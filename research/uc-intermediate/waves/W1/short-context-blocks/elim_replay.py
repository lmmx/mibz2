"""Exact replay of Open's right-end elimination (WordIET) for an arbitrary choice of thin pieces kept
(retained) vs converted to strips.

Self-contained. The arena build (split_pieces, hist_from_pieces, strips_and_dom_gaps_from_pieces,
build_arena_from_strips_rank, _bucket_base) is copied verbatim from
research/explorations/bulk-operation-synthesis/dsl.py (sha256 e411b3ac..., last commit bb7417c9), whose docstring
states it matches LeanBwt.RankGaps.arena & Pass1Induction.buildAuxLists. The elimination loop is dsl.elim_from_arena's
loop (LeanBwt/Elimination.lean:162-189) with a doubly linked list so each step is O(1); the list operations are the
same (insert_after / pop / replace). Validated against research/cost-map/results/block-costs.tsv (m, strips,
init_nodes, final_nodes, steps by type, puts, put_bytes, bands, bands_short, bands_long, long_spells) - see
the md file, s2.
Outputs: m (retained), ns (strips), N0 (arena nodes), steps (by type), Nf (final nodes), sealed bands
(final nodes cut at queue byte boundaries), joins (non-empty word concatenations), tape bytes, long bands."""
import sys
import numpy as np


def _bucket_base(counts, c):
    return sum(v for k, v in counts.items() if k < c)


def split_pieces(runs, primary, limit):
    """Exact mirror of LeanBwt.RankGaps.split (dsl.py:63)."""
    out = []
    pos = 0
    for c, w in runs:
        if w <= limit:
            out.append((pos, c, w, True))
        elif pos <= primary < pos + w:
            if pos < primary:
                out.append((pos, c, primary - pos, False))
            out.append((primary, c, 1, True))
            if primary + 1 < pos + w:
                out.append((primary + 1, c, pos + w - primary - 1, False))
        else:
            out.append((pos, c, w, False))
        pos += w
    return tuple(out)


def hist_from_pieces(pieces):
    thin, thick, thick_rows = {}, {}, {}
    m = 0
    for _pos, c, w, keep in pieces:
        if keep:
            thin[c] = thin.get(c, 0) + w
            m += w
        else:
            thick[c] = thick.get(c, 0) + 1
            thick_rows[c] = thick_rows.get(c, 0) + w
    canon = lambda d: tuple(sorted((k, v) for k, v in d.items() if v != 0))
    return canon(thin), canon(thick), canon(thick_rows), m


def strips_and_dom_gaps_from_pieces(pieces, n):
    thin = {}
    strips, dom_gaps = [], []
    cur_gap = 0
    for pos, c, w, keep in pieces:
        if keep:
            thin[c] = thin.get(c, 0) + w
            cur_gap += w
        else:
            dom_gaps.append(cur_gap)
            cur_gap = 0
            strips.append((pos, thin.get(c, 0), c, w))
    dom_gaps.append(cur_gap)
    assert sum(dom_gaps) + sum(s[3] for s in strips) == n
    return tuple(strips), tuple(dom_gaps)


def build_arena_from_strips_rank(n, m, thin_canon, strips):
    """dsl.py:153 verbatim (types dropped). top = img_gaps ++ dom_items; bot = dom_gaps ++ img_items."""
    thin_dict = dict(thin_canon)
    dom_items, dom_gaps_only = [], []
    dg_id = 0
    x = 0
    for i, (pos, _tb, c, w) in enumerate(strips):
        if x < pos:
            g = (("d", dg_id), pos - x)
            dg_id += 1
            dom_items.append(g)
            dom_gaps_only.append(g)
        dom_items.append((("s", i), w))
        x = pos + w
    if x < n:
        g = (("d", dg_id), n - x)
        dom_items.append(g)
        dom_gaps_only.append(g)
    img_pairs = []
    for i, (_pos, tb, c, w) in enumerate(strips):
        img_pairs.append((c, i, _bucket_base(thin_dict, c) + tb, w))
    img_pairs.sort(key=lambda t: (t[0], t[1]))
    img_items, img_gaps_only = [], []
    ig_id = 0
    x = 0
    for _c, i, rank, w in img_pairs:
        if x < rank:
            g = (("i", ig_id), rank - x)
            ig_id += 1
            img_items.append(g)
            img_gaps_only.append(g)
        img_items.append((("s", i), w))
        x = rank
    if x < m:
        g = (("i", ig_id), m - x)
        img_items.append(g)
        img_gaps_only.append(g)
    top = tuple(img_gaps_only + dom_items)
    bot = tuple(dom_gaps_only + img_items)
    strip_syms = tuple(s[2] for s in strips)
    return (top, bot, strip_syms)


