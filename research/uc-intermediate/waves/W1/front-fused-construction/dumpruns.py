"""Dump maximal L runs of train blocks for the isolated Rust arena harness (rs/).

Format (little endian): u32 count; per block: u32 id, n, p, r; u32 lens[r]; u8 bytes[r]; pad to 4.
Usage: python3 dumpruns.py OUT.bin [N|all]
"""
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

out = sys.argv[1]
arg = sys.argv[2] if len(sys.argv) > 2 else "all"
tr, _ = B.split("x1")
ids = tr if arg == "all" else [tr[k] for k in np.linspace(0, len(tr) - 1, int(arg)).astype(int)]
with open(out, "wb") as f:
    f.write(np.uint32(len(ids)).tobytes())
    for i in ids:
        b = B.load(i, "x1")
        st, ln, by = b.runs()
        r = len(st)
        f.write(np.array([i, b.n, b.p, r], np.uint32).tobytes())
        f.write(ln.astype(np.uint32).tobytes())
        bb = by.astype(np.uint8).tobytes()
        f.write(bb + b"\0" * ((-len(bb)) % 4))
print("wrote", len(ids), "blocks to", out)
