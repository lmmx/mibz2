"""Exploration 3: row-contiguous windows with <= K distinct L bytes (k-byte 'multi-strips'), covering thin rows.
Greedy maximal left-to-right segmentation of the run sequence: extend while the window has <= K distinct bytes.
Counts thin rows inside windows of >= 17 rows that contain >= 2 runs (i.e. not already a strip)."""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def seg(by, ln, K):
    out = []  # (start_run, end_run)
    i = 0; R = len(by)
    while i < R:
        s = set(); j = i
        while j < R and (by[j] in s or len(s) < K):
            s.add(by[j]); j += 1
        out.append((i, j)); i = j
    return out

def one(sset, i):
    b = B.load(i, sset)
    st, ln, by = b.runs()
    byl = by.tolist(); lnl = ln.tolist()
    thin = ln <= 16
    tot_thin_rows = int(ln[thin].sum())
    res = dict(id=i, thin_rows=tot_thin_rows)
    for K in (2, 3, 4):
        cov = 0; wins = 0
        for a, e in seg(byl, lnl, K):
            if e - a < 2: continue
            w = ln[a:e]
            if w.sum() >= 17:
                cov += int(w[w <= 16].sum()); wins += 1
        res[f"K{K}_cov"] = round(cov / tot_thin_rows, 3); res[f"K{K}_wins"] = wins
    return res

if __name__ == "__main__":
    sset = sys.argv[1]
    for i in [int(x) for x in sys.argv[2:]]:
        print(one(sset, i), flush=True)
