"""Bucket-front induction: Open's first-return map onto R computed ONLINE over the run stream.

Exact mirror of Open's induction in a different ORDER (analysis; build-free).

Arena (per-byte variant of dsl.build_arena_from_strips_rank / LeanBwt.RankGaps.arena): coordinates [0, m+n).
Kept region [0, m): top = I-gaps (thin images between consecutive SAME-BYTE strips) in I order; bot = D-gaps
(maximal blocks of retained rows between strips) in D order.  Removed region [m, m+n): coordinate m+rho is row
rho (top: D-items = strips and D-gaps in row order) and F-position rho (bot: image items = I-gaps and strip
images in F order).  Differences from Open's arena (both proved harmless and checked below): I-gaps are cut at
byte boundaries, and D-items are cut at the F-bucket boundaries C[b] (C = the MTF front's byte counts,
src/runs.rs:152-162).  Segment b = coordinates [C[b], C[b+1]): its top items are the D-items at rows in that
range, its bot items are the images of byte-b runs.

Order: one LEFT front per segment.  At front F of segment b, x = first live top node of segment b (top interval
starts at F), y = first live bot node of segment b (bot interval starts at F); remove [F, F+min(aw,bw)):
  aw < bw : x moves BEFORE y in top (takes the first aw of y's top), width(y) -= aw, word(x) = word(x)+word(y)
  bw < aw : y moves BEFORE x in bot (takes the first bw of x's bot), width(x) -= bw, word(y) = word(x)+word(y)
  aw = bw : x takes y's top slot, y leaves both lists, word(x) = word(x)+word(y)
  x == y  : selfClose (a closed cycle of removed rows; periodic blocks only)
(the left-end mirror of WordIET.step, Elimination.lean:162, with Open's word convention word[x]+word[y]).

Schedule (`online`): the run stream is read in row order (pieces = dsl.split_pieces, i.e. maximal runs with the
primary split out).  A thin piece grows the current D-gap of its segment and the current I-gap of its byte; a
thick piece closes both and appends a strip node.  After every piece, fronts whose nodes are present run until
blocked; a comparison involving a still-growing gap is executed only when it is already decided (a growing D-gap
of known width > bw, a growing I-gap of known width > aw).  At the end of the stream all gaps close and the
remaining front work runs (the "tail").  Schedule `offline`: everything arrives first.
`single`: one front over the whole removed region (no C cut) = left-end order on the per-byte arena.

Checks: final nodes == Open's sealed bands (node of Open's right-end elimination cut at I-bucket boundaries) as
sets of (I-start, D-start, width, node word), on every block; Open's steps/bands from block-costs.tsv.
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


# ---------------------------------------------------------------- Open's bands (reference)
def open_eliminate(arena, target_m):
    """census-tour/elim.py `eliminate` (= dsl.elim_from_arena's loop), verbatim, plus puts."""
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
    steps = puts = put_bytes = 0
    kinds = dict(self=0, bw=0, tw=0, eq=0)
    while total > target_m and top and bot:
        steps += 1
        x = top[-1]
        y = bot[-1]
        wx = width[x]
        wy = width[y]
        if word[x] and word[y]:
            puts += 1
            put_bytes += len(word[x]) + len(word[y])
        w_new = word[x] + word[y]
        if x == y:
            kinds["self"] += 1
            top.pop()
            bot.pop()
            total -= wx
        elif wx < wy:
            kinds["bw"] += 1
            top = insert_after(top[:-1], y, x)
            width[y] = wy - wx
            word[x] = w_new
            total -= wx
        elif wy < wx:
            kinds["tw"] += 1
            bot = insert_after(bot[:-1], x, y)
            width[x] = wx - wy
            word[y] = w_new
            total -= wy
        else:
            kinds["eq"] += 1
            top_dl = top[:-1]
            pos = top_dl.index(y)
            top_dl[pos] = x
            top = top_dl
            bot.pop()
            word[x] = w_new
            total -= wx
    return top, bot, width, word, dict(steps=steps, puts=puts, put_bytes=put_bytes, **kinds)


def open_bands(b, pieces, m):
    n = b.n
    thin_canon, _thick, _trows, m2 = dsl.hist_from_pieces(pieces)
    assert m2 == m
    strips, _dg = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    arena = dsl.build_arena_from_strips_rank(n, m, thin_canon, strips)
    top, bot, width, word, st = open_eliminate(arena, m)
    ts, bs = {}, {}
    acc = 0
    for u in top:
        ts[u] = acc
        acc += width[u]
    acc = 0
    for u in bot:
        bs[u] = acc
        acc += width[u]
    thin = dict(thin_canon)
    cuts = []
    acc = 0
    for c in sorted(thin):
        cuts.append(acc)
        acc += thin[c]
    cuts = np.array(cuts[1:], np.int64)
    bands = []
    for u in top:
        a, w, d = ts[u], width[u], bs[u]
        inner = cuts[(cuts > a) & (cuts < a + w)]
        pts = [a] + inner.tolist() + [a + w]
        for s, e in zip(pts[:-1], pts[1:]):
            bands.append((s, d + (s - a), e - s, word[u]))
    st["init_nodes"] = len(arena[0])
    st["final_nodes"] = len(top)
    return sorted(bands), st


# ---------------------------------------------------------------- bucket-front induction
class FrontIET:
    def __init__(self, nseg):
        self.width, self.word, self.grow = [], [], []
        self.tp, self.tn, self.bp, self.bn = [], [], [], []
        self.treg, self.breg, self.sent = [], [], []
        self.nseg = nseg
        # top list: KT[0..256] kept I-region per byte, then ST[0..nseg] segment regions
        # bot list: KB0, KB1 kept D-region, then IS[0..256] image regions per byte
        self.KT = [self._new(0, (), sentinel=True) for _ in range(257)]
        self.ST = [self._new(0, (), sentinel=True) for _ in range(nseg + 1)]
        self.KB0 = self._new(0, (), sentinel=True)
        self.KB1 = self._new(0, (), sentinel=True)
        self.IS = [self._new(0, (), sentinel=True) for _ in range(257)]
        tl = self.KT + self.ST
        for a, c in zip(tl[:-1], tl[1:]):
            self.tn[a] = c
            self.tp[c] = a
        bl = [self.KB0, self.KB1] + self.IS
        for a, c in zip(bl[:-1], bl[1:]):
            self.bn[a] = c
            self.bp[c] = a
        # a sentinel carries the label of the region it TERMINATES (insert-before-sentinel = append)
        for i, s in enumerate(self.KT):
            self.treg[s] = ("K", i - 1)
        self.treg[self.ST[0]] = ("K", 256)
        for i, s in enumerate(self.ST[1:], start=1):
            self.treg[s] = ("S", i - 1)
        self.breg[self.KB0] = self.breg[self.KB1] = ("K", 0)
        self.breg[self.IS[0]] = ("K", 0)
        for i, s in enumerate(self.IS[1:], start=1):
            self.breg[s] = ("I", i - 1)

    def _new(self, w, word, sentinel=False, grow=False):
        k = len(self.width)
        self.width.append(w)
        self.word.append(word)
        self.grow.append(grow)
        self.tp.append(-1)
        self.tn.append(-1)
        self.bp.append(-1)
        self.bn.append(-1)
        self.treg.append(None)
        self.breg.append(None)
        self.sent.append(sentinel)
        return k

    # list primitives
    def t_insert_before(self, u, z):
        p = self.tp[z]
        self.tp[u], self.tn[u] = p, z
        self.tn[p] = u
        self.tp[z] = u
        self.treg[u] = self.treg[z]

    def t_remove(self, u):
        p, q = self.tp[u], self.tn[u]
        self.tn[p] = q
        self.tp[q] = p

    def b_insert_before(self, u, z):
        p = self.bp[z]
        self.bp[u], self.bn[u] = p, z
        self.bn[p] = u
        self.bp[z] = u
        self.breg[u] = self.breg[z]

    def b_remove(self, u):
        p, q = self.bp[u], self.bn[u]
        self.bn[p] = q
        self.bp[q] = p


def bucket_front(b, pieces, m, schedule="online", single=False, closed_only=False, fifo=False):
    n = b.n
    cnt = np.bincount(b.L, minlength=256)
    C = np.concatenate(([0], np.cumsum(cnt))).astype(np.int64)  # C[c] = rows with byte < c
    if single:
        seg_lo = np.array([0], np.int64)
        seg_of_img = np.zeros(256, np.int64)        # every byte's image region feeds segment 0
        nseg = 1
    else:
        seg_lo = C[:256]
        seg_of_img = np.arange(256)
        nseg = 256
    seg_hi = np.append(seg_lo[1:], n) if not single else np.array([n], np.int64)
    G = FrontIET(nseg)
    rem = (seg_hi - seg_lo).astype(np.int64).tolist()
    # in `single` mode the bot region of segment 0 is the concatenation of all byte image regions
    # (F order); the front's bot node is the first live node after IS[0] that is not a sentinel.
    stat = dict(steps=0, bw=0, tw=0, eq=0, self=0, puts=0, put_bytes=0, blocked=0, cross_moves=0,
                steps_in_stream=0, max_live_pending=0, max_pending_width=0, decided_on_growing=0,
                wakeups=0, useful_wakeups=0, strips=0, arrivals=0)
    live_pending = 0          # live nodes whose top or bot lies in the removed region
    arrived_width = [0] * nseg
    step_pos = []             # stream row at which each step ran (n for the tail)
    cur_dgap = [-1] * nseg    # growing D-gap of each segment
    cur_igap = [-1] * 256     # growing I-gap of each byte
    cur_seg = -1

    def seg_of_row(r):
        return 0 if single else int(np.searchsorted(seg_lo, r, side="right") - 1)

    def top_front(s):
        u = G.tn[G.ST[s]]
        return None if G.sent[u] else u

    def bot_front(s):
        if single:
            u = G.bn[G.IS[0]]
            while G.sent[u]:
                if u == G.IS[256]:
                    return None
                u = G.bn[u]
            return u
        u = G.bn[G.IS[s]]
        return None if G.sent[u] else u

    def pend(u):
        return 1 if (G.treg[u][0] == "S" or G.breg[u][0] == "I") else 0

    def try_seg(s, where):
        nonlocal live_pending
        done_any = False
        touched = set()
        while rem[s] > 0:
            x = top_front(s)
            y = bot_front(s)
            if x is None or y is None:
                stat["blocked"] += 1
                break
            aw, bw = G.width[x], G.width[y]
            gx, gy = G.grow[x], G.grow[y]
            if x == y:
                if gx:
                    stat["blocked"] += 1
                    break
                kind = "self"
            elif gx and gy:
                stat["blocked"] += 1
                break
            elif closed_only and (gx or gy):
                stat["blocked"] += 1
                break
            elif gx:
                if aw > bw:
                    kind = "tw"
                    stat["decided_on_growing"] += 1
                else:
                    stat["blocked"] += 1
                    break
            elif gy:
                if bw > aw:
                    kind = "bw"
                    stat["decided_on_growing"] += 1
                else:
                    stat["blocked"] += 1
                    break
            else:
                kind = "bw" if aw < bw else ("tw" if bw < aw else "eq")
            # execute
            stat["steps"] += 1
            stat[kind] += 1
            step_pos.append(where)
            if where < n:
                stat["steps_in_stream"] += 1
            wx, wy = G.word[x], G.word[y]
            if kind != "self" and wx and wy:
                stat["puts"] += 1
                stat["put_bytes"] += len(wx) + len(wy)
            px, py = pend(x), pend(y)
            if kind == "self":
                G.t_remove(x)
                G.b_remove(x)
                rem[s] -= aw
                live_pending -= px
            elif kind == "bw":
                G.t_remove(x)
                G.t_insert_before(x, y)
                G.width[y] = bw - aw
                G.word[x] = wx + wy
                rem[s] -= aw
                tr = G.treg[y]
                if tr[0] == "S":
                    touched.add(tr[1])
                    if tr[1] != s:
                        stat["cross_moves"] += 1
                live_pending += pend(x) - px
            elif kind == "tw":
                G.b_remove(y)
                G.b_insert_before(y, x)
                G.width[x] = aw - bw
                G.word[y] = wx + wy
                rem[s] -= bw
                br = G.breg[x]
                if br[0] == "I":
                    t2 = int(seg_of_img[br[1]])
                    touched.add(t2)
                    if t2 != s:
                        stat["cross_moves"] += 1
                live_pending += pend(y) - py
            else:  # eq
                G.t_remove(x)
                G.t_insert_before(x, y)
                G.t_remove(y)
                G.b_remove(y)
                G.word[x] = wx + wy
                rem[s] -= aw
                live_pending -= py
                tr = G.treg[x]
                if tr[0] == "S":
                    touched.add(tr[1])
                    if tr[1] != s:
                        stat["cross_moves"] += 1
                live_pending += pend(x) - px
            done_any = True
        touched.discard(s)
        return done_any, touched

    work = []
    inwork = set()

    def push(s):
        if s not in inwork:
            inwork.add(s)
            work.append(s)

    def drain(where):
        while work:
            s = work.pop(0) if fifo else work.pop()
            inwork.discard(s)
            did, touched = try_seg(s, where)
            stat["wakeups"] += 1
            stat["useful_wakeups"] += int(did)
            for t in touched:
                push(t)

    def close_dgap(s):
        if cur_dgap[s] >= 0:
            G.grow[cur_dgap[s]] = False
            cur_dgap[s] = -1
            push(s)

    def close_igap(c):
        if cur_igap[c] >= 0:
            G.grow[cur_igap[c]] = False
            cur_igap[c] = -1
            push(int(seg_of_img[c]))

    def arrive(pos, c, w, keep):
        nonlocal live_pending, cur_seg
        s = seg_of_row(pos)
        if s != cur_seg:
            if cur_seg >= 0:
                for t in range(cur_seg, s):
                    close_dgap(t)
            cur_seg = s
        sc = int(seg_of_img[c])
        if keep:
            # D-gap (top in segment s, bot kept D-region)
            u = cur_dgap[s]
            if u < 0:
                u = G._new(0, (), grow=True)
                G.t_insert_before(u, G.ST[s + 1])
                G.b_insert_before(u, G.KB1)
                cur_dgap[s] = u
                live_pending += 1
            G.width[u] += w
            # I-gap (top kept I-region of byte c, bot image region of byte c)
            v = cur_igap[c]
            if v < 0:
                v = G._new(0, (), grow=True)
                G.t_insert_before(v, G.KT[c + 1])
                G.b_insert_before(v, G.IS[c + 1])
                cur_igap[c] = v
                live_pending += 1
            G.width[v] += w
        else:
            close_dgap(s)
            close_igap(c)
            u = G._new(w, (c,))
            G.t_insert_before(u, G.ST[s + 1])
            G.b_insert_before(u, G.IS[c + 1])
            live_pending += 1
        arrived_width[s] += w
        stat["arrivals"] += 1
        stat["strips"] += int(not keep)
        push(s)
        push(sc)
        stat["max_live_pending"] = max(stat["max_live_pending"], live_pending)

    # stream: pieces cut at segment boundaries
    stream = []
    for pos, c, w, keep in pieces:
        x = pos
        e = pos + w
        while x < e:
            s = seg_of_row(x)
            y = min(e, int(seg_hi[s]))
            stream.append((x, c, y - x, keep))
            x = y
    if schedule == "online":
        for (pos, c, w, keep) in stream:
            arrive(pos, c, w, keep)
            drain(pos + w)
    else:
        for (pos, c, w, keep) in stream:
            arrive(pos, c, w, keep)
    # end of stream: close every gap, run the tail
    for s in range(nseg):
        close_dgap(s)
    for c in range(256):
        close_igap(c)
    for s in range(nseg):
        push(s)
    drain(n)
    assert all(r == 0 for r in rem), ("unfinished segments", [i for i, r in enumerate(rem) if r])
    # read out the final IET on [0, m)
    ts, bs = {}, {}
    acc = 0
    u = G.tn[G.KT[0]]
    while u != G.ST[0]:
        if not G.sent[u]:
            ts[u] = acc
            acc += G.width[u]
        u = G.tn[u]
    assert acc == m, (acc, m)
    acc = 0
    u = G.bn[G.KB0]
    while u != G.KB1:
        bs[u] = acc
        acc += G.width[u]
        u = G.bn[u]
    assert acc == m and set(ts) == set(bs)
    # nothing left in the removed region
    for s in range(nseg):
        assert G.tn[G.ST[s]] == G.ST[s + 1]
    final = sorted((ts[u], bs[u], G.width[u], G.word[u]) for u in ts)
    stat["final_nodes"] = len(final)
    stat["initial_nodes"] = len(G.width) - (257 + nseg + 1 + 2 + 257)
    sp = np.array(step_pos, np.int64)
    stat["exec_frac_by_stream"] = {str(f): float((sp <= f * n).mean()) for f in (0.25, 0.5, 0.75, 0.9, 0.99, 1.0 - 1e-9)}
    return final, stat


def run(i, modes):
    t0 = time.time()
    b = B.load(i)
    st, ln, by = b.runs()
    runs = tuple(zip(by.tolist(), ln.tolist()))
    pieces = dsl.split_pieces(runs, b.p, 16)
    m = int(sum(w for _p, _c, w, k in pieces if k))
    ref, ost = open_bands(b, pieces, m)
    c = COSTS[i]
    out = dict(id=i, n=b.n, m=m, open=ost, open_costmap=dict(steps=int(c["steps"]), bands=int(c["bands"]),
               final_nodes=int(c["final_nodes"]), puts=int(c["puts"]), put_bytes=int(c["put_bytes"]),
               init_nodes=int(c["init_nodes"])), open_bands=len(ref))
    for mode in modes:
        sched, single, co, ff = {"online": ("online", False, False, False),
                                 "online_closed": ("online", False, True, False),
                                 "online_fifo": ("online", False, False, True),
                                 "offline": ("offline", False, False, False),
                                 "single": ("offline", True, False, False)}[mode]
        fin, stt = bucket_front(b, pieces, m, schedule=sched, single=single, closed_only=co, fifo=ff)
        stt["equal_to_open_bands"] = (fin == ref)
        out[mode] = stt
    out["secs"] = round(time.time() - t0, 2)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    modes = sys.argv[2].split(",") if len(sys.argv) > 2 else ["online", "online_closed", "online_fifo", "offline", "single"]
    for i in ids:
        print(json.dumps(run(i, modes)), flush=True)
