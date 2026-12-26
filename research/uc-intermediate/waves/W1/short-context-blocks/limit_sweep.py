"""Exact Open-elimination counts for global LIMIT values (thin = maximal run width <= LIMIT), per block."""
import sys, json
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B
from elim_replay import replay

if __name__ == "__main__":
    sset = sys.argv[1]; limits = [int(x) for x in sys.argv[2].split(",")]
    for i in [int(x) for x in sys.argv[3:]]:
        b = B.load(i, sset)
        st, ln, by = b.runs()
        runs = list(zip(by.tolist(), ln.tolist()))
        out = dict(sset=sset, id=i, n=b.n, r=len(st))
        for L in limits:
            out[L] = replay(runs, b.p, b.n, limit=L)
            out[L]["thin_runs"] = int((ln <= L).sum())
        print(json.dumps(out), flush=True)
