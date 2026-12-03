"""Production adapter. Private DNS credentials and the ACME account stay on this server."""
import ipaddress
import os
from pathlib import Path
import subprocess
import sys

from broker import DEVICE, LAN


def setting(name):
    path = Path(os.environ[name])
    if not path.is_absolute():
        raise ValueError(f"{name} must be absolute")
    return str(path)


def main():
    action, name, *arguments = sys.argv[1:]
    zone = os.environ["WINDROP_DEVICE_ZONE"]
    if not DEVICE.fullmatch(name) or name.split(".", 1)[1] != zone:
        raise ValueError("Unexpected device zone")
    if action in ("address", "remove"):
        address = None
        if action == "address":
            address, = arguments
            address = ipaddress.IPv4Address(address)
            if not any(address in network for network in LAN):
                raise ValueError("Expected RFC1918")
        elif arguments:
            raise ValueError("Unexpected arguments")
        dns = ipaddress.ip_address(os.environ["WINDROP_A_DNS_SERVER"])
        commands = [f"server {dns}", f"zone {zone}.", f"update delete {name}. A"]
        if address:
            commands.append(f"update add {name}. 30 A {address}")
        subprocess.run([setting("WINDROP_NSUPDATE"), "-k", setting("WINDROP_A_TSIG")],
                       input="\n".join([*commands, "send", ""]), text=True, timeout=10, check=True)
        return
    if action != "issue":
        raise ValueError("Unexpected adapter action")
    csr, fullchain = map(Path, arguments)
    if not csr.is_absolute() or fullchain.parent != csr.parent:
        raise ValueError("Invalid CSR workspace")
    directory = os.environ["WINDROP_ACME_DIRECTORY"]
    if not directory.startswith("https://"):
        raise ValueError("Expected HTTPS ACME directory")
    subprocess.run([
        setting("WINDROP_CERTBOT"), "certonly", "--non-interactive", "--agree-tos",
        "--email", os.environ["WINDROP_ACME_EMAIL"], "--server", directory,
        "--config-dir", setting("WINDROP_ACME_CONFIG"), "--work-dir", setting("WINDROP_ACME_WORK"),
        "--logs-dir", setting("WINDROP_ACME_LOGS"), "--preferred-challenges", "dns",
        "--dns-rfc2136", "--dns-rfc2136-credentials", setting("WINDROP_TXT_CREDENTIALS"),
        "--dns-rfc2136-propagation-seconds", os.environ.get("WINDROP_DNS_PROPAGATION", "30"),
        "--csr", str(csr), "--cert-path", str(csr.parent / "leaf.pem"),
        "--chain-path", str(csr.parent / "chain.pem"), "--fullchain-path", str(fullchain),
    ], check=True, timeout=110)


if __name__ == "__main__":
    main()
