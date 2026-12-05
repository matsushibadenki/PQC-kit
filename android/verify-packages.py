"""Check the release AAR and the Java sample APKs produced by Gradle."""
from pathlib import Path
from zipfile import ZipFile

android = Path(__file__).resolve().parent
outputs = android / "sample/build/outputs/apk"
fixtures = android.parent / "swift/Tests/PQCKitTests/Profile1"
library = "arm64-v8a/libpqc_kit_android.so"

with (ZipFile(android / "library/build/outputs/aar/library-release.aar") as aar,
      ZipFile(outputs / "debug/sample-debug.apk") as app,
      ZipFile(outputs / "androidTest/debug/sample-debug-androidTest.apk") as tests):
    native = aar.read("jni/" + library)
    # ELF64, little endian, AArch64 (e_machine=183).
    if native[:6] != b"\x7fELF\x02\x01" or int.from_bytes(native[18:20], "little") != 183:
        raise SystemExit("The AAR must contain an arm64 ELF library")
    if app.read("lib/" + library) != native:
        raise SystemExit("The sample APK must contain the JNI library from the release AAR")

    for name in ("recipient.seed", "recipient.pub", "signer.seed", "signer.pub",
                 "plaintext.bin", "envelope.bin", "signature.bin"):
        asset = "assets/" + name
        if asset in aar.namelist() or asset in app.namelist():
            raise SystemExit(f"Test fixture packaged in the release AAR or sample APK: {asset}")
        if tests.read(asset) != (fixtures / name).read_bytes():
            raise SystemExit(f"Instrumentation APK fixture differs from source: {asset}")

print("Verified the arm64 JNI library in the release AAR and sample APK, and all seven test fixtures")
