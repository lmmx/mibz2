"""Exploration 5: does an L pattern (template) recur at another row range? For window length k, hash every
L window that lies wholly in thin rows and spans >= 2 runs; count thin rows covered by windows whose
content occurs at >= 2 distinct, non-overlapping row ranges."""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def one(sset, i, ks=(8, 16, 32)):
    b = B.load(i, sset)
    L = b.L.astype(np.uint64)
    n = b.n
    mask = b.open_retained()
    st, ln, by = b.runs()
    thinrow = np.repeat(ln <= 16, ln)
    head = np.zeros(n, np.int64); head[st] = 1
    runs_pref = np.cumsum(head)
    tpref = np.concatenate(([0], np.cumsum(~thinrow)))
    res = dict(id=i, thin_rows=int(thinrow.sum()))
    P = np.uint64(1000003)
    for k in ks:
        h = np.zeros(n - k + 1, np.uint64)
        for j in range(k):
            h = h * P + L[j:n - k + 1 + j] + np.uint64(1)
        s = np.arange(n - k + 1)
        ok = (tpref[s + k] - tpref[s] == 0) & (runs_pref[s + k - 1] - runs_pref[s] >= 1)
        hs, ss = h[ok], s[ok]
        o = np.argsort(hs, kind="stable"); hs, ss = hs[o], ss[o]
        # groups with >= 2 members whose first and last start differ by >= k (non-overlapping occurrence)
        brk = np.flatnonzero(np.diff(hs)) + 1
        starts = np.concatenate(([0], brk)); ends = np.concatenate((brk, [len(hs)]))
        cov = np.zeros(n + 1, np.int64)
        for a, z in zip(starts, ends):
            if z - a >= 2 and ss[z - 1] - ss[a] >= k:
                for x in ss[a:z]:
                    cov[x] += 1; cov[x + k] -= 1
        covered = np.cumsum(cov)[:n] > 0
        res[f"k{k}_cov"] = round(float((covered & thinrow).sum() / thinrow.sum()), 4)
    return res

if __name__ == "__main__":
    sset = sys.argv[1]
    for i in [int(x) for x in sys.argv[2:]]:
        print(one(sset, i), flush=True)
