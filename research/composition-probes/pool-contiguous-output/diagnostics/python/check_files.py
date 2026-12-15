"""Check exact immutable caller-sized output against the standard bzip2 decoder."""

import bz2
from pathlib import Path
import sys

import _placed

for name in sys.argv[1:]:
    data = Path(name).read_bytes()
    expected = bz2.decompress(data)
    actual, direct = _placed.decompress_exact(data, len(expected), 4)
    if type(actual) is not bytes or not direct or actual != expected:
        raise ValueError(f"direct Python output disagrees on {name}")
    print(Path(name).name, len(actual), "bytes matched", flush=True)
    del actual, expected
