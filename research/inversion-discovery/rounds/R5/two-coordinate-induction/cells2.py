"""R5 two-coordinate-induction, B3-LP inputs: exact (uncapped) rigid pair chains of Phi and (a, b)-cell widths.

Line, pieces and pair map pi as in zk.py. F[y] = number of consecutive unbroken pairs y, pi y, pi^2 y, ...
(uncapped, pointer jumping); Bk[y] = number of consecutive unbroken predecessor pairs. A tile of a rigid piece
(w, l) at offset j has all its w-1 internal pairs with F >= l - j and Bk >= j. Outputs (counts, exact):
  ab[a,b][W] = points in maximal line runs of pairs with F >= a and Bk >= b, run width >= W
  chain[L]   = unbroken pairs with F + Bk >= L
usage: python3 cells2.py OUT.jsonl ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
B = PC.B
WS = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 128, 256, 1024]
AG = [1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096]
AB = [(a, 0) for a in AG] + [(1, b) for b in AG] + [(k, k) for k in [1, 2, 4, 8, 16, 32, 64, 128, 512]]
LG = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 256, 512, 1024, 2048, 4096, 16384, 65536, 262144]


def ranklen(nxt, val):
    """list ranking: sum of val along nxt until a self-loop (pointer jumping)"""
    d = val.astype(np.int64).copy()
    p = nxt.copy()
    for _ in range(64):
        if (p[p] == p).all() and (d[p] == 0).all():
            break
        d = d + d[p]
        p = p[p]
    return d


def run(i):
    b = B.load(i)
    s = PC.setup(b)
    n, m = s["n"], s["m"]
    trk, jof, tt, qrank, order = s["trk"], s["jof"], s["tt"], s["qrank"], s["order"]
    rmq = PC.RMQ(s["lcpR"])
    psi1 = trk[(jof + 1) % m]
    ell = (tt[(jof + 1) % m] - tt[jof]) % n
    G = qrank[psi1]
    lc = rmq.q(np.arange(m - 1), np.arange(m - 1))
    gun = (G[1:] == G[:-1] + 1) & (ell[1:] == ell[:-1]) & (lc >= ell[:-1])
    qun = order[1:] == order[:-1] + 1
    M2 = 2 * m
    phi = np.empty(M2, np.int64)
    phi[:m] = m + G
    phi[m:] = order
    un = np.zeros(M2, bool)
    un[: m - 1] = gun
    un[m: M2 - 1] = qun
    idx = np.arange(M2)
    nxtF = np.where(un, phi, idx)                       # unbroken pair -> its image pair; broken = terminal
    F = ranklen(nxtF, un)
    pre = np.full(M2, -1, np.int64)
    pre[phi[un]] = idx[un]
    hasp = pre >= 0
    nxtB = np.where(hasp, pre, idx)
    Bk = ranklen(nxtB, hasp)
    # sanity vs the capped recurrences
    assert (F[un] == 1 + np.where(un[phi[un]], F[phi[un]], 0)).all()
    out = dict(id=i, m=m, maxF=int(F.max()), maxB=int(Bk.max()), ab={}, chain={})
    lam = np.where(un, F + Bk, 0)
    sp = np.arange(M2) >= m                              # False = D-space point/pair, True = I-space
    out["chainD"], out["chainI"], out["abD"], out["abI"] = {}, {}, {}, {}
    for L in LG:
        out["chain"][str(L)] = int((lam >= L).sum())
        out["chainD"][str(L)] = int(((lam >= L) & ~sp).sum())
        out["chainI"][str(L)] = int(((lam >= L) & sp).sum())
    for a, bb in AB:
        joined = (F >= a) & (Bk >= bb)
        start = np.ones(M2, bool)
        start[1:] = ~joined[:-1]
        cid = np.cumsum(start) - 1
        width = np.bincount(cid)
        wpt = width[cid]
        out["ab"][f"{a},{bb}"] = {str(W): int((wpt >= W).sum()) for W in WS}
        out["abD"][f"{a},{bb}"] = {str(W): int(((wpt >= W) & ~sp).sum()) for W in WS}
        out["abI"][f"{a},{bb}"] = {str(W): int(((wpt >= W) & sp).sum()) for W in WS}
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            f.write(json.dumps(run(i)) + "\n")
            f.flush()
    rows = [json.loads(l) for l in open(dst)]
    M = sum(r["m"] for r in rows)
    print(f"blocks {[r['id'] for r in rows]}  m = {M:,}; max F {max(r['maxF'] for r in rows)}, max Bk {max(r['maxB'] for r in rows)}")
    print("chain[L]/m (unbroken pairs on rigid chains of >= L pairs): " +
          ", ".join(f"{L}:{sum(r['chain'][str(L)] for r in rows) / M:.4f}" for L in LG))
    for nm in ("chainD", "chainI"):
        print(f"{nm}[L]/m: " + ", ".join(f"{L}:{sum(r[nm][str(L)] for r in rows) / M:.4f}" for L in LG))
    for nm in ("abD", "abI"):
        print(f"{nm}: (a,b)-cell points in runs of width >= W, / m")
        print("  (a,b)     " + " ".join(f"{W:>7d}" for W in WS))
        for a, bb in AB[:11]:
            key = f"{a},{bb}"
            print(f"  {key:9s} " + " ".join(f"{sum(r[nm][key][str(W)] for r in rows) / M:7.4f}" for W in WS))
    print("(a,b)-cells: points in runs of width >= W, / m")
    print("  (a,b)     " + " ".join(f"{W:>7d}" for W in WS))
    for a, bb in AB:
        key = f"{a},{bb}"
        print(f"  {key:9s} " + " ".join(f"{sum(r['ab'][key][str(W)] for r in rows) / M:7.4f}" for W in WS))
