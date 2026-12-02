#!/usr/bin/env python3
"""Compare the untimed exported stream against independent libbzip2."""
import bz2
import hashlib
import json
from pathlib import Path

root = Path(__file__).resolve().parents[3]
data = root / "target/opencells-review-data"
decoded = bz2.decompress((data / "heldout116.bz2").read_bytes())
assert decoded == (data / "decoded.bin").read_bytes()
recorded = json.loads(Path(__file__).with_name("exactness.json").read_text())
assert len(decoded) == recorded["decoded_bytes"]
assert hashlib.sha256(decoded).hexdigest() == recorded["decoded_sha256"]
assert hashlib.sha256((data / "wikidata.bz2").read_bytes()).hexdigest() == recorded["corpus_sha256"]
assert hashlib.sha256((data / "heldout116.bz2").read_bytes()).hexdigest() == recorded["heldout_bz2_sha256"]
print(f"PASS: {len(decoded)} decoded bytes; libbzip2 equality and three SHA-256 identities")
