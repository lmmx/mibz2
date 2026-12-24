"""Exact Open bands by replaying Open's right-end elimination (analysis only).

Arena = dsl.build_arena_from_strips_rank (research/explorations/bulk-operation-synthesis/dsl.py:153,
"Canonical arena representation matching LeanBwt.RankGaps.arena & Pass1Induction.buildAuxLists");
the elimination loop is dsl.elim_from_arena's loop (dsl.py:310-372, "Exact WordIET right-end elimination
matching LeanBwt/Elimination.lean:162-189"), copied verbatim; only the final projection is replaced by
interval arithmetic (the dsl projection is O(m * nodes)).

Final IET on [0, m): top coordinate = queue rank (order of R by (L byte, row) = LF(R) in F order),
bot coordinate = R-rank.  eval(top j) = bot a  <=>  LF_R(x_j) = z_a  <=>  psiR(z_a) = x_j.
Sealed band = node (top interval) cut at byte-bucket boundaries of the queue (docs/site/stages/wiring.md
"What a band is, exactly").  Checks: every row of every node satisfies qrank[psiR[a]] == j and
l(a) == len(node word) + 1; node and band counts are compared with research/cost-map block-costs.tsv.
"""
import csv
import json
import sys
import time

import numpy as np

BOS = "/home/user/mibz2/research/explorations/bulk-operation-synthesis"
sys.path.insert(0, BOS)
import dsl  # noqa: E402

sys.path.pop(0)
del sys.modules["blocks"]
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-tour")
import blocks as B  # noqa: E402
import census as C  # noqa: E402

COSTS = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        COSTS[int(r["block"])] = r


def eliminate(arena, target_m):
    top_spec, bot_spec, strip_syms = arena
    width, word, top, bot = {}, {}, [], []
    for nid, w in top_spec:
        top.append(nid)
        width[nid] = w
        word[nid] = (strip_syms[nid[1]],) if nid[0] == "s" else ()
    for nid, w in bot_spec:
        bot.append(nid)
        width[nid] = w
        if nid not in word:
            word[nid] = (strip_syms[nid[1]],) if nid[0] == "s" else ()

    def insert_after(xs, target, elem):
        pos = xs.index(target)
        return xs[: pos + 1] + [elem] + xs[pos + 1:]

    total = sum(width[u] for u in top)
    steps = 0
    while total > target_m and top and bot:
        steps += 1
        x = top[-1]
        y = bot[-1]
        wx = width[x]
        wy = width[y]
        w_new = word[x] + word[y]
        if x == y:
            top.pop()
            bot.pop()
            total -= wx
        elif wx < wy:
            top = insert_after(top[:-1], y, x)
            width[y] = wy - wx
            word[x] = w_new
            total -= wx
        elif wy < wx:
            bot = insert_after(bot[:-1], x, y)
            width[x] = wx - wy
            word[y] = w_new
            total -= wy
        else:
            top_dl = top[:-1]
            pos = top_dl.index(y)
            top_dl[pos] = x
            top = top_dl
            bot.pop()
            word[x] = w_new
            total -= wx
    return top, bot, width, word, steps


