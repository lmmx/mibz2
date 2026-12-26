"""Exploration 1: thin-run width classes, literal visits, zones (E0, oracle tour for counting only)."""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def one(sset, i):
    b = B.load(i, sset)
    st, ln, by = b.runs()
    thin = ln <= 16
    mask = b.open_retained()
    m = int(mask.sum())
    # width class of retained rows
    wrow = np.repeat(ln, ln)
    cls = {}
    for lo, hi in [(1, 1), (2, 2), (3, 4), (5, 8), (9, 16)]:
        cls[f"w{lo}-{hi}"] = int(((wrow >= lo) & (wrow <= hi)).sum())
    # zones: maximal stretches of consecutive thin runs
    t = thin.astype(np.int8)
    e = np.flatnonzero(np.diff(np.concatenate(([0], t, [0]))))
    zs, ze = e[::2], e[1::2]          # run indices
    zruns = ze - zs
    zrows = np.array([ln[a:b_].sum() for a, b_ in zip(zs, ze)])
    # distinct bytes per zone (sample all)
    nd = np.array([len(np.unique(by[a:b_])) for a, b_ in zip(zs, ze)])
    # literal
    rows, tt, lens = b.tour(mask)
    lit = int((lens == 1).sum())
    return dict(id=i, n=b.n, m=m, lit=lit, **cls, zones=len(zs), zone_rows_mean=float(zrows.mean()),
                zone_runs_mean=float(zruns.mean()), zone_nd_mean=float((nd * zrows).sum() / zrows.sum()),
                zone_rows_p50=float(np.median(zrows)), rows_in_zones_ge64=int(zrows[zrows >= 64].sum()))

if __name__ == "__main__":
    sset = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    for i in ids:
        print(one(sset, i), flush=True)
