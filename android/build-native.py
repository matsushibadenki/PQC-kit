"""Build the locked Rust library and stage the arm64-v8a slice for the AAR."""
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys

android = Path(__file__).resolve().parent
ndk, output = map(Path, sys.argv[1:])
host = {"Darwin": "darwin-x86_64", "Linux": "linux-x86_64"}[platform.system()]
tools = ndk / "toolchains/llvm/prebuilt" / host / "bin"
target = "aarch64-linux-android"
cc = str(tools / (target + "24-clang"))
env = dict(os.environ, ANDROID_NDK=str(ndk), ANDROID_NDK_ROOT=str(ndk),
           CC_aarch64_linux_android=cc, CXX_aarch64_linux_android=cc + "++",
           AR_aarch64_linux_android=str(tools / "llvm-ar"),
           CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=cc)
build = subprocess.check_output(
    ["cargo", "build", "--release", "--locked", "--target", target, "-p", "pqc-kit-android",
     "--message-format=json-render-diagnostics"], cwd=android, env=env, text=True)
for line in build.splitlines():
    item = json.loads(line)
    if item.get("reason") == "compiler-artifact" and item["target"]["name"] == "pqc_kit_android":
        library = next(Path(path) for path in item["filenames"] if path.endswith(".so"))
        destination = output / "arm64-v8a"
        destination.mkdir(parents=True, exist_ok=True)
        shutil.copy2(library, destination / library.name)
        break
else:
    sys.exit("Cargo did not produce libpqc_kit_android.so")
