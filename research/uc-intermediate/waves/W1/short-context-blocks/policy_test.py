"""Is width the right front-decidable feature for the retained set? For runs of width 17..32 (strips at LIMIT 16),
make them thin only under a front-decidable predicate and price per strip converted (central prices, price.py).
Predicates: ALL (= LIMIT 32), NBR_THIN (previous and next runs both thin, w<=16), NBR_STRIP (a neighbour is a strip),
RANK1 (MTF rank of the run's byte at its head == 1), RANK2P (rank >= 2), W17_24 / W25_32 (width bands).
Usage: python3 policy_test.py SSET ID..."""
import sys, json
from multiprocessing import Pool
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B
from elim_replay import replay
from price import net


def mtf_ranks(by):
    lst = list(range(256)); out = np.zeros(len(by), np.int64)
    for k, c in enumerate(by.tolist()):
        i = lst.index(c); out[k] = i
        if i:
            del lst[i]; lst.insert(0, c)
    return out


def one(args):
    sset, i = args
    b = B.load(i, sset)
    st, ln, by = b.runs()
    rk = mtf_ranks(by)
    runs = list(zip(by.tolist(), ln.tolist()))
    k_of = {int(s): k for k, s in enumerate(st.tolist())}
    R = len(ln)
    prev_thin = np.r_[True, ln[:-1] <= 16]; next_thin = np.r_[ln[1:] <= 16, True]
    preds = dict(ALL=lambda k: True, NBR_THIN=lambda k: prev_thin[k] and next_thin[k],
                 NBR_STRIP=lambda k: not (prev_thin[k] and next_thin[k]), RANK1=lambda k: rk[k] == 1,
                 RANK2P=lambda k: rk[k] >= 2, W17_24=lambda k: ln[k] <= 24, W25_32=lambda k: ln[k] > 24)
    base = replay(runs, b.p, b.n)
    out = dict(id=i)
    for name, pr in preds.items():
        def keep(pos, c, w, pr=pr):
            if w <= 16:
                return True
            return bool(pr(k_of[pos]))
        x = replay(runs, b.p, b.n, keep_fn=keep, limit=32)
        conv = base["ns"] - x["ns"]
        out[name] = dict(conv=int(conv), net_ns=net(base, x, "c"), dm=x["m"] - base["m"])
    return out


if __name__ == "__main__":
    sset = sys.argv[1]; ids = [int(a) for a in sys.argv[2:]]
    with Pool(3) as p:
        res = p.map(one, [(sset, i) for i in ids])
    names = [k for k in res[0] if k != "id"]
    print(f"{sset} blocks {ids}")
    for nm in names:
        conv = sum(r[nm]["conv"] for r in res); nt = sum(r[nm]["net_ns"] for r in res); dm = sum(r[nm]["dm"] for r in res)
        print(f"  {nm:10s} strips converted {conv:7d}  rows->visits {dm:8d}  net {nt/1e3:+9.1f} us  per strip {nt/max(conv,1):+7.1f} ns")
