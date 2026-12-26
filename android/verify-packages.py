"""Check the release AAR and the Java consumer APKs."""
import argparse
import json
from pathlib import Path
from zipfile import ZipFile

from page_alignment import check_apk_entry, check_load_segments

parser = argparse.ArgumentParser(description=__doc__)
variant = parser.add_mutually_exclusive_group()
variant.add_argument("--minified", action="store_true", help="check the monolithic R8 consumer")
variant.add_argument("--splits", type=Path, help="check device APKs extracted by bundletool")
args = parser.parse_args()
android = Path(__file__).resolve().parent
outputs = android / "sample/build/outputs/apk"
fixtures = android.parent / "swift/Tests/PQCKitTests/Profile1"
names = ("recipient.seed", "recipient.pub", "signer.seed", "signer.pub",
         "plaintext.bin", "envelope.bin", "signature.bin", "conformance-v1.json")
library = "arm64-v8a/libpqc_kit_android.so"


def exclude_fixtures(archive):
    for name in names:
        if "assets/" + name in archive.namelist():
            raise SystemExit(f"Test fixture {name} packaged in {archive.filename}")


def check_r8(app):
    dex = app.read("classes.dex")
    marker = dex.find(b"~~R8{")
    if marker == -1:
        raise SystemExit("The minified APK lacks the R8 DEX marker")
    settings = json.loads(dex[marker + len(b"~~R8"):].split(b"\0", 1)[0])
    if settings.get("compilation-mode") != "release" or settings.get("r8-mode") != "full":
        raise SystemExit("Expected a release APK compiled with R8 full mode")


with ZipFile(android / "library/build/outputs/aar/library-release.aar") as aar:
    exclude_fixtures(aar)
    native = aar.read("jni/" + library)

if args.splits:
    apks = sorted(args.splits.glob("*.apk"))
    code_apk = args.splits / "base-master.apk"
    native_apk = args.splits / "base-arm64_v8a.apk"
    if code_apk not in apks or native_apk not in apks:
        raise SystemExit("Expected the base master APK and a separate arm64-v8a configuration APK")
else:
    build = "minified" if args.minified else "debug"
    code_apk = native_apk = outputs / build / f"sample-{build}.apk"
    apks = [code_apk]

for apk in apks:
    with apk.open("rb") as file, ZipFile(file) as app:
        exclude_fixtures(app)
        if apk == code_apk and (args.minified or args.splits):
            check_r8(app)
            print(f"{apk.name}: verified R8 full-mode release DEX")
        if apk != native_apk:
            if "lib/" + library in app.namelist():
                raise SystemExit(f"JNI library duplicated outside the ABI split in {apk.name}")
            continue
        entry = app.getinfo("lib/" + library)
        if app.read(entry) != native:
            raise SystemExit("The sample APK must contain the JNI library from the release AAR")
        try:
            loads = check_load_segments(native)
            offset = check_apk_entry(file, entry)
        except ValueError as error:
            raise SystemExit(f"{apk.name}: {error}") from error
        print(f"{apk.name}: verified 16 KiB alignment of {loads} PT_LOAD segments and APK data offset {offset}")

if not (args.minified or args.splits):
    with ZipFile(outputs / "androidTest/debug/sample-debug-androidTest.apk") as tests:
        for name in names:
            asset = "assets/" + name
            if tests.read(asset) != (fixtures / name).read_bytes():
                raise SystemExit(f"Instrumentation APK fixture differs from source: {asset}")
    print("Verified the seven instrumentation fixtures and conformance manifest")
