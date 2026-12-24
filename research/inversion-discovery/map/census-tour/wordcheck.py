"""content check: Open's node word + bucket byte == forward return word W(z) (first/last row of every node)"""
import sys
import numpy as np
ids = [int(x) for x in sys.argv[1].split(",")]
sys.argv = ["x"]
import elim as E  # noqa: E402
B, dsl = E.B, E.dsl
for i in ids:
    b = B.load(i); n = b.n
    st, ln, by = b.runs()
    pieces = dsl.split_pieces(tuple(zip(by.tolist(), ln.tolist())), b.p, 16)
    thin_canon, _t, _r, m = dsl.hist_from_pieces(pieces)
    strips, _ = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    top, bot, width, word, steps = E.eliminate(dsl.build_arena_from_strips_rank(n, m, thin_canon, strips), m)
    ts, bs, acc = {}, {}, 0
    for u in top:
        ts[u] = acc; acc += width[u]
    acc = 0
    for u in bot:
        bs[u] = acc; acc += width[u]
    mask = b.open_retained(); R = np.flatnonzero(mask)
    rank_of = np.full(n, -1, np.int64); rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask); trk = rank_of[tr]
    jof = np.empty(m, np.int64); jof[trk] = np.arange(m)
    order = np.lexsort((R, b.L[R]))
    T2 = np.concatenate([b.T, b.T])
    ok = tot = 0
    for u in top:
        for a in (bs[u], bs[u] + width[u] - 1):
            j = jof[a]
            x = R[order[ts[u] + (a - bs[u])]]
            ok += T2[tt[j]:tt[j] + tl[j]].tolist() == list(word[u]) + [int(b.L[x])]
            tot += 1
    print(i, "rows checked", tot, "W == node word + bucket byte", ok)
