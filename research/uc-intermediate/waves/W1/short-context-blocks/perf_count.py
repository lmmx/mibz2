"""Perforated strips: c-dominated stretches c (h c)+ with holes h = runs of other bytes of width <= H;
count thin c-pieces in stretches whose c-rows total >= 17 (convertible rows), by hole width."""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def stretches(by, ln, H, MINROWS=17):
    """yield (list of run indices of the dominant byte) for maximal stretches c h c h c ..."""
    R = len(by); i = 0
    out = []
    while i < R:
        c = by[i]; idx = [i]; j = i
        while j + 2 < R and ln[j + 1] <= H and by[j + 2] == c:
            j += 2; idx.append(j)
        if len(idx) >= 2 and sum(ln[k] for k in idx) >= MINROWS:
            out.append(idx)
            i = j + 1
        else:
            i += 1
    return out

def one(sset, i, H):
    b = B.load(i, sset)
    st, ln, by = b.runs()
    byl, lnl = by.tolist(), ln.tolist()
    thin_rows = int(ln[ln <= 16].sum())
    conv_rows = conv_runs = holes = holes_rows = 0
    for idx in stretches(byl, lnl, H):
        for k in idx:
            if lnl[k] <= 16 and not (st[k] <= b.p < st[k] + lnl[k]):
                conv_rows += lnl[k]; conv_runs += 1
        holes += len(idx) - 1
        holes_rows += sum(lnl[k + 1] for k in idx[:-1])
    return dict(id=i, H=H, thin_rows=thin_rows, conv_rows=conv_rows, conv_share=round(conv_rows / thin_rows, 4),
                conv_runs=conv_runs, rows_per_run=round(conv_rows / max(conv_runs, 1), 2), holes=holes, hole_rows=holes_rows)

if __name__ == "__main__":
    sset = sys.argv[1]; H = int(sys.argv[2])
    for i in [int(x) for x in sys.argv[3:]]:
        print(one(sset, i, H), flush=True)
