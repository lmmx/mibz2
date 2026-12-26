"""Exploration 2: MTF rank of each maximal run's byte (rank 1 = alternation), lcp at thin-run heads (oracle)."""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def mtf_ranks(by):
    lst = list(range(256))
    out = np.empty(len(by), np.int32)
    for k, c in enumerate(by.tolist()):
        r = lst.index(c)
        out[k] = r
        if r:
            del lst[r]
            lst.insert(0, c)
    return out

def one(sset, i):
    b = B.load(i, sset)
    st, ln, by = b.runs()
    thin = ln <= 16
    rk = mtf_ranks(by)
    lcp = b.lcp
    hl = lcp[st]           # lcp between run head row and previous row
    rows_thin = ln[thin].sum()
    res = dict(id=i, runs=len(st), thin=int(thin.sum()))
    for r in (1, 2, 3):
        res[f"rk{r}"] = round(float((ln[thin & (rk == r)]).sum() / rows_thin), 3)
    res["rk4+"] = round(float((ln[thin & (rk >= 4)]).sum() / rows_thin), 3)
    q = np.percentile(hl[thin], [10, 25, 50, 75, 90])
    res["lcp_head_thin_pct"] = q.tolist()
    res["lcp_head_thick_p50"] = float(np.median(hl[~thin])) if (~thin).any() else -1
    return res

if __name__ == "__main__":
    sset = sys.argv[1]
    for i in [int(x) for x in sys.argv[2:]]:
        print(one(sset, i), flush=True)
