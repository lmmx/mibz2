"""Shared immutable captures for build-free pricing (paid-inversion-climb).

    import sys; sys.path.insert(0, "research/explorations/paid-inversion-climb/captures")
    from load import blocks, load
    for b in blocks():            # 16 dev blocks: 8 x1 Open (tag x1), 8 distinct-dev (tag dev)
        B = load(b)               # arrays are read-only memmaps
        B.L, B.p, B.n             # last column (u8[n]), primary row, block length
        B.psi                     # u32[n]: the forward successor row (libbzip2's tt high bits)
        B.walk                    # u32[n]: rows in output order; text[k] = L[walk[k]]
        B.pos                     # u32[n]: pos[row] = k with walk[k] = row
        B.text                    # u8[n]: the block before RLE1 decoding (= L[walk])
        B.thin                    # bool[n]: rows outside every strip (runs > 16, cut at p)
        B.S                       # u32[m]: thin rows in output order (the tour, from p's successor)
        B.wlen                    # u32[m]: return-word lengths; word i is text[off[i]:off[i]+wlen[i]]
        B.off                     # u32[m]: output offset of word i
        B.strips                  # i64[k,4]: strip (from, to, w, byte), LF sends [from,from+w) to [to,to+w)
        B.syms                    # u16[]: MTF/RLE2 symbols of the block (before MTF decoding)
        B.meta                    # dict: tag, idx, n, orig_ptr, crc, nsym, out_bytes, checks

Definitions (validated by derive.py against research/cost-map/results/block-costs.tsv for the x1
blocks: m, strips, long words, tour and spelled length): thin rows and strips are the census
definition (synth-operation-holes/census/src/strips.rs, LIMIT 16, the run holding p cut at p).
The tour visits thin rows in output order; word i is what the walk emits from thin row S[i]
up to, not including, the next thin row's emission. Direction: walk[k+1] = psi[walk[k]], with
psi = LF^-1 (libbzip2's forward decode), walk[n-1] = p.
"""
import json
import os
from pathlib import Path
from types import SimpleNamespace

import numpy as np

ROOT = Path(os.environ.get("PIC_CAPTURES", "/home/user/scratch/pic/captures"))


def blocks():
    out = []
    for tag in ("x1", "dev"):
        for line in (ROOT / f"meta-{tag}.jsonl").read_text().splitlines():
            out.append((tag, json.loads(line)["idx"]))
    return out


def load(b):
    tag, idx = b
    d = ROOT / "derived" / f"{tag}-b{idx}"
    meta = json.loads((d / "meta.json").read_text())
    ns = SimpleNamespace(meta=meta, n=meta["n"], p=meta["orig_ptr"])
    ns.L = np.memmap(ROOT / f"{tag}-b{idx}.L", dtype=np.uint8, mode="r")
    ns.syms = np.memmap(ROOT / f"{tag}-b{idx}.sym", dtype="<u2", mode="r")
    for k in ("psi", "walk", "pos", "text", "thin", "S", "wlen", "off", "strips"):
        setattr(ns, k, np.load(d / f"{k}.npy", mmap_mode="r"))
    return ns
