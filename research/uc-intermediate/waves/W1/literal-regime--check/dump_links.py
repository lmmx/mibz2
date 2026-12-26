"""Dump Open-shaped link tables (code << bits | target, anchors as sentinels) for the E1 kernel crate.
Codes: literals = byte; non-literal rows = one code per distinct word (from ck_exact.build_links).
Writes e1k/data/bNNNN.{links,rs,init,txt}. Usage: python3 dump_links.py ID [ID ...]"""
import os
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import blocks as B  # noqa: E402
import ck_exact as E  # noqa: E402

out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "e1k", "data")
os.makedirs(out, exist_ok=True)
for i in map(int, sys.argv[1:]):
    L = E.build_links(B.load(i, "x1"))
    m = L["m"]
    bits = max(1, int(np.ceil(np.log2(m))))
    stop = min((2**32 - 1) >> bits, 65535)
    ncode = len(L["wlen"])
    links = (L["code"].astype(np.uint64) << np.uint64(bits)) | L["tgt"].astype(np.uint64)
    at = E.anchors(m, L["root"])
    init = links[at].copy()
    for a in at:
        links[a] = (stop << bits) | a
    links.astype(np.uint32).tofile(f"{out}/b{i:04d}.links")
    L["rs"].astype(np.uint32).tofile(f"{out}/b{i:04d}.rs")
    init.astype(np.uint32).tofile(f"{out}/b{i:04d}.init")
    open(f"{out}/b{i:04d}.txt", "w").write(f"{m} {bits} {stop} {ncode}\n")
    print(i, m, bits, stop, ncode)
