"""Measure a fresh release process per operation and report median peak RSS in MiB."""
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def measure(binary, operation, size, fixture):
    with subprocess.Popen([binary, operation, str(size), fixture]) as worker:
        _, status, usage = os.wait4(worker.pid, 0)
        worker.returncode = os.waitstatus_to_exitcode(status)
        if worker.returncode:
            raise RuntimeError(f"{operation} exited with {worker.returncode}")
    byte_scale = 1 if sys.platform == "darwin" else 1024
    return usage.ru_maxrss * byte_scale / (1024 ** 2)


def main():
    if sys.platform not in ("darwin", "linux"):
        sys.exit("This peak RSS measurement supports macOS and Linux.")
    command = ["cargo", "build", "--release", "--locked", "-p", "pqc-kit",
               "--example", "signature_memory", "--message-format=json"]
    build = subprocess.check_output(command, cwd=ROOT, text=True)
    binary = next(item["executable"] for item in map(json.loads, build.splitlines())
                  if item.get("target", {}).get("name") == "signature_memory" and item.get("executable"))
    print("body_MiB  baseline_MiB  sign_MiB  verify_MiB  accept_MiB  reject_MiB", flush=True)
    with tempfile.TemporaryDirectory() as directory:
        signature = Path(directory) / "signature.bin"
        envelope = Path(directory) / "envelope.bin"
        for mib in (0, 1, 16, 64):
            size = mib * 1024 ** 2
            subprocess.run([binary, "prepare", str(size), envelope], check=True)
            values = []
            for operation in ("baseline", "sign", "verify", "accept", "reject"):
                fixture = envelope if operation in ("accept", "reject") else signature
                values.append(median(measure(binary, operation, size, fixture)
                                     for _ in range(3)))
            print(f"{mib:8}", *(f"{value:10.1f}" for value in values), flush=True)


if __name__ == "__main__":
    main()
