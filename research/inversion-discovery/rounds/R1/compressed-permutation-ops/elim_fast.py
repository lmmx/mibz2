"""Exact replay of Open's right-end elimination for ANY kept/eliminated piece split (analysis only).

Mirror of map/census-tour/elim.py `eliminate` (itself a verbatim copy of dsl.elim_from_arena's loop,
research/explorations/bulk-operation-synthesis/dsl.py:310-372, = LeanBwt Elimination.lean:162-189), with the
O(nodes) list operations replaced by doubly linked lists (same step sequence, O(1) per step).
Arena = dsl.build_arena_from_strips_rank (dsl.py:153).  Modes (kept rows):
  open      : dsl.split_pieces(runs, p, 16)                      (Open's R; validated vs block-costs.tsv)
  thinheads : head row of every thin run (<= 16) + p; thin non-head rows and thick runs eliminated
  allheads  : head row of every run + p (thick runs keep their head too)
Every run is checked: eval(top j) = bot a <=> psiR'(z_a) = row of queue rank j on EVERY kept row (map_ok),
and the return-word length l(a) = |word| + 1 (len_ok).
usage: python3 elim_fast.py OUTFILE MODE ID [ID ...]
"""
import csv, json, sys, time
import numpy as np
BOS = "/home/user/mibz2/research/explorations/bulk-operation-synthesis"
sys.path.insert(0, BOS)
import dsl  # noqa: E402
sys.path.pop(0)
del sys.modules["blocks"]
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

COSTS = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        COSTS[int(r["block"])] = r


def pieces_for(mode, runs, p):
    if mode == "open":
        return dsl.split_pieces(runs, p, 16)
    out, pos = [], 0
    for c, w in runs:
        keep_head = (w <= 16) or mode == "allheads"
        if pos <= p < pos + w:            # primary row always kept (Open's mark)
            if keep_head and pos < p:
                out.append((pos, c, 1, True))
                if pos + 1 < p:
                    out.append((pos + 1, c, p - pos - 1, False))
            elif pos < p:
                out.append((pos, c, p - pos, False))
            out.append((p, c, 1, True))
            if p + 1 < pos + w:
                out.append((p + 1, c, pos + w - p - 1, False))
        elif keep_head:
            out.append((pos, c, 1, True))
            if w > 1:
                out.append((pos + 1, c, w - 1, False))
        else:
            out.append((pos, c, w, False))
        pos += w
    return tuple(out)


def eliminate_ll(arena, target_m):
    top_spec, bot_spec, strip_syms = arena
    ids = {}
    for nid, _ in list(top_spec) + list(bot_spec):
        if nid not in ids:
            ids[nid] = len(ids)
    K = len(ids)
    width = [0] * K
    wlen = [0] * K                     # word length only (content not needed for counts)
    for nid, w in top_spec:
        width[ids[nid]] = w
        wlen[ids[nid]] = 1 if nid[0] == "s" else 0
    for nid, w in bot_spec:
        width[ids[nid]] = w
        if nid[0] == "s":
            wlen[ids[nid]] = 1
    NIL = -1
    def mk(spec):
        nx, pv = [NIL] * K, [NIL] * K
        seq = [ids[nid] for nid, _ in spec]
        for a, b_ in zip(seq, seq[1:]):
            nx[a] = b_; pv[b_] = a
        return nx, pv, seq[0], seq[-1]
    tn, tp, th, tt = mk(top_spec)
    bn, bp, bh, bt = mk(bot_spec)
    total = sum(w for _, w in top_spec)
    steps = 0
    while total > target_m and tt != NIL and bt != NIL:
        steps += 1
        x, y = tt, bt
        wx, wy = width[x], width[y]
        wnew = wlen[x] + wlen[y]
        if x == y:
            # pop both
            tt = tp[x]; tn[tt] = NIL if tt != NIL else NIL
            if tt == NIL: th = NIL
            bt = bp[y];
            if bt != NIL: bn[bt] = NIL
            else: bh = NIL
            total -= wx
        elif wx < wy:
            # remove x from top tail, insert after y in top
            tt = tp[x]; tn[tt] = NIL
            nxt = tn[y]
            tn[y] = x; tp[x] = y; tn[x] = nxt
            if nxt != NIL: tp[nxt] = x
            else: tt = x
            width[y] = wy - wx
            wlen[x] = wnew
            total -= wx
        elif wy < wx:
            bt = bp[y]; bn[bt] = NIL
            nxt = bn[x]
            bn[x] = y; bp[y] = x; bn[y] = nxt
            if nxt != NIL: bp[nxt] = y
            else: bt = y
            width[x] = wx - wy
            wlen[y] = wnew
            total -= wy
        else:
            # equal widths, x != y: x leaves top tail and takes y's place in top; y leaves bot tail
            tt = tp[x]; tn[tt] = NIL
            py, ny = tp[y], tn[y]
            tp[x], tn[x] = py, ny
            if py != NIL: tn[py] = x
            else: th = x
            if ny != NIL: tp[ny] = x
            else: tt = x
            bt = bp[y]; bn[bt] = NIL
            wlen[x] = wnew
            total -= wx
    # final top order
    order = []
    u = th
    while u != NIL:
        order.append(u); u = tn[u]
    border = []
    u = bh
    while u != NIL:
        border.append(u); u = bn[u]
    return order, border, width, wlen, steps


