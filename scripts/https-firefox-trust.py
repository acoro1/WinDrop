"""Import a CA into the NSS database of a new, test-owned Firefox profile."""
import ctypes as c
import os
from pathlib import Path
import ssl
import sys


class Item(c.Structure):
    _fields_ = [("type", c.c_uint), ("data", c.c_void_p), ("length", c.c_uint)]


class Trust(c.Structure):
    _fields_ = [("ssl", c.c_uint), ("email", c.c_uint), ("objects", c.c_uint)]


def install(binary, profile, pem):
    artifacts = Path("artifacts").resolve()
    if not binary.is_relative_to(artifacts / "https-tools" / "browsers"):
        raise ValueError("Expected the test Firefox installation")
    if profile.parent.parent != artifacts or not profile.parent.name.startswith("https-browser-"):
        raise ValueError("Expected an isolated WinDrop test profile")
    profile.mkdir()
    with os.add_dll_directory(str(binary.parent)):
        c.CDLL(str(binary.parent / "mozglue.dll"))
        nss = c.CDLL(str(binary.parent / "nss3.dll"))

        def bind(name, result, *arguments):
            function = getattr(nss, name)
            function.restype, function.argtypes = result, arguments
            return function

        p, i, s = c.c_void_p, c.c_int, c.c_char_p
        init = bind("NSS_InitReadWrite", i, s)
        shutdown = bind("NSS_Shutdown", i)
        db = bind("CERT_GetDefaultCertDB", p)
        slot = bind("PK11_GetInternalKeySlot", p)
        need_pin = bind("PK11_NeedUserInit", i, p)
        init_pin = bind("PK11_InitPin", i, p, s, s)
        free_slot = bind("PK11_FreeSlot", None, p)
        temporary = bind("CERT_NewTempCertificate", p, p, c.POINTER(Item), s, i, i)
        destroy = bind("CERT_DestroyCertificate", None, p)
        decode_trust = bind("CERT_DecodeTrustString", i, c.POINTER(Trust), s)
        import_certificate = bind("PK11_ImportCert", i, p, p, c.c_ulong, s, i)
        change_trust = bind("CERT_ChangeCertTrust", i, p, p, c.POINTER(Trust))
        get_error = bind("PORT_GetError", i)

        def check(result, operation):
            if result != 0:
                raise RuntimeError(f"NSS {operation} failed ({get_error()})")

        check(init(("sql:" + str(profile)).encode()), "initialization")
        key_slot = cert = None
        try:
            handle = db()
            key_slot = slot()
            if not handle or not key_slot:
                raise RuntimeError("NSS database or internal slot unavailable")
            if need_pin(key_slot):
                check(init_pin(key_slot, None, b""), "database setup")
            der = ssl.PEM_cert_to_DER_cert(pem.read_text(encoding="ascii"))
            raw = c.create_string_buffer(der)
            item = Item(0, c.cast(raw, p), len(der))
            nick = b"WinDrop isolated HTTPS test CA"
            cert = temporary(handle, c.byref(item), None, 0, 1)
            if not cert:
                raise RuntimeError(f"NSS certificate decoding failed ({get_error()})")
            check(import_certificate(key_slot, cert, 0, nick, 0), "certificate import")
            trust = Trust()
            check(decode_trust(c.byref(trust), b"C,,"), "trust decoding")
            check(change_trust(handle, cert, c.byref(trust)), "server CA trust")
        finally:
            if cert:
                destroy(cert)
            if key_slot:
                free_slot(key_slot)
            check(shutdown(), "shutdown")


if __name__ == "__main__":
    install(*(Path(value).resolve() for value in sys.argv[1:]))
