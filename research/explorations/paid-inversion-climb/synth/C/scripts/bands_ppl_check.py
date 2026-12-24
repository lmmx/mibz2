#!/usr/bin/env python3
"""bands_ppl_check.py: independent adversarial check of INV1 bands C1 `bands-ppl` (pre-paired literal
nodes). Written from the Lean step (research/lean-bwt/LeanBwt/Elimination.lean:162-189) and the census
strip definition only; it shares no code with bands_census.py / bands_ppl.py.

What it does, per block:
  1. strips from (L, p, LIMIT) (runs > LIMIT, the primary row cut out and kept thin);
  2. a row-order EVENT SWEEP over the 4 strip boundaries (the merged two-order walk the body needs) that
     classifies every maximal row run as literal (thin and outside every image), dgap piece (thin, inside
     an image), igap piece (J, inside a domain); it counts the sweep's items and class switches;
  3. the WordIET of the shipped arena (top = J gaps ++ domain line, bot = thin gaps ++ image line) and of
     the PairedArena (top = igap pieces + literal nodes ++ domain line of strips + dgap pieces, bot = dgap
     pieces + literal nodes ++ image line of strips + igap pieces), each eliminated by the Lean step from
     the right end until the interior is empty, recording every step's kind and the BM8 kernel's branch
     outcomes (eliminate_narrow_bm8_avx2, out_scratch_flat.rs:2060-2187);
  4. the first-return map computed directly: from every J row (k order) follow LF through strip domains
     to the first thin row (d) and hash the reversed byte path; both arenas' final nodes must reproduce it
     row by row, and the two final-node lists must be equal;
  5. gshare and bimodal predictor screens (Callgrind-like, ratios only) on the two branch traces.

    python3 bands_ppl_check.py captures      # 16 shared captures (about 5 s)
    python3 bands_ppl_check.py small         # exhaustive small suite + fixed suite + random/periodic blocks
    python3 bands_ppl_check.py edges         # edge-case coverage of the two suites
    python3 bands_ppl_check.py walks         # node-build branch screen: shipped two walks vs merged walk
    python3 bands_ppl_check.py capacity      # PPL arena nodes against Kernel::nodes_most(ns) = 3ns+3
    python3 bands_ppl_check.py price         # the checker's charge sheet (x1 CPU ms)
    python3 bands_ppl_check.py all           # small + captures + edges
"""
import itertools
import random
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
REPO = INV.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(REPO / "research/explorations/bulk-operation-synthesis"))

B1, B2 = np.uint64(1099511628211), np.uint64(0x9E3779B97F4A7C15)


# ---------------------------------------------------------------- strips (census definition)
def lf_of(L):
    order = np.argsort(np.asarray(L), kind="stable")
    LF = np.empty(len(L), np.int64)
    LF[order] = np.arange(len(L))
    return LF


def strips_of(L, p, limit):
    L = np.asarray(L)
    n = len(L)
    LF = lf_of(L)
    out = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        w = j - i
        if w > limit:
            if i <= p < j:
                if p > i:
                    out.append((i, int(LF[i]), p - i, int(L[i])))
                if j > p + 1:
                    out.append((p + 1, int(LF[p + 1]), j - p - 1, int(L[i])))
            else:
                out.append((i, int(LF[i]), w, int(L[i])))
        i = j
    return out, LF


# ---------------------------------------------------------------- event sweep (merged two-order walk)
def sweep(n, st):
    """Row-order sweep over domain and image boundaries. Returns the maximal runs of each class and the
    walk's counts: items (2 per strip), class switches between consecutive sweep segments."""
    ev = []
    for (f, t, w, _c) in st:
        ev.append((f, 0, 1)); ev.append((f + w, 0, -1))
        ev.append((t, 1, 1)); ev.append((t + w, 1, -1))
    ev.sort()
    dom = img = 0
    pos = 0
    segs = []           # (a, b, cls) cls: 'L' literal, 'D' dgap piece, 'I' igap piece, 'S' strip/strip
    k = 0
    while k < len(ev):
        x = ev[k][0]
        if x > pos:
            cls = ("L" if not img else "D") if not dom else ("I" if not img else "S")
            if segs and segs[-1][2] == cls and segs[-1][1] == pos:
                segs[-1] = (segs[-1][0], x, cls)
            else:
                segs.append((pos, x, cls))
            pos = x
        while k < len(ev) and ev[k][0] == x:
            if ev[k][1] == 0:
                dom += ev[k][2]
            else:
                img += ev[k][2]
            k += 1
    if pos < n:
        cls = "L"
        if segs and segs[-1][2] == cls and segs[-1][1] == pos:
            segs[-1] = (segs[-1][0], n, cls)
        else:
            segs.append((pos, n, cls))
    assert dom == 0 and img == 0
    runs = {"L": [], "D": [], "I": []}
    for a, b, c in segs:
        if c != "S":
            runs[c].append((a, b))
    # the merge's data-dependent choice: consecutive strip items (domain starts, image starts) in row
    # order that come from different orders
    starts = sorted([(f, 0) for (f, _t, _w, _c) in st] + [(t, 1) for (_f, t, _w, _c) in st])
    switches = sum(1 for u, v in zip(starts, starts[1:]) if u[1] != v[1])
    return runs, dict(items=2 * len(st), segs=len(segs), switches=switches)


