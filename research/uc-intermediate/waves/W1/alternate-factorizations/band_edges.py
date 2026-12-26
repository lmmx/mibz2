"""B2 census (E0, exact on captures; T/sa used only as the analysis oracle for the tour order and words).

Band-level exact edges ("band-to-band factorization" of psi_R). Open's maximal band B = consecutive
retained ranks [d, d+s) with one return word whose targets are s consecutive entries of one byte's
queue. B is *contractible* when its targets are also s consecutive retained ranks [y, y+s) lying
inside ONE maximal band B' and not containing the primary row's rank: then x in B can jump straight
to psi_R(y) with word w(B) ++ w(B'), and rows [y, y+s) are never visited (one composite band, one
new code, no new interval-exchange piece).

Per block it reports: m, bands, contractible bands (single level), rows removed (single level),
rows removed per contraction event, removable rows by span class, contracted word length classes
(<=16 B inline / >16 B LONG), and the share of contractible targets that are whole thin runs
(the run-level exact towers of the prior census, for comparison). A greedy fixpoint over chains
(contract repeatedly, word cap 16 B and uncapped) gives the multi-level removal and its events.

Usage: python3 band_edges.py ID [ID ...]   (x1 TRAIN ids only)
"""
import sys
import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402
import os
SSET = os.environ.get("SSET", "x1")


def setup(b):
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)                  # tour (text) order
    m = len(rows)
    srt = np.flatnonzero(mask)                    # R in row order
    rank = np.full(b.n, -1, np.int64)
    rank[srt] = np.arange(m)
    r_of = rank[rows]
    nxt = np.empty(m, np.int64)
    nxt[r_of] = np.roll(r_of, -1)                 # target retained rank of each source rank
    wst = np.empty(m, np.int64); wst[r_of] = t
    wl = np.empty(m, np.int64); wl[r_of] = lens
    Lr = b.L[srt].astype(np.int64)                # L byte of each retained rank
    # queue rank of each retained rank within its L byte (row order)
    o = np.argsort(Lr, kind="stable")
    st = np.searchsorted(Lr[o], np.arange(256))
    qr = np.empty(m, np.int64); qr[o] = np.arange(m) - st[Lr[o]]
    return m, srt, rank, nxt, wst, wl, Lr, qr


def same_word(T, n, wst, wl, a_idx, b_idx):
    """vectorised: word(a) == word(b) for index arrays (lengths assumed equal)"""
    ok = np.ones(len(a_idx), bool)
    L = wl[a_idx]
    maxl = int(L.max()) if len(L) else 0
    for k in range(maxl):
        live = ok & (L > k)
        if not live.any():
            break
        idx = np.flatnonzero(live)
        x = T[(wst[a_idx[idx]] + k) % n]
        y = T[(wst[b_idx[idx]] + k) % n]
        ok[idx[x != y]] = False
    return ok


def maximal_bands(T, n, nxt, wst, wl, Lr, qr):
    m = len(nxt)
    tb = Lr[nxt]                                   # target byte
    tq = qr[nxt]                                   # target queue rank
    cand = np.flatnonzero((wl[1:] == wl[:-1]) & (tb[1:] == tb[:-1]) & (tq[1:] == tq[:-1] + 1))
    ok = same_word(T, n, wst, wl, cand, cand + 1)
    cont = np.zeros(m, bool)
    cont[cand[ok] + 1] = True                      # rank i+1 continues the band of i
    start = ~cont
    bid = np.cumsum(start) - 1
    bstart = np.flatnonzero(start)
    bspan = np.diff(np.append(bstart, m))
    return bid, bstart, bspan


