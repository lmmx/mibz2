"""Exploration 4: exactly periodic run patterns (byte AND width periodic, period q<=4, >=3 periods)
covering thin rows; and the share of thin rows in such stretches of >= 17 rows."""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

def one(sset, i):
    b = B.load(i, sset)
    st, ln, by = b.runs()
    key = by.astype(np.int64) * 1024 + ln
    thin = ln <= 16
    tot = int(ln[thin].sum())
    covered = np.zeros(len(key), bool); covered17 = np.zeros(len(key), bool)
    res = dict(id=i)
    for q in (2, 3, 4):
        eq = np.zeros(len(key), bool)
        eq[q:] = key[q:] == key[:-q]
        # maximal stretches where eq holds for consecutive run indices j (meaning run j repeats run j-q)
        e = np.flatnonzero(np.diff(np.concatenate(([0], eq.astype(np.int8), [0]))))
        for a, z in zip(e[::2], e[1::2]):
            s = a - q  # stretch of runs [a-q, z) is periodic with period q
            if z - s >= 3 * q:
                covered[s:z] = True
                if ln[s:z].sum() >= 17:
                    covered17[s:z] = True
    res["periodic_cov"] = round(int(ln[covered & thin].sum()) / tot, 4)
    res["periodic17_cov"] = round(int(ln[covered17 & thin].sum()) / tot, 4)
    return res

if __name__ == "__main__":
    sset = sys.argv[1]
    for i in [int(x) for x in sys.argv[2:]]:
        print(one(sset, i), flush=True)