def run(i, mode):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    st, ln, by = b.runs()
    runs = tuple(zip(by.tolist(), ln.tolist()))
    pieces = pieces_for(mode, runs, b.p)
    thin_canon, _thick, _trows, m = dsl.hist_from_pieces(pieces)
    strips, _dg = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    arena = dsl.build_arena_from_strips_rank(n, m, thin_canon, strips)
    init_nodes = len(set(nid for nid, _ in arena[0]))
    top, bot, width, wlen, steps = eliminate_ll(arena, m)
    # kept mask
    mask = np.zeros(n, bool)
    for pos, c, w, keep in pieces:
        if keep:
            mask[pos:pos + w] = True
    R = np.flatnonzero(mask); assert len(R) == m
    W = np.array([width[u] for u in top], np.int64)
    TS = np.concatenate(([0], np.cumsum(W)))[:-1]
    bpos = {}
    acc = 0
    for u in bot:
        bpos[u] = acc; acc += width[u]
    assert acc == m and set(top) == set(bot)
    BS = np.array([bpos[u] for u in top], np.int64)
    WL = np.array([wlen[u] for u in top], np.int64)
    # tour on the kept set (oracle sa only for the check)
    sa = b.sa.astype(np.int64)
    tR = sa[R]; o = np.argsort(tR, kind="stable")
    psiR = np.empty(m, np.int64); psiR[o] = np.roll(o, -1)
    ell = (tR[psiR] - tR) % n; ell[ell == 0] = n
    Lr = b.L[R]
    order = np.lexsort((R, Lr)); qrank = np.empty(m, np.int64); qrank[order] = np.arange(m)
    off = np.arange(m) - np.repeat(np.cumsum(W) - W, W)
    j_all = np.repeat(TS, W) + off
    a_all = np.repeat(BS, W) + off
    map_ok = bool((qrank[psiR[a_all]] == j_all).all())
    len_ok = bool((ell[a_all] == np.repeat(WL, W) + 1).all())
    cnt = np.bincount(Lr, minlength=256)
    Q = np.unique(np.concatenate(([0], np.cumsum(cnt))))
    inner = np.searchsorted(Q, TS + W - 1, side="right") - np.searchsorted(Q, TS, side="right")
    bands = int(len(top) + inner.sum())
    out = dict(id=i, mode=mode, n=n, m=m, strips=len(strips), init_nodes=init_nodes, steps=steps,
               final_nodes=len(top), bands=bands, map_ok=map_ok, len_ok=len_ok,
               long_visits=int((ell > 16).sum()), inline_visits=int(((ell >= 2) & (ell <= 16)).sum()),
               literal_visits=int((ell == 1).sum()))
    if mode == "open":
        c = COSTS[i]
        out.update(steps_cm=int(c["steps"]), nodes_cm=int(c["final_nodes"]), bands_cm=int(c["bands"]),
                   strips_cm=int(c["strips"]), m_cm=int(c["m"]), init_nodes_cm=int(c["init_nodes"]))
    out["secs"] = round(time.time() - T0, 2)
    return out


if __name__ == "__main__":
    dst, mode = sys.argv[1], sys.argv[2]
    with open(dst, "a") as f:
        for i in map(int, sys.argv[3:]):
            o = run(i, mode)
            f.write(json.dumps(o) + "\n"); f.flush()
            print(json.dumps(o), flush=True)
