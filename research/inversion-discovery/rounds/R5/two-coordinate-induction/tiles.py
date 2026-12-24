"""R5 two-coordinate-induction, item 2b: ANY stopping set S of the two-phase IET Phi (oracle census).

The 2m-cycle of Phi in time order: position 2t = D-phase of x_t (applies G, emits W(x_t)), position 2t+1 =
I-phase of x_{t+1} (applies Q, emits nothing). S = a set of cycle positions, given by row sets A (D-phase) and
B (I-phase). S-order (the induced IET's line) = A by D-rank, then B by I-rank. For each S-point: excursion
length ell (Phi applications to the next S-point), word = T[time(row) .. time(row at return)), image S-rank.
Induced pieces P_S: maximal S-consecutive runs with consecutive image S-ranks, equal ell and equal word
(itinerary-cylinder proxy). Tiles = sum over pieces of ell = interval-map applications needed to build Phi_S
by following itineraries. Derived bound (two-coordinate-induction.md B3): tiles + |S| >= cells_D + cells_I + P_S.
sa/lcp/T are ORACLES (counting only).
usage: python3 tiles.py OUT.jsonl ID [ID ...]
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
B = PC.B


def census(b, s, rmq, name, inA, inB):
    """inA[a], inB[a]: D-rank a has its D-phase / I-phase in S"""
    n, m = s["n"], s["m"]
    trk, tt, qrank = s["trk"], s["tt"], s["qrank"]
    nxt_row = np.roll(trk, -1)
    # cycle arrays
    cyc_row = np.empty(2 * m, np.int64)
    cyc_row[0::2] = trk
    cyc_row[1::2] = nxt_row
    cyc_time = np.empty(2 * m, np.int64)
    cyc_time[0::2] = tt
    cyc_time[1::2] = np.roll(tt, -1)
    cyc_in = np.empty(2 * m, bool)
    cyc_in[0::2] = inA[trk]
    cyc_in[1::2] = inB[nxt_row]
    pos = np.flatnonzero(cyc_in)
    k = len(pos)
    if k == 0:
        return None
    nxtpos = np.roll(pos, -1)
    ell = (nxtpos - pos) % (2 * m)
    ell[ell == 0] = 2 * m
    wlen = (cyc_time[nxtpos] - cyc_time[pos]) % n
    if k == 1:
        wlen[:] = n                                         # a single S-point returns after the whole text
    # wlen == 0 otherwise only for a trivial return (I-phase -> own D-phase, Q step, empty word)
    phase = pos % 2
    row = cyc_row[pos]
    key = np.where(phase == 0, row, m + qrank[row])        # line key (A by D, then B by I)
    o = np.argsort(key, kind="stable")
    srank = np.empty(k, np.int64)
    srank[o] = np.arange(k)
    img = np.roll(np.arange(k), -1)                         # index (in pos order) of the next S-point
    u, v = o[:-1], o[1:]
    ru, rv = row[u], row[v]
    lo, hi = np.minimum(ru, rv), np.maximum(ru, rv)
    lc = np.full(k - 1, n, np.int64)
    d = hi > lo
    if d.any():
        lc[d] = rmq.q(lo[d], hi[d] - 1)
    weq = (wlen[u] == wlen[v]) & (lc >= wlen[u])
    un = (srank[img[v]] == srank[img[u]] + 1) & (ell[u] == ell[v]) & weq
    P_S = int(k - un.sum())
    starts = np.concatenate(([True], ~un))
    tiles = int(ell[o][starts].sum())
    piece_w = np.diff(np.append(np.flatnonzero(starts), k))
    return dict(S=name, size=int(k), size_m=round(k / m, 4), A=int(inA.sum()), B=int(inB.sum()), P_S=P_S,
                tiles=tiles, mean_piece_w=round(k / P_S, 3), mean_ell=round(float(ell.mean()), 3),
                words_bytes_flat=int(wlen[o][starts].sum()), visits_per_S=round(m / k, 3),
                trivial_returns=int((wlen == 0).sum()),
                piece_w_le2=round(float((piece_w <= 2).mean()), 4))


def run(i):
    t0 = time.time()
    b = B.load(i)
    s = PC.setup(b)
    n, m = s["n"], s["m"]
    rmq = PC.RMQ(s["lcpR"])
    pc = [json.loads(l) for l in open("/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction/out/pieces8.jsonl")]
    pc = {r["id"]: r for r in pc}[i]
    C = pc["cells_D"] + pc["cells_I"]
    trk, jof, tt = s["trk"], s["jof"], s["tt"]
    ell1 = (tt[(jof + 1) % m] - tt[jof]) % n                # return length of D-rank a
    qrank = s["qrank"]
    R = s["R"]
    st, ln, _ = b.runs()
    runid = np.repeat(np.arange(len(st)), ln)[R]
    head = np.ones(m, bool)
    head[1:] = runid[1:] != runid[:-1]                      # first retained row of its run (thin-run heads; p splits)
    psi1 = trk[(jof + 1) % m]
    G = qrank[psi1]
    gbrk = np.ones(m, bool)
    gbrk[1:] = ~((G[1:] == G[:-1] + 1) & (ell1[1:] == ell1[:-1]))     # G-piece starts (translation + length proxy)
    rng = np.random.default_rng(20261224 + i)
    Z = np.zeros(m, bool)
    ONE = np.ones(m, bool)
    D = np.arange(m)
    fam = [
        ("D (Open tour, Q o G)", ONE, Z),
        ("I (G o Q)", Z, ONE),
        ("D<m/2 u I<m/2 (CH2)", D < m // 2, qrank < m // 2),
        ("D<m/2 (DI residual m/2)", D < m // 2, Z),
        ("D<m/4", D < m // 4, Z),
        ("I<m/2 (ID residual m/2)", Z, qrank < m // 2),
        ("non-literal rows, D", ell1 > 1, Z),
        ("long rows (>16 B), D", ell1 > 16, Z),
        ("run heads, D", head, Z),
        ("G-piece starts, D", gbrk, Z),
        ("random 1/2, D", rng.random(m) < 0.5, Z),
        ("random 1/4, D", rng.random(m) < 0.25, Z),
        ("random 1/16, D", rng.random(m) < 1 / 16, Z),
        ("non-literal D u literal I", ell1 > 1, ell1 == 1),
        ("non-literal I", Z, ell1 > 1),
    ]
    out = dict(id=i, m=m, n=n, C=C, cells_D=pc["cells_D"], cells_I=pc["cells_I"], fams=[])
    for name, a, bb in fam:
        a = a.copy()
        a[s["R"].searchsorted(b.p)] = a[s["R"].searchsorted(b.p)] or not bb.any()  # keep the mark reachable
        c = census(b, s, rmq, name, a, bb)
        c["bound_ok"] = bool(c["tiles"] + c["size"] >= C + c["P_S"])
        c["slack"] = int(c["tiles"] + c["size"] - C - c["P_S"])
        out["fams"].append(c)
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            o = run(i)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(o["id"], o["secs"], [(c["S"][:14], c["size_m"], c["P_S"], c["tiles"], c["bound_ok"]) for c in o["fams"][:4]], flush=True)
