"""Install the sample split APKs and verify Package Manager's installed bytes."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
from zipfile import ZipFile

PACKAGE = "org.pqckit.sample.r8"


def build_tool(name):
    sdk = os.environ.get("ANDROID_HOME")
    return str(Path(sdk) / "build-tools/35.0.0" / name) if sdk else name


def verify_same_split_payloads(first, retry):
    # APK signing blocks are outside the ZIP entries. Omit only JAR signature metadata.
    jar_signature = re.compile(r"META-INF/(?:MANIFEST\.MF|[^/]+\.(?:SF|RSA|DSA|EC)|SIG-[^/]+)", re.IGNORECASE)

    def payload(apk):
        entries = {}
        with ZipFile(apk) as archive:
            for entry in archive.infolist():
                if entry.is_dir() or jar_signature.fullmatch(entry.filename):
                    continue
                if entry.filename in entries:
                    raise SystemExit(f"Duplicate APK entry {entry.filename} in {apk}")
                entries[entry.filename] = hashlib.sha256(archive.read(entry)).digest()
        return entries

    names = {apk.name for apk in first.glob("*.apk")}
    if not names or names != {apk.name for apk in retry.glob("*.apk")}:
        raise SystemExit("The rejected and retried versions must contain the same split APKs")
    for name in sorted(names):
        if payload(first / name) != payload(retry / name):
            raise SystemExit(f"Application contents differ between signatures for {name}")
    print(f"Verified identical application contents in {len(names)} re-signed APKs", flush=True)


def split_identity(directory, device_api=None, previous_signer=None, require_no_rollback=False, *, require_no_lineage=False):
    apks = sorted(directory.glob("*.apk"))
    if directory / "base-master.apk" not in apks:
        raise SystemExit(f"Missing base-master.apk in {directory}")
    identities = set()
    for apk in apks:
        manifest = subprocess.check_output([build_tool("aapt"), "dump", "badging", apk], text=True)
        package = re.search(r"^package: name='([^']+)' versionCode='([0-9]+)'", manifest, re.MULTILINE)
        if not package or package[1] != PACKAGE:
            raise SystemExit(f"Expected {PACKAGE} in {apk}")
        signer = build_tool("apksigner")
        api_range = ["--min-sdk-version", device_api, "--max-sdk-version", device_api] if device_api else []
        report = subprocess.check_output([signer, "verify", *api_range, "--print-certs", apk], text=True)
        certs = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([0-9a-fA-F]{64})$", report, re.MULTILINE)
        if len(certs) != 1:
            raise SystemExit(f"Expected exactly one verified app signer in {apk}")
        current = certs[0].lower()
        if previous_signer is not None or require_no_lineage:
            lineage = subprocess.run([signer, "lineage", "--in", apk, "--print-certs"],
                                     capture_output=True, text=True)
        if require_no_lineage:
            # Build Tools 35 reports this specific diagnostic for a verified standalone APK.
            diagnostic = (lineage.stdout + lineage.stderr).strip()
            if lineage.returncode != 1 or diagnostic != "The provided APK does not contain a valid lineage.":
                raise SystemExit(f"Could not confirm the absence of a signing lineage in {apk}: {diagnostic}")
        if previous_signer is not None:
            if lineage.returncode != 0:
                raise SystemExit(f"Could not verify the signing lineage embedded in {apk}: {lineage.stderr.strip()}")
            history = re.findall(r"^signer #\d+ in lineage certificate sha-256 digest: ([0-9a-f]{64})$",
                                 lineage.stdout.lower(), re.MULTILINE)
            if current == previous_signer or history[-2:] != [previous_signer, current]:
                raise SystemExit(f"Missing the expected old-to-new signing certificate rotation in {apk}")
            if require_no_rollback:
                # Capabilities belong to individual certificates. Check the old signer's block.
                blocks = re.split(r"^Signer #\d+ in lineage certificate DN:", lineage.stdout, flags=re.MULTILINE)
                if len(blocks) < 3 or not re.search(r"^Has rollback capability\s*:\s*false$",
                                                    blocks[-2], re.MULTILINE):
                    raise SystemExit(f"Expected rollback capability to be disabled for the retired signer in {apk}")
        identities.add((int(package[2]), current))
    if len(identities) != 1:
        raise SystemExit(f"Version or signing certificate differs between APKs in {directory}")
    return identities.pop()


def verify_installed(directory, adb, expected_version):
    def device(*command):
        return subprocess.check_output([*adb, *command], text=True, timeout=120).strip()

    apks = sorted(directory.glob("*.apk"))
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


def install_splits(directory, adb, expected_version=None, rejected_against=None):
    subprocess.run([sys.executable, Path(__file__).with_name("verify-packages.py"),
                    "--splits", directory], check=True)
    apks = sorted(directory.glob("*.apk"))
    install = subprocess.run([*adb, "install-multiple", "-r", "-t", *apks], timeout=120,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    print(install.stdout.strip(), flush=True)
    if rejected_against is None:
        install.check_returncode()
        verify_installed(directory, adb, expected_version)
    else:
        if (install.returncode == 0 or "INSTALL_FAILED_UPDATE_INCOMPATIBLE" not in install.stdout
                or "signatures do not match" not in install.stdout):
            raise SystemExit("Expected Package Manager to reject the update for a signing mismatch")
        device_api = subprocess.check_output([*adb, "shell", "getprop", "ro.build.version.sdk"],
                                             text=True, timeout=30).strip()
        original_version, _ = split_identity(rejected_against, device_api)
        verify_installed(rejected_against, adb, original_version)
        # Start authentication in a fresh process, with only the persisted credential available.
        subprocess.run([*adb, "shell", "am", "force-stop", PACKAGE], check=True, timeout=30)


if __name__ == "__main__":
    # Called mid-login by the Rust integration test, with its verifier still alive.
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("directory", type=Path)
    parser.add_argument("version", type=int)
    parser.add_argument("--rejected-against", type=Path, metavar="ORIGINAL_SPLITS")
    args = parser.parse_args()
    install_splits(args.directory, ["adb", "-s", args.serial], args.version, args.rejected_against)
