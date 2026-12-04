"""Run PQCKit on the oldest and newest available iOS 26 iPhone simulator runtimes."""

import argparse
import json
import re
import subprocess
import tempfile
from pathlib import Path


SWIFT_PACKAGE = Path(__file__).resolve().parents[1] / "swift"
REQUIRED_CASES = {
    "DeviceAuthTests/testBindsIdentityByUTF8AndKeyID()",
    "DeviceAuthTests/testRejectsMalformedChallenges()",
    "FrozenProfileTests/testFrozenProfileAndRecipientRotation()",
    "ProfileTests/testEncryption()",
    "ProfileTests/testSignatures()",
    "SeedKeychainTests/testProtectionOnInsertAndWriteErrors()",
    "SeedKeychainTests/testRestoreDistinguishesCancellationUnavailableAndInvalidSeed()",
    "XWingVectorTests/testXWingAppendixC()",
}


def destinations(devices):
    iphones = {}
    for runtime, group in devices.items():
        match = re.fullmatch(r"com\.apple\.CoreSimulator\.SimRuntime\.iOS-(26(?:-\d+)*)", runtime)
        if not match:
            continue
        available = [d for d in group if d["isAvailable"] and
                     d["deviceTypeIdentifier"].startswith("com.apple.CoreSimulator.SimDeviceType.iPhone-")]
        if available:
            version = tuple(map(int, match[1].split("-")))
            iphones[version] = min(available, key=lambda d: (
                not d["name"].startswith("iPhone"), d["state"] != "Booted", d["name"], d["udid"]
            ))
    if not iphones:
        raise ValueError("The active Xcode needs an available iPhone simulator with an iOS 26 runtime")
    return [(version, iphones[version]) for version in sorted({min(iphones), max(iphones)})]


def check_result(report, udid, version, required_cases):
    devices = report["devices"]
    if len(devices) != 1 or devices[0]["platform"] != "iOS Simulator" or devices[0]["deviceId"] != udid:
        raise ValueError("The test result does not identify the selected iOS simulator")
    os_version = devices[0]["osVersion"]
    if os_version != version and not os_version.startswith(version + "."):
        raise ValueError(f"Expected iOS {version}, got {os_version}")

    passed = set()
    nodes = list(report["testNodes"])
    while nodes:
        node = nodes.pop()
        nodes.extend(node.get("children", []))
        if node["nodeType"] == "Test Case" and node["result"] == "Passed":
            passed.add(node["nodeIdentifier"])
    missing = required_cases - passed
    if missing:
        raise ValueError("Required tests did not pass: " + ", ".join(sorted(missing)))
    print(f"iOS {os_version} · {devices[0]['modelName']} · passed {len(passed)}", flush=True)


def test_destination(parts, device, build, results):
    version = ".".join(map(str, parts))
    print(f"Testing iOS {version} on {device['name']} ({device['udid']})", flush=True)
    suites = [
        ("PQCKit-Package", ["-skip-testing:PQCKitTests/ProfileTests/testNodeExchange"], REQUIRED_CASES),
        ("KeychainHost", ["-project", str(SWIFT_PACKAGE.parent / "tests/ios-keychain/KeychainHost.xcodeproj")],
         {"KeychainRoundTripTests/testKeychainRoundTrip()"}),
    ]
    for scheme, options, required in suites:
        bundle = results / f"iOS-{version}-{scheme}.xcresult"
        subprocess.run([
            "xcodebuild", "test", "-scheme", scheme, *options,
            "-destination", f"platform=iOS Simulator,id={device['udid']}",
            "-parallel-testing-enabled", "NO", "-derivedDataPath", str(build / scheme),
            "-resultBundlePath", str(bundle),
        ], cwd=SWIFT_PACKAGE, check=True)
        report = subprocess.check_output([
            "xcrun", "xcresulttool", "get", "test-results", "tests", "--path", str(bundle),
        ])
        check_result(json.loads(report), device["udid"], version, required)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--results-dir", type=Path, help="Keep the .xcresult bundles in this directory")
    args = parser.parse_args()
    inventory = json.loads(subprocess.check_output(["xcrun", "simctl", "list", "devices", "available", "--json"]))
    with tempfile.TemporaryDirectory(prefix="pqc-ios-") as work:
        results = Path(work)
        if args.results_dir:
            args.results_dir.mkdir(parents=True, exist_ok=True)
            results = Path(tempfile.mkdtemp(prefix="run-", dir=args.results_dir.resolve()))
            print(f"Saving test reports in {results}", flush=True)
        failures = []
        for parts, device in destinations(inventory["devices"]):
            try:
                test_destination(parts, device, Path(work) / "build", results)
            except (subprocess.CalledProcessError, ValueError) as error:
                failures.append(f"{device['name']} ({device['udid']}): {error}")
        if failures:
            raise SystemExit("\n".join(failures))


if __name__ == "__main__":
    main()
