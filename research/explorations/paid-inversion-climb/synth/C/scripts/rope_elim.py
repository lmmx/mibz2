#!/usr/bin/env python3
"""rope_elim.py (C / b-seed-dyn-rope-elim-fused-sealwire): build-free replay of the shipped Open arena +
right-end elimination (BM8 semantics: out_scratch_flat.rs:487-640 node build, :2060
eliminate_narrow_bm8_avx2, :706-870 seal) on the 16 shared captures, with every nonempty join ALSO
recorded as a rope node (left handle, right handle). It answers the pick's kill-first questions:

  * how many expansion visits a rope seal needs, against the 1,647,746 x1 puts it removes,
    for a pure rope (atoms are leaves) and for hybrid ropes (joins kept flat below a cut);
  * how the joins split into the BM8 inline 32-byte path, the cold path and empty forwards;
  * whether rope expansion is exact: every band word (node word ++ thin byte) is expanded from its
    rope and compared byte for byte with the flat tape word, and the width-weighted multiset of band
    words is compared with the captures' independent return words (walk-derived, B.wlen/B.off).

Production counts for the 8 x1 blocks are compared with research/cost-map/results/block-costs.tsv
(init_nodes, final_nodes, steps, puts, put_bytes, self_close, bot_wins, top_wins, equal, bands,
bands_long). Output: one line per block and scripts/out/rope_elim.json (per block and pooled).

    python3 rope_elim.py              # all 16 captures, about 1-2 minutes
    python3 rope_elim.py x1-b1        # one block

Pins: decoder origin/master 10ffe9de12b6 (semantics), captures per ../../../captures/MANIFEST.json.
"""
import json
import sys
from collections import Counter
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
INLINE = 16        # seal: a node word shorter than INLINE is sealed inline, else LONG
BM8_INLINE = 32    # eliminate_narrow_bm8_avx2: inline join iff m <= 32 and n <= 32
CUTS = (16, 32, 64, 128)


def arena(B):
    """Shipped node build (as INV1/scripts/elimsim.py). Node 0 sentinel, 1..ns strips in L order,
    then domain gaps, then image gaps. Words are handles: 0 empty, 1..256 atoms (byte + 1)."""
    st = [tuple(int(v) for v in r) for r in B.strips]
    ns, n = len(st), B.n
    prev, nxt, width, word = [[0], [0]], [[0], [0]], [0], [0]

    def node(w, wd):
        prev[0].append(0); prev[1].append(0); nxt[0].append(0); nxt[1].append(0)
        width.append(w); word.append(wd)
        return len(width) - 1

    for (_f, _t, w, c) in st:
        node(w, c + 1)
    order = [[0, 0], [0, 0]]
    terminals = [[0, 0], [0, 0]]

    def append_to(lst, i, side):
        if lst[1] == 0:
            lst[0] = i
        else:
            nxt[side][lst[1]] = i
        prev[side][i] = lst[1]
        lst[1] = i

    x = 0
    for i, (f, _t, w, _c) in enumerate(st):
        if x < f:
            g = node(f - x, 0)
            append_to(order[0], g, 0); append_to(terminals[1], g, 1)
        append_to(order[0], i + 1, 0)
        x = f + w
    if x < n:
        g = node(n - x, 0)
        append_to(order[0], g, 0); append_to(terminals[1], g, 1)
    image_order = sorted(range(ns), key=lambda i: (st[i][3], i))
    x = 0
    for i in image_order:
        _f, t, w, _c = st[i]
        if x < t:
            g = node(t - x, 0)
            append_to(order[1], g, 1); append_to(terminals[0], g, 0)
        append_to(order[1], i + 1, 1)
        x = t + w
    if x < n:
        g = node(n - x, 0)
        append_to(order[1], g, 1); append_to(terminals[0], g, 0)
    for side in (0, 1):
        p = 0
        for (h, t) in (terminals[side], order[side]):
            if t == 0:
                continue
            nxt[side][p] = h
            prev[side][h] = p
            p = t
        nxt[side][p] = 0
        prev[side][0] = p
    return prev, nxt, width, word, ns


