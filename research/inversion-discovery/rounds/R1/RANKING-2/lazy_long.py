"""Count the skipped-long share of orbit-ruling-sets' lazy claims (the candidate assumed 10% of U).
Uses ors.prep (read-only import of the candidate's module); oracles sa/lcp only to measure."""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets")
import ors  # noqa: E402
B = ors.B

def run(i, Ls=(4, 8, 16)):
    b = B.load(i)
    P = ors.prep(b)
    psiR, twin, ell = P["psiR"], P["twin"], P["ell"]
    a0 = np.flatnonzero(P["start"])
    idx = np.arange(len(a0)); cur = a0; k = 0
    res = {L: dict(U=0, long=0, lit=0, bytes=0) for L in Ls}
    allv = dict(U=0, long=0, lit=0)
    while len(idx):
        x = cur + 1
        e = ell[x]
        allv["U"] += len(x); allv["long"] += int((e > 16).sum()); allv["lit"] += int((e == 1).sum())
        for L in Ls:
            if k >= L:
                d = res[L]; d["U"] += len(x); d["long"] += int((e > 16).sum()); d["lit"] += int((e == 1).sum())
                d["bytes"] += int(e.sum())
        nxt = psiR[cur]; ok = twin[nxt]; idx = idx[ok]; cur = nxt[ok]; k += 1
    return dict(id=i, m=P["m"], long_all_m=int((ell > 16).sum()), strands_all=allv,
                lazy={str(L): v for L, v in res.items()})

if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(run(i)), flush=True)
