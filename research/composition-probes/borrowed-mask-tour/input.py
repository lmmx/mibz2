"""Recover the original twelve streams without guessing magic offsets."""

import bz2
import hashlib
import json
from pathlib import Path

root = Path(__file__).resolve().parents[3]
target = root / "target/borrowed-mask-tour"
target.mkdir(parents=True, exist_ok=True)
spec = json.loads((root / "bench/wikidata.json").read_text())
data = (root / "corpora/wikidata.bz2").read_bytes()
assert hashlib.sha256(data).hexdigest() == spec["corpus_sha256"]
for name in ["train", "held"]:
    part = data
    with (target / f"{name}.raw").open("wb") as f:
        for _ in range(6):
            d = bz2.BZ2Decompressor()
            f.write(d.decompress(data))
            assert d.eof
            data = d.unused_data
    (target / f"{name}.bz2").write_bytes(part[: len(part) - len(data)])
assert not data
