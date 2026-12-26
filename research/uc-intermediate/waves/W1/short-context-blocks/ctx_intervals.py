"""lcp-defined context intervals (rows sharing their first d bytes; lcp is an oracle, counting only): for each
depth d, the distribution of distinct L bytes per interval, weighted by the thin rows it holds, and the share of
thin rows whose depth-d interval has <= 2 distinct L bytes (the 'alternating context' premise), separating intervals of >= 17 rows (where a template could amortise) from
intervals of <= 2 rows (trivially <= 2 bytes)."""
import sys
from multiprocessing import Pool
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B
DEPTHS = (2, 3, 4, 6, 8, 12)

def one(args):
    sset, i = args
    b = B.load(i, sset)
    st, ln, by = b.runs()
    thinrow = np.repeat(ln <= 16, ln)
    lcp = b.lcp; L = b.L.astype(np.int64); n = b.n
    out = [int(thinrow.sum())]
    anyq = np.zeros(n, bool)
    for d in DEPTHS:
        iid = np.cumsum(lcp < d) - 1                 # interval id per row (row 0 has lcp 0 -> boundary)
        key = iid * 256 + L
        u = np.unique(key)
        nd = np.bincount(u // 256, minlength=iid[-1] + 1)   # distinct L per interval
        ndr = nd[iid]
        sz = np.bincount(iid)[iid]                    # interval size (rows) per row
        big = sz >= 17
        anyq |= big & (ndr <= 2)
        out += [int((thinrow & (ndr <= 2)).sum()), int((thinrow & (ndr >= 5)).sum()), int((ndr[thinrow]).sum()),
                int((thinrow & big).sum()), int((thinrow & big & (ndr <= 2)).sum()), int((thinrow & (sz <= 2)).sum())]
    out.append(int((thinrow & anyq).sum()))
    return out

if __name__ == "__main__":
    for sset in ("x1", "distinct"):
        ids = B.split(sset)[0]
        with Pool(3) as p:
            res = np.array(p.map(one, [(sset, i) for i in ids]), np.int64).sum(0)
        th = res[0]
        print(f"{sset} ({len(ids)} blocks, thin rows {th}):")
        for k, d in enumerate(DEPTHS):
            le2, ge5, s, big, big2, tiny = res[1 + 6 * k: 7 + 6 * k]
            print(f"   depth {d:2d}: <=2 distinct L {le2/th:.3f}, >=5 distinct {ge5/th:.3f}, mean distinct {s/th:.2f}; "
                  f"in intervals >=17 rows {big/th:.3f}, of which <=2 distinct L {big2/th:.3f}; in intervals <=2 rows {tiny/th:.3f}")
        print(f"   union over depths {DEPTHS}: thin rows in some >=17-row interval with <=2 distinct L: {res[-1]} = {res[-1]/th:.4f}")
