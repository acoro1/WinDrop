"""Loopback-only HTTPS enrollment backend. The TLS ingress is a separate reverse proxy."""

import argparse
from contextlib import closing, contextmanager
import hashlib
import hmac
import ipaddress
import json
import os
from pathlib import Path
import re
import secrets
import sqlite3
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from cryptography import x509
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ec

DEVICE = re.compile(r"[a-f0-9]{32}\.(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?")
TOKEN = re.compile(r"[0-9a-f]{64}")
LAN = tuple(map(ipaddress.IPv4Network, ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")))
MAX_REQUEST = 8192
RENEW_BEFORE = 14 * 86400


class Rejected(Exception):
    def __init__(self, status):
        self.status = status


def key_bytes(key):
    return key.public_bytes(serialization.Encoding.DER, serialization.PublicFormat.SubjectPublicKeyInfo)


def request_key(pem, hostname):
    csr = x509.load_pem_x509_csr(pem)
    if len(csr.extensions) != 1 or len(csr.subject) != 0:
        raise ValueError("Unexpected CSR signature, extensions or subject")
    san = csr.extensions.get_extension_for_class(x509.SubjectAlternativeName).value
    key = csr.public_key()
    if (list(san) != [x509.DNSName(hostname)] or not isinstance(key, ec.EllipticCurvePublicKey)
            or not isinstance(key.curve, ec.SECP256R1) or not csr.is_signature_valid):
        raise ValueError("Unexpected CSR identity or key")
    return key_bytes(key)


class Broker:
    def __init__(self, database, adapter, weekly_orders=40):
        self.database = database
        self.adapter = adapter
        self.weekly_orders = weekly_orders
        self.operation = threading.Lock()
        with self.connect() as db:
            db.executescript("""
                CREATE TABLE IF NOT EXISTS devices (
                    name TEXT PRIMARY KEY, digest TEXT, address TEXT, updated INTEGER DEFAULT 0,
                    csr TEXT, certificate TEXT, expires INTEGER DEFAULT 0, attempt INTEGER DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS orders (attempt INTEGER NOT NULL);
            """)

    @contextmanager
    def connect(self):
        with closing(sqlite3.connect(self.database, timeout=3)) as db, db:
            db.row_factory = sqlite3.Row
            yield db

    def register(self, endpoint, domain, output):
        from urllib.parse import urlsplit
        parsed = urlsplit(endpoint)
        if (parsed.scheme != "https" or not parsed.hostname or parsed.username is not None
                or parsed.password is not None or parsed.path != "/v1/direct" or parsed.query or parsed.fragment):
            raise ValueError("Expected HTTPS endpoint ending in /v1/direct")
        name, token = f"{secrets.token_hex(16)}.{domain}", secrets.token_hex(32)
        if len(name) > 253 or not DEVICE.fullmatch(name):
            raise ValueError("Invalid production DNS suffix")
        descriptor = os.open(output, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
        try:
            with os.fdopen(descriptor, "w", encoding="utf-8") as file, self.connect() as db:
                db.execute("INSERT INTO devices(name,digest) VALUES(?,?)", (name, hashlib.sha256(token.encode()).hexdigest()))
                json.dump({"endpoint": endpoint, "hostname": name, "token": token}, file)
        except Exception:
            Path(output).unlink(missing_ok=True)
            raise

    def revoke(self, name):
        if not DEVICE.fullmatch(name):
            raise ValueError("Invalid hostname")
        with self.connect() as db:
            updated = db.execute("UPDATE devices SET digest=NULL WHERE name=?", (name,))
            if not updated.rowcount:
                raise ValueError("Unknown device")
        # Revocation of the capability takes effect even if DNS removal needs a retry.
        self.adapter("remove", name)

    def authenticate(self, name, auth):
        if not isinstance(name, str) or not DEVICE.fullmatch(name) or not auth.startswith("Bearer "):
            raise Rejected(401)
        token = auth[7:]
        if not TOKEN.fullmatch(token):
            raise Rejected(401)
        with self.connect() as db:
            record = db.execute("SELECT * FROM devices WHERE name=?", (name,)).fetchone()
        expected = record["digest"] if record and record["digest"] else "0" * 64
        equal = hmac.compare_digest(expected, hashlib.sha256(token.encode()).hexdigest())
        if not equal or not record or not record["digest"]:
            raise Rejected(401)
        return record

    def order(self, payload, auth):
        if not isinstance(payload, dict) or set(payload) != {"hostname", "address", "csr"}:
            raise Rejected(400)
        name, address, csr = payload["hostname"], payload["address"], payload["csr"]
        record = self.authenticate(name, auth)
        try:
            if not isinstance(address, str):
                raise ValueError("Expected address")
            ip = ipaddress.IPv4Address(address)
            if not any(ip in network for network in LAN):
                raise ValueError("Not RFC1918")
            if csr is not None and (not isinstance(csr, str) or len(csr) > 4096):
                raise ValueError("Invalid CSR")
            pem = csr.encode("ascii") if csr is not None else None
            public = request_key(pem, name) if pem is not None else None
        except (ValueError, UnicodeError, x509.ExtensionNotFound):
            raise Rejected(400) from None
        if not self.operation.acquire(blocking=False):
            raise Rejected(503)
        try:
            # Refresh authorization/state after entering the serialized mutation lane.
            record = self.authenticate(name, auth)
            current = int(time.time())
            if record["address"] != str(ip):
                if current - record["updated"] < 30:
                    raise Rejected(429)
                self.adapter("address", name, str(ip))
                with self.connect() as db:
                    db.execute("UPDATE devices SET address=?,updated=? WHERE name=?", (str(ip), current, name))
            if pem is None:
                return {"certificate": None}
            fingerprint = hashlib.sha256(pem).hexdigest()
            if record["expires"] > current + RENEW_BEFORE:
                if record["csr"] != fingerprint:
                    raise Rejected(429)
                return {"certificate": record["certificate"]}
            if current - record["attempt"] < 300:
                raise Rejected(429)
            with self.connect() as db:
                db.execute("BEGIN IMMEDIATE")
                db.execute("DELETE FROM orders WHERE attempt <= ?", (current - 7 * 86400,))
                if db.execute("SELECT count(*) FROM orders").fetchone()[0] >= self.weekly_orders:
                    raise Rejected(429)
                db.execute("INSERT INTO orders VALUES(?)", (current,))
                db.execute("UPDATE devices SET attempt=? WHERE name=?", (current, name))
            with tempfile.TemporaryDirectory(prefix="windrop-csr-") as directory:
                source, fullchain = Path(directory, "request.pem"), Path(directory, "fullchain.pem")
                source.write_bytes(pem)
                self.adapter("issue", name, str(source), str(fullchain))
                with fullchain.open("rb") as file:
                    chain = file.read(32769)
                if len(chain) > 32768:
                    raise ValueError("Oversized chain")
                leaf = x509.load_pem_x509_certificates(chain)[0]
                expires = int(leaf.not_valid_after_utc.timestamp())
                san = leaf.extensions.get_extension_for_class(x509.SubjectAlternativeName).value
                if (list(san) != [x509.DNSName(name)] or key_bytes(leaf.public_key()) != public
                        or expires <= current + 120 or leaf.not_valid_before_utc.timestamp() > time.time()):
                    raise ValueError("Incorrect issued certificate")
            with self.connect() as db:
                db.execute("UPDATE devices SET csr=?,certificate=?,expires=? WHERE name=?",
                           (fingerprint, chain.decode("ascii"), expires, name))
            return {"certificate": chain.decode("ascii")}
        finally:
            self.operation.release()


class LocalServer(ThreadingHTTPServer):
    daemon_threads = True
    slots = threading.BoundedSemaphore(8)

    def process_request(self, request, address):
        if not self.slots.acquire(blocking=False):
            self.shutdown_request(request)
            return
        try:
            request.settimeout(8)
            super().process_request(request, address)
        except BaseException:
            self.slots.release()
            raise

    def process_request_thread(self, request, address):
        try:
            super().process_request_thread(request, address)
        finally:
            self.slots.release()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        try:
            if self.path != "/v1/direct":
                raise Rejected(404)
            lengths = self.headers.get_all("Content-Length", [])
            if (len(lengths) != 1 or not re.fullmatch(r"[0-9]{1,5}", lengths[0])
                    or not 1 <= int(lengths[0]) <= MAX_REQUEST or "Transfer-Encoding" in self.headers
                    or len(self.headers.get_all("Authorization", [])) != 1):
                raise Rejected(400)
            payload = self.rfile.read(int(lengths[0]))
            reply = self.server.broker.order(json.loads(payload), self.headers["Authorization"])
            status = 200
        except Rejected as error:
            status, reply = error.status, {}
        except (ValueError, TimeoutError):
            status, reply = 400, {}
        except (OSError, sqlite3.Error, subprocess.SubprocessError, x509.ExtensionNotFound):
            status, reply = 503, {}
        body = json.dumps(reply).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", required=True, type=Path)
    parser.add_argument("--adapter", help="Absolute executable followed by fixed arguments as a JSON list")
    parser.add_argument("--weekly-orders", type=int, default=40)
    commands = parser.add_subparsers(dest="action", required=True)
    register = commands.add_parser("register")
    register.add_argument("endpoint")
    register.add_argument("domain")
    register.add_argument("output")
    revoke = commands.add_parser("revoke")
    revoke.add_argument("hostname")
    serve = commands.add_parser("serve")
    serve.add_argument("--port", type=int, default=8787)
    args = parser.parse_args()
    command = json.loads(args.adapter) if args.adapter else []
    if args.action != "register" and (not isinstance(command, list) or not command or not Path(command[0]).is_absolute()):
        parser.error("Configure a trusted absolute adapter executable")
    if args.weekly_orders < 1:
        parser.error("Weekly order budget must be positive")

    def adapter(*parameters):
        subprocess.run([*command, *parameters], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, timeout=120, check=True)

    broker = Broker(args.db, adapter, args.weekly_orders)
    if args.action == "register":
        broker.register(args.endpoint, args.domain, args.output)
    elif args.action == "revoke":
        broker.revoke(args.hostname)
    else:
        with LocalServer(("127.0.0.1", args.port), Handler) as server:
            server.broker = broker
            server.serve_forever()


if __name__ == "__main__":
    main()