def gaps(n, intervals):
    """complement runs of a set of disjoint intervals [(a, w)] in [0, n)"""
    out, x = [], 0
    for a, w in sorted(intervals):
        if x < a:
            out.append((x, a))
        x = a + w
    if x < n:
        out.append((x, n))
    return out


# ---------------------------------------------------------------- WordIET and the Lean step
class IET:
    def __init__(self):
        self.w, self.word = [0], [b""]
        self.prev, self.next = [[0], [0]], [[0], [0]]

    def node(self, w, word):
        self.w.append(w); self.word.append(word)
        for s in (0, 1):
            self.prev[s].append(0); self.next[s].append(0)
        return len(self.w) - 1

    def chain(self, side, ids):
        p = 0
        for i in ids:
            self.next[side][p] = i; self.prev[side][i] = p; p = i
        self.next[side][p] = 0; self.prev[side][0] = p

    def unlink_tail(self, side):
        t = self.prev[side][0]
        p = self.prev[side][t]
        self.next[side][p] = 0; self.prev[side][0] = p
        return t

    def insert_after(self, side, a, x):
        nx = self.next[side][a]
        self.next[side][a] = x; self.prev[side][x] = a
        self.next[side][x] = nx; self.prev[side][nx] = x   # nx == 0: x becomes the tail
        return nx

    def replace(self, side, y, x):
        p, q = self.prev[side][y], self.next[side][y]
        self.next[side][p] = x; self.prev[side][x] = p
        self.next[side][x] = q; self.prev[side][q] = x
        return q

    def eliminate(self, interior, trace=None):
        """Lean WordIET.step from the right end until `interior` rows are gone. Kinds and the BM8 kernel's
        branch outcomes (pc, taken) are recorded."""
        kinds = dict(sc=0, lt=0, gt=0, eq=0)
        left, steps, puts = interior, 0, 0
        lit_steps = []
        while left:
            x, y = self.prev[0][0], self.prev[1][0]
            aw, bw = self.w[x], self.w[y]
            wd = min(aw, bw)
            assert 0 < wd <= left
            left -= wd; steps += 1
            if trace is not None:
                trace.append((1, x == y))
            if x == y:
                self.unlink_tail(0); self.unlink_tail(1); kinds["sc"] += 1
                continue
            wx, wy = self.word[x], self.word[y]
            if trace is not None:
                trace.append((2, len(wx) == 0))
                if wx:
                    trace.append((3, len(wy) == 0))
                    if wy:
                        trace.append((4, len(wx) <= 32 and len(wy) <= 32))
            if wx and wy:
                puts += 1
            neww = wx + wy
            if trace is not None:
                trace.append((5, aw < bw))
                if not aw < bw:
                    trace.append((6, aw > bw))
            if aw < bw:
                kinds["lt"] += 1
                self.unlink_tail(0)
                nx = self.insert_after(0, y, x)
                self.w[y] = bw - aw; self.word[x] = neww
                if trace is not None:
                    trace.append((7, nx == 0))
            elif bw < aw:
                kinds["gt"] += 1
                self.unlink_tail(1)
                nx = self.insert_after(1, x, y)
                self.w[x] = aw - bw; self.word[y] = neww
                if trace is not None:
                    trace.append((8, nx == 0))
            else:
                kinds["eq"] += 1
                self.unlink_tail(0)
                q = self.replace(0, y, x)
                self.unlink_tail(1)
                self.word[x] = neww
                if trace is not None:
                    trace.append((9, q == 0))
            if trace is not None:
                trace.append((0, left == 0))
        return dict(steps=steps, puts=puts, **kinds)

    def final(self):
        """final nodes as (k0, w, d0, word) from the two terminal lists"""
        k, top = 0, {}
        i = self.next[0][0]
        while i:
            top[i] = k; k += self.w[i]; i = self.next[0][i]
        d, bot = 0, {}
        i = self.next[1][0]
        while i:
            bot[i] = d; d += self.w[i]; i = self.next[1][i]
        assert top.keys() == bot.keys()
        return sorted((top[i], self.w[i], bot[i], self.word[i]) for i in top), k, d


