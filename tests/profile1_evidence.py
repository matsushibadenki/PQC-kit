"""Read the shared test fixtures and record cases executed by a consumer."""
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "swift/Tests/PQCKitTests/Profile1"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def load_corpus():
    raw = (FIXTURES / "conformance-v1.json").read_bytes()
    manifest = json.loads(raw)
    fixtures = {name: (FIXTURES / name).read_bytes() for name in manifest["fixtures"]}
    if (manifest["schemaVersion"], manifest["profile"]) != (1, 1):
        raise ValueError("expected Profile 1 corpus v1")
    if {name: sha256(data) for name, data in fixtures.items()} != manifest["fixtures"]:
        raise ValueError("Profile 1 fixture SHA-256 mismatch")
    return sha256(raw), manifest["cases"], fixtures


def evidence(corpus_sha256, target, runtime, results, package_sha256):
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    return json.dumps({
        "schemaVersion": 1, "profile": 1, "commit": commit, "corpusSha256": corpus_sha256,
        "target": target, "runtime": runtime, "packageSha256": package_sha256, "results": results,
    }, separators=(",", ":"))