class Ropes:
    """Join DAG: handle h > 256 is join h with children (L[h], R[h]) and length N[h]; the flat tape
    bytes of every handle are kept in F for the exactness check (tape semantics of FlatSlice::put)."""

    def __init__(self):
        self.L = {}; self.R = {}; self.N = {}; self.F = {}; self.cold = {}
        self.next = 257

    def length(self, h):
        return 0 if h == 0 else (1 if h <= 256 else self.N[h])

    def flat(self, h):
        return b"" if h == 0 else (bytes([h - 1]) if h <= 256 else self.F[h])

    def join(self, x, y):
        h = self.next; self.next += 1
        self.L[h], self.R[h] = x, y
        self.N[h] = self.length(x) + self.length(y)
        self.F[h] = self.flat(x) + self.flat(y)
        return h

    def expand(self, h, out):
        """Iterative left-to-right expansion of the rope alone (never reads F)."""
        stack = [h]
        while stack:
            u = stack.pop()
            if u == 0:
                continue
            if u <= 256:
                out.append(u - 1)
            else:
                stack.append(self.R[u]); stack.append(self.L[u])
        return out


def eliminate(prev, nxt, width, word, n, R, census):
    """eliminate_narrow_bm8_avx2 semantics on handles; every nonempty join becomes a rope node."""
    left = n
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]
    wx, wy = word[x], word[y]
    c = census
    while left:
        w = min(aw, bw)
        assert 0 < w <= left
        left -= w
        c["steps"] += 1
        if x == y:
            c["self_close"] += 1
            px, py = prev[0][x], prev[1][x]
            nxt[0][px] = 0; nxt[1][py] = 0
            x, y = px, py
            aw, bw = width[x], width[y]
            wx, wy = word[x], word[y]
            continue
        bs = c.get("_branches")
        if bs is not None:
            bs.append((1, wx == 0))
            if wx != 0:
                bs.append((2, wy == 0))
        if wx == 0:
            wd = wy; c["fwd_x_empty"] += 1
        elif wy == 0:
            wd = wx; c["fwd_y_empty"] += 1
        else:
            lx, ly = R.length(wx), R.length(wy)
            if bs is not None:
                bs.append((3, lx <= BM8_INLINE and ly <= BM8_INLINE))
            wd = R.join(wx, wy)
            R.cold[wd] = not (lx <= BM8_INLINE and ly <= BM8_INLINE)
            c["puts"] += 1
            c["put_bytes"] += lx + ly
            if lx <= BM8_INLINE and ly <= BM8_INLINE:
                c["inline_puts"] += 1; c["inline_bytes"] += lx + ly
            else:
                c["cold_puts"] += 1; c["cold_bytes"] += lx + ly
        if bs is not None:
            bs.append((4, aw < bw))
            if aw >= bw:
                bs.append((5, aw > bw))
        if aw < bw:
            c["bot_wins"] += 1
            px = prev[0][x]
            nxt[0][px] = 0
            ny = nxt[0][y]
            prev[0][x] = y; nxt[0][x] = ny; nxt[0][y] = x
            if ny:
                prev[0][ny] = x
            width[x] = aw; word[x] = wd
            bw -= aw
            if ny == 0:
                wx = wd
            else:
                x = px
                aw, wx = width[x], word[x]
        elif aw > bw:
            c["top_wins"] += 1
            py = prev[1][y]
            nxt[1][py] = 0
            nx = nxt[1][x]
            prev[1][y] = x; nxt[1][y] = nx; nxt[1][x] = y
            if nx:
                prev[1][nx] = y
            width[y] = bw; word[y] = wd
            aw -= bw
            if nx == 0:
                wy = wd
            else:
                y = py
                bw, wy = width[y], word[y]
        else:
            c["equal"] += 1
            px = prev[0][x]
            nxt[0][px] = 0
            py0, ny0 = prev[0][y], nxt[0][y]
            prev[0][x] = py0; nxt[0][x] = ny0; nxt[0][py0] = x
            if ny0:
                prev[0][ny0] = x
            py1 = prev[1][y]
            nxt[1][py1] = 0
            width[x] = aw; word[x] = wd
            if ny0 == 0:
                wx = wd
            else:
                x = px
                aw, wx = width[x], word[x]
            y = py1
            bw, wy = width[y], word[y]
    prev[0][0] = x; prev[1][0] = y
    if x:
        width[x] = aw
    if y:
        width[y] = bw


