"""Print the output buffer's address range in a staged whole-worker trace.

The output buffer's address range in a staged whole-worker trace: the extent of the walk's
16- and 32-byte stores (spelled words), widened to whole 4 KiB pages.
"""

import os, sys
import numpy as np

sys.path.insert(0, os.path.dirname(__file__))
from dstl import read

h, r = read(sys.argv[1])
w = {v: k for k, v in h["stages"].items()}["walk"]
s = r[(r["stage"] == w) & (r["kind"] == 1) & ((r["size"] == 16) | (r["size"] == 32))]
a = np.sort(s["addr"].astype(np.int64))
cut = np.flatnonzero(np.diff(a) > 65536) + 1
groups = np.split(a, cut)
g = max(groups, key=len)  # the spelled output: most of the walk's word stores
lo, hi = int(g.min()) & ~4095, (int(g.max()) + 4096) & ~4095
print(f"{lo:#x}-{hi:#x}")
