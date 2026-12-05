"""Install the sample split APKs and verify Package Manager's installed bytes."""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys

PACKAGE = "org.pqckit.sample.r8"


def build_tool(name):
    sdk = os.environ.get("ANDROID_HOME")
    return str(Path(sdk) / "build-tools/35.0.0" / name) if sdk else name


def split_identity(directory):
    base = directory / "base-master.apk"
    manifest = subprocess.check_output([build_tool("aapt"), "dump", "badging", base], text=True)
    package = re.search(r"^package: name='([^']+)' versionCode='([0-9]+)'", manifest, re.MULTILINE)
    if not package or package[1] != PACKAGE:
        raise SystemExit(f"Expected {PACKAGE} in {base}")
    report = subprocess.check_output([build_tool("apksigner"), "verify", "--print-certs", base], text=True)
    certs = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([0-9a-fA-F]{64})$", report, re.MULTILINE)
    if len(certs) != 1:
        raise SystemExit(f"Expected exactly one verified app signer in {base}")
    return int(package[2]), certs[0].lower()


def install_splits(directory, adb, expected_version=None):
    def device(*command):
        return subprocess.check_output([*adb, *command], text=True, timeout=120).strip()

    subprocess.run([sys.executable, Path(__file__).with_name("verify-packages.py"),
                    "--splits", directory], check=True)
    apks = sorted(directory.glob("*.apk"))
    print(device("install-multiple", "-r", "-t", *map(str, apks)), flush=True)
    # Match Package Manager's installed bytes, including every split, before testing JNI.
    installed = device("shell", "pm", "path", PACKAGE).splitlines()
    local_hashes = sorted(hashlib.sha256(apk.read_bytes()).hexdigest() for apk in apks)
    remote_hashes = []
    for line in installed:
        if not line.startswith("package:"):
            raise SystemExit(f"Unexpected Package Manager path: {line}")
        remote_hashes.append(device("shell", "sha256sum", line[len("package:"):]).split()[0])
    if sorted(remote_hashes) != local_hashes:
        raise SystemExit("Installed APKs differ from the verified device-specific split set")
    print(f"Verified {len(apks)} installed APKs by SHA-256", flush=True)
    if expected_version is not None:
        info = device("shell", "dumpsys", "package", PACKAGE)
        versions = re.findall(r"^\s*versionCode=(\d+)\b", info, re.MULTILINE)
        if versions != [str(expected_version)]:
            raise SystemExit(f"Expected installed versionCode {expected_version}, got {versions}")
        print(f"Verified installed versionCode {expected_version}", flush=True)


if __name__ == "__main__":
    # Called mid-login by the Rust integration test, with its verifier still alive.
    serial, directory, version = sys.argv[1:]
    install_splits(Path(directory), ["adb", "-s", serial], int(version))