def visits(R, h, flat_pred, memo):
    """DFS node visits to expand handle h when joins satisfying flat_pred(h) are flat leaves:
    returns (visits, leaves). Atoms and flat joins are 1 visit / 1 leaf; a rope node is 1 visit
    plus its children."""
    if h == 0:
        return (0, 0)
    if h <= 256 or flat_pred(h):
        return (1, 1)
    r = memo.get(h)
    if r is None:
        a = visits(R, R.L[h], flat_pred, memo)
        b = visits(R, R.R[h], flat_pred, memo)
        r = (1 + a[0] + b[0], a[1] + b[1])
        memo[h] = r
    return r


def reach(R, roots, flat_pred):
    """Distinct rope (non-flat) nodes reachable from the roots, and the flat leaves among them."""
    seen, leaves, stack = set(), set(), list(roots)
    while stack:
        u = stack.pop()
        if u <= 256:
            continue
        if flat_pred(u):
            leaves.add(u)
            continue
        if u in seen:
            continue
        seen.add(u)
        stack.append(R.L[u]); stack.append(R.R[u])
    return len(seen), len(leaves)


def memo_seal(R, bands, hist_bits=14):
    """Strongest rope body: every join is a rope node; the seal materialises each band word once, in
    seal order, and memoises every expanded node's location (a later reference copies it contiguously,
    like a back-reference into the spelling). Returns event counts and a gshare simulation (global history
    hist_bits, 2-bit counters) of the data-dependent child-type branches (atom? then memoised?)."""
    memo = set()
    ev = Counter()
    tbl = [1] * (1 << hist_bits)
    st = {"ghr": 0, "miss": 0, "br": 0}
    mask = (1 << hist_bits) - 1

    def predict(pc, taken):
        i = (st["ghr"] ^ (pc * 0x9E3779B1)) & mask
        if (tbl[i] >= 2) != taken:
            st["miss"] += 1
        st["br"] += 1
        tbl[i] = min(3, tbl[i] + 1) if taken else max(0, tbl[i] - 1)
        st["ghr"] = ((st["ghr"] << 1) | int(taken)) & mask

    def bucket(L_):
        return "le32" if L_ <= 32 else ("le64" if L_ <= 64 else "gt64")

    def expand(u, depth):
        ev["visit"] += 1
        ev["max_depth"] = max(ev["max_depth"], depth)
        for side, ch in ((0, R.L[u]), (1, R.R[u])):
            is_atom = ch <= 256
            predict(2 * side, is_atom)
            if is_atom:
                ev["atom"] += 1
                continue
            hit = ch in memo
            predict(2 * side + 1, hit)
            if hit:
                ev["copy"] += 1; ev["copy_" + bucket(R.N[ch])] += 1; ev["copy_bytes"] += R.N[ch]
                continue
            ev["recurse"] += 1
            expand(ch, depth + 1)
        memo.add(u)

    for _n, _w, h, _a in bands:
        if h == 0:
            ev["root_literal"] += 1
            continue
        if h <= 256:
            ev["root_atom"] += 1
            continue
        hit = h in memo
        predict(4, hit)
        if hit:
            ev["root_copy"] += 1; ev["root_copy_bytes"] += R.N[h]
            continue
        ev["root_expand"] += 1
        expand(h, 1)
    ev["branches"] = st["br"]
    ev["mispredicts"] = st["miss"]
    ev["expanded_all"] = int(len(memo) == len(R.N))
    return dict(ev)


def predict_stream(stream, hist_bits, table_bits):
    """gshare (global history hist_bits, 2^table_bits 2-bit counters, index = pc hash xor history) on the
    elimination's branch stream in program order; returns mispredicts per branch pc. Cachegrind/callgrind's
    simulator is of this family (16,384 counters, address xor recent global outcomes)."""
    tbl = bytearray([1]) * (1 << table_bits)
    tmask = (1 << table_bits) - 1
    hmask = (1 << hist_bits) - 1
    ghr = 0
    miss = Counter()
    for pc, t in stream:
        i = ((pc * 0x9E3779B1) ^ ghr) & tmask
        if (tbl[i] >= 2) != t:
            miss[pc] += 1
        tbl[i] = min(3, tbl[i] + 1) if t else max(0, tbl[i] - 1)
        ghr = ((ghr << 1) | int(t)) & hmask
    return miss


