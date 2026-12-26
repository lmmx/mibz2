"""First-return structure of Open's retained set on captures (E0, exact counts; oracle-derived).

For retained set R (maximal L runs of width <= 16, plus the primary), compute in tour order the
first-return map nxt: R -> R and the return words. Open's band (docs/site/stages/wiring.md, "What a
band is, exactly") is a run of consecutive retained rows (R-rank order) that map to consecutive
*queue ranks* of one terminating byte c and share one return word; the queue of c is the retained
rows y with L[y] = c in row order (psi is monotone on F-bucket c). Open's seal never joins
neighbours, so its count = live nodes + bucket splits; this census computes the MAXIMAL version
(adjacent literal pieces from different nodes merged), which should equal Open's count minus the
918/block coalescible literal bands reported there.
"""
import sys
import numpy as np
sys.path.insert(0, __file__.rsplit("/census/", 1)[0] + "/tools")
import blocks as B


def first_return(b, mask):
    rows, t, lens = b.tour(mask)                 # tour order
    m = len(rows)
    nxt_row = np.roll(rows, -1)                  # next retained row in tour order
    rank = np.full(b.n, -1, np.int64)
    srt = np.flatnonzero(mask)                   # R in row order
    rank[srt] = np.arange(m)
    # per R-rank: next rank, word start time, word length
    r_of = rank[rows]
    # queue rank of each retained row within its L byte
    Ls = b.L[srt].astype(np.int64)
    o = np.argsort(Ls, kind="stable")
    qr = np.empty(m, np.int64)
    starts = np.searchsorted(Ls[o], np.arange(256))
    qr[o] = np.arange(m) - starts[Ls[o]]
    qrank = np.full(b.n, -1, np.int64); qrank[srt] = qr
    nxt = np.empty(m, np.int64); nxt[r_of] = qrank[nxt_row] + (b.L[nxt_row].astype(np.int64) << 32)
    wst = np.empty(m, np.int64); wst[r_of] = t
    wl = np.empty(m, np.int64); wl[r_of] = lens
    return srt, nxt, wst, wl


def bands(b, mask):
    srt, nxt, wst, wl = first_return(b, mask)
    m = len(srt)
    T = b.T
    # same word for consecutive R-ranks i, i+1: equal length and equal bytes
    same = np.zeros(m, bool)
    eq_len = wl[1:] == wl[:-1]
    trans = nxt[1:] == nxt[:-1] + 1
    cand = np.flatnonzero(eq_len & trans)
    n = b.n
    TT = np.concatenate([T, T[:4096]])
    ok = np.ones(len(cand), bool)
    # compare words byte by byte (vectorised by chunks)
    L = wl[cand]
    a0, b0 = wst[cand], wst[cand + 1]
    maxl = int(L.max()) if len(L) else 0
    for k in range(maxl):
        live = ok & (L > k)
        if not live.any():
            break
        idx = np.flatnonzero(live)
        x = TT[(a0[idx] + k) % n] if True else None
        y = TT[(b0[idx] + k) % n]
        ok[idx[x != y]] = False
    same[cand[ok] + 1] = True                     # i+1 continues the band of i
    start = ~same
    nb = int(start.sum())
    return dict(m=m, bands=nb, words=len(set(map(bytes, []))) if False else None,
                literal_bands=int(((wl == 1) & start).sum()))


if __name__ == "__main__":
    sset = sys.argv[1] if len(sys.argv) > 1 else "x1"
    ids = [int(x) for x in sys.argv[2:]] or B.ids(sset)[:3]
    for i in ids:
        b = B.load(i, sset)
        mask = b.open_retained()
        st, ln, _ = b.runs()
        d = bands(b, mask)
        print(sset, i, "n", b.n, "r", len(st), "strips", int((ln > 16).sum()), "m", d["m"], "bands", d["bands"], "lit_bands", d["literal_bands"])
