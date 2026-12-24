"""R5 two-coordinate-induction, B3'': width distribution of the two-sided rigid cells Z_k of Phi (exact, oracle).

Same line, pieces and F/Bk recurrences as zk.py. For k in KS and W in WS: pts_k(>=W) = number of line points
lying in Z_k cells of width >= W. Used in the width-split tile bound
  tiles >= (2m - pts_k(>=W) - (2k-1)|S|) / (W - 1)        (two-coordinate-induction.md B3'').
usage: python3 cells.py OUT.jsonl ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
B = PC.B
KS = [1, 2, 4, 8, 16]
WS = [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 128]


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
    img = np.where(un, phi, -1)
    pre = np.full(M2, -1, np.int64)
    pre[img[un]] = np.flatnonzero(un)
    K = max(KS)
    F = np.zeros(M2, np.int64)
    for _ in range(K):
        F = np.minimum(np.where(un, 1 + np.where(img >= 0, F[np.maximum(img, 0)], 0), 0), K)
    Bk = np.zeros(M2, np.int64)
    hasp = pre >= 0
    for _ in range(K):
        Bk = np.minimum(np.where(hasp, 1 + Bk[np.maximum(pre, 0)], 0), K)
    out = dict(id=i, m=m, pts={})
    for k in KS:
        joined = (F >= k) & (Bk >= k)                    # pair y joined in Z_k
        start = np.ones(M2, bool)
        start[1:] = ~joined[:-1]
        cid = np.cumsum(start) - 1
        width = np.bincount(cid)
        wpt = width[cid]
        out["pts"][str(k)] = {str(W): int((wpt >= W).sum()) for W in WS}
        out["pts"][str(k)]["cells"] = int(len(width))
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            f.write(json.dumps(run(i)) + "\n")
            f.flush()
    rows = [json.loads(l) for l in open(dst)]
    M = sum(r["m"] for r in rows)
    print(f"blocks {[r['id'] for r in rows]}  m = {M:,}  (points on the line: 2m)")
    print("pts_k(>=W) / m  (points in two-sided depth-k rigid cells of width >= W)")
    print("   k  cells/m " + " ".join(f"W>={W:<4d}" for W in WS))
    for k in KS:
        c = sum(r["pts"][str(k)]["cells"] for r in rows) / M
        print(f"  {k:2d}  {c:7.4f} " + " ".join(f"{sum(r['pts'][str(k)][str(W)] for r in rows) / M:7.4f}" for W in WS))
