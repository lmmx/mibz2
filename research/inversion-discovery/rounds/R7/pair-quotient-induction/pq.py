#!/usr/bin/env python3
"""R7 pair-quotient-induction: census of Allsup-style pairing on Open's arena (ANALYSIS ONLY; build-free).

Per block (Open's retained set, LIMIT 16, p split out of its thick run; arena = clb.py / dsl.py mirror):
  open     right-end elimination replay with junction typing: every non-self step creates the junction
           (last atom of x, first atom of y); new/dup x {strip-strip, gap}. Checked vs block-costs.tsv.
  scale2   the same replay with every width doubled (an exactly T-compatible arena, T = (2k,2k+1)): the
           trace (case sequence) must be identical (PairQuotient.lean: trace_scale).
  parity   initial-arena parity census: odd widths, odd translations t_u = b_u - a_u.
  T0       global pairing (2k,2k+1): intact pairs = pairs inside a piece with even translation.
  Tphase   Allsup's heuristic (pair_transport/followup/README.md s1): one phase bit per top piece; each
           overlay cell c = bot(u) ∩ top(v) of width >= 2 imposes phi_u xor phi_v = (b_u xor a_v) & 1;
           parity union-find in decreasing cell width. Exact count of intact / interrupted pairs, singletons.
  refined  exact quotient-with-exceptions in interval form: every piece split into maximal runs of intact
           pairs (pair interiors, shared) and exception runs; right-end elimination on the refined arena
           (same map, finer pieces) -> steps, final nodes, bands (final nodes cut at I-axis buckets).
  half     inexact control: widths ceil(w/2) (the naive quotient), replay, first trace divergence.
Usage: pq.py ID ...   (prints one JSON line per block)
"""
import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

COSTS = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        COSTS[int(r["block"])] = r

STRIP, DGAP, IGAP = 1, 2, 3
POS = []   # right-end positions visited by the last replay (rows still to remove after each step)
PRIME = (1 << 61) - 1
BASE = 1_000_003
_rng = np.random.default_rng(12345)
HA = [int(x) for x in _rng.integers(1, PRIME - 1, size=200_000, dtype=np.int64)]


def build_arena(n, p, st, ln, by, LIMIT=16):
    """Open's retained-rank arena (clb.py open_replay / dsl.build_arena_from_strips_rank mirror).
    Returns width[], kind[], byte[] (strip byte or -1), top list, bot list, m, thin_base."""
    pieces = []
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        if w <= LIMIT:
            pieces.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                pieces.append((s, c, p - s, False))
            pieces.append((p, c, 1, True))
            if p + 1 < s + w:
                pieces.append((p + 1, c, s + w - p - 1, False))
        else:
            pieces.append((s, c, w, False))
    thin = np.zeros(256, np.int64)
    for s, c, w, k in pieces:
        if k:
            thin[c] += w
    m = int(thin.sum())
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    kind = [0] + [STRIP] * ns
    byte = [-1] + [s[1] for s in strips]
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); kind.append(DGAP); byte.append(-1); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); kind.append(DGAP); byte.append(-1); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); kind.append(IGAP); byte.append(-1); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); kind.append(IGAP); byte.append(-1); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    return width, kind, byte, top, bot, m, thin_base, len(top_dom)


