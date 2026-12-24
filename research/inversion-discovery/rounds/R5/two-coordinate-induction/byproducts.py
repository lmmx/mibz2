"""R5 two-coordinate-induction, item 3: what composed maps exist ON TOP of Open's paid elimination.

Open's elimination ends with G^-1 = LF_R: I -> D as live nodes (+ bucket splits = sealed bands) and band words
on the tape; it never reads Q (theorem in two-coordinate-induction.md B4). The only composed strip maps a
tour could jump with are compositions through Q. Here (oracle G, Q; counting only):
  maximal band B = G-piece [a0, a0+w) (constant word, I-image [k, k+w));
  Q-rigid: Q is one translation on [k, k+w)  ->  Q o G is affine on B (link[x] = x + delta_B, no stored link);
  composed: Q-rigid AND Q(G(B)) inside ONE maximal band B'  ->  G o Q o G is one piece on B: a Psi^2 strip map;
  chains: follow composed transitions B -> B' -> B'' (each step a composed map) and report row-weighted lengths.
Also: band successor determinism (all rows of B go to one band B', translation or not).
usage: python3 byproducts.py OUT.jsonl ID [ID ...]
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
B = PC.B


def run(i):
    t0 = time.time()
    b = B.load(i)
    s = PC.setup(b)
    n, m = s["n"], s["m"]
    trk, jof, tt, qrank, order = s["trk"], s["jof"], s["tt"], s["qrank"], s["order"]
    rmq = PC.RMQ(s["lcpR"])
    psi1 = trk[(jof + 1) % m]
    ell = (tt[(jof + 1) % m] - tt[jof]) % n
    G = qrank[psi1]
    lc = rmq.q(np.arange(m - 1), np.arange(m - 1))
    weq = (ell[1:] == ell[:-1]) & (lc >= ell[:-1])
    gun = (G[1:] == G[:-1] + 1) & weq                     # D-adjacent pair inside one maximal band
    bid = np.concatenate(([0], np.cumsum(~gun)))          # maximal band id of each D-rank
    nb = int(bid[-1] + 1)
    st = np.flatnonzero(np.concatenate(([True], ~gun)))
    w = np.diff(np.append(st, m))
    k0 = G[st]
    qun = order[1:] == order[:-1] + 1                     # I-adjacent pair inside one Q-piece
    qbrk_cum = np.concatenate(([0], np.cumsum(~qun)))      # breaks among I-pairs (j, j+1), j < m-1
    # Q-rigid iff no Q-break among pairs k0 .. k0+w-2
    qrig = (qbrk_cum[k0 + w - 1] - qbrk_cum[k0]) == 0
    d0 = order[k0]                                        # D-start of Q(G(B)) when rigid
    gbrk_cum = np.concatenate(([0], np.cumsum(~gun)))
    inone = qrig & ((gbrk_cum[d0 + w - 1] - gbrk_cum[d0]) == 0)
    # successor determinism: all rows of B have Psi into one band (any order)
    succ_band = bid[psi1]
    sb_min = np.minimum.reduceat(succ_band, st)
    sb_max = np.maximum.reduceat(succ_band, st)
    det = sb_min == sb_max
    # chains of composed transitions: next band of a composed band = bid[d0]
    nxt = np.where(inone, bid[d0], -1)
    # chain length (number of consecutive composed steps) starting at each band, capped
    L = np.zeros(nb, np.int64)
    cur = np.arange(nb)
    alive = inone.copy()
    for step in range(1, 33):
        L[alive] = step
        cur = np.where(alive, nxt[cur], cur)
        alive = alive & (cur >= 0)
        alive[alive] = inone[cur[alive]]
    wide = w >= 2
    out = dict(id=i, m=m, n=n, bands=nb, rows_lit=int((ell == 1).sum()),
               bands_w_ge2=int(wide.sum()), rows_in_w_ge2=int(w[wide].sum()),
               qrigid_bands_w_ge2=int((qrig & wide).sum()), qrigid_rows_w_ge2=int(w[qrig & wide].sum()),
               qrigid_rows_all=int(w[qrig].sum()),
               composed_bands_w_ge2=int((inone & wide).sum()), composed_rows_w_ge2=int(w[inone & wide].sum()),
               composed_rows_all=int(w[inone].sum()),
               det_bands=int(det.sum()), det_rows=int(w[det].sum()), det_rows_w_ge2=int(w[det & wide].sum()),
               chain_rows_ge2=int(w[L >= 2].sum()), chain_rows_ge4=int(w[L >= 4].sum()),
               chain_rows_ge8=int(w[L >= 8].sum()),
               width_hist_rows={str(q): int(w[w >= q].sum()) for q in (1, 2, 4, 8, 16, 32, 64, 256)},
               secs=round(time.time() - t0, 1))
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            o = run(i)
            f.write(json.dumps(o) + "\n")
            f.flush()
    rows = [json.loads(l) for l in open(dst)]
    M = sum(r["m"] for r in rows)
    keys = [k for k in rows[0] if k not in ("id", "m", "n", "secs", "width_hist_rows")]
    print(f"blocks {[r['id'] for r in rows]}  m = {M:,}")
    for k in keys:
        v = sum(r[k] for r in rows)
        print(f"  {k:24s} {v:10,d}  {v / M:.4f} m")
    wh = {q: sum(r["width_hist_rows"][q] for r in rows) for q in rows[0]["width_hist_rows"]}
    print("  rows in maximal bands of width >= q:", {q: round(v / M, 4) for q, v in wh.items()})
