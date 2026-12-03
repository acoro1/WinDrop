import datetime as dt
import hashlib
import ipaddress
import json
from pathlib import Path
import ssl
import tempfile
import threading
import unittest
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import ExtendedKeyUsageOID, NameOID

from broker import Broker, Handler, LocalServer, Rejected


def ca():
    time = dt.datetime.now(dt.timezone.utc)
    key = ec.generate_private_key(ec.SECP256R1())
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "WinDrop isolated TLS lab")])
    cert = (x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key())
            .serial_number(x509.random_serial_number()).not_valid_before(time - dt.timedelta(days=1))
            .not_valid_after(time + dt.timedelta(days=120))
            .add_extension(x509.BasicConstraints(ca=True, path_length=1), critical=True)
            .add_extension(x509.SubjectKeyIdentifier.from_public_key(key.public_key()), critical=False)
            .sign(key, hashes.SHA256()))
    return key, cert


def leaf(issuer, public, names):
    root_key, root = issuer
    time = dt.datetime.now(dt.timezone.utc)
    return (x509.CertificateBuilder().subject_name(x509.Name([])).issuer_name(root.subject).public_key(public)
            .serial_number(x509.random_serial_number()).not_valid_before(time - dt.timedelta(days=1))
            .not_valid_after(time + dt.timedelta(days=60))
            .add_extension(x509.SubjectAlternativeName(names), critical=True)
            .add_extension(x509.ExtendedKeyUsage([ExtendedKeyUsageOID.SERVER_AUTH]), critical=False)
            .add_extension(x509.AuthorityKeyIdentifier.from_issuer_public_key(root_key.public_key()), critical=False)
            .sign(root_key, hashes.SHA256()))


def fixture(directory):
    directory.mkdir()
    root_key, root = ca()
    key = ec.generate_private_key(ec.SECP256R1())
    cert = leaf((root_key, root), key.public_key(),
                [x509.IPAddress(ipaddress.IPv4Address("127.0.0.1")), x509.DNSName("localhost")])
    (directory / "ca.pem").write_bytes(root.public_bytes(serialization.Encoding.PEM))
    (directory / "chain.pem").write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    (directory / "key.pem").write_bytes(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))


def csr(name, *additional):
    return (x509.CertificateSigningRequestBuilder().subject_name(x509.Name([]))
            .add_extension(x509.SubjectAlternativeName([x509.DNSName(n) for n in (name, *additional)]), False)
            .sign(ec.generate_private_key(ec.SECP256R1()), hashes.SHA256())
            .public_bytes(serialization.Encoding.PEM).decode())


class EnrollmentTests(unittest.TestCase):
    def setUp(self):
        context = tempfile.TemporaryDirectory()
        self.addCleanup(context.cleanup)
        directory = Path(context.name)
        self.calls = []
        self.root = ca()
        self.broker = Broker(directory / "state.db", self.adapter, weekly_orders=2)
        profile = directory / "enroll.json"
        self.broker.register("https://control.example.com/v1/direct", "devices.example.com", profile)
        self.enrollment = json.loads(profile.read_text())
        self.name = self.enrollment["hostname"]
        self.auth = "Bearer " + self.enrollment["token"]
        self.request = {"hostname": self.name, "address": "192.168.10.8", "csr": csr(self.name)}

    def adapter(self, action, name, *args):
        self.calls.append((action, name))
        if action == "issue":
            request = x509.load_pem_x509_csr(Path(args[0]).read_bytes())
            cert = leaf(self.root, request.public_key(), [x509.DNSName(name)])
            Path(args[1]).write_bytes(cert.public_bytes(serialization.Encoding.PEM))

    def denied(self, payload, expected, auth=None):
        with self.assertRaises(Rejected) as failure:
            self.broker.order(payload, auth or self.auth)
        self.assertEqual(failure.exception.status, expected)

    def test_scoped_issuance_address_change_renewal_and_revocation(self):
        first = self.broker.order(self.request, self.auth)
        self.assertIn("BEGIN CERTIFICATE", first["certificate"])
        self.assertEqual(self.broker.order(self.request, self.auth), first)
        self.denied({**self.request, "csr": csr(self.name)}, 429)
        new_address = {**self.request, "address": "172.20.2.9", "csr": None}
        self.denied(new_address, 429)
        with self.broker.connect() as database:
            database.execute("UPDATE devices SET updated=0,expires=0,attempt=0")
        self.assertEqual(self.broker.order(new_address, self.auth), {"certificate": None})
        renewed = self.broker.order({**new_address, "csr": csr(self.name)}, self.auth)
        self.assertNotEqual(first, renewed)
        with self.broker.connect() as database:
            database.execute("UPDATE devices SET expires=0,attempt=0")
        self.denied({**new_address, "csr": csr(self.name)}, 429)
        self.broker.revoke(self.name)
        self.denied(new_address, 401)
        self.assertEqual([x[0] for x in self.calls], ["address", "issue", "address", "issue", "remove"])

    def test_disallows_other_names_wildcards_public_addresses_and_bad_tokens(self):
        for value in ("8.8.8.8", "127.0.0.1", "169.254.1.1", "100.64.0.1"):
            self.denied({**self.request, "address": value}, 400)
        self.denied(self.request, 401, "Bearer " + "0" * 64)
        self.denied({**self.request, "hostname": "0"*32 + ".devices.example.com"}, 401)
        for request in (csr("other.example.com"), csr(self.name, "*.example.com"), "broken"):
            self.denied({**self.request, "csr": request}, 400)
        self.assertFalse(self.calls)
        raw = self.broker.database.read_bytes()
        self.assertNotIn(self.enrollment["token"].encode(), raw)
        self.assertIn(hashlib.sha256(self.enrollment["token"].encode()).hexdigest().encode(), raw)

    def test_https_control_wire_validates_server_and_device(self):
        directory = self.broker.database.parent / "control"
        fixture(directory)
        with LocalServer(("127.0.0.1", 0), Handler) as server:
            server.broker = self.broker
            tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            tls.load_cert_chain(directory / "chain.pem", directory / "key.pem")
            server.socket = tls.wrap_socket(server.socket, server_side=True)
            worker = threading.Thread(target=server.serve_forever)
            worker.start()
            try:
                address = f"https://127.0.0.1:{server.server_port}/v1/direct"
                body = json.dumps(self.request).encode()
                request = Request(address, body, {"Authorization": self.auth})
                with self.assertRaises(URLError) as unknown:
                    urlopen(request, timeout=5)
                self.assertIsInstance(unknown.exception.reason, ssl.SSLCertVerificationError)
                trusted = ssl.create_default_context(cafile=str(directory / "ca.pem"))
                with urlopen(request, context=trusted, timeout=5) as response:
                    self.assertIn("BEGIN CERTIFICATE", json.load(response)["certificate"])
                with self.assertRaises(HTTPError) as forbidden:
                    urlopen(Request(address, body, {"Authorization": "Bearer " + "0" * 64}),
                            context=trusted, timeout=5)
                self.assertEqual(forbidden.exception.code, 401)
            finally:
                server.shutdown()
                worker.join()


if __name__ == "__main__":
    import sys
    if len(sys.argv) == 3 and sys.argv[1] == "fixture":
        fixture(Path(sys.argv[2]))
    else:
        unittest.main()