def open_bands(i):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    st, ln, by = b.runs()
    runs = tuple(zip(by.tolist(), ln.tolist()))
    pieces = dsl.split_pieces(runs, b.p, 16)
    thin_canon, _thick, _trows, m = dsl.hist_from_pieces(pieces)
    strips, _dg = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    arena = dsl.build_arena_from_strips_rank(n, m, thin_canon, strips)
    top, bot, width, word, steps = eliminate(arena, m)
    # interval projection
    ts, bs = {}, {}
    acc = 0
    for u in top:
        ts[u] = acc
        acc += width[u]
    assert acc == m
    acc = 0
    for u in bot:
        bs[u] = acc
        acc += width[u]
    assert acc == m and set(top) == set(bot)
    # retained structure from the captures
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    assert len(R) == m
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    Lr = b.L[R]
    order = np.lexsort((R, Lr))
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    # bucket boundaries in queue-rank coordinates
    cnt = np.bincount(Lr, minlength=256)
    Q = np.concatenate(([0], np.cumsum(cnt)))
    # check every node and cut into bands
    nodes = list(top)
    W = np.array([width[u] for u in nodes], np.int64)
    TS = np.array([ts[u] for u in nodes], np.int64)
    BS = np.array([bs[u] for u in nodes], np.int64)
    WL = np.array([len(word[u]) for u in nodes], np.int64)
    off = np.arange(m) - np.repeat(np.cumsum(W) - W, W)
    j_all = np.repeat(TS, W) + off
    a_all = np.repeat(BS, W) + off
    ok_map = bool((qrank[psiR[a_all]] == j_all).all())
    ok_len = bool((ell[a_all] == np.repeat(WL, W) + 1).all())
    # bands: cut each node's top interval at bucket starts Q[c]
    Qu = np.unique(Q)
    inner = np.searchsorted(Qu, TS + W - 1, side="right") - np.searchsorted(Qu, TS, side="right")
    nbands = int(len(nodes) + inner.sum())
    # band id per R-rank: (node, bucket of the queue rank)
    node_of_a = np.empty(m, np.int64)
    node_of_a[a_all] = np.repeat(np.arange(len(nodes)), W)
    bucket_of_a = np.empty(m, np.int64)
    bucket_of_a[a_all] = np.searchsorted(Q, j_all, side="right") - 1
    key = node_of_a * 256 + bucket_of_a
    bid = np.unique(key, return_inverse=True)[1].astype(np.int64)
    assert bid.max() + 1 == nbands
    # literal / inline / long bands by full word length
    blen = np.zeros(nbands, np.int64)
    blen[bid] = ell
    c = COSTS[i]
    out = dict(
        id=i, n=n, m=m, steps=steps, steps_costmap=int(c["steps"]), nodes=len(nodes),
        nodes_costmap=int(c["final_nodes"]), bands=nbands, bands_costmap=int(c["bands"]),
        bands_short=int(((blen >= 2) & (blen <= 16)).sum()), bands_short_costmap=int(c["bands_short"]),
        bands_long=int((blen > 16).sum()), bands_long_costmap=int(c["bands_long"]),
        bands_literal=int((blen == 1).sum()), map_ok=ok_map, len_ok=ok_len,
    )
    # relation to maximal bands: each Open band inside one maximal band?
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    qn = qrank[psiR]
    band_un = eqw & (qn[1:] == qn[:-1] + 1)
    mid = np.concatenate(([0], np.cumsum(~band_un)))
    inside = bool((np.diff(bid) == 0)[np.diff(mid) != 0].sum() == 0)  # no Open band spans a maximal break
    out["maximal_bands"] = int(mid[-1] + 1)
    out["open_bands_inside_maximal"] = inside
    # open band boundaries that are not maximal boundaries (coalescable), split by literal
    obreak = np.diff(bid) != 0
    coal = obreak & band_un
    out["coalescable_boundaries"] = int(coal.sum())
    out["coalescable_literal"] = int((coal & (ell[1:] == 1)).sum())
    # itinerary over Open's sealed bands
    seq = bid[trk]
    z, starts = C.lz_of_seq(seq)
    out["lz77_open_band_phrases"] = z
    out["open_band_kgrams"] = {}
    for k in (2, 4, 8):
        acc_ = np.unique(seq, return_inverse=True)[1].astype(np.int64)
        span = 1
        while span < k:
            acc_ = np.unique(acc_ * (acc_.max() + 1) + np.roll(acc_, -span), return_inverse=True)[1].astype(np.int64)
            span *= 2
        out["open_band_kgrams"][k] = int(acc_.max() + 1)
    # tour band changes: how often the next visit stays in the same band
    out["tour_same_open_band_consecutive"] = int((seq[1:] == seq[:-1]).sum())
    # band entries: visits per band (= band width), and per visit the band's width
    bw = np.bincount(bid)
    out["open_band_width"] = C.qstats(bw)
    out["visit_weighted_band_width_mean"] = float((bw[bid] ).mean())
    out["secs"] = round(time.time() - T0, 2)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    res = []
    for i in ids:
        r = open_bands(i)
        res.append(r)
        print(json.dumps(r), flush=True)
    if len(sys.argv) > 2:
        json.dump(res, open(sys.argv[2], "w"))