def census(i):
    b = B.load(i, SSET)
    T, n, p = b.T, b.n, b.p
    m, srt, rank, nxt, wst, wl, Lr, qr = setup(b)
    mark = rank[p]
    bid, bstart, bspan = maximal_bands(T, n, nxt, wst, wl, Lr, qr)
    nb = len(bstart)
    y0 = nxt[bstart]
    y1 = nxt[bstart + bspan - 1]
    consec = (y1 - y0) == (bspan - 1)
    inone = consec & (bid[y0] == bid[np.minimum(y1, m - 1)])
    nomark = ~((y0 <= mark) & (mark <= y1))
    ctr = inone & nomark
    s = bspan[ctr]
    newlen = wl[bstart[ctr]] + wl[y0[ctr]]
    # thin-run structure of retained ranks: run id per retained rank (maximal L runs)
    st, ln, _ = b.runs()
    runid_row = np.repeat(np.arange(len(st)), ln)
    rid = runid_row[srt]
    whole_run = np.zeros(nb, bool)
    yy0, yy1 = y0[ctr], y1[ctr]
    whole_run[ctr] = (rid[yy0] == rid[yy1]) & (ln[rid[yy0]] == (yy1 - yy0 + 1))
    out = dict(id=i, m=m, bands=nb, consec=int(consec.sum()), ctr=int(ctr.sum()), removed=int(s.sum()),
               rows_per_event=round(float(s.mean()), 3) if len(s) else 0,
               removed_s1=int(s[s == 1].sum()), removed_s2_7=int(s[(s >= 2) & (s <= 7)].sum()),
               removed_s8_15=int(s[(s >= 8) & (s <= 15)].sum()), removed_s16p=int(s[s >= 16].sum()),
               events_s16p=int((s >= 16).sum()),
               newlong=int(s[newlen > 16].sum()), wholerun_rows=int(bspan[whole_run].sum()))
    # greedy multi-level fixpoint at row level, band-uniform: a band absorbs its target band slice
    for cap, tag in ((16, "c16"), (64, "c64"), (256, "c256")):
        alive = np.ones(m, bool)
        nx = nxt.copy(); w = wl.copy()
        events = 0; removed = 0; splits = 0
        did = np.zeros(len(bstart), bool)
        # code of each rank: identity for the band; contraction keeps sources' band membership
        changed = True
        rounds = 0
        bsz = bspan.copy(); bst = bstart.copy()
        while changed and rounds < 100000:
            changed = False; rounds += 1
            yA = nx[bst]; yB = nx[bst + bsz - 1]
            dead_c = np.concatenate(([0], np.cumsum(~alive)))
            whole_alive = (dead_c[bst + bsz] - dead_c[bst]) == 0
            okc = whole_alive & ((yB - yA) == (bsz - 1)) & (bid[yA] == bid[np.minimum(yB, m - 1)])
            okc &= (dead_c[np.minimum(yB, m - 1) + 1] - dead_c[yA]) == 0
            okc &= ~((yA <= mark) & (mark <= yB))
            okc &= (w[bst] + w[yA]) <= cap
            # never contract a band into itself or into a band that contracts this round (avoid races)
            tgt_band = bid[yA]
            src_set = np.zeros(len(bst), bool)
            idx = np.flatnonzero(okc)
            src_set[idx] = True
            okc &= ~src_set[tgt_band] | (tgt_band == np.arange(len(bst)))
            okc &= tgt_band != np.arange(len(bst))
            idx = np.flatnonzero(okc)
            if len(idx) == 0:
                break
            changed = True
            for j in idx:                     # small per-round loop over bands only
                d0, sp = bst[j], bsz[j]
                ya = nx[d0]
                alive[ya:ya + sp] = False
                nx[d0:d0 + sp] = nx[ya:ya + sp]
                w[d0:d0 + sp] = w[d0:d0 + sp] + w[ya:ya + sp]
                events += 1; removed += sp
                did[j] = True
                tb_ = bid[ya]
                if not (ya == bstart[tb_] and sp == bspan[tb_]):
                    splits += 1
        # exactness of the contracted first-return map: every live source's composite word ends where
        # its new target's word starts (times from the oracle), the live set is one cycle through p,
        # and the composite words still sum to n
        al = np.flatnonzero(alive)
        assert ((wst[al] + w[al]) % n == wst[nx[al]]).all(), "contracted word/target mismatch"
        assert int(w[al].sum()) == n and alive[mark]
        assert alive[nx[al]].all()
        out[f"fix_{tag}_removed"] = removed
        out[f"fix_{tag}_events"] = events
        out[f"fix_{tag}_rounds"] = rounds
        out[f"fix_{tag}_long_visits"] = int((alive & (w > 16)).sum())
        out[f"fix_{tag}_splits"] = splits
        out[f"fix_{tag}_cbands"] = int(did.sum())
        out[f"fix_{tag}_cbytes"] = int(w[bstart[did]].sum())
        out[f"fix_{tag}_clong"] = int((w[bstart[did]] > 16).sum())
    out["long_visits_open"] = int((wl > 16).sum())
    return out


if __name__ == "__main__":
    first = True
    for x in sys.argv[1:]:
        r = census(int(x))
        if first:
            print("\t".join(r.keys())); first = False
        print("\t".join(map(str, r.values())), flush=True)
