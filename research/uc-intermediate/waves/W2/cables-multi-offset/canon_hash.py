#!/usr/bin/env python3
"""sha256 of a census dump with lines sorted by block id (thread order independent). Usage: canon_hash.py F..."""
import gzip
import hashlib
import json
import sys
from pathlib import Path

for p in sys.argv[1:]:
    raw = gzip.decompress(Path(p).read_bytes()) if p.endswith(".gz") else Path(p).read_bytes()
    ls = [x for x in raw.decode().splitlines() if x.strip()]
    ls.sort(key=lambda x: json.loads(x)["id"])
    print(hashlib.sha256(("\n".join(ls) + "\n").encode()).hexdigest(), len(ls), Path(p).name.removesuffix(".gz"))
