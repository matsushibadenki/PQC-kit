"""Run the Java AAR consumer checks on the specified running Android emulator."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from install_splits import install_splits, split_identity

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("serial", help="adb emulator serial, e.g. emulator-5554")
variant = parser.add_mutually_exclusive_group()
variant.add_argument("--minified", action="store_true", help="run the R8 consumer APK instead of the debug suite")
variant.add_argument("--splits", type=Path, help="install and test device-specific R8 APKs on 16 KiB pages")
parser.add_argument("--require-16k", action="store_true",
                    help="require a runtime page size of 16384 bytes before installing either APK")
parser.add_argument("--upgrade-to", type=Path, metavar="SPLITS",
                    help="update --splits in place and authenticate with its original enrollment")
args = parser.parse_args()
if args.upgrade_to and not args.splits:
    parser.error("--upgrade-to requires --splits")
sdk = os.environ.get("ANDROID_HOME")
adb = [str(Path(sdk) / "platform-tools/adb") if sdk else "adb", "-s", args.serial]

def device(*command):
    return subprocess.check_output([*adb, *command], text=True, timeout=120).strip()

if device("shell", "getprop", "ro.kernel.qemu") != "1" and device("shell", "getprop", "ro.boot.qemu") != "1":
    raise SystemExit("Select an Android emulator with adb devices")
abis = device("shell", "getprop", "ro.product.cpu.abilist")
if "arm64-v8a" not in abis.split(","):
    raise SystemExit("This AAR requires arm64-v8a")
if device("shell", "getprop", "sys.boot_completed") != "1":
    raise SystemExit("Wait for the emulator to finish booting")
print("Android API", device("shell", "getprop", "ro.build.version.sdk"), abis, flush=True)
if args.require_16k or args.splits:
    page_size = device("shell", "getconf", "PAGE_SIZE")
    if page_size != "16384":
        raise SystemExit(f"Expected 16384-byte memory pages on {args.serial}, got {page_size}")
    print(f"Verified runtime page size on {args.serial}: {page_size} bytes", flush=True)
outputs = Path(__file__).resolve().parent / "sample/build/outputs/apk"


def run_rust_test(suite, test, **settings):
    env = dict(os.environ, PQC_ANDROID_SERIAL=args.serial, **settings)
    if sdk:
        env["PATH"] = str(Path(sdk) / "platform-tools") + os.pathsep + env["PATH"]
    run = subprocess.run(["cargo", "test", "--locked", "-p", "pqc-kit", "--test", suite,
                          test, "--", "--ignored", "--exact", "--format", "pretty"],
                         cwd=Path(__file__).resolve().parent, env=env, timeout=300,
                         stdout=subprocess.PIPE, text=True)
    print(run.stdout, flush=True)
    run.check_returncode()
    # Cargo also returns success when the filter matches zero tests.
    if f"test {test} ... ok" not in run.stdout.splitlines():
        raise SystemExit(f"The Rust integration test did not run: {test}")


if args.splits:
    if args.upgrade_to:
        before, original_cert = split_identity(args.splits)
        after, update_cert = split_identity(args.upgrade_to)
        if after <= before or original_cert != update_cert:
            raise SystemExit("Upgrade requires a higher versionCode and the same app signing certificate")
        print(f"Testing versionCode {before} -> {after}, app signer SHA-256 {original_cert}", flush=True)
        install_splits(args.splits, adb, before)
        run_rust_test("device_auth", "android_split_upgrade_keeps_signer",
                      PQC_ANDROID_UPDATE_SPLITS=str(args.upgrade_to.resolve()),
                      PQC_ANDROID_UPDATE_VERSION=str(after), PQC_ANDROID_PYTHON=sys.executable)
    else:
        install_splits(args.splits, adb)
        run_rust_test("device_auth", "android_minified_client_exchange")
    raise SystemExit(0)

if args.minified or args.require_16k:
    verify = [sys.executable, Path(__file__).with_name("verify-packages.py")]
    if args.minified:
        verify.append("--minified")
    subprocess.run(verify, check=True)

if args.minified:
    print(device("install", "-r", "-t", str(outputs / "minified/sample-minified.apk")), flush=True)
    run_rust_test("device_auth", "android_minified_client_exchange")
    raise SystemExit(0)

for apk in ("debug/sample-debug.apk", "androidTest/debug/sample-debug-androidTest.apk"):
    print(device("install", "-r", "-t", str(outputs / apk)), flush=True)
report = device("shell", "am", "instrument", "-w",
                "org.pqckit.sample.test/org.pqckit.sample.Profile1Instrumentation")
print(report)
if not {"INSTRUMENTATION_RESULT: profile1=passed", "INSTRUMENTATION_RESULT: enrollment=saved",
        "INSTRUMENTATION_RESULT: removal=interrupted", "INSTRUMENTATION_CODE: -1"}.issubset(report.splitlines()):
    raise SystemExit("The installed AAR consumer did not pass the Profile 1 checks")
with tempfile.TemporaryDirectory(prefix="pqc-android-") as exchange:
    for name in ("android.envelope", "android.signature"):
        data = subprocess.check_output([*adb, "exec-out", "run-as", "org.pqckit.sample",
                                        "cat", "files/" + name], timeout=30)
        (Path(exchange) / name).write_bytes(data)
    run_rust_test("frozen_profile", "android_profile1_reply", PQC_ANDROID_EXCHANGE=exchange)

# The second instrumentation process must recover the enrolled signer from storage.
device("shell", "am", "force-stop", "org.pqckit.sample")
run_rust_test("device_auth", "android_client_exchange")
