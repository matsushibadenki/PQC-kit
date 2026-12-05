"""Run the Java AAR consumer checks on the specified running Android emulator."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from install_splits import install_splits, split_identity, verify_same_split_payloads

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("serial", help="adb emulator serial, e.g. emulator-5554")
variant = parser.add_mutually_exclusive_group()
variant.add_argument("--minified", action="store_true", help="run the R8 consumer APK instead of the debug suite")
variant.add_argument("--splits", type=Path, help="install and test device-specific R8 APKs on 16 KiB pages")
parser.add_argument("--require-16k", action="store_true",
                    help="require a runtime page size of 16384 bytes before installing either APK")
update = parser.add_mutually_exclusive_group()
update.add_argument("--upgrade-to", type=Path, metavar="SPLITS",
                    help="update --splits in place and authenticate with its original enrollment")
update.add_argument("--reject-upgrade-to", type=Path, metavar="SPLITS",
                    help="attempt a differently signed update and authenticate with the original app")
update.add_argument("--rotate-upgrade-to", type=Path, metavar="SPLITS",
                    help="update with proof of signing-key rotation and authenticate with the original enrollment")
parser.add_argument("--reject-retired-signer", type=Path, metavar="SPLITS",
                    help="after --rotate-upgrade-to, attempt a higher version signed by the retired key alone")
parser.add_argument("--retry-current-signer", type=Path, metavar="SPLITS", action="append", default=[],
                    help="retry each rejected release with the current key, in version order")
parser.add_argument("--reject-after-retry", type=Path, metavar="SPLITS", action="append", default=[],
                    help="reject a higher version after the corresponding current-key retry (in version order)")
args = parser.parse_args()
if len(args.retry_current_signer) > 8:
    parser.error("at most eight current-key retries are supported")
if len(args.retry_current_signer) > 1 + len(args.reject_after_retry):
    parser.error("each additional --retry-current-signer requires a corresponding --reject-after-retry")
if len(args.reject_after_retry) > len(args.retry_current_signer):
    parser.error("each --reject-after-retry requires a corresponding --retry-current-signer")
if args.retry_current_signer and not args.reject_retired_signer:
    parser.error("--retry-current-signer requires --reject-retired-signer")
if args.reject_retired_signer and not args.rotate_upgrade_to:
    parser.error("--reject-retired-signer requires --rotate-upgrade-to")
candidate = args.upgrade_to or args.reject_upgrade_to or args.rotate_upgrade_to
if candidate and not args.splits:
    parser.error("upgrade checks require --splits")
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
device_api = device("shell", "getprop", "ro.build.version.sdk")
print("Android API", device_api, abis, flush=True)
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


def retired_update_version(directory, installed_version, original_cert):
    version, cert = split_identity(directory, device_api, require_no_lineage=True)
    if version <= installed_version or cert != original_cert:
        raise SystemExit("Expected a higher versionCode signed solely by the original app signer")
    print(f"Verified retired signer {cert} for versionCode {version} targeting installed version {installed_version}",
          flush=True)
    return version


def verify_retry(rejected, retry, rejected_version, current_cert):
    version, cert = split_identity(retry, device_api, require_no_lineage=True)
    if version != rejected_version or cert != current_cert:
        raise SystemExit("Retry requires the rejected versionCode and the rotated app signer")
    verify_same_split_payloads(rejected, retry)
    print(f"Verified retry for versionCode {version} with app signer SHA-256 {cert}", flush=True)


if args.splits:
    if candidate:
        before, original_cert = split_identity(args.splits, device_api)
        after, update_cert = split_identity(candidate, device_api, original_cert if args.rotate_upgrade_to else None,
                                            require_no_rollback=bool(args.reject_retired_signer))
        if after <= before:
            raise SystemExit("Upgrade requires a higher versionCode")
        settings = {}
        if args.rotate_upgrade_to:
            test = "android_rotated_split_upgrade_keeps_signer"
            settings.update(PQC_ANDROID_OLD_CERT=original_cert, PQC_ANDROID_NEW_CERT=update_cert)
        elif args.reject_upgrade_to:
            if original_cert == update_cert:
                raise SystemExit("Rejection test requires a different app signing certificate")
            test = "android_rejected_split_upgrade_keeps_signer"
            settings["PQC_ANDROID_ORIGINAL_SPLITS"] = str(args.splits.resolve())
        else:
            if original_cert != update_cert:
                raise SystemExit("Upgrade requires the same app signing certificate")
            test = "android_split_upgrade_keeps_signer"
        if args.reject_retired_signer:
            third = retired_update_version(args.reject_retired_signer, after, original_cert)
            test = "android_retired_signer_update_rejected_after_rotation"
            settings.update(PQC_ANDROID_RETIRED_SPLITS=str(args.reject_retired_signer.resolve()),
                            PQC_ANDROID_RETIRED_VERSION=str(third))
        if args.retry_current_signer:
            retry = args.retry_current_signer[0]
            verify_retry(args.reject_retired_signer, retry, third, update_cert)
            test = "android_current_signer_retries_rejected_version"
            settings["PQC_ANDROID_RETRY_SPLITS"] = str(retry.resolve())
        if args.reject_after_retry:
            retired_fourth = args.reject_after_retry[0]
            fourth = retired_update_version(retired_fourth, third, original_cert)
            test = "android_retired_signer_rejected_after_current_signer_retry"
            settings.update(PQC_ANDROID_AFTER_RETRY_SPLITS=str(retired_fourth.resolve()),
                            PQC_ANDROID_AFTER_RETRY_VERSION=str(fourth))
            if len(args.retry_current_signer) >= 2:
                retry = args.retry_current_signer[1]
                verify_retry(retired_fourth, retry, fourth, update_cert)
                test = "android_current_signer_retries_both_rejected_versions"
                settings["PQC_ANDROID_SECOND_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) >= 2:
            retired_fifth = args.reject_after_retry[1]
            fifth = retired_update_version(retired_fifth, fourth, original_cert)
            test = "android_retired_signer_rejected_after_second_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_SECOND_RETRY_SPLITS=str(retired_fifth.resolve()),
                            PQC_ANDROID_AFTER_SECOND_RETRY_VERSION=str(fifth))
            if len(args.retry_current_signer) >= 3:
                retry = args.retry_current_signer[2]
                verify_retry(retired_fifth, retry, fifth, update_cert)
                test = "android_current_signer_retries_third_rejected_version"
                settings["PQC_ANDROID_THIRD_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) >= 3:
            retired_sixth = args.reject_after_retry[2]
            sixth = retired_update_version(retired_sixth, fifth, original_cert)
            test = "android_retired_signer_rejected_after_third_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_THIRD_RETRY_SPLITS=str(retired_sixth.resolve()),
                            PQC_ANDROID_AFTER_THIRD_RETRY_VERSION=str(sixth))
            if len(args.retry_current_signer) >= 4:
                retry = args.retry_current_signer[3]
                verify_retry(retired_sixth, retry, sixth, update_cert)
                test = "android_current_signer_retries_fourth_rejected_version"
                settings["PQC_ANDROID_FOURTH_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) >= 4:
            retired_seventh = args.reject_after_retry[3]
            seventh = retired_update_version(retired_seventh, sixth, original_cert)
            test = "android_retired_signer_rejected_after_fourth_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_FOURTH_RETRY_SPLITS=str(retired_seventh.resolve()),
                            PQC_ANDROID_AFTER_FOURTH_RETRY_VERSION=str(seventh))
            if len(args.retry_current_signer) >= 5:
                retry = args.retry_current_signer[4]
                verify_retry(retired_seventh, retry, seventh, update_cert)
                test = "android_current_signer_retries_fifth_rejected_version"
                settings["PQC_ANDROID_FIFTH_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) >= 5:
            retired_eighth = args.reject_after_retry[4]
            eighth = retired_update_version(retired_eighth, seventh, original_cert)
            test = "android_retired_signer_rejected_after_fifth_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_FIFTH_RETRY_SPLITS=str(retired_eighth.resolve()),
                            PQC_ANDROID_AFTER_FIFTH_RETRY_VERSION=str(eighth))
            if len(args.retry_current_signer) >= 6:
                retry = args.retry_current_signer[5]
                verify_retry(retired_eighth, retry, eighth, update_cert)
                test = "android_current_signer_retries_sixth_rejected_version"
                settings["PQC_ANDROID_SIXTH_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) >= 6:
            retired_ninth = args.reject_after_retry[5]
            ninth = retired_update_version(retired_ninth, eighth, original_cert)
            test = "android_retired_signer_rejected_after_sixth_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_SIXTH_RETRY_SPLITS=str(retired_ninth.resolve()),
                            PQC_ANDROID_AFTER_SIXTH_RETRY_VERSION=str(ninth))
            if len(args.retry_current_signer) >= 7:
                retry = args.retry_current_signer[6]
                verify_retry(retired_ninth, retry, ninth, update_cert)
                test = "android_current_signer_retries_seventh_rejected_version"
                settings["PQC_ANDROID_SEVENTH_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) >= 7:
            retired_tenth = args.reject_after_retry[6]
            tenth = retired_update_version(retired_tenth, ninth, original_cert)
            test = "android_retired_signer_rejected_after_seventh_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_SEVENTH_RETRY_SPLITS=str(retired_tenth.resolve()),
                            PQC_ANDROID_AFTER_SEVENTH_RETRY_VERSION=str(tenth))
            if len(args.retry_current_signer) == 8:
                retry = args.retry_current_signer[7]
                verify_retry(retired_tenth, retry, tenth, update_cert)
                test = "android_current_signer_retries_eighth_rejected_version"
                settings["PQC_ANDROID_EIGHTH_RETRY_SPLITS"] = str(retry.resolve())
        if len(args.reject_after_retry) == 8:
            retired_eleventh = args.reject_after_retry[7]
            eleventh = retired_update_version(retired_eleventh, tenth, original_cert)
            test = "android_retired_signer_rejected_after_eighth_current_key_retry"
            settings.update(PQC_ANDROID_AFTER_EIGHTH_RETRY_SPLITS=str(retired_eleventh.resolve()),
                            PQC_ANDROID_AFTER_EIGHTH_RETRY_VERSION=str(eleventh))
        print(f"Testing versionCode {before} -> {after}, app signer SHA-256 "
              f"{original_cert} -> {update_cert}", flush=True)
        install_splits(args.splits, adb, before)
        run_rust_test("device_auth", test, PQC_ANDROID_UPDATE_SPLITS=str(candidate.resolve()),
                      PQC_ANDROID_UPDATE_VERSION=str(after), PQC_ANDROID_PYTHON=sys.executable, **settings)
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
