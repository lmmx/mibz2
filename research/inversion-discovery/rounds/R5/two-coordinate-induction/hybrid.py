"""R5 two-coordinate-induction, item 2d: natural TOWER-ALIGNED stopping sets, priced as hybrid tours (oracle census).

Exact rigid pair data as cells2.py: F (forward) and Bk (backward) rigid run lengths of Phi pairs. A D-row y is
INTERIOR(c) if one of its row-adjacent D-pairs arrived co-travelling (Bk >= c) and stays rigid through the next
visit (F >= 3). Two families: S_c = D-rows with both pairs Bk < c (skip all co-travel), T_c = D-rows that are not
INTERIOR(c) (keep group starts and the block before each break, so towers land as blocks). Census as tiles.py.
Hybrid price per induced piece: l = 2 (one ordinary Open visit) costs 3.500 ns per S-point (wire 0.338 + chase
1.433 + spell 1.729); any other piece costs TILE l + PIECE + Vn x width, Vn = 3.162 (chase + spell). Body = cost
x 26.5676 + 14.66 ms x1 (settle + rle1/crc), budget ThinQ+Bands -> Output 99.60.
usage: python3 hybrid.py OUT.jsonl ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
from cells2 import ranklen  # noqa: E402
B = PC.B
CS = [2, 4, 8, 32]
PRICES = [(2.84, 15.0, 3.162), (2.84, 5.92, 3.162), (1.33, 5.92, 3.162)]


def pieces_of(s, rmq, inA):
    """induced pieces of Phi_S for S = D-phases of rows inA: returns (ell per piece, width per piece)"""
    n, m = s["n"], s["m"]
    trk, tt = s["trk"], s["tt"]
    inA_t = inA[trk]
    pos = np.flatnonzero(inA_t)                          # tour positions (Open visits) of S-rows
    k = len(pos)
    nxt = np.roll(pos, -1)
    ell = 2 * ((nxt - pos) % m)
    ell[ell == 0] = 2 * m
    wl = (tt[nxt] - tt[pos]) % n
    if k == 1:
        wl[:] = n
    row = trk[pos]
    o = np.argsort(row, kind="stable")
    srank = np.empty(k, np.int64)
    srank[o] = np.arange(k)
    img = np.roll(np.arange(k), -1)
    u, v = o[:-1], o[1:]
    ru, rv = row[u], row[v]
    lc = rmq.q(ru, rv - 1)
    un = (srank[img[v]] == srank[img[u]] + 1) & (ell[u] == ell[v]) & (wl[u] == wl[v]) & (lc >= wl[u])
    starts = np.concatenate(([True], ~un))
    st = np.flatnonzero(starts)
    width = np.diff(np.append(st, k))
    return ell[o][st], width


def run(i):
    b = B.load(i)
    s = PC.setup(b)
    n, m = s["n"], s["m"]
    trk, jof, tt, qrank, order = s["trk"], s["jof"], s["tt"], s["qrank"], s["order"]
    rmq = PC.RMQ(s["lcpR"])
    psi1 = trk[(jof + 1) % m]
    ell1 = (tt[(jof + 1) % m] - tt[jof]) % n
    G = qrank[psi1]
    lc = rmq.q(np.arange(m - 1), np.arange(m - 1))
    gun = (G[1:] == G[:-1] + 1) & (ell1[1:] == ell1[:-1]) & (lc >= ell1[:-1])
    qun = order[1:] == order[:-1] + 1
    M2 = 2 * m
    phi = np.empty(M2, np.int64)
    phi[:m] = m + G
    phi[m:] = order
    un = np.zeros(M2, bool)
    un[: m - 1] = gun
    un[m: M2 - 1] = qun
    idx = np.arange(M2)
    F = ranklen(np.where(un, phi, idx), un)
    pre = np.full(M2, -1, np.int64)
    pre[phi[un]] = idx[un]
    hasp = pre >= 0
    Bk = ranklen(np.where(hasp, pre, idx), hasp)
    BkD = np.concatenate((Bk[: m - 1], [0]))             # pair (y, y+1) for y < m-1; y = m-1 none
    FD = np.concatenate((F[: m - 1], [0]))
    pD = int(np.searchsorted(s["R"], b.p))
    out = dict(id=i, m=m, n=n, fams=[])
    for c in CS:
        lp = np.concatenate(([0], BkD[:-1]))
        rp = BkD
        lf = np.concatenate(([0], FD[:-1]))
        rf = FD
        fam = {"S": (lp < c) & (rp < c), "T": ~(((lp >= c) & (lf >= 3)) | ((rp >= c) & (rf >= 3)))}
        for nm, A in fam.items():
            A = A.copy()
            A[pD] = True
            el, wd = pieces_of(s, rmq, A)
            rec = dict(name=f"{nm}_{c}", size=int(wd.sum()), P=int(len(wd)), tiles=int(el.sum()),
                       open_pts=int(wd[el == 2].sum()), cost={})
            for TILE, PIECE, Vn in PRICES:
                other = el != 2
                cost = 3.500 * wd[~other].sum() + (TILE * el[other] + PIECE + Vn * wd[other]).sum()
                rec["cost"][f"{TILE},{PIECE},{Vn}"] = float(cost)
            out["fams"].append(rec)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            f.write(json.dumps(run(i)) + "\n")
            f.flush()
    rows = [json.loads(l) for l in open(dst)]
    M = sum(r["m"] for r in rows)
    MX1 = 26_567_581
    print(f"blocks {[r['id'] for r in rows]}  m = {M:,}; all-Open hybrid body = {3.5 * MX1 / 1e6 + 14.66:.2f} ms")
    names = [f["name"] for f in rows[0]["fams"]]
    for j, nm in enumerate(names):
        fs = [r["fams"][j] for r in rows]
        S = sum(x["size"] for x in fs) / M
        P = sum(x["P"] for x in fs) / M
        T = sum(x["tiles"] for x in fs) / M
        op = sum(x["open_pts"] for x in fs) / M
        bodies = []
        for key in rows[0]["fams"][j]["cost"]:
            c = sum(x["cost"][key] for x in fs) / M
            bodies.append(f"[{key}] {c * MX1 / 1e6 + 14.66:6.1f}")
        print(f"  {nm:5s} |S| {S:.4f} P {P:.4f} width {S / P:.3f} tiles {T:.4f} open-visit S-points {op:.4f} m | body " + "  ".join(bodies))
