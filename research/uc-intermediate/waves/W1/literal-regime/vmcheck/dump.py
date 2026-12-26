"""Dump Open-shaped plain link tables for the VM reject-only check (vmcheck). Oracle captures -> links.

links[x] = code << bits | psi_R(x); code = F[x] for literal x (0..255), 256 + min(len, 4000) % 16000 for others,
anchors and p carry the stop code (sentinel installed before the sweep, as in body B2). ret_start[a] = first D of
F-bucket a. Files: data/bNNN.links (u32), data/bNNN.rs (u32 x 257), data/bNNN.meta (json).
Usage: python3 dump.py ID [ID ...]
"""
import json
import os
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime")
import blocks as B  # noqa: E402
from replay import build, N_ANCH  # noqa: E402

os.makedirs("data", exist_ok=True)
for a in sys.argv[1:]:
    i = int(a)
    b = B.load(i, "x1")
    m, nxt, wl, tt, Fb, root = build(b)
    bits = max(1, int(np.ceil(np.log2(m))))
    stop = min((2**32 - 1) >> bits, 65535)
    code = np.where(wl == 1, Fb, 256 + (np.minimum(wl, 4000) % 1000)).astype(np.uint64)
    at = [(root + j * m // N_ANCH) % m for j in range(N_ANCH)]
    links = (code << bits) | nxt.astype(np.uint64)
    links[at] = (np.uint64(stop) << np.uint64(bits)) | np.array(at, np.uint64)   # sentinel self-loops
    initial = ((code[at] << bits) | nxt[at].astype(np.uint64)).astype(np.uint32)
    rs = np.searchsorted(Fb, np.arange(257)).astype(np.uint32)
    links.astype(np.uint32).tofile(f"data/b{i:03d}.links")
    rs.tofile(f"data/b{i:03d}.rs")
    initial.tofile(f"data/b{i:03d}.init")
    json.dump(dict(m=m, bits=bits, stop=stop, root=root, at=at), open(f"data/b{i:03d}.meta", "w"))
    print(i, m, bits, stop)
