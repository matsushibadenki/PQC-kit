"""Check the release AAR's ARM64 library through an installed Android app."""
import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tests"))
from profile1_evidence import evidence, load_corpus, sha256

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("serial")
parser.add_argument("output", type=Path)
args = parser.parse_args()
android = Path(__file__).resolve().parent
aar = android / "library/build/outputs/aar/library-release.aar"
outputs = android / "sample/build/outputs/apk"
apk = outputs / "debug/sample-debug.apk"
test_apk = outputs / "androidTest/debug/sample-debug-androidTest.apk"
adb = Path(os.environ["ANDROID_HOME"]) / "platform-tools/adb"


def device(*command, timeout=90):
    return subprocess.check_output([adb, "-s", args.serial, *command], text=True, timeout=timeout).strip()


corpus_sha, cases, _ = load_corpus()
subprocess.run([sys.executable, android / "verify-packages.py"], check=True)
device("install", "--abi", "arm64-v8a", "-r", "-t", apk)
device("install", "-r", "-t", test_apk)
installed = device("shell", "pm", "path", "org.pqckit.sample").removeprefix("package:")
if not installed.startswith("/") or "\n" in installed:
    raise RuntimeError("Expected one installed sample APK")
if device("shell", "sha256sum", installed).split()[0] != sha256(apk.read_bytes()):
    raise RuntimeError("Installed sample differs from the APK checked against the AAR")
package = device("shell", "dumpsys", "package", "org.pqckit.sample")
if "primaryCpuAbi=arm64-v8a" not in package.split():
    raise RuntimeError("Android did not select the packaged ARM64 library")
output = device("shell", "am", "instrument", "-w", "-e", "profileConformance", "true",
                "org.pqckit.sample.test/org.pqckit.sample.Profile1Instrumentation")
print(output)
lines = output.splitlines()
if "INSTRUMENTATION_CODE: -1" not in lines:
    raise RuntimeError("Android conformance test failed")


def field(name):
    prefix = f"INSTRUMENTATION_RESULT: {name}="
    return next(line.removeprefix(prefix) for line in lines if line.startswith(prefix))


if base64.b64decode(field("profile1_digest"), validate=True).hex() != corpus_sha:
    raise RuntimeError("Tested Android corpus SHA-256 mismatch")
passed = json.loads(field("profile1_cases"))
if passed != [case["id"] for case in cases]:
    raise RuntimeError("Android did not pass every shared case")
runtime = {"api": int(device("shell", "getprop", "ro.build.version.sdk")),
           "systemAbi": device("shell", "getprop", "ro.product.cpu.abi"),
           "packageAbi": "arm64-v8a",
           "nativeBridge": device("shell", "getprop", "ro.dalvik.vm.native.bridge"),
           "fingerprint": device("shell", "getprop", "ro.build.fingerprint"),
           "pageSize": int(device("shell", "getconf", "PAGE_SIZE"))}
args.output.write_text(evidence(corpus_sha, "android-arm64-v8a", runtime,
                                {"java": passed}, sha256(aar.read_bytes())), encoding="utf-8")
