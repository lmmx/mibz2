"""Right-end elimination with stream provenance (analysis; build-free).

Replays Open's right-end elimination exactly (arena = dsl.build_arena_from_strips_rank, loop = the
census-tour elim.py loop = dsl.elim_from_arena's loop) and tracks, for every live node, the span of
stream rows [lo, hi] that its initial constituents depend on:
  strip    : its own rows, plus the row before/after (to know it is maximal)       -> [pos-1, pos+w]
  D-gap    : its rows, plus the bounding strip rows                                 -> [start-1, end]
  I-gap    : every thin row whose LF image lies in it, plus the bounding same-byte strips
             (for a gap that crosses a byte boundary this is ~the whole stream).
A step combining x and y needs both provenances.  need_rev[s] = min lo over all nodes touched by steps
1..s (the reverse stream must have read rows [need_rev, n)); need_fwd[s] = max hi (the forward stream must
have read rows [0, need_fwd]).
Output (json per block): steps (must equal block-costs.tsv), the fraction of steps executable when the
last / first f of the stream has been read, for f in FR, and the first-step provenances.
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
import blocks as B  # noqa: E402

COSTS = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        COSTS[int(r["block"])] = r

FR = [0.01, 0.05, 0.10, 0.25, 0.50, 0.75, 0.90, 0.95, 0.99, 0.999, 1.0]


def provenance(b, pieces, strips, arena, m):
    """(lo, hi) stream-row span per initial arena node id."""
    n = b.n
    top_spec, bot_spec, _syms = arena
    prov = {}
    # strips
    for i, (pos, _tb, c, w) in enumerate(strips):
        prov[("s", i)] = (max(pos - 1, 0), min(pos + w, n - 1))
    # D-gaps: in domain order between strips (dsl numbering: k-th nonempty domain gap)
    dg = 0
    x = 0
    for (pos, _tb, _c, w) in strips:
        if x < pos:
            prov[("d", dg)] = (max(x - 1, 0), pos)
            dg += 1
        x = pos + w
    if x < n:
        prov[("d", dg)] = (max(x - 1, 0), n - 1)
    # I-gaps: walk img items in F order exactly as dsl does, collecting the thin rows per gap.
    # thin rows of byte c in row order -> their I-rank = base_c + (rank among thin c rows)
    keep = np.zeros(n, bool)
    for pos, c, w, k in pieces:
        if k:
            keep[pos:pos + w] = True
    R = np.flatnonzero(keep)
    Lr = b.L[R]
    order = np.lexsort((R, Lr))          # I order
    rows_in_I = R[order]                 # row of I-rank k
    # strip image ranks (dsl): rank = base_c + tb; image gaps = maximal I-intervals between them
    thin_dict = {}
    for _pos, c, w, k in pieces:
        if k:
            thin_dict[c] = thin_dict.get(c, 0) + w
    base = {}
    acc = 0
    for c in sorted(thin_dict):
        base[c] = acc
        acc += thin_dict[c]
    img_pairs = sorted([(c, i, base.get(c, sum(v for kk, v in thin_dict.items() if kk < c)) + tb, w)
                        for i, (_pos, tb, c, w) in enumerate(strips)], key=lambda t: (t[0], t[1]))
    ig = 0
    x = 0
    prev_strip = None
    gaps = []
    for c, i, rank, w in img_pairs:
        if x < rank:
            gaps.append((x, rank, prev_strip, i))
        x = rank
        prev_strip = i
    if x < m:
        gaps.append((x, m, prev_strip, None))
    for (a, e, s_before, s_after) in gaps:
        rows = rows_in_I[a:e]
        bytes_ = sorted(set(b.L[rows].tolist()))
        if len(bytes_) > 1:
            # crosses a byte boundary: needs the end of byte c1 (no later c1 strip) and the start of
            # the next byte (its first thin rows): the whole stream
            lo, hi = 0, n - 1
        else:
            c = bytes_[0]
            lo = strips[s_before][0] + strips[s_before][3] - 1 if (s_before is not None and strips[s_before][2] == c) else 0
            hi = strips[s_after][0] if (s_after is not None and strips[s_after][2] == c) else n - 1
            lo = min(lo, int(rows.min()))
            hi = max(hi, int(rows.max()))
        prov[("i", ig)] = (int(lo), int(hi))
        ig += 1
    return prov


def eliminate_prov(arena, target_m, prov):
    top_spec, bot_spec, strip_syms = arena
    width, top, bot = {}, [], []
    P = dict(prov)
    for nid, w in top_spec:
        top.append(nid)
        width[nid] = w
    for nid, w in bot_spec:
        bot.append(nid)
        width[nid] = w

    def insert_after(xs, target, elem):
        pos = xs.index(target)
        return xs[: pos + 1] + [elem] + xs[pos + 1:]

    total = sum(width[u] for u in top)
    lo_cum, hi_cum = 10 ** 18, -1
    need_rev, need_fwd = [], []
    first = None
    steps = 0
    while total > target_m and top and bot:
        steps += 1
        x = top[-1]
        y = bot[-1]
        wx, wy = width[x], width[y]
        px, py = P[x], P[y]
        if first is None:
            first = dict(x=list(x), y=list(y), prov_x=px, prov_y=py, wx=wx, wy=wy)
        lo_cum = min(lo_cum, px[0], py[0])
        hi_cum = max(hi_cum, px[1], py[1])
        need_rev.append(lo_cum)
        need_fwd.append(hi_cum)
        u = (min(px[0], py[0]), max(px[1], py[1]))
        if x == y:
            top.pop()
            bot.pop()
            total -= wx
        elif wx < wy:
            top = insert_after(top[:-1], y, x)
            width[y] = wy - wx
            P[x] = u
            total -= wx
        elif wy < wx:
            bot = insert_after(bot[:-1], x, y)
            width[x] = wx - wy
            P[y] = u
            total -= wy
        else:
            top_dl = top[:-1]
            top_dl[top_dl.index(y)] = x
            top = top_dl
            bot.pop()
            P[x] = u
            total -= wx
    return steps, np.array(need_rev), np.array(need_fwd), first


def run(i):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    st, ln, by = b.runs()
    runs = tuple(zip(by.tolist(), ln.tolist()))
    pieces = dsl.split_pieces(runs, b.p, 16)
    thin_canon, _thick, _trows, m = dsl.hist_from_pieces(pieces)
    strips, _dg = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    arena = dsl.build_arena_from_strips_rank(n, m, thin_canon, strips)
    prov = provenance(b, pieces, strips, arena, m)
    steps, nrev, nfwd, first = eliminate_prov(arena, m, prov)
    out = dict(id=i, n=n, m=m, steps=steps, steps_costmap=int(COSTS[i]["steps"]),
               init_nodes=len(arena[0]), first=first)
    # reverse stream: rows [n - f n, n) read -> step executable iff need_rev >= n - f n
    out["rev_exec_frac"] = {str(f): float((nrev >= n - f * n).mean()) for f in FR}
    out["fwd_exec_frac"] = {str(f): float((nfwd <= f * n - 1).mean()) for f in FR}
    # how far into the elimination before the reverse stream must be (nearly) complete
    for q in (0.5, 0.9, 0.99):
        k = int(np.argmax(nrev < (1 - q) * n)) if (nrev < (1 - q) * n).any() else steps
        out[f"rev_steps_before_needing_{q}"] = k
    out["secs"] = round(time.time() - t0, 2)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    for i in ids:
        print(json.dumps(run(i)), flush=True)
