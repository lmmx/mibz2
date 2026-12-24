#!/usr/bin/env python3
"""Whole-corpus slim LZ77 / lex-parse count (ANALYSIS ORACLES sa, lcp). Per block: z, v, literals, copy
phrases with the nearest-in-rank source at rank distance 1 (count, bytes), cut-row classes (retained, run
head, width-1 run, thick interior), RLE1 pattern splits by LZ77 cuts.
usage: python3 lz_corpus.py CHUNK NCHUNKS  -> results/lz_corpus.CHUNK.tsv  (blocks B.ids()[CHUNK::NCHUNKS])
"""
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
sys.path.insert(0, str(HERE))
import blocks as B  # noqa: E402
import ct  # noqa: E402
from lz_census import rle1_splits  # noqa: E402

COLS = ["id", "n", "r", "m", "z", "v", "literals", "copies", "rd1_phr", "rd1_bytes", "rd_le4_phr", "rd_le4_bytes",
        "cut_retained", "cut_run_head", "cut_width1", "cut_thick_interior", "lex_cut_retained", "lex_cut_run_head",
        "rle1", "rle1_split_lz", "lz_bytes_ge64", "lz_count_ge64", "lz_sumsq"]


def one(i):
    b = B.load(i)
    n = b.n
    isa = b.isa()
    st_r, ln_r, _ = b.runs()
    keep = b.open_retained()
    head = np.zeros(n, bool)
    head[st_r] = True
    w = np.repeat(ln_r, ln_r)
    tail = np.zeros(n, bool)
    tail[st_r + ln_r - 1] = True
    thick_int = (w > 16) & ~head & ~tail
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    cp = LPF[st] > 0
    d = DIST[st]
    lst, _ = ct.lex_parse(b.sa, b.lcp, isa)
    cut = isa[st[1:]]
    lcut = isa[lst[1:]]
    P, _ = ct.rle1_patterns(b.T)
    return dict(id=i, n=n, r=len(st_r), m=int(keep.sum()), z=len(st), v=len(lst), literals=int((~cp).sum()),
                copies=int(cp.sum()), rd1_phr=int((cp & (d == 1)).sum()), rd1_bytes=int(ln[cp & (d == 1)].sum()),
                rd_le4_phr=int((cp & (d <= 4)).sum()), rd_le4_bytes=int(ln[cp & (d <= 4)].sum()),
                cut_retained=int(keep[cut].sum()), cut_run_head=int(head[cut].sum()),
                cut_width1=int((w[cut] == 1).sum()), cut_thick_interior=int(thick_int[cut].sum()),
                lex_cut_retained=int(keep[lcut].sum()), lex_cut_run_head=int(head[lcut].sum()),
                rle1=len(P), rle1_split_lz=rle1_splits(st[1:], P), lz_bytes_ge64=int(ln[ln >= 64].sum()),
                lz_count_ge64=int((ln >= 64).sum()), lz_sumsq=int((ln.astype(np.int64) ** 2).sum()))


def main():
    k, K = int(sys.argv[1]), int(sys.argv[2])
    ids = B.ids()[k::K]
    out = HERE / "results" / f"lz_corpus.{k}.tsv"
    with open(out, "w") as f:
        f.write("\t".join(COLS) + "\n")
        for i in ids:
            r = one(i)
            f.write("\t".join(str(r[c]) for c in COLS) + "\n")
            f.flush()
    print("done", k, len(ids))


if __name__ == "__main__":
    main()
