"""Band seeds: which band boundaries could the front know in k-space?

A band is a maximal run of consecutive queue ranks k of one byte a whose sources are consecutive
retained ranks with one word (census/bands.py, maximal form). A boundary at (a, k), k > 0, is
FRONT-SEEDED when an a-strip lies between the k-1-th and k-th retained a-rows (its thin_before
equals k): the front writes exactly that number in the strip record. Every other boundary depends
on F-side facts (retained status of F-rows, first-return words) that need C (I1).
Usage: python3 seeds.py [N|all]
"""
import sys
from multiprocessing import Pool

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/census")
import blocks as B  # noqa: E402
import bands as BD  # noqa: E402


def one(i):
    b = B.load(i, "x1")
    mask = b.open_retained()
    srt, nxt, wst, wl = BD.first_return(b, mask)
    m = len(srt)
    # maximal band starts in source (R-rank) order, as census/bands.py
    T = b.T
    n = b.n
    same = np.zeros(m, bool)
    cand = np.flatnonzero((wl[1:] == wl[:-1]) & (nxt[1:] == nxt[:-1] + 1))
    TT = np.concatenate([T, T[:8192]])
    ok = np.ones(len(cand), bool)
    Lc = wl[cand]
    a0, b0 = wst[cand], wst[cand + 1]
    for k in range(int(Lc.max()) if len(Lc) else 0):
        live = ok & (Lc > k)
        if not live.any():
            break
        idx = np.flatnonzero(live)
        ok[idx[TT[(a0[idx] + k) % n] != TT[(b0[idx] + k) % n]]] = False
    same[cand[ok] + 1] = True
    starts = ~same
    byte = nxt >> 32
    k = nxt & 0xffffffff
    # k-space boundaries: every (a, k) that starts a band, k > 0
    sb, sk = byte[starts], k[starts]
    keep = sk > 0
    sb, sk = sb[keep], sk[keep]
    # front-known strip positions in k-space: (byte, thin_before) of every strip fragment
    st, ln, by = b.runs()
    thick = ln > 16
    # thin_before = retained rows of that byte before the strip start
    yb = b.L[srt].astype(np.int64)
    tb_keys = set()
    for s0, w, c in zip(st[thick], ln[thick], by[thick]):
        # primary split: fragments [s0, p) and (p, s0+w) have thin_before differing by one
        rows_c = srt[yb == c]
        tb = int(np.searchsorted(rows_c, s0))
        tb_keys.add((int(c), tb))
        if s0 <= b.p < s0 + w:
            tb_keys.add((int(c), tb + 1))
    seeded = np.array([(int(x), int(y)) in tb_keys for x, y in zip(sb, sk)], bool)
    return dict(id=i, bands=int(starts.sum()), kbounds=int(len(sk)), seeded=int(seeded.sum()),
                strips=int(thick.sum()))


if __name__ == "__main__":
    tr, _ = B.split("x1")
    arg = sys.argv[1] if len(sys.argv) > 1 else "24"
    ids = tr if arg == "all" else [tr[k] for k in np.linspace(0, len(tr) - 1, int(arg)).astype(int)]
    with Pool(4) as p:
        rows = p.map(one, ids)
    import json
    for r in rows:
        print(json.dumps(r))
    S = {k: sum(r[k] for r in rows) for k in rows[0] if k != "id"}
    print(f"# {len(rows)} train blocks: maximal bands {S['bands']} ({S['bands'] / len(rows):.0f}/blk), k-boundaries {S['kbounds']},"
          f" front-seeded {S['seeded']} = {S['seeded'] / S['kbounds']:.4f}; strips {S['strips']}")
