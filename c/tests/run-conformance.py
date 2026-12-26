"""Exercise the C and C++ executables against the installed SDK."""
import argparse
import platform
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
from profile1_evidence import evidence, load_corpus, sha256


def inputs(case, fixtures):
    opening = case["operation"] == "open"
    data = bytearray(fixtures["envelope.bin" if opening else "signature.bin"])
    message = bytearray(fixtures["envelope.bin"])
    key = fixtures["recipient.seed" if opening else "signer.pub"]
    mutation = case["mutation"]
    if mutation == "flip":
        data[case["at"]] ^= 1
    elif mutation == "truncate":
        data = data[:case["at"]]
    elif mutation == "appendZero":
        data.append(0)
    elif mutation == "flipMessage":
        message[case["at"]] ^= 1
    elif mutation == "truncateKey":
        key = key[:case["at"]]
    elif mutation != "original":
        raise ValueError(f"Unknown conformance mutation: {mutation}")
    return (key, data, fixtures["plaintext.bin"]) if opening else (key, message, data)


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("c", type=Path)
parser.add_argument("cpp", type=Path)
parser.add_argument("library", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("--sdk-sha256", help="Digest of the downloaded SDK ZIP")
args = parser.parse_args()
corpus_sha256, cases, fixtures = load_corpus()
results = {"c": [], "cpp": []}
with tempfile.TemporaryDirectory(prefix="pqc-native-conformance-") as temp:
    files = [Path(temp) / name for name in ("key", "input", "expected")]
    for case in cases:
        for path, data in zip(files, inputs(case, fixtures)):
            path.write_bytes(data)
        for implementation, executable in (("c", args.c), ("cpp", args.cpp)):
            command = [executable, "--conformance", case["operation"], *files, case["expected"]]
            result = subprocess.run(command, timeout=10)
            if result.returncode != 0:
                raise RuntimeError(f"{implementation} failed {case['id']} (exit {result.returncode})")
            results[implementation].append(case["id"])
target = "c-sdk-win32-x64" if sys.platform == "win32" else f"c-sdk-{sys.platform}-{platform.machine()}"
runtime = {"os": platform.platform(), "cpu": platform.machine(),
           "librarySha256": sha256(args.library.read_bytes())}
args.output.write_text(evidence(corpus_sha256, target, runtime, results,
                                args.sdk_sha256 or runtime["librarySha256"]), encoding="utf-8")
print(f"Installed SDK: {len(cases)} Profile 1 cases passed in each of C and C++")