def build(n, st, mode):
    """mode 'shipped' or 'ppl'. Returns (IET, interior width, node count, literal runs)."""
    E = IET()
    sid = [E.node(w, bytes([c])) for (_f, _t, w, c) in st]
    dom_line = [(f, sid[i]) for i, (f, _t, _w, _c) in enumerate(st)]
    img_line = [(t, sid[i]) for i, (_f, t, _w, _c) in enumerate(st)]
    topterm, botterm = [], []
    if mode == "shipped":
        tg = gaps(n, [(f, w) for (f, _t, w, _c) in st])          # thin gaps
        jg = gaps(n, [(t, w) for (_f, t, w, _c) in st])          # J gaps
        for a, b in tg:
            g = E.node(b - a, b""); dom_line.append((a, g)); botterm.append((a, g))
        for a, b in jg:
            g = E.node(b - a, b""); img_line.append((a, g)); topterm.append((a, g))
        lit, sw = 0, None
        interior = n
    else:
        runs, sw = sweep(n, st)
        for a, b in runs["D"]:
            g = E.node(b - a, b""); dom_line.append((a, g)); botterm.append((a, g))
        for a, b in runs["I"]:
            g = E.node(b - a, b""); img_line.append((a, g)); topterm.append((a, g))
        for a, b in runs["L"]:
            g = E.node(b - a, b""); topterm.append((a, g)); botterm.append((a, g))
        lit = len(runs["L"])
        interior = n - sum(b - a for a, b in runs["L"])
    E.chain(0, [i for _a, i in sorted(topterm)] + [i for _a, i in sorted(dom_line)])
    E.chain(1, [i for _a, i in sorted(botterm)] + [i for _a, i in sorted(img_line)])
    return E, interior, len(E.w) - 1, lit, sw


# ---------------------------------------------------------------- direct first-return map
def direct(n, st, LF):
    """per J row in row order (k): d of the first thin row reached by LF through strip domains, and the
    hash/length of the byte path reversed (the elimination's word order)."""
    dom_id = np.full(n, -1, np.int64)
    inimg = np.zeros(n, bool)
    a = np.asarray(st, dtype=np.int64).reshape(-1, 4)
    for i, (f, t, w, _c) in enumerate(a.tolist()):
        dom_id[f:f + w] = i
        inimg[t:t + w] = True
    thin = dom_id < 0
    drank = np.cumsum(thin) - 1
    J = np.flatnonzero(~inimg)
    z = J.astype(np.int64).copy()
    h1 = np.zeros(len(J), np.uint64); h2 = np.zeros(len(J), np.uint64)
    p1 = np.ones(len(J), np.uint64); p2 = np.ones(len(J), np.uint64)
    ln = np.zeros(len(J), np.int64)
    act = np.arange(len(J))
    guard = 0
    with np.errstate(over="ignore"):
        while act.size:
            s = dom_id[z[act]]
            go = s >= 0
            act = act[go]; s = s[go]
            if not act.size:
                break
            c = (a[s, 3] + 1).astype(np.uint64)
            h1[act] += c * p1[act]; p1[act] *= B1
            h2[act] += c * p2[act]; p2[act] *= B2
            ln[act] += 1
            z[act] = a[s, 1] + (z[act] - a[s, 0])
            guard += 1
            assert guard <= n + 1
    return drank[z], h1, h2, ln, len(J), int(thin.sum())


def word_hash(word):
    h1 = h2 = np.uint64(0)
    with np.errstate(over="ignore"):
        for b in word:
            h1 = h1 * B1 + np.uint64(b + 1)
            h2 = h2 * B2 + np.uint64(b + 1)
    return h1, h2


def check_rows(fin, d, h1, h2, ln):
    k_end = 0
    for (k0, w, d0, word) in fin:
        if k0 != k_end:
            return False
        g1, g2 = word_hash(word)
        sl = slice(k0, k0 + w)
        if not (np.array_equal(d[sl], np.arange(d0, d0 + w)) and (h1[sl] == g1).all() and (h2[sl] == g2).all()
                and (ln[sl] == len(word)).all()):
            return False
        k_end = k0 + w
    return k_end == len(d)