def replay(width0, kind, top, bot, remove, atoms=None, want_trace=True):
    """kind is indexed by ATOM id (original node id)."""
    """Right-end elimination (clb.py loop, linked lists) removing `remove` rows.
    atoms[u] = atom id of node u's initial word (default u). Returns counts, trace, final top order, widths, first/last."""
    N = len(width0)
    width = list(width0)
    if atoms is None:
        atoms = list(range(N))
    first = list(atoms)
    last = list(atoms)
    hsh = [HA[a] for a in atoms]     # rolling hash of the atom word
    hln = [1] * N                    # atom-word length
    prv = [[0] * N, [0] * N]
    nxt = [[0] * N, [0] * N]
    for side, lst in ((0, top), (1, bot)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    cnt = dict(steps=0, bot_wins=0, top_wins=0, equal=0, self_close=0, near=0)
    trace = []
    POS.clear()
    seen = {}
    jt = dict(ss_new=0, ss_dup=0, gap_new=0, gap_dup=0)
    left = remove
    akind = kind  # kind of an atom = kind of its initial node
    while left > 0:
        xx, yy = prv[0][0], prv[1][0]
        if xx == 0 or yy == 0:
            break
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        cnt["steps"] += 1
        left -= w
        POS.append(left)
        if xx == yy:
            cnt["self_close"] += 1
            if want_trace:
                trace.append(0)
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        if abs(aw - bw) == 1:
            cnt["near"] += 1
        jn = (last[xx], first[yy])
        ss = akind[jn[0]] == STRIP and akind[jn[1]] == STRIP
        if jn in seen:
            seen[jn] += 1
            jt["ss_dup" if ss else "gap_dup"] += 1
        else:
            seen[jn] = 1
            jt["ss_new" if ss else "gap_new"] += 1
        nf, nl = first[xx], last[yy]
        nh = (hsh[xx] * pow(BASE, hln[yy], PRIME) + hsh[yy]) % PRIME
        nln = hln[xx] + hln[yy]
        if aw <= bw:
            hsh[xx], hln[xx] = nh, nln
            pop_tail(xx, 0); insert(yy, xx, 0); first[xx], last[xx] = nf, nl
            if aw == bw:
                cnt["equal"] += 1
                if want_trace:
                    trace.append(3)
                cut(yy, 0); pop_tail(yy, 1)
            else:
                cnt["bot_wins"] += 1
                if want_trace:
                    trace.append(1)
                width[yy] = bw - w
        else:
            cnt["top_wins"] += 1
            if want_trace:
                trace.append(2)
            pop_tail(yy, 1); insert(xx, yy, 1); first[yy], last[yy] = nf, nl
            hsh[yy], hln[yy] = nh, nln
            width[xx] = aw - w
    fin = []
    u = nxt[0][0]
    while u:
        fin.append(u); u = nxt[0][u]
    mult = np.bincount(np.array(list(seen.values()), np.int64)) if seen else np.zeros(1, np.int64)
    return cnt, jt, trace, fin, width, first, last, mult, hsh, prv, nxt


def final_map(fin, width, hsh, prv, nxt, m):
    """per I-row (top coordinate on [0,m)): translation to the D-coordinate and the atom-word hash."""
    # bottom order of final nodes: walk side-1 list from sentinel
    bot = []
    u = nxt[1][0]
    while u:
        bot.append(u); u = nxt[1][u]
    ps, acc = positions(fin, width)
    pb, acc2 = positions(bot, width)
    assert acc == m and acc2 == m and set(bot) == set(fin)
    tr = np.empty(m, np.int64)
    hh = np.empty(m, object)
    for u in fin:
        s0, w0 = ps[u], width[u]
        tr[s0:s0 + w0] = pb[u] - s0
        hh[s0:s0 + w0] = hsh[u]
    return tr, hh


def same_map(fin, wfin, hsh, prv, nxt, finR, wfR, hshR, prvR, nxtR, m):
    t1, h1 = final_map(fin, wfin, hsh, prv, nxt, m)
    t2, h2 = final_map(finR, wfR, hshR, prvR, nxtR, m)
    return bool((t1 == t2).all() and (h1 == h2).all())


def mult_summary(mult):
    k = np.arange(len(mult))
    dups = int(((k - 1).clip(0) * mult).sum())
    d2 = int(mult[2]) if len(mult) > 2 else 0
    return dict(dups=dups, dups_from_mult2=d2, dups_from_mult_ge3=dups - d2, max_mult=int(len(mult) - 1),
                junctions_mult_ge3=int(mult[3:].sum()),
                pairable=int(((k // 2) * mult).sum()))   # an involution on creators shares <= floor(k/2) per class


def positions(order, width):
    pos = {}
    acc = 0
    for u in order:
        pos[u] = acc
        acc += width[u]
    return pos, acc


def bands_of(fin, width, thin_base, m):
    """final nodes (top order on the I-axis [0,m)) cut at byte-bucket starts"""
    W = np.array([width[u] for u in fin], np.int64)
    TS = np.concatenate(([0], np.cumsum(W)[:-1]))
    assert int(W.sum()) == m, (int(W.sum()), m)
    Qu = np.unique(thin_base)
    inner = np.searchsorted(Qu, TS + W - 1, side="right") - np.searchsorted(Qu, TS, side="right")
    return int(len(fin) + inner.sum())


class PUF:
    """parity union-find"""

    def __init__(self, N):
        self.par = list(range(N))
        self.rel = [0] * N  # parity to parent

    def find(self, u):
        path = []
        while self.par[u] != u:
            path.append(u)
            u = self.par[u]
        root = u
        # compress
        acc = 0
        for v in reversed(path):
            acc ^= self.rel[v]
            self.rel[v] = acc
            self.par[v] = root
        return root

    def parity(self, u):
        self.find(u)
        return self.rel[u] if self.par[u] != u else 0

    def union(self, u, v, p):
        """impose phi_u xor phi_v = p; returns True if satisfied (or merged), False if violated"""
        ru, rv = self.find(u), self.find(v)
        pu, pv = self.parity(u), self.parity(v)
        if ru == rv:
            return (pu ^ pv) == p
        self.par[ru] = rv
        self.rel[ru] = pu ^ pv ^ p
        return True


def cells(top, bot, width):
    """overlay cells of the top and bottom partitions of [0,M): arrays (start, end, u_bot, v_top)"""
    pa, M = positions(top, width)
    pb, M2 = positions(bot, width)
    assert M == M2
    ta = np.array([pa[u] for u in top], np.int64)
    tb = np.array([pb[u] for u in bot], np.int64)
    bnd = np.unique(np.concatenate((ta, tb, [M])))
    cs, ce = bnd[:-1], bnd[1:]
    topv = np.array(top, np.int64)[np.searchsorted(ta, cs, side="right") - 1]
    botu = np.array(bot, np.int64)[np.searchsorted(tb, cs, side="right") - 1]
    return cs, ce, botu, topv, pa, pb, M


def pair_census(top, bot, width, phase_mode):
    """phase_mode 'T0': global pairing (phi_u = a_u & 1); 'heur': Allsup's union-find heuristic.
    Returns phases, per-node intact pair index intervals, counts."""
    N = len(width)
    cs, ce, botu, topv, pa, pb, M = cells(top, bot, width)
    a = np.zeros(N, np.int64); b = np.zeros(N, np.int64)
    for u in top:
        a[u] = pa[u]
    for u in bot:
        b[u] = pb[u]
    w = np.array(width, np.int64)
    if phase_mode == "T0":
        phi = (a & 1).astype(np.int64)   # pairs start at even absolute positions
        viol = None
        ncons = 0
    else:
        cw = ce - cs
        par = ((b[botu] ^ a[topv]) & 1).astype(np.int64)
        sel = np.flatnonzero(cw >= 2)
        order = sel[np.lexsort((cs[sel], -cw[sel]))]
        uf = PUF(N)
        viol = 0
        for k in order.tolist():
            if not uf.union(int(botu[k]), int(topv[k]), int(par[k])):
                viol += 1
        ncons = len(order)
        phi = np.zeros(N, np.int64)
        for u in top:
            phi[u] = uf.parity(u)
    P = np.maximum(0, (w - phi) // 2)   # pairs of u inside top(u)
    P[0] = 0
    # intact pairs per cell: u = botu (source), image pairs start at b_u + phi_u + 2i
    base = b[botu] + phi[botu]
    cons = ((base - a[topv] - phi[topv]) & 1) == 0
    i_lo = np.maximum(0, -((base - cs) // 2))          # ceil((cs-base)/2)
    i_hi = np.minimum(P[botu] - 1, (ce - base - 2) // 2)
    cnt = np.where(cons, np.maximum(0, i_hi - i_lo + 1), 0)
    intact = int(cnt.sum())
    totalP = int(P[1:].sum())
    singles = int((w[1:] - 2 * P[1:]).sum())
    # per-node intact index intervals (sorted by cell start within bot(u) = image order)
    ivs = {}
    nz = np.flatnonzero(cnt > 0)
    for k in nz.tolist():
        u = int(botu[k])
        ivs.setdefault(u, []).append((int(max(i_lo[k], 0)), int(i_hi[k])))
    return dict(phi=phi, P=P, ivs=ivs, intact=intact, pairs=totalP, interrupted=totalP - intact,
                singletons=singles, cells=int(len(cs)), cells_ge2=int((ce - cs >= 2).sum()),
                constraints=ncons, violated=viol)


def refine(top, bot, width, kind, pc):
    """split every node into maximal runs of intact pairs and exception runs (top-interval offsets)."""
    N = len(width)
    phi, P, ivs = pc["phi"], pc["P"], pc["ivs"]
    sub = {}          # u -> list of new ids in offset order
    nwidth = [0]
    nkind = [0]
    natom = [0]
    exc_runs = 0
    pair_runs = 0
    for u in range(1, N):
        wu = width[u]
        marks = []    # (start_offset, end_offset, is_pair)
        merged = []
        for lo, hi in sorted(ivs.get(u, [])):
            if merged and lo <= merged[-1][1] + 1:
                merged[-1][1] = max(merged[-1][1], hi)
            else:
                merged.append([lo, hi])
        off = 0
        for lo, hi in merged:
            s = int(phi[u]) + 2 * lo
            e = int(phi[u]) + 2 * hi + 2
            if s > off:
                marks.append((off, s, False))
            marks.append((s, e, True))
            off = e
        if off < wu:
            marks.append((off, wu, False))
        ids = []
        for s, e, isp in marks:
            nwidth.append(e - s); nkind.append(kind[u]); natom.append(u)
            ids.append(len(nwidth) - 1)
            if isp:
                pair_runs += 1
            else:
                exc_runs += 1
        sub[u] = ids
    ntop = [v for u in top for v in sub[u]]
    nbot = [v for u in bot for v in sub[u]]
    return nwidth, nkind, natom, ntop, nbot, pair_runs, exc_runs


def run_block(i):
    t0 = time.time()
    b = B.load(i)
    n = b.n
    st, ln, by = b.runs()
    width, kind, byte, top, bot, m, thin_base, ntopdom = build_arena(n, b.p, st, ln, by)
    N = len(width)
    c = COSTS[i]
    out = dict(id=i, n=n, m=m, r=int(len(st)), strips=int(sum(1 for k in kind if k == STRIP)),
               init_nodes=N - 1)
    # --- Open replay
    cnt, jt, trace, fin, wfin, first, last, mult, hsh, prvO, nxtO = replay(width, kind, top, bot, n)
    pos_open = set(POS)
    out["open"] = dict(**cnt, **jt, final_nodes=len(fin), bands=bands_of(fin, wfin, thin_base, m),
                       dup_mult_hist=mult.tolist()[:8], **{"mult_" + k: v for k, v in mult_summary(mult).items()})
    out["open"]["costmap_ok"] = (cnt["steps"] == int(c["steps"]) and len(fin) == int(c["final_nodes"])
                                 and cnt["bot_wins"] == int(c["bot_wins"]) and cnt["top_wins"] == int(c["top_wins"])
                                 and cnt["equal"] == int(c["equal"]) and out["open"]["bands"] == int(c["bands"]))
    fk = sorted(set((kind[first[u]], kind[last[u]]) for u in fin))
    out["open"]["final_first_last_kinds"] = fk
    out["open"]["d2"] = jt["ss_new"] + jt["gap_new"]
    out["open"]["dSS"] = jt["ss_new"]
    # --- exact double (T0-compatible): trace identity
    w2 = [2 * x for x in width]
    cnt2, jt2, trace2, fin2, wfin2, _, _, _, _, _, _ = replay(w2, kind, top, bot, 2 * n)
    out["scale2"] = dict(steps=cnt2["steps"], trace_identical=(trace2 == trace), final_nodes=len(fin2),
                         final_widths_doubled=all(wfin2[u] == 2 * wfin[u] for u in fin2) and fin2 == fin)
    # --- parity census of the initial arena
    pa, M = positions(top, width)
    pb, _ = positions(bot, width)
    W = np.array(width[1:], np.int64)
    A = np.array([pa[u] for u in range(1, N)], np.int64)
    Bp = np.array([pb[u] for u in range(1, N)], np.int64)
    K = np.array(kind[1:], np.int64)
    oddt = ((Bp - A) & 1) == 1
    out["parity"] = dict(M=M, odd_width=int((W & 1).sum()), odd_translation=int(oddt.sum()),
                         rows_in_odd_translation=int(W[oddt].sum()),
                         strips_odd_width=int(((W & 1) == 1)[K == STRIP].sum()),
                         strips_odd_translation=int(oddt[K == STRIP].sum()))
    # --- pairings
    for mode in ("T0", "heur"):
        pc = pair_census(top, bot, width, mode)
        rec = {k: v for k, v in pc.items() if k not in ("phi", "P", "ivs")}
        if mode == "heur":
            nwidth, nkind, natom, ntop, nbot, pruns, eruns = refine(top, bot, width, kind, pc)
            assert sum(nwidth) == sum(width)
            # remove = rows of the dom region (n), same as Open: refined arena represents the same map
            cR, jR, trR, finR, wfR, firstR, lastR, multR, hshR, prvR, nxtR = replay(nwidth, kind, ntop, nbot, n,
                                                                  atoms=natom, want_trace=False)
            rec["refined_positions_superset"] = pos_open <= set(POS)
            rec["refined_map_equal_open"] = same_map(fin, wfin, hsh, prvO, nxtO, finR, wfR, hshR, prvR, nxtR, m)
            fkR = sorted(set((kind[firstR[u]], kind[lastR[u]]) for u in finR))
            # final node atom words must start with an I-gap atom and end with a D-gap atom
            rec["refined"] = dict(nodes=len(nwidth) - 1, pair_runs=pruns, exc_runs=eruns, **cR, **jR,
                                  final_nodes=len(finR), bands=bands_of(finR, wfR, thin_base, m),
                                  final_first_last_kinds=fkR, dup_mult_hist=multR.tolist()[:8],
                                  **{"mult_" + k: v for k, v in mult_summary(multR).items()})
            # variant: split only at singleton rows (every pair inside a node kept as one run)
            pc_s = dict(pc)
            pc_s["ivs"] = {u: [(0, int(pc["P"][u]) - 1)] for u in range(1, N) if pc["P"][u] > 0}
            nwidth, nkind, natom, ntop, nbot, pruns, eruns = refine(top, bot, width, kind, pc_s)
            cS, jS, _, finS, wfS, _, _, multS, hshS, prvS, nxtS = replay(nwidth, kind, ntop, nbot, n,
                                                                         atoms=natom, want_trace=False)
            sup_s = pos_open <= set(POS)
            rec["refined_singletons_only"] = dict(nodes=len(nwidth) - 1, pair_runs=pruns, exc_runs=eruns,
                                                  steps=cS["steps"], **jS, final_nodes=len(finS),
                                                  bands=bands_of(finS, wfS, thin_base, m),
                                                  positions_superset=sup_s,
                                                  map_equal_open=same_map(fin, wfin, hsh, prvO, nxtO, finS, wfS,
                                                                          hshS, prvS, nxtS, m))
        out[mode] = rec
    # --- naive half widths (inexact control)
    wh = [0] + [(x + 1) // 2 for x in width[1:]]
    remove_h = sum(wh[u] for u in top[len(top) - ntopdom:])
    ch, jh, trh, finh, wfh, _, _, _, _, _, _ = replay(wh, kind, top, bot, remove_h)
    div = next((k for k in range(min(len(trh), len(trace))) if trh[k] != trace[k]), None)
    out["half"] = dict(steps=ch["steps"], first_divergence=div, trace_identical=(trh == trace),
                       final_nodes=len(finh), final_width=int(sum(wfh[u] for u in finh)),
                       m_half_top=int(sum(wh[u] for u in top[:len(top) - ntopdom])))
    out["secs"] = round(time.time() - t0, 2)
    return out


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(run_block(i)), flush=True)
