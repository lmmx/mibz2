#!/usr/bin/env python3
"""Whole-corpus long-phrase profile of the greedy LZ77 parse (ANALYSIS ORACLES sa, lcp, isa). For each
threshold lam: phrases with length >= lam, their bytes, the Open retained times (visits) inside them
([t, t+l)), and the row class of the cut that ends them (retained / run head / thick-run interior), and how
many have a nearest-in-rank source at rank distance 1.
usage: python3 lz_long.py CHUNK NCHUNKS -> results/lz_long.CHUNK.tsv"""
import pathlib, sys
import numpy as np
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools")); sys.path.insert(0, str(HERE))
import blocks as B, ct
LAM = [1, 8, 16, 32, 64, 128, 256, 1024]
COLS = ["id", "n", "m", "z", "ls", "ls_bytes"] + [f"{k}{x}" for x in LAM for k in ("cnt", "byt", "vis", "lsv", "ret", "hd", "thi", "rd1")]


def one(i):
    b = B.load(i); n = b.n; isa = b.isa(); sa = b.sa.astype(np.int64)
    st_r, ln_r, _ = b.runs(); keep = b.open_retained()
    head = np.zeros(n, bool); head[st_r] = True
    tail = np.zeros(n, bool); tail[st_r + ln_r - 1] = True
    w = np.repeat(ln_r, ln_r); thi = (w > 16) & ~head & ~tail
    R = np.sort(sa[np.flatnonzero(keep)])
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp); st, ln = ct.greedy(LPF)
    pos = np.searchsorted(R, np.append(st, n))
    vis = np.diff(pos)  # retained times in [t, t+l)
    g = np.diff(np.append(R, R[0] + n))  # Open return-word length at each visit
    lng = g > 16
    csl = np.concatenate(([0], np.cumsum(lng)))
    lsv = csl[pos[1:]] - csl[pos[:-1]]  # long spells whose visit lies in [t, t+l)
    end = (st + ln) % n; er = isa[end]
    d = DIST[st]; cp = LPF[st] > 0
    out = dict(id=i, n=n, m=int(keep.sum()), z=len(st), ls=int(lng.sum()), ls_bytes=int(g[lng].sum()))
    for x in LAM:
        s = ln >= x
        out[f"cnt{x}"] = int(s.sum()); out[f"byt{x}"] = int(ln[s].sum()); out[f"vis{x}"] = int(vis[s].sum()); out[f"lsv{x}"] = int(lsv[s].sum())
        out[f"ret{x}"] = int(keep[er[s]].sum()); out[f"hd{x}"] = int(head[er[s]].sum()); out[f"thi{x}"] = int(thi[er[s]].sum())
        out[f"rd1{x}"] = int((s & cp & (d == 1)).sum())
    return out


k, K = int(sys.argv[1]), int(sys.argv[2])
with open(HERE / "results" / f"lz_long.{k}.tsv", "w") as f:
    f.write("\t".join(COLS) + "\n")
    for i in B.ids()[k::K]:
        r = one(i); f.write("\t".join(str(r[c]) for c in COLS) + "\n"); f.flush()
print("done", k)