# ---------------------------------------------------------------- predictor screens (ratios only)
def gshare(trace, bits=14, hist=12):
    tab = np.full(1 << bits, 2, np.int8).tolist()
    mask, hmask = (1 << bits) - 1, (1 << hist) - 1
    g = miss = 0
    for pc, t in trace:
        i = ((pc * 0x2545F491) ^ g) & mask
        c = tab[i]
        if (c >= 2) != t:
            miss += 1
        tab[i] = min(3, c + 1) if t else max(0, c - 1)
        g = ((g << 1) | int(t)) & hmask
    return miss


def bimodal(trace):
    tab = {}
    miss = 0
    for pc, t in trace:
        c = tab.get(pc, 2)
        if (c >= 2) != t:
            miss += 1
        tab[pc] = min(3, c + 1) if t else max(0, c - 1)
    return miss


def per_pc(trace, bits=14, hist=12):
    tab = np.full(1 << bits, 2, np.int8).tolist()
    mask, hmask = (1 << bits) - 1, (1 << hist) - 1
    g = 0
    out = {}
    for pc, t in trace:
        i = ((pc * 0x2545F491) ^ g) & mask
        c = tab[i]
        if (c >= 2) != t:
            out[pc] = out.get(pc, 0) + 1
        tab[i] = min(3, c + 1) if t else max(0, c - 1)
        g = ((g << 1) | int(t)) & hmask
    return out


# ---------------------------------------------------------------- one block
def literal_kinds(n, st):
    """kind of the single shipped step of each literal run, and the (1,1) gap/gap runs (#3996)"""
    tg = gaps(n, [(f, w) for (f, _t, w, _c) in st])
    jg = gaps(n, [(t, w) for (_f, t, w, _c) in st])
    out = dict(lit_lt=0, lit_gt=0, lit_eq=0, lit_11=0)
    i = j = 0
    while i < len(tg) and j < len(jg):
        a, b = max(tg[i][0], jg[j][0]), min(tg[i][1], jg[j][1])
        if a < b:
            d1, i1 = tg[i][0], jg[j][0]
            if d1 > i1:
                out["lit_lt"] += 1          # aw < bw: the thin gap is the shorter tail
            elif i1 > d1:
                out["lit_gt"] += 1
            else:
                out["lit_eq"] += 1
                if tg[i][1] == jg[j][1]:
                    out["lit_11"] += 1      # thin gap == J gap: a (1,1) gap/gap block of #3996
        if tg[i][1] <= jg[j][1]:
            i += 1
        else:
            j += 1
    return out


def run_block(L, p, limit, want_trace=False, rows=True):
    n = len(L)
    st, LF = strips_of(L, p, limit)
    ts = [] if want_trace else None
    tp = [] if want_trace else None
    Es, ins, nodes_s, _, _ = build(n, st, "shipped")
    rs = Es.eliminate(ins, ts)
    fs, ks, ds = Es.final()
    Ep, inp, nodes_p, lit, sw = build(n, st, "ppl")
    rp = Ep.eliminate(inp, tp)
    fp, kp, dp = Ep.final()
    out = dict(n=n, ns=len(st), nodes_s=nodes_s, nodes_p=nodes_p, lit=lit, steps_s=rs["steps"],
               steps_p=rp["steps"], puts_s=rs["puts"], puts_p=rp["puts"], final_s=len(fs), final_p=len(fp),
               same_final=fs == fp, steps_identity=rs["steps"] - rp["steps"] == lit,
               bound=3 * len(st) + 3, **{f"s_{k}": v for k, v in rs.items() if k in ("sc", "lt", "gt", "eq")},
               **{f"p_{k}": v for k, v in rp.items() if k in ("sc", "lt", "gt", "eq")}, **sw)
    out.update(literal_kinds(n, st))
    if rows:
        d, h1, h2, ln, m, mthin = direct(n, st, LF)
        assert m == mthin and ks == m and ds == m
        out["rows_s"] = check_rows(fs, d, h1, h2, ln)
        out["rows_p"] = check_rows(fp, d, h1, h2, ln)
    if want_trace:
        out["trace_s"], out["trace_p"] = ts, tp
    return out


