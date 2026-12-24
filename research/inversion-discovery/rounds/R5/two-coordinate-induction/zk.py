"""R5 two-coordinate-induction, B3': two-sided depth-k cylinders Z_k of the two-phase IET Phi (exact, oracle).

Line = [D-space (G-pieces, labelled with Open's band word), I-space (Q-pieces)]. A line-adjacent pair (y, y+1)
(same space) is unbroken if both lie in one Phi-piece; its image pair is (Phi y, Phi y + 1). F[y] = number of
consecutive unbroken forward steps, Bk[y] = number of consecutive unbroken predecessor pairs. Z_k cell boundary
at pair y unless F[y] >= k and Bk[y] >= k. |Z_1| = cells_D + cells_I (= C). Used in the bound
  tiles >= max_k (|Z_k| - (2k-1)|S|) + P_S   (two-coordinate-induction.md B3').
usage: python3 zk.py OUT.jsonl ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
B = PC.B
KS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128]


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
    gun = (G[1:] == G[:-1] + 1) & (ell[1:] == ell[:-1]) & (lc >= ell[:-1])   # D-pair in one labelled G-piece
    qun = order[1:] == order[:-1] + 1                                       # I-pair in one Q-piece
    M2 = 2 * m
    phi = np.empty(M2, np.int64)
    phi[:m] = m + G
    phi[m:] = order
    un = np.zeros(M2, bool)            # pair index y = (y, y+1); y = m-1 (junction) and 2m-1 stay broken
    un[: m - 1] = gun
    un[m: M2 - 1] = qun
    img = np.where(un, phi, -1)
    assert (img[un] < M2 - 1).all() and (img[un] != m - 1).all()
    pre = np.full(M2, -1, np.int64)
    pre[img[un]] = np.flatnonzero(un)
    K = max(KS)
    F = np.zeros(M2, np.int64)
    for _ in range(K):
        F = np.where(un, 1 + np.where(img >= 0, F[np.maximum(img, 0)], 0), 0)
        F = np.minimum(F, K)
    Bk = np.zeros(M2, np.int64)
    hasp = pre >= 0
    for _ in range(K):
        Bk = np.where(hasp, 1 + np.where(hasp, Bk[np.maximum(pre, 0)], 0), 0)
        Bk = np.minimum(Bk, K)
    # Bk counts predecessor pairs that are unbroken; the pair itself need not be unbroken for Bk
    Z = {str(k): int(M2 - ((F >= k) & (Bk >= k)).sum()) for k in KS}
    return dict(id=i, m=m, Z=Z)


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            f.write(json.dumps(run(i)) + "\n")
            f.flush()
    rows = [json.loads(l) for l in open(dst)]
    M = sum(r["m"] for r in rows)
    pcs = {json.loads(l)["id"]: json.loads(l) for l in open("/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction/out/pieces8.jsonl")}
    C = sum(pcs[r["id"]]["cells_D"] + pcs[r["id"]]["cells_I"] for r in rows)
    print(f"blocks {[r['id'] for r in rows]}  m = {M:,}  2m = {2 * M:,}  C (cells_D + cells_I) = {C:,} = {C / M:.4f} m")
    for k in KS:
        z = sum(r["Z"][str(k)] for r in rows)
        print(f"  |Z_{k:<3d}| = {z:9,d} = {z / M:.4f} m")
