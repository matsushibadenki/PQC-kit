"""Compare all Appendix C fields in local IETF draft XML files with the frozen corpus."""

import argparse
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path


def compare(path, expected):
    root = ET.parse(path).getroot()
    revision = root.get("docName", "")
    if not re.fullmatch(r"draft-connolly-cfrg-xwing-kem-\d+", revision):
        raise ValueError(f"{path} is not an X-Wing draft")
    blocks = [
        artwork for section in root.iter("section")
        if section.findtext("name", "").lower().startswith("test vectors")
        for artwork in section.findall("artwork")
    ]
    if len(blocks) != 1:
        raise ValueError(f"{revision} must have one test-vector block")

    vectors = []
    field = None
    for line in (blocks[0].text or "").splitlines():
        if not line.strip():
            continue
        if line[0].isspace():
            if field is None:
                raise ValueError(f"{revision} has unlabeled vector data")
            vectors[-1][field] += line.strip().lower()
            continue
        field, *value = line.split()
        if field == "seed":
            vectors.append({})
        if not vectors or field in vectors[-1]:
            raise ValueError(f"{revision} has an unexpected field {field}")
        vectors[-1][field] = "".join(value).lower()

    if len(vectors) != len(expected):
        raise ValueError(f"{revision} has {len(vectors)} vectors, expected {len(expected)}")
    for index, (actual, reference) in enumerate(zip(vectors, expected), start=1):
        for name in actual.keys() | reference.keys():
            if actual.get(name) != reference.get(name):
                raise ValueError(f"{revision} vector {index} differs in {name}")
    print(f"{revision} matches all {len(expected)} vectors")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("xml", nargs="+", type=Path)
    args = parser.parse_args()
    root_dir = Path(__file__).resolve().parents[1]
    corpus = root_dir / "swift/Tests/PQCKitTests/XWing/test-vectors.json"
    expected = json.loads(corpus.read_bytes())
    for path in args.xml:
        compare(path, expected)