# ---------------------------------------------------------------- suites
def captures():
    from load import blocks, load
    tot = {}
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        r = run_block(L, B.p, 16, want_trace=True)
        assert r["ns"] == len(B.strips)
        ts, tp = r.pop("trace_s"), r.pop("trace_p")
        r["gs_s"], r["gs_p"] = gshare(ts), gshare(tp)
        r["bi_s"], r["bi_p"] = bimodal(ts), bimodal(tp)
        if b == ("x1", 1):
            pcs = per_pc(ts)
            r["pc_b1"] = {k: round(v / r["steps_s"], 3) for k, v in sorted(pcs.items())}
        line = dict(tag=f"{b[0]}-b{b[1]}", **r)
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in r.items():
            if isinstance(v, (bool, int)) and not isinstance(v, dict):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] = max(tot[b[0]][k], v) if k == "ratio_max" else tot[b[0]][k] + int(v)
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()))


def small():
    suite = small_suite()
    bad = []
    agg = dict(blocks=0, same_final=0, steps_identity=0, rows_s=0, rows_p=0, lit=0, max_ratio=0.0,
               over_bound=0)
    worst = None
    for col, p, lim, name in suite:
        L = np.array(col, dtype=np.int64)
        r = run_block(L, p, lim)
        agg["blocks"] += 1
        for k in ("same_final", "steps_identity", "rows_s", "rows_p"):
            agg[k] += int(r[k])
        agg["lit"] += r["lit"]
        ratio = r["nodes_p"] / r["bound"]
        if ratio > agg["max_ratio"]:
            agg["max_ratio"], worst = ratio, (name, r["ns"], r["nodes_p"], r["nodes_s"], r["bound"])
        agg["over_bound"] += int(r["nodes_p"] > r["bound"])
        if not (r["same_final"] and r["steps_identity"] and r["rows_p"] and r["rows_s"]):
            bad.append((name, col, p, lim, {k: r[k] for k in ("same_final", "steps_identity", "rows_s",
                                                             "rows_p", "lit", "steps_s", "steps_p")}))
    print("SMALL", " ".join(f"{k}={v}" for k, v in agg.items()), "worst_node_ratio=", worst)
    print("COUNTEREXAMPLES", len(bad))
    for x in bad[:10]:
        print("  ", x)


def edges():
    """Coverage of the edge cases the check must exercise, over the same small suite (which contains the
    whole exhaustive set T.possible uses) and the 16 captures: blocks without strips, literal runs at row 0,
    at row n-1, containing the primary row, of width 1, a single literal run spanning the block, blocks
    whose LF has more than one cycle, and the LIMIT values present."""
    def cycles(LF):
        seen = np.zeros(len(LF), bool)
        c = 0
        for s in range(len(LF)):
            if not seen[s]:
                c += 1
                x = s
                while not seen[x]:
                    seen[x] = True
                    x = LF[x]
        return c
    agg = dict(blocks=0, no_strips=0, lit_at_0=0, lit_at_end=0, lit_has_primary=0, lit_w1=0,
               lit_whole=0, multi_cycle=0, multi_cycle_with_lit=0, lit_blocks=0)
    limits = {}
    for col, p, lim, _name in small_suite():
        L = np.array(col, dtype=np.int64)
        n = len(L)
        st, LF = strips_of(L, p, lim)
        runs, _ = sweep(n, st)
        lit = runs["L"]
        agg["blocks"] += 1
        limits[lim] = limits.get(lim, 0) + 1
        agg["no_strips"] += int(not st)
        agg["lit_blocks"] += int(bool(lit))
        agg["lit_at_0"] += int(any(a == 0 for a, _b in lit))
        agg["lit_at_end"] += int(any(b == n for _a, b in lit))
        agg["lit_has_primary"] += int(any(a <= p < b for a, b in lit))
        agg["lit_w1"] += sum(1 for a, b in lit if b - a == 1)
        agg["lit_whole"] += int(lit == [(0, n)])
        c = cycles(LF)
        agg["multi_cycle"] += int(c > 1)
        agg["multi_cycle_with_lit"] += int(c > 1 and bool(lit))
    print("EDGES small", " ".join(f"{k}={v}" for k, v in agg.items()), "limits=", dict(sorted(limits.items())))
    from load import blocks, load
    cap = dict(blocks=0, lit_at_0=0, lit_at_end=0, lit_has_primary=0, lit_w1=0, lit_runs=0)
    for b in blocks():
        B = load(b)
        n = B.n
        st, _ = strips_of(np.asarray(B.L), B.p, 16)
        lit = sweep(n, st)[0]["L"]
        cap["blocks"] += 1
        cap["lit_runs"] += len(lit)
        cap["lit_at_0"] += int(any(a == 0 for a, _b in lit))
        cap["lit_at_end"] += int(any(b2 == n for _a, b2 in lit))
        cap["lit_has_primary"] += int(any(a <= B.p < b2 for a, b2 in lit))
        cap["lit_w1"] += sum(1 for a, b2 in lit if b2 - a == 1)
    print("EDGES captures", " ".join(f"{k}={v}" for k, v in cap.items()))