def oracle_stream(stream, k):
    """Context-majority bound: for each (pc, last k outcomes) context, mispredicts if every occurrence were
    predicted by that context's majority outcome (trained on the same data: optimistic for any predictor
    that uses only k bits of global history)."""
    cnt = {}
    ghr = 0
    hmask = (1 << k) - 1
    for pc, t in stream:
        key = (pc, ghr)
        a = cnt.get(key)
        if a is None:
            a = cnt[key] = [0, 0]
        a[int(t)] += 1
        ghr = ((ghr << 1) | int(t)) & hmask
    miss = Counter()
    for (pc, _h), (f, t) in cnt.items():
        miss[pc] += min(f, t)
    return miss


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


def run_block(b):
    sys.setrecursionlimit(100000)
    B = load(b)
    prev, nxt, width, word, ns = arena(B)
    init_nodes = len(width) - 1
    keys = ("steps self_close bot_wins top_wins equal fwd_x_empty fwd_y_empty puts put_bytes "
            "inline_puts inline_bytes cold_puts cold_bytes").split()
    c = {k: 0 for k in keys}
    c["_branches"] = []
    R = Ropes()
    eliminate(prev, nxt, width, word, B.n, R, c)
    branch_stream = c.pop("_branches")
    # final pieces: side-0 list from the head (the seal's order)
    fin, i = [], nxt[0][0]
    while i:
        fin.append((i, width[i], word[i]))
        i = nxt[0][i]
    m = int(B.meta["m"])
    assert sum(wd for _i, wd, _h in fin) == m
    # bands: refine the pieces by the thin-byte partition of retained ranks (seal :723-870)
    thin = np.bincount(np.asarray(B.L)[np.asarray(B.thin)], minlength=256).tolist()
    bands = []  # (node id, width, handle, byte a)
    j, in_node, k = 0, 0, 0
    for a in range(256):
        end = k + thin[a]
        while k < end:
            nid, nw, h = fin[j]
            wd = min(end - k, nw - in_node)
            bands.append((nid, wd, h, a))
            in_node += wd; k += wd
            if in_node == nw:
                j += 1; in_node = 0
    assert j == len(fin)
    # exactness: rope expansion == flat tape word for every final node; band words vs return words
    exp_ok = True
    for _nid, _w, h in fin:
        if bytes(R.expand(h, bytearray())) != R.flat(h):
            exp_ok = False
            break
    text = np.asarray(B.text).tobytes()
    tt = text + text
    off = np.asarray(B.off).tolist(); wl = np.asarray(B.wlen).tolist()
    ret = Counter(tt[o + 1:o + w + 1] for o, w in zip(off, wl))
    got = Counter()
    for _nid, wd, h, a in bands:
        got[R.flat(h) + bytes([a])] += wd
    words_ok = ret == got
    mass_ok = sum(wd * (R.length(h) + 1) for _n, wd, h, _a in bands) == B.n
    # rope counts
    out = dict(block=f"{b[0]}-b{b[1]}", tag=b[0], n=B.n, m=m, ns=ns, init_nodes=init_nodes,
               final_nodes=len(fin), bands=len(bands), **c,
               exact_rope_expansion=exp_ok, exact_band_words=words_ok, mass_ok=mass_ok)
    blen = [R.length(h) for _n, _w, h, _a in bands]
    out["bands_long"] = sum(1 for L_ in blen if L_ >= INLINE)
    out["bands_short"] = sum(1 for L_ in blen if 0 < L_ < INLINE)
    out["bands_literal"] = sum(1 for L_ in blen if L_ == 0)
    out["band_word_bytes"] = sum(blen)                       # node-word bytes the seal reads, per band
    out["long_band_bytes"] = sum(L_ for L_ in blen if L_ >= INLINE)
    out["final_node_word_bytes"] = sum(R.length(h) for _i, _w, h in fin)
    out["tape_amplification"] = c["put_bytes"] / max(1, out["band_word_bytes"])
    roots_all = [h for _n, _w, h, _a in bands if h > 256]
    roots_long = [h for _n, _w, h, _a in bands if R.length(h) >= INLINE]
    rules = {"pure": lambda h: False}
    for K in CUTS:
        rules[f"len<={K}"] = (lambda K: (lambda h: R.N[h] <= K))(K)
        rules[f"ops<={K}"] = (lambda K: (lambda h: R.length(R.L[h]) <= K and R.length(R.R[h]) <= K))(K)
    rv = {}
    for name, pred in rules.items():
        memo = {}
        v_all = [visits(R, h, pred, memo) for h in roots_all]
        v_long = [visits(R, h, pred, memo) for h in roots_long]
        rope_nodes = sum(1 for h in R.N if not pred(h))
        flat_joins = len(R.N) - rope_nodes
        flat_bytes = sum(R.N[h] for h in R.N if pred(h))
        rr, rl = reach(R, roots_all, pred)
        rope_ids = [h for h in R.N if not pred(h)]
        v_root = [visits(R, h, pred, memo) for h in roots_all if not pred(h)]
        rv[name] = dict(
            rope_from_inline=sum(1 for h in rope_ids if not R.cold[h]),
            rope_from_cold=sum(1 for h in rope_ids if R.cold[h]),
            rope_bytes_from_inline=sum(R.N[h] for h in rope_ids if not R.cold[h]),
            rope_bytes_from_cold=sum(R.N[h] for h in rope_ids if R.cold[h]),
            visits_rope_root_bands=sum(v for v, _l in v_root), leaves_rope_root_bands=sum(lv for _v, lv in v_root),
            rope_nodes=rope_nodes, flat_joins=flat_joins, flat_tape_bytes=flat_bytes,
            # per-band expansion (the seal visits each band; a node split by a byte boundary twice)
            visits_all_bands=sum(v for v, _l in v_all), leaves_all_bands=sum(lv for _v, lv in v_all),
            visits_long_bands=sum(v for v, _l in v_long), leaves_long_bands=sum(lv for _v, lv in v_long),
            # rope roots among bands (bands whose word is a rope node, not flat or atom)
            rope_root_bands=sum(1 for h in roots_all if not pred(h)),
            reachable_rope_nodes=rr, reachable_flat_leaves=rl)
    out["rules"] = rv
    # Design-independent bound. paths(v) = occurrences of join v in the full expansion of all band words
    # (a rope node must be visited once per root path, since a rope child forces rope ancestors in any
    # down-closed flat set). g(v) = the shipped put work v removes at atlas prices (pre-BM8 FlatSlice::put:
    # 5.55 ns inline, 13.8 ns cold, 0.095 ns/B). Relaxed optimum over all rope/flat choices, leaf costs
    # dropped: UB = sum_v max(0, g(v) - 0.205 (node store) - 0.67 x paths(v) (L1 MLP hop floor)).
    cnt = Counter()
    for _n, _w, h, _a in bands:
        if h > 256:
            cnt[h] += 1
    ub = 0.0
    ub_nodes = 0
    ubg_atlas_terms = []
    for v in sorted(R.N, reverse=True):
        c = cnt.get(v, 0)
        for ch in (R.L[v], R.R[v]):
            if ch > 256:
                cnt[ch] += c
        g = (13.8 if R.cold[v] else 5.55) + 0.095 * R.N[v]
        gain = g - 0.205 - 0.67 * c
        if gain > 0:
            ub += gain; ub_nodes += 1
        # any design (a flat consumer may expand rope operands once at its own creation): every join has
        # >= 1 consumer event, which pays >= one L1 MLP visit (0.67) + one extra copy op (0.205)
        ubg_atlas_terms.append(max(0.0, g - 0.205 - 0.875))
    out["memo_seal"] = memo_seal(R, bands)
    names = {1: "fwd_x", 2: "fwd_y", 3: "inline", 4: "aw_lt_bw", 5: "aw_gt_bw"}
    pred = {}
    for label, fn in (("gshare14", lambda st: predict_stream(st, 14, 14)),
                      ("gshare18_h24", lambda st: predict_stream(st, 24, 18)),
                      ("oracle_h12", lambda st: oracle_stream(st, 12)),
                      ("oracle_h20", lambda st: oracle_stream(st, 20))):
        mm = fn(branch_stream)
        pred[label] = {names[pc]: mm.get(pc, 0) for pc in names}
    pred["executed"] = {names[pc]: sum(1 for q, _t in branch_stream if q == pc) for pc in names}
    out["branch_sim"] = pred
    out["ub_any_rope_ns"] = ub
    out["ub_general_atlas_ns"] = sum(ubg_atlas_terms)
    out["ub_positive_nodes"] = ub_nodes
    out["paths_total"] = sum(cnt.values())
    out["paths_zero_nodes"] = sum(1 for v in R.N if cnt.get(v, 0) == 0)
    return out