class DL:
    """doubly linked list over hashable ids with O(1) insert_after / pop_tail / replace."""
    def __init__(self, items):
        self.prev, self.next = {}, {}
        self.head = self.tail = None
        for u in items:
            self.append(u)

    def append(self, u):
        self.prev[u] = self.tail; self.next[u] = None
        if self.tail is None: self.head = u
        else: self.next[self.tail] = u
        self.tail = u

    def pop(self):
        u = self.tail; p = self.prev.pop(u); self.next.pop(u)
        self.tail = p
        if p is None: self.head = None
        else: self.next[p] = None
        return u

    def insert_after(self, t, u):
        nx = self.next[t]
        self.prev[u] = t; self.next[u] = nx; self.next[t] = u
        if nx is None: self.tail = u
        else: self.prev[nx] = u

    def replace(self, old, new):
        p, nx = self.prev.pop(old), self.next.pop(old)
        self.prev[new] = p; self.next[new] = nx
        if p is None: self.head = new
        else: self.next[p] = new
        if nx is None: self.tail = new
        else: self.prev[nx] = new

    def __iter__(self):
        u = self.head
        while u is not None:
            yield u; u = self.next[u]


def eliminate(arena, target_m):
    top_spec, bot_spec, strip_syms = arena
    width, wlen = {}, {}
    for nid, w in list(top_spec) + list(bot_spec):
        width[nid] = w
        wlen[nid] = 1 if nid[0] == "s" else 0
    top = DL([u for u, _ in top_spec]); bot = DL([u for u, _ in bot_spec])
    total = sum(w for _, w in top_spec)
    st = dict(steps=0, self=0, bot=0, top=0, eq=0, joins=0, tape=0)
    while total > target_m and top.tail is not None and bot.tail is not None:
        st["steps"] += 1
        x = top.tail; y = bot.tail
        wx, wy = width[x], width[y]
        lx, ly = wlen[x], wlen[y]
        nl = lx + ly
        if lx and ly:
            st["joins"] += 1; st["tape"] += nl
        if x == y:
            st["self"] += 1; top.pop(); bot.pop(); total -= wx
        elif wx < wy:
            st["bot"] += 1
            top.pop(); top.insert_after(y, x); width[y] = wy - wx; wlen[x] = nl; total -= wx
        elif wy < wx:
            st["top"] += 1
            bot.pop(); bot.insert_after(x, y); width[x] = wx - wy; wlen[y] = nl; total -= wy
        else:
            st["eq"] += 1
            top.pop(); top.replace(y, x); bot.pop(); wlen[x] = nl; total -= wx
    return top, bot, width, wlen, st


def replay(runs, p, n, keep_fn=None, limit=16):
    """runs: list of (byte, width) maximal runs. keep_fn(k, byte, width, pos) -> bool overrides keep for
    thin pieces (only pieces with w <= limit, never p's piece)."""
    pieces = list(split_pieces(tuple(runs), p, limit))
    if keep_fn is not None:
        out = []
        k = -1; lastpos = -1
        for pos, c, w, keep in pieces:
            if keep and not (pos <= p < pos + w):
                keep = keep_fn(pos, c, w)
            out.append((pos, c, w, keep))
        pieces = out
    pieces = tuple(pieces)
    thin_canon, _thick, _trows, m = hist_from_pieces(pieces)
    strips, _dg = strips_and_dom_gaps_from_pieces(pieces, n)
    arena = build_arena_from_strips_rank(n, m, thin_canon, strips)
    N0 = len(set(u for u, _ in arena[0]))
    top, bot, width, wlen, st = eliminate(arena, m)
    nodes = list(top)
    # queue byte boundaries (top coordinate = queue rank in (L byte, row) order)
    thin = dict(thin_canon)
    Q = np.cumsum([0] + [thin.get(c, 0) for c in range(256)])
    Qu = np.unique(Q)
    W = np.array([width[u] for u in nodes]); TS = np.cumsum(W) - W
    inner = np.searchsorted(Qu, TS + W - 1, side="right") - np.searchsorted(Qu, TS, side="right")
    WL = np.array([wlen[u] for u in nodes])
    bands = int(len(nodes) + inner.sum())
    # band word classes (tape word length wl; spelled word = wl + 1)
    nb = 1 + inner
    long_b = int(nb[WL >= 16].sum()); short_b = int(nb[(WL >= 1) & (WL < 16)].sum())
    long_rows = int(W[WL >= 16].sum())
    return dict(m=m, ns=len(strips), N0=N0, Nf=len(nodes), bands=bands, long_bands=long_b,
                short_bands=short_b, long_visits=long_rows, **st)


if __name__ == "__main__":
    import time
    sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
    import blocks as B
    sset = sys.argv[1]
    for i in [int(x) for x in sys.argv[2:]]:
        t0 = time.time()
        b = B.load(i, sset)
        st_, ln, by = b.runs()
        res = replay(list(zip(by.tolist(), ln.tolist())), b.p, b.n)
        print(sset, i, res, round(time.time() - t0, 1), "s", flush=True)