def small_suite():
    import blocks as BB
    suite = [(bi.col, bi.primary, bi.limit, bi.name) for bi in BB.exhaustive_suite() + BB.fixed_suite()]
    rng = random.Random(20261224)
    # random real BWTs (single text, cyclic rotations, any p) with long-run structure
    for trial in range(600):
        q = rng.choice([2, 3, 4])
        unit = [rng.randrange(q) for _ in range(rng.randint(1, 6))]
        txt = []
        while len(txt) < rng.randint(20, 300):
            if rng.random() < 0.5:
                txt += [rng.randrange(q)] * rng.randint(1, 30)
            else:
                txt += unit * rng.randint(1, 8)
        col, orig = BB.bwt_last_and_orig(tuple(txt))
        suite.append((col, orig, rng.choice([1, 2, 3, 4, 16]), f"rand{trial}"))
    # purely periodic texts (multi-cycle LF) and random columns (arbitrary multi-cycle permutations)
    for per in ((0, 1), (0, 1, 2), (0, 0, 1), (2, 1, 0, 0), (0, 1, 1, 2, 2, 2)):
        for reps in (3, 5, 8, 13):
            col, orig = BB.bwt_last_and_orig(tuple(per * reps))
            for lim in (1, 2, 3):
                suite.append((col, orig, lim, f"per{per}x{reps}l{lim}"))
    for trial in range(800):
        n = rng.randint(2, 120)
        q = rng.choice([2, 3])
        col = []
        while len(col) < n:
            col += [rng.randrange(q)] * rng.choice([1, 1, 2, 3, 5, 9, 17, 25])
        col = tuple(col[:n])
        suite.append((col, rng.randrange(n), rng.choice([1, 2, 3, 16]), f"col{trial}"))
    return suite


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    if what in ("small", "all"):
        small()
    if what in ("captures", "all"):
        captures()
    if what in ("edges", "all"):
        edges()


# ---------------------------------------------------------------- node-build branch screens (ratios only)
def walk_traces(n, st):
    """Branch outcome sequences of (a) the shipped two walks (domain walk: `x < from` per strip, then the
    image walk: `x < to` per strip, out_scratch_flat.rs:562-623) and (b) a branchy merged row-order walk
    for the PairedArena: per boundary event the stream choice (domain event first?), whether the segment
    before it is non-empty, whether its class differs from the open piece's (emit), and the class bits."""
    ship = []
    x = 0
    for (f, _t, w, _c) in sorted(st):
        ship.append((30, x < f)); x = f + w
    x = 0
    for (_f, t, w, _c) in sorted(st, key=lambda s: s[1]):
        ship.append((31, x < t)); x = t + w
    dev = sorted([(f, 0) for (f, _t, w, _c) in st] + [(f + w, 0) for (f, _t, w, _c) in st])
    iev = sorted([(t, 1) for (_f, t, w, _c) in st] + [(t + w, 1) for (_f, t, w, _c) in st])
    ppl = []
    i = j = 0
    dom = img = 0
    pos = 0
    open_cls = None
    while i < len(dev) or j < len(iev):
        a = dev[i][0] if i < len(dev) else n + 1
        b = iev[j][0] if j < len(iev) else n + 1
        take_d = a <= b
        ppl.append((40, take_d))
        xpos = a if take_d else b
        nonempty = xpos > pos
        ppl.append((41, nonempty))
        if nonempty:
            cls = (dom, img)
            ppl.append((42, cls != open_cls))
            if cls != open_cls:
                ppl.append((43, dom == 1)); ppl.append((44, img == 1))
                open_cls = cls
            pos = xpos
        if take_d:
            dom ^= 1; i += 1
        else:
            img ^= 1; j += 1
    return ship, ppl


def walks():
    from load import blocks, load
    tot = {}
    for b in blocks():
        B = load(b)
        st, _ = strips_of(np.asarray(B.L), B.p, 16)
        ship, ppl = walk_traces(B.n, st)
        r = dict(ns=len(st), ship_br=len(ship), ppl_br=len(ppl), ship_gs=gshare(ship), ppl_gs=gshare(ppl))
        print(f"{b[0]}-b{b[1]}", " ".join(f"{k}={v}" for k, v in r.items()), flush=True)
        for k, v in r.items():
            tot.setdefault(b[0], {}).setdefault(k, 0)
            tot[b[0]][k] += v
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()),
              f"ship_miss/strip={d['ship_gs'] / d['ns']:.3f} ppl_miss/strip={d['ppl_gs'] / d['ns']:.3f}"
              f" extra/strip={(d['ppl_gs'] - d['ship_gs']) / d['ns']:.3f}")


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "walks":
    walks()


