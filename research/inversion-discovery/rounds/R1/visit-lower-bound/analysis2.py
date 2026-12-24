"""R1 visit-lower-bound, part 2: substring complexity delta (lower bound on any bidirectional copy scheme),
and the tour statistics of the block-tailored offset-level containment sets (the best case for local
per-row rules that must contain every phrase-start rank). usage: python3 analysis2.py ID [ID ...]"""
import json, sys, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import lz, tourstats as TS  # noqa: E402
from analysis import context_classes  # noqa: E402


def delta(b, kmax=4096):
    """delta_lin >= max_k (d_k^cyc - (k-1)) / k, d_k^cyc = #rows with cyclic lcp < k (row 0 has lcp 0)"""
    h = np.bincount(np.minimum(b.lcp.astype(np.int64), kmax), minlength=kmax + 1)
    d = np.cumsum(h)[:kmax]          # d[k-1] = #{lcp < k}
    k = np.arange(1, kmax + 1)
    v = (d - (k - 1)) / k
    j = int(v.argmax())
    return float(v[j]), j + 1


def main(ids):
    for i in ids:
        t0 = time.time()
        b = B.load(i)
        n, p = b.n, b.p
        st, ln, by = b.runs()
        out, _ = lz.parse(b)
        sA = out["A"][0]
        isa = b.isa()
        S = isa[sA]
        dl, dk = delta(b)
        rec = dict(id=i, n=n, r=len(st), m=int(b.open_retained().sum()), zA=len(sA), delta=round(dl, 1), delta_k=dk)
        r = len(st)
        run_of = np.repeat(np.arange(r), ln)
        off = np.arange(n) - st[run_of]
        H = TS.Hasher(b.T)
        for a in (0, 1):
            cls = context_classes(by.astype(np.int64), ln.astype(np.int64), a)
            key = cls[run_of].astype(np.int64) * (n + 1) + off
            mask = np.isin(key, np.unique(key[S]))
            mask[p] = True
            rec[f"Roff_a{a}"] = TS.stats(b, mask, H)
        rec["secs"] = round(time.time() - t0, 1)
        print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]])
