"""Write the c1+ (consumer, fill-free) variant of a staged whole-worker log.

c1+ variant of a staged whole-worker log: decoding into a consumer with construction's fill of
the output buffer removed. Construction's string fills of `out` (runs of >= 64 sequential one-byte
stores, as Valgrind splits rep stos) are dropped; the walk's accesses to `out` (head output and
code pages) are folded into a RING-byte buffer. Lackey logs carry no dependences, so records are
filtered directly.   consumer_variant.py IN OUT LO HI RING
"""

import os, sys
import numpy as np

sys.path.insert(0, os.path.dirname(__file__))
from dstl import read
from staged_census import fills

src, dst, lo, hi, ring = (
    sys.argv[1],
    sys.argv[2],
    int(sys.argv[3], 16),
    int(sys.argv[4], 16),
    int(sys.argv[5]),
)
h, r = read(src)
st = {v: k for k, v in h["stages"].items()}
r = r.copy()
front = r["stage"] == st["front"]
ino = (r["addr"] >= lo) & (r["addr"] < hi)
fm = np.zeros(len(r), bool)
idx = np.flatnonzero(front)
fm[idx] = fills(r[idx])
keep = ~(front & ino & fm)
walk_out = (r["stage"] == st["walk"]) & ino
r["addr"][walk_out] = lo + (r["addr"][walk_out] - lo) % ring
r = r[keep]
with open(dst, "wb") as f:
    f.write(b"dstl 1\n")
    for m in h["meta"]:
        f.write(f"meta {m}\n".encode())
    f.write(
        b"meta xform consumer_variant: front fills of out dropped; walk out folded into a ring\n"
    )
    f.write(b"region 0 address-space 0x0 4611686018427387904\n")
    for k, v in sorted(h["stages"].items()):
        f.write(f"stage {k} {v}\n".encode())
    f.write(f"records {len(r)}\nend\n".encode())
    f.write(r.tobytes())