# ---------------------------------------------------------------- charged prices (x1 CPU ms, 10t_direct)
def price():
    """Checker's own charge sheet (PRICED; every input printed). Counts: this script's captures runs and the
    233-block census of the Schur-T record (docs/journal/2026-12-23-schur-strip-complement.md: 1,920.1
    removed empty_both steps a block; the PPL interior IET is that record's Schur-T IET, see the check
    file). Prices: vocab/prices.md (branch_miss 3.65, elim_step_l2_prod 6.19, gap node 4.12), map/prices.md
    (BM8/kernel-A ratio 0.5558-0.6116), INV1/induction.md (corrected eliminate 18.2-24.6 ms x1), #3996
    (BM8 (1,1) step removal 9.9 ns VM against a 13.2 ns VM mean), Schur-T timing table (VM, per block:
    Open build 86.62, Open elim 136.66, sweep_contig 32.10, build delta +11.26, elim-only win -26.73;
    distinct: sweep 43.87, build delta +40.90, elim win -31.90)."""
    steps_x1, puts_x1, strips_x1 = 2_668_970, 1_647_746, 755_021
    gaps_x1 = 1_802_974 - strips_x1
    rem_cap = 13_534 / 84_488 * steps_x1
    rem_233 = 1_920.1 * 233
    lo, hi = 18.2, 24.6
    stale_nonput = (32.666 - puts_x1 * 6.99e-6) / steps_x1 * 1e6
    print(f"removed steps x1: captures-scaled {rem_cap:,.0f} ({rem_cap / steps_x1:.2%}); "
          f"233-block census {rem_233:,.0f} ({rem_233 / steps_x1:.2%})")
    print("per removed step (ns): kernel-A x BM8 ratio %.2f-%.2f; stale non-put share %.2f, corrected "
          "%.2f-%.2f; #3996 (1,1) removal ratio on the corrected mean %.2f-%.2f" % (
              6.19 * 0.5558, 6.19 * 0.6116, stale_nonput, stale_nonput * lo / 32.666,
              stale_nonput * hi / 32.666, 9.9 / 13.2 * lo / steps_x1 * 1e6, 9.9 / 13.2 * hi / steps_x1 * 1e6))
    schur_frac = 26.73 / 136.66
    s1 = dict(real=rem_233 * 4.5e-6, lo=rem_233 * 3.4e-6, hi=rem_233 * 6.0e-6,
              opt=schur_frac * hi, stale_opt=schur_frac * 32.666)
    print("S1 eliminate (removed literal steps): realistic %.2f (%.2f-%.2f); optimistic, Schur-T measured "
          "elim fraction %.4f x corrected 24.6: %.2f; at the stale 32.666: %.2f" % (
              s1["real"], s1["lo"], s1["hi"], schur_frac, s1["opt"], s1["stale_opt"]))
    dg = gaps_x1 * (1 - 29_220 / 31_627)
    s2 = dict(real=dg * 4.12e-6 * 0.6, opt=dg * 4.12e-6)
    print("S2 arena (fewer gap-type nodes, x1 %.0f): realistic %.2f, optimistic %.2f; held-out sign is "
          "negative (+4.1%% pieces)" % (dg, s2["real"], s2["opt"]))
    vm_b = 9.819 / (86.62 * 233 / 1000)
    vm_e = (lo / (136.66 * 233 / 1000), hi / (136.66 * 233 / 1000))
    k = dict(inv=2 * strips_x1 * 1.5e-6 + gaps_x1 * 29_220 / 31_627 * 0.3 * 3.65e-6,
             branchy=strips_x1 * 0.914 * 3.65e-6 + 2 * strips_x1 * 1.0e-6,
             schur_b=32.10 * 233 / 1000 * vm_b, schur_e=(32.10 * 233 / 1000 * vm_e[0], 32.10 * 233 / 1000 * vm_e[1]),
             build_b=11.26 * 233 / 1000 * vm_b, floor=2 * strips_x1 * 0.5e-6)
    print("K identification + build: inventor branch-free K1+K2 %.2f; branchy merged walk (gshare +0.914 "
          "miss a strip) %.2f; Schur-T sweep_contig at the build VM->i9 ratio %.3f: %.2f, at the elim ratio "
          "%.3f-%.3f: %.2f-%.2f; Schur-T build delta %.2f; floor %.2f" % (
              k["inv"], k["branchy"], vm_b, k["schur_b"], vm_e[0], vm_e[1], k["schur_e"][0], k["schur_e"][1],
              k["build_b"], k["floor"]))
    k_real, k_lo, k_hi = 3.6, 2.3, 4.9
    real = s1["real"] + s2["real"] - k_real
    rng = (s1["lo"] + s2["real"] - k_hi, s1["hi"] + s2["real"] - k_lo)
    ceil = s1["opt"] + s2["opt"] - k["floor"]
    print("NET master x1: realistic %.2f (range %.2f .. %.2f); ceiling %.2f; stale-price ceiling %.2f; "
          "zero-identification stale upper bound %.2f; bar 10.58" % (
              real, rng[0], rng[1], ceil, s1["stale_opt"] + s2["opt"] - k["floor"], s1["stale_opt"] + s2["opt"]))
    same = (32.10 / 26.73, (32.10 + 11.26) / 26.73, 43.87 / 31.90, (43.87 + 40.90) / 31.90)
    print("Schur-T same-harness: sweep / elim win %.3f, (sweep+build) / elim win %.3f (Wikidata); "
          "distinct %.3f, %.3f" % same)
    k3 = (strips_x1 * 0.5e-6, strips_x1 * 1.0e-6)
    k4 = (0.0, 1_802_974 * 0.5e-6)
    real40 = s1["real"] + 0.56 * s2["real"] - k_real - sum(k3) / 2 - sum(k4) / 2
    ceil40 = s1["opt"] + 0.56 * s2["opt"] - k["floor"] - k3[0] - k4[0]
    print("#3940 head 3e28f5db (retained build): K3 absolute image starts %.2f-%.2f, K4 explicit top links "
          "%.2f-%.2f (0 if ids follow top order), S2 x0.56; NET realistic %.2f, ceiling %.2f" % (
              k3[0], k3[1], k4[0], k4[1], real40, ceil40))
    # held-out (dev captures) against x1 captures, per 8 blocks, at the inventor's per-item prices
    for tag, lit, ns, pieces, gaps, miss, avg in (("x1", 13_534, 21_957, 29_220, 31_627, 9_044 / 13_534,
                                                  56_524 / 84_488),
                                                 ("dev", 17_488, 24_469, 42_542, 40_852, 6_992 / 17_488,
                                                  69_411 / 110_758)):
        s1c = lit * (4.5 - (avg - miss) * 3.65) * 1e-3
        kc = (2 * ns * 1.5 + pieces * 0.3 * 3.65) * 1e-3
        s2c = (gaps - pieces) * 4.12 * 0.6 * 1e-3
        print("captures %s (8 blocks, us): S1 %.1f (removed-step miss %.3f) S2 %.1f K %.1f NET %.1f" % (
            tag, s1c, miss, s2c, kc, s1c + s2c - kc))


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "price":
    price()


