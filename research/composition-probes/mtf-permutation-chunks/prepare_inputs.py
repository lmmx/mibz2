"""Prepare the frozen small native inputs; origin/bench-data supplies the window."""
import bz2
import hashlib
import json
import random
from pathlib import Path

root = Path(__file__).resolve().parents[3]
out = root / "target/mtf-native-inputs"
out.mkdir(parents=True, exist_ok=True)
source = b"".join(p.read_bytes() for p in sorted((root / "src").glob("*.rs")))
source = (source * 8)[:4 * 1024 * 1024]
rng = random.Random(0x4D5446)
manifest = []
for name, data in [
    ("text", source),
    ("constant", b"A" * 262144),
    ("random", bytes(rng.randrange(256) for _ in range(262144))),
]:
    compressed = bz2.compress(data, compresslevel=9)
    (out / (name + ".bz2")).write_bytes(compressed)
    manifest.append(dict(
        name=name, source_bytes=len(data),
        source_sha256=hashlib.sha256(data).hexdigest(),
        compressed_sha256=hashlib.sha256(compressed).hexdigest(),
    ))
p = root / "windows/wikidata-20261019/w00.bin"
expected = "b03bd32b1e03616c73c10e12981a500ec4829f46b1040a48dcd4a55cb1cc7024"
assert hashlib.sha256(p.read_bytes()).hexdigest() == expected
manifest.append(dict(name="wikidata-first-window-first16", source_sha256=expected))
print(json.dumps(manifest, indent=2))
