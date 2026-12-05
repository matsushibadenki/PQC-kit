"""Run the Java AAR consumer checks on the specified running Android emulator."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("serial", help="adb emulator serial, e.g. emulator-5554")
args = parser.parse_args()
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
outputs = Path(__file__).resolve().parent / "sample/build/outputs/apk"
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
    subprocess.run(["cargo", "test", "--locked", "-p", "pqc-kit", "--test", "frozen_profile",
                    "android_profile1_reply", "--", "--ignored", "--exact"], check=True,
                   env=dict(os.environ, PQC_ANDROID_EXCHANGE=exchange), cwd=Path(__file__).resolve().parent)

# The second instrumentation process must recover the enrolled signer from storage.
device("shell", "am", "force-stop", "org.pqckit.sample")
# Rust keeps the issuing verifier and login alive while the emulator signs its challenge.
env = dict(os.environ, PQC_ANDROID_SERIAL=args.serial)
if sdk:
    env["PATH"] = str(Path(sdk) / "platform-tools") + os.pathsep + env["PATH"]
subprocess.run(["cargo", "test", "--locked", "-p", "pqc-kit", "--test", "device_auth",
                "android_client_exchange", "--", "--ignored", "--exact"], check=True,
               cwd=Path(__file__).resolve().parent, env=env, timeout=300)