# ---------------------------------------------------------------- arena capacity (sentinel included)
def capacity():
    """PPL's arena (sentinel + strips + dgap + igap + literal pieces) against the shipped allocation
    Kernel::nodes_most(ns) = 3ns+3 (endpoint.rs:630, sentinel included) and the PPL worst case 5ns+2."""
    over, worst, blocks_ = 0, (0.0, None), 0
    for col, p, lim, name in small_suite():
        L = np.array(col, dtype=np.int64)
        st, _ = strips_of(L, p, lim)
        runs, _ = sweep(len(L), st)
        used = 1 + len(st) + sum(len(v) for v in runs.values())
        assert used <= 5 * len(st) + 2
        blocks_ += 1
        over += int(used > 3 * len(st) + 3)
        r = used / (3 * len(st) + 3)
        if r > worst[0]:
            worst = (r, (name, len(st), used, 3 * len(st) + 3, 5 * len(st) + 2))
    print(f"CAPACITY small blocks={blocks_} over_3ns+3={over} worst={worst}")
    from load import blocks, load
    for b in blocks():
        B = load(b)
        st, _ = strips_of(np.asarray(B.L), B.p, 16)
        runs, _ = sweep(B.n, st)
        used = 1 + len(st) + sum(len(v) for v in runs.values())
        print(f"CAPACITY {b[0]}-b{b[1]} ns={len(st)} ppl_nodes={used} shipped_alloc={3 * len(st) + 3} "
              f"ratio={used / (3 * len(st) + 3):.3f}")


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "capacity":
    capacity()