def main():
    C = costs()
    sel = sys.argv[1:]
    res = []
    for b in blocks():
        name = f"{b[0]}-b{b[1]}"
        if sel and name not in sel:
            continue
        r = run_block(b)
        chk = ""
        if b[0] == "x1":
            cc = C[b[1]]
            bad = [(k, r[k], int(cc[k])) for k in ("init_nodes", "final_nodes", "steps", "puts", "put_bytes",
                                                    "self_close", "bot_wins", "top_wins", "equal", "bands",
                                                    "bands_long") if r[k] != int(cc[k])]
            r["production_match"] = not bad
            chk = "production exact" if not bad else f"MISMATCH {bad}"
        p = r["rules"]["pure"]; h32 = r["rules"]["ops<=32"]
        print(f"{name}: steps {r['steps']} puts {r['puts']} (inline {r['inline_puts']} cold {r['cold_puts']}) "
              f"put_bytes {r['put_bytes']} bands {r['bands']} long {r['bands_long']} word_bytes "
              f"{r['band_word_bytes']} | pure visits {p['visits_all_bands']} | ops<=32 rope {h32['rope_nodes']} "
              f"visits {h32['visits_all_bands']} leaves {h32['leaves_all_bands']} | exact "
              f"{r['exact_rope_expansion']}/{r['exact_band_words']}/{r['mass_ok']} | {chk}", flush=True)
        res.append(r)
    pooled = {}
    for tag in ("x1", "dev"):
        rs = [r for r in res if r["tag"] == tag]
        if not rs:
            continue
        agg = {}
        for k, v in rs[0].items():
            if isinstance(v, (int, float)) and not isinstance(v, bool):
                agg[k] = sum(r[k] for r in rs)
        agg["rules"] = {name: {k: sum(r["rules"][name][k] for r in rs) for k in rs[0]["rules"][name]}
                        for name in rs[0]["rules"]}
        keys_ms = sorted({k for r in rs for k in r["memo_seal"]})
        agg["memo_seal"] = {k: (max if k == "max_depth" else sum)(r["memo_seal"].get(k, 0) for r in rs)
                            for k in keys_ms}
        agg["memo_seal"]["expanded_all"] = int(all(r["memo_seal"]["expanded_all"] for r in rs))
        agg["branch_sim"] = {lab: {k: sum(r["branch_sim"][lab][k] for r in rs) for k in rs[0]["branch_sim"][lab]}
                             for lab in rs[0]["branch_sim"]}
        pooled[tag] = agg
    (HERE / "out").mkdir(exist_ok=True)
    if not sel:
        (HERE / "out/rope_elim.json").write_text(json.dumps({"blocks": res, "pooled": pooled}, indent=1) + "\n")
    for tag, agg in pooled.items():
        print(f"pooled {tag}: steps {agg['steps']} puts {agg['puts']} put_bytes {agg['put_bytes']} "
              f"bands {agg['bands']} band_word_bytes {agg['band_word_bytes']} | any-rope UB "
              f"{agg['ub_any_rope_ns'] / 1e6:.4f} ms ({agg['ub_positive_nodes']} nodes with positive gain) "
              f"paths {agg['paths_total']} unreferenced joins {agg['paths_zero_nodes']}")
        print(f"  memo_seal: {agg['memo_seal']}")
        for lab, mm in agg["branch_sim"].items():
            print(f"  branch_sim {lab}: {mm} | forwarding per step "
                  f"{(mm['fwd_x'] + mm['fwd_y']) / agg['steps']:.4f}")
        for name, rv in agg["rules"].items():
            print(f"  {name:9s} rope_nodes {rv['rope_nodes']:8d} flat_bytes {rv['flat_tape_bytes']:9d} "
                  f"visits(all bands) {rv['visits_all_bands']:9d} leaves {rv['leaves_all_bands']:9d} "
                  f"visits(long) {rv['visits_long_bands']:9d} rope-root bands {rv['rope_root_bands']:7d} "
                  f"reach {rv['reachable_rope_nodes']:8d}")


if __name__ == "__main__":
    main()
