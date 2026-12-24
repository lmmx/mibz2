#!/usr/bin/env python3
"""Independent adversarial check of seed-words-chainfold-nodebuild (1a-bf), climb C/b.

Build-free: Python 3 + numpy on the shared captures only; compiles nothing; imports none of the
inventor's scripts (chainfold_place.py, price_chainfold.py, fold_possible.py).

What it re-implements from the shipped source at pin 10ffe9de12b6 (/home/user/scratch/pic/base/src):
  * strips: maximal runs of L longer than LIMIT 16, the run holding p cut at p (open.rs:420-437);
  * the classic node build of the Program route (out_scratch_flat.rs:548-627: strip nodes, domain pass
    with ret_start, image pass, close); `rle_meta.enabled` makes `try_rank` false (open.rs:938), so this
    is the build that runs on master's 10t_direct Program route;
  * the elimination with the generic `eliminate::<false>` semantics (out_scratch_flat.rs:1701-1760);
  * assign_bottom (:1444) and the seal split by letter (:723-864), band classes literal/short/LONG;
  * the wire's aa_bands (open.rs:2141-2171) and the edited_length aa intersection (interval_rle.rs:416-516);
and the candidate body exactly as specified:
  * StripTileDir: u16 table indexed by row >> 4, never cleared (stale across blocks), fill
    tile[from_i >> 4] = i in L order; probe c = tile[to_y >> 4], hit iff c < ns && from_c == to_y &&
    w_c == w_y;
  * image pass FIRST (image order): hit -> succ[y] = c, absorbed[c] = 1, y's image skipped and the image
    gap carried; a tail appends node id tail + 1;
  * domain pass (L order) over every strip (ret_start fed in place); absorbed strips skipped with the
    domain gap carried; at a survivor, walk succ to the tail and write the chain node in slot tail + 1
    (width w, word = chain bytes tail first); absorbed slots never written;
  * interior = n - absorbed widths; cycle guard: hits != strips reached from heads -> stock rebuild.

Subcommands:
  captures   16 captures: production check (stock, 12 counters), per-row (k, d, word) exactness of stock and
             fold against an independent first-return reference, ret_start, widest, aa_bands invariance,
             tile-table traffic, branch-predictor screens of concrete code shapes; writes out/cnb_check.captures.json
  small      exhaustive small blocks (every L in {0,1}^n n<=10, {0,1,2}^n n<=6, every p, LIMIT 0..3, stale
             tables) + periodic / multi-cycle blocks; per-row exactness of the body; writes out/cnb_check.small.json
"""
import json
import math
import random
import sys
import zlib
from itertools import product
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402  (shared loader only)

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
INLINE = 16
CERTIFIED_WIDTH = 32_768
NARROW_NODES = 1 << 16
NONE = -1


# ----------------------------------------------------------------------------- block primitives
def lf_of(L):
    """LF[i] = C[L[i]] + rank_{L[i]}(i) (stable counting; libbzip2's inverse)."""
    L = np.asarray(L, dtype=np.int64)
    n = len(L)
    order = np.argsort(L, kind="stable")          # order[j] = i with LF(i) = j
    lf = np.empty(n, np.int64)
    lf[order] = np.arange(n, dtype=np.int64)
    return lf


def strips_of(L, p, limit):
    """Maximal runs of L longer than `limit`, the run holding p cut at p. Returns int64 (ns, 4):
    from, to (= LF(from)), w, byte; in L order."""
    L = np.asarray(L, dtype=np.int64)
    n = len(L)
    lf = lf_of(L)
    if n == 0:
        return np.zeros((0, 4), np.int64), lf
    chg = np.flatnonzero(L[1:] != L[:-1]) + 1
    starts = np.concatenate([[0], chg]).tolist()
    ends = np.concatenate([chg, [n]]).tolist()
    out = []
    for a, b in zip(starts, ends):
        w = b - a
        if w <= limit:
            continue
        c = int(L[a])
        if a <= p < b:
            if p > a:
                out.append((a, int(lf[a]), p - a, c))
            if p + 1 < b:
                out.append((p + 1, int(lf[p + 1]), b - p - 1, c))
        else:
            out.append((a, int(lf[a]), w, c))
    return np.array(out, dtype=np.int64).reshape(-1, 4), lf


# ----------------------------------------------------------------------------- StripTileDir
class TileDir:
    """The candidate's u16 table: never cleared between blocks (stale-tolerant by validation)."""

    def __init__(self, n_max, shift=4, seed=1):
        self.shift = shift
        rng = np.random.default_rng(seed)
        self.t = rng.integers(0, 1 << 16, size=(n_max >> shift) + 2, dtype=np.int64)   # garbage

    def fill(self, frm):
        sh = self.shift
        for i, f in enumerate(frm):
            self.t[f >> sh] = i                        # later strips overwrite (L order)

    def probe(self, to_y, w_y, frm, w, ns):
        c = int(self.t[to_y >> self.shift])
        hit = c < ns and frm[c] == to_y and w[c] == w_y
        return hit, c


def exact_links(st):
    """Ground-truth exact links y -> x (to_y == from_x and w_y == w_x), by a dict on from."""
    at = {int(f): i for i, f in enumerate(st[:, 0].tolist())}
    succ = [NONE] * len(st)
    for y in range(len(st)):
        x = at.get(int(st[y, 1]), NONE)
        if x != NONE and st[x, 2] == st[y, 2]:
            succ[y] = x
    return succ


# ----------------------------------------------------------------------------- arena
class Arena:
    """Two doubly linked lists over node slots (side 0, side 1), width, word (bytes)."""

    def __init__(self, cap):
        self.prev = [[0] * cap, [0] * cap]
        self.next = [[0] * cap, [0] * cap]
        self.width = [0] * cap
        self.word = [b""] * cap
        self.written = [False] * cap
        self.nodes = 1                  # slot 0 = sentinel
        self.written[0] = True

    def grow(self, k):
        for s in (0, 1):
            self.prev[s].extend([0] * k)
            self.next[s].extend([0] * k)
        self.width.extend([0] * k)
        self.word.extend([b""] * k)
        self.written.extend([False] * k)

    def new(self, width, word):
        i = self.nodes
        if i >= len(self.width):
            self.grow(max(16, i))
        self.nodes += 1
        self.prev[0][i] = self.prev[1][i] = self.next[0][i] = self.next[1][i] = 0
        self.width[i], self.word[i], self.written[i] = width, word, True
        return i

    def append(self, lst, i, side):
        h, t = lst
        if t == 0:
            lst[0] = i
        else:
            self.next[side][t] = i
        self.prev[side][i] = t
        lst[1] = i

    def close(self, side, first, second):
        p = 0
        for h, t in (first, second):
            if t == 0:
                continue
            self.next[side][p] = h
            self.prev[side][h] = p
            p = t
        self.next[side][p] = 0
        self.prev[side][0] = p


def build_stock(st, n, collect=None):
    """out_scratch_flat.rs:548-627. collect: dict to receive ret_start inputs (thin ranks per row)."""
    ns = len(st)
    A = Arena(3 * ns + 4)
    widest = 0
    for i in range(ns):                       # creation loop: strip i is node i + 1, word = its atom
        A.new(int(st[i, 2]), bytes([int(st[i, 3])]))
        widest = max(widest, int(st[i, 2]))
    term, order = [[0, 0], [0, 0]], [[0, 0], [0, 0]]
    x = 0
    gaps_d = gaps_i = 0
    for i in range(ns):                       # domain pass
        f, w = int(st[i, 0]), int(st[i, 2])
        if x < f:
            widest = max(widest, f - x)
            g = A.new(f - x, b"")
            A.append(order[0], g, 0)
            A.append(term[1], g, 1)
            gaps_d += 1
        A.append(order[0], i + 1, 0)
        x = f + w
    if x < n:
        widest = max(widest, n - x)
        g = A.new(n - x, b"")
        A.append(order[0], g, 0)
        A.append(term[1], g, 1)
        gaps_d += 1
    x = 0
    for i in image_order(st):                 # image pass
        t, w = int(st[i, 1]), int(st[i, 2])
        if x < t:
            widest = max(widest, t - x)
            g = A.new(t - x, b"")
            A.append(order[1], g, 1)
            A.append(term[0], g, 0)
            gaps_i += 1
        A.append(order[1], i + 1, 1)
        x = t + w
    if x < n:
        widest = max(widest, n - x)
        g = A.new(n - x, b"")
        A.append(order[1], g, 1)
        A.append(term[0], g, 0)
        gaps_i += 1
    for s in (0, 1):
        A.close(s, term[s], order[s])
    info = dict(init_nodes=A.nodes - 1, dgaps=gaps_d, igaps=gaps_i, widest=widest, interior=n,
                absorbed=0, hops=0, chains_ge2=0, chain_bytes=0, guard=False, written_nodes=A.nodes - 1)
    return A, info


def image_order(st):
    """image_order as open.rs:1061-1075 builds it: per byte bucket, L order; i.e. sorted by `to`."""
    return sorted(range(len(st)), key=lambda i: (int(st[i, 1])))


def build_fold(st, n, tdir):
    """The candidate 1a-bf body (semantics; selects vs branches are a cost matter, screened separately)."""
    ns = len(st)
    frm = st[:, 0].tolist()
    to = st[:, 1].tolist()
    w = st[:, 2].tolist()
    by = st[:, 3].tolist()
    tdir.fill(frm)                                          # replaces the strip-node creation loop
    A = Arena(3 * ns + 4)
    A.nodes = ns + 1                                        # slots 1..ns reserved (chain node = tail + 1)
    succ = [NONE] * ns
    absorbed = [False] * ns
    hits = 0
    term, order = [[0, 0], [0, 0]], [[0, 0], [0, 0]]
    widest = 0
    # ---- image pass first (image order), probe fused
    x, carry = 0, 0
    gaps_i = 0
    for y in image_order(st):
        carry += to[y] - x
        x = to[y] + w[y]
        hit, c = tdir.probe(to[y], w[y], frm, w, ns)
        if hit:
            succ[y] = c
            absorbed[c] = True
            hits += 1
            continue                                        # y's image = D_c leaves the row space
        if carry > 0:
            widest = max(widest, carry)
            g = A.new(carry, b"")
            A.append(order[1], g, 1)
            A.append(term[0], g, 0)
            gaps_i += 1
        carry = 0
        A.append(order[1], y + 1, 1)                        # tail's chain node
    carry += n - x
    if carry > 0:
        widest = max(widest, carry)
        g = A.new(carry, b"")
        A.append(order[1], g, 1)
        A.append(term[0], g, 0)
        gaps_i += 1
    # ---- domain pass (L order), every strip visited
    x, carry = 0, 0
    gaps_d = 0
    hops = 0
    chains_ge2 = chain_bytes = 0
    for i in range(ns):
        carry += frm[i] - x
        x = frm[i] + w[i]
        if absorbed[i]:
            continue
        if carry > 0:
            widest = max(widest, carry)
            g = A.new(carry, b"")
            A.append(order[0], g, 0)
            A.append(term[1], g, 1)
            gaps_d += 1
        carry = 0
        t = i
        bs = [by[i]]
        while succ[t] != NONE:
            t = succ[t]
            bs.append(by[t])
            hops += 1
        word = bytes(reversed(bs))                          # tail byte first
        if len(bs) > 1:
            chains_ge2 += 1
            chain_bytes += len(bs)
        slot = t + 1
        A.width[slot], A.word[slot], A.written[slot] = w[i], word, True
        widest = max(widest, w[i])
        A.append(order[0], slot, 0)
    carry += n - x
    if carry > 0:
        widest = max(widest, carry)
        g = A.new(carry, b"")
        A.append(order[0], g, 0)
        A.append(term[1], g, 1)
        gaps_d += 1
    guard = hops != hits                                    # closed exact cycle somewhere
    if guard:
        A, info = build_stock(st, n)
        info["guard"] = True
        info["hits"] = hits
        return A, info, succ
    for s in (0, 1):
        A.close(s, term[s], order[s])
    interior = n - sum(w[i] for i in range(ns) if absorbed[i])
    written = sum(1 for k in range(1, A.nodes) if A.written[k])
    info = dict(init_nodes=written, dgaps=gaps_d, igaps=gaps_i, widest=widest, interior=interior,
                absorbed=hits, hops=hops, chains_ge2=chains_ge2, chain_bytes=chain_bytes, guard=False,
                hits=hits, written_nodes=written, slots=A.nodes - 1)
    return A, info, succ


# ----------------------------------------------------------------------------- elimination (generic semantics)
def eliminate(A, left):
    """eliminate::<false> (out_scratch_flat.rs:1701-1760): right-end Rauzy steps."""
    c = dict(steps=0, sc=0, lt=0, gt=0, eq=0, puts=0, put_bytes=0, empty=0)
    P, N, W, WD = A.prev, A.next, A.width, A.word

    def pop_tail(i, s):
        p = P[s][i]
        N[s][p] = 0
        P[s][0] = p

    def insert(at, i, s):
        nx = N[s][at]
        P[s][i] = at
        N[s][i] = nx
        N[s][at] = i
        P[s][nx] = i

    def cut(i, s):
        p, nx = P[s][i], N[s][i]
        N[s][p] = nx
        P[s][nx] = p

    while left:
        x, y = P[0][0], P[1][0]
        aw, bw = W[x], W[y]
        wmin = min(aw, bw)
        if not (0 < wmin <= left):
            raise RuntimeError("step out of range")
        left -= wmin
        c["steps"] += 1
        if x == y:
            c["sc"] += 1
            pop_tail(x, 0)
            pop_tail(x, 1)
            continue
        wx, wy = WD[x], WD[y]
        if wx and wy:
            word = wx + wy
            c["puts"] += 1
            c["put_bytes"] += len(word)
        else:
            word = wx or wy
            c["empty"] += 1
        if aw <= bw:
            pop_tail(x, 0)
            insert(y, x, 0)
            WD[x] = word
            if aw == bw:
                c["eq"] += 1
                cut(y, 0)
                pop_tail(y, 1)
            else:
                c["lt"] += 1
                W[y] = bw - wmin
        else:
            c["gt"] += 1
            pop_tail(y, 1)
            insert(x, y, 1)
            WD[y] = word
            W[x] = aw - wmin
    return c


def eliminate_bm8_branches(A, left, P):
    """Replays the elimination (same list semantics as eliminate()) and feeds the BM8 kernel's
    data-dependent branch sites (out_scratch_flat.rs:2077-2168) to the predictor P:
      guard (w-1 >= left), x == y, wx == 0, wy == 0, inline guard (m,n <= 32), aw < bw, aw > bw,
      ny == 0 / nx == 0 / ny0 == 0 (the moved node becomes the new tail)."""
    Pv, N, W, WD = A.prev, A.next, A.width, A.word
    steps = 0

    def pop_tail(i, s):
        p = Pv[s][i]
        N[s][p] = 0
        Pv[s][0] = p

    def insert(at, i, s):
        nx = N[s][at]
        Pv[s][i] = at
        N[s][i] = nx
        N[s][at] = i
        Pv[s][nx] = i

    def cut(i, s):
        p, nx = Pv[s][i], N[s][i]
        N[s][p] = nx
        Pv[s][nx] = p

    while left:
        x, y = Pv[0][0], Pv[1][0]
        aw, bw = W[x], W[y]
        wmin = min(aw, bw)
        P.br("E_guard", wmin - 1 >= left)
        left -= wmin
        steps += 1
        P.br("E_self", x == y)
        if x == y:
            pop_tail(x, 0)
            pop_tail(x, 1)
            continue
        wx, wy = WD[x], WD[y]
        P.br("E_wx0", not wx)
        if wx:
            P.br("E_wy0", not wy)
            if wy:
                P.br("E_inl", len(wx) <= 32 and len(wy) <= 32)
        word = (wx + wy) if (wx and wy) else (wx or wy)
        P.br("E_lt", aw < bw)
        if aw < bw:
            pop_tail(x, 0)
            P.br("E_n0", N[0][y] == 0)
            insert(y, x, 0)
            WD[x] = word
            W[y] = bw - wmin
            continue
        P.br("E_gt", aw > bw)
        if aw > bw:
            pop_tail(y, 1)
            P.br("E_n0", N[1][x] == 0)
            insert(x, y, 1)
            WD[y] = word
            W[x] = aw - wmin
            continue
        pop_tail(x, 0)
        P.br("E_n0", N[0][y] == 0)
        insert(y, x, 0)
        WD[x] = word
        cut(y, 0)
        pop_tail(y, 1)
    return steps


def seal(A, m, thin_cnt):
    """assign_bottom (:1444, over side 1) then the seal split over side 0 by letter (:723-864).
    Returns bands [(k_end, dst, word_with_letter, letter)] and counts."""
    P, N, W, WD = A.prev, A.next, A.width, A.word
    bot = {}
    first, last = N[1][0], P[1][0]
    lo, hi = 0, m
    final = 0
    seen = set()
    while first != last:
        nx, pv = N[1][first], P[1][last]
        bot[first] = lo
        hi -= W[last]
        bot[last] = hi
        seen.add(first)
        seen.add(last)
        lo += W[first]
        if nx == last:
            break
        first, last = nx, pv
    else:
        if first != 0:
            bot[first] = lo
            seen.add(first)
            lo += W[first]
    final = len(seen)
    bands = []
    i = N[0][0]
    in_node = k = 0
    for a in range(256):
        end = k + int(thin_cnt[a])
        while k < end:
            wd = min(end - k, W[i] - in_node)
            assert wd > 0
            bands.append((k + wd, bot[i] + in_node, WD[i] + bytes([a]), a))
            in_node += wd
            k += wd
            if in_node == W[i]:
                i = N[0][i]
                in_node = 0
    assert i == 0
    lit = sum(1 for b in bands if len(b[2]) == 1)
    short = sum(1 for b in bands if 1 < len(b[2]) <= INLINE)
    return bands, dict(final=final, bands=len(bands), lit=lit, short=short, long=len(bands) - lit - short)


# ----------------------------------------------------------------------------- reference (first-return)
B1, B2 = np.uint64(0x9E3779B97F4A7C15), np.uint64(0xC2B2AE3D27D4EB4F)


def word_hash(bs):
    h1 = h2 = np.uint64(0)
    with np.errstate(over="ignore"):
        for b in bs:
            h1 = h1 * B1 + np.uint64(b + 1)
            h2 = h2 * B2 + np.uint64(b + 1)
    return int(h1), int(h2), len(bs)


def reference_rows(L, thin, lf):
    """For every J row j (image of a thin row) in row order: d = thin rank of the first thin row on the LF
    walk from j (j itself if thin), and the word in forward text order (strip bytes reversed, then F[j]).
    Vectorised with two 64-bit polynomial hashes and the length."""
    L = np.asarray(L, dtype=np.int64)
    n = len(L)
    thin = np.asarray(thin, bool)
    inv = np.empty(n, np.int64)
    inv[lf] = np.arange(n)                       # psi: inv[j] = i with LF(i) = j
    isJ = thin[inv]                              # j = LF(y), y thin
    J = np.flatnonzero(isJ)
    cur = J.copy()
    h1 = np.zeros(len(J), np.uint64)
    h2 = np.zeros(len(J), np.uint64)
    p1 = np.ones(len(J), np.uint64)
    p2 = np.ones(len(J), np.uint64)
    ln = np.ones(len(J), np.int64)
    act = np.flatnonzero(~thin[cur])
    with np.errstate(over="ignore"):
        while len(act):
            r = cur[act]
            b = (L[r] + 1).astype(np.uint64)
            p1[act] *= B1
            p2[act] *= B2
            h1[act] += b * p1[act]
            h2[act] += b * p2[act]
            ln[act] += 1
            cur[act] = lf[r]
            act = act[~thin[cur[act]]]
        a = (L[inv[J]] + 1).astype(np.uint64)    # F[j] = L[psi(j)], the thin source row's byte
        h1 += a
        h2 += a
    trank = np.cumsum(thin) - 1
    return trank[cur], h1, h2, ln


def band_rows(bands):
    """Expand bands to per-row (d, hash1, hash2, len) in k order."""
    d, h1, h2, ln = [], [], [], []
    k0 = 0
    for kend, dst, wd, _a in bands:
        hh1, hh2, ll = poly_hash_fwd(wd)
        span = kend - k0
        d.extend(range(dst, dst + span))
        h1.extend([hh1] * span)
        h2.extend([hh2] * span)
        ln.extend([ll] * span)
        k0 = kend
    return (np.array(d, np.int64), np.array(h1, np.uint64), np.array(h2, np.uint64), np.array(ln, np.int64))


def poly_hash_fwd(wd):
    """Hash of a forward-order word consistent with reference_rows: H = a + sum b_i B^i where the word is
    (b_k, ..., b_1, a). Equivalent to Horner over the forward word."""
    h1 = h2 = np.uint64(0)
    with np.errstate(over="ignore"):
        for b in wd:
            h1 = h1 * B1 + np.uint64(b + 1)
            h2 = h2 * B2 + np.uint64(b + 1)
    return h1, h2, len(wd)


def rows_equal(a, b):
    return all(len(x) == len(y) and bool((x == y).all()) for x, y in zip(a, b))


# ----------------------------------------------------------------------------- RLE1 metadata
def ret_start_ref(L, thin):
    """ret_start[a] = thin rank of the first row of F-bucket a (a = 0..256)."""
    cnt = np.bincount(np.asarray(L, dtype=np.int64), minlength=256)
    first = np.concatenate([[0], np.cumsum(cnt)])            # 257 bucket starts
    trank = np.concatenate([[0], np.cumsum(np.asarray(thin, np.int64))])
    return trank[first], first[:256]


def ret_start_domain_pass(st, n, first):
    """The shipped loop (out_scratch_flat.rs:559-604) over ORIGINAL gaps, every strip visited: the fold's
    domain pass must run it in original coordinates, so it is identical by construction; replayed here."""
    rs = [0] * 257
    x = cum = fb = 0
    for f, _t, w, _c in st.tolist():
        if x < f:
            while fb < 256 and first[fb] <= x:
                rs[fb] = cum
                fb += 1
            while fb < 256 and first[fb] < f:
                rs[fb] = cum + (first[fb] - x)
                fb += 1
            cum += f - x
        x = f + w
    if x < n:
        while fb < 256 and first[fb] <= x:
            rs[fb] = cum
            fb += 1
        while fb < 256 and first[fb] < n:
            rs[fb] = cum + (first[fb] - x)
            fb += 1
        cum += n - x
    while fb <= 256:
        rs[fb] = cum
        fb += 1
    return rs


def aa_bands(bands, queues, rs):
    """wire_fwd_edges_aa (open.rs:2141-2171): per letter a, bands whose [y_first, y_last] meets
    [ret_start[a], ret_start[a+1]); y = the letter's ThinQ entries (thin a-rows' retained ranks, L order).
    Returns per letter: list of (y_first, y_last, ys)."""
    out = {}
    k0 = 0
    pos = {a: 0 for a in range(256)}
    for kend, _dst, _wd, a in bands:
        span = kend - k0
        q = queues[a]
        ys = q[pos[a]:pos[a] + span]
        pos[a] += span
        k0 = kend
        lo1, hi1 = rs[a], rs[a + 1]
        if lo1 < hi1 and ys[-1] >= lo1 and ys[0] < hi1:
            out.setdefault(a, []).append((ys[0], ys[-1], ys))
    return out


def aa_hit_sequence(aa, rs):
    """The rows the aa intersection can ever emit for letter a: every y of every recorded band that lies in
    [lo1, hi1), in band order (a superset of every [lo3, hi3) query, interval_rle.rs:498-516)."""
    seq = {}
    for a, lst in aa.items():
        lo1, hi1 = rs[a], rs[a + 1]
        seq[a] = [y for (_f, _l, ys) in lst for y in ys if lo1 <= y < hi1]
    return seq


# ----------------------------------------------------------------------------- predictor proxies (ratios only)
class Pred:
    """gshare (2^14 2-bit counters, 14-bit global history, site-hashed) and per-site bimodal 2-bit."""

    def __init__(self):
        self.g = [2] * (1 << 14)
        self.b = {}
        self.h = 0
        self.site = {}

    def br(self, site, t):
        t = bool(t)
        idx = (zlib.crc32(site.encode()) * 0x9E37 ^ self.h) & 0x3FFF   # stable across processes
        rec = self.site.setdefault(site, [0, 0, 0])
        rec[0] += 1
        c = self.g[idx]
        if (c >= 2) != t:
            rec[1] += 1
        self.g[idx] = min(3, c + 1) if t else max(0, c - 1)
        cb = self.b.get(site, 2)
        if (cb >= 2) != t:
            rec[2] += 1
        self.b[site] = min(3, cb + 1) if t else max(0, cb - 1)
        self.h = ((self.h << 1) | int(t)) & 0x3FFF

    def miss(self, sites=None):
        g = b = 0
        for s, (_n, mg, mb) in self.site.items():
            if sites is None or s in sites:
                g += mg
                b += mb
        return g, b


def screen_build(st, n, succ_hit, first):
    """Branch streams of concrete code shapes of the two passes. Returns {shape: (gshare, bimodal, branches)}.
    stock:   domain gap test (+ ret_start fb loops at gaps) ; image gap test
    bf_v1:   1a-bf with ret_start branch-free (fb loop evaluated every strip), skip = select,
             gap emission branch (live && carry > 0), head walk loop (live && succ != NONE)
    bf_v2:   1a-bf keeping the stock gap test for ret_start (original gaps), plus emission + walk branches
    branchy: 1a with skip branches (absorbed / has-successor) and survivor-only gap and walk tests
    """
    ns = len(st)
    frm, to, w = st[:, 0].tolist(), st[:, 1].tolist(), st[:, 2].tolist()
    img = image_order(st)
    absorbed = [False] * ns
    for y in range(ns):
        if succ_hit[y] != NONE:
            absorbed[succ_hit[y]] = True
    out = {}

    def fb_loop(P, tag, x, f, fb):
        while fb < 256 and first[fb] <= x:
            P.br(tag + "fb1", True)
            fb += 1
        P.br(tag + "fb1", False)
        while fb < 256 and first[fb] < f:
            P.br(tag + "fb2", True)
            fb += 1
        P.br(tag + "fb2", False)
        return fb

    # stock
    P = Pred()
    x = fb = 0
    for i in range(ns):
        g = x < frm[i]
        P.br("D_gap", g)
        if g:
            fb = fb_loop(P, "D_", x, frm[i], fb)
        x = frm[i] + w[i]
    x = 0
    for i in img:
        P.br("I_gap", x < to[i])
        x = to[i] + w[i]
    out["stock"] = P

    for shape in ("bf_v1", "bf_v2", "branchy"):
        P = Pred()
        x = carry = 0
        for y in img:
            carry += to[y] - x
            x = to[y] + w[y]
            hit = succ_hit[y] != NONE
            if shape == "branchy":
                P.br("I_skip", hit)
                if hit:
                    continue
                P.br("I_gap", carry > 0)
            else:
                P.br("I_emit", (not hit) and carry > 0)
                if hit:
                    continue
            carry = 0
        x = carry = fb = 0
        for i in range(ns):
            if shape == "bf_v1":
                fb = fb_loop(P, "D_", x, frm[i], fb)
            elif shape in ("bf_v2", "branchy"):
                g = x < frm[i]
                P.br("D_orig", g)
                if g:
                    fb = fb_loop(P, "D_", x, frm[i], fb)
            carry += frm[i] - x
            x = frm[i] + w[i]
            live = not absorbed[i]
            if shape == "branchy":
                P.br("D_skip", not live)
                if not live:
                    continue
                P.br("D_gap", carry > 0)
                t = i
                while True:
                    nxt = succ_hit[t]
                    P.br("D_walk", nxt != NONE)
                    if nxt == NONE:
                        break
                    t = nxt
            else:
                P.br("D_emit", live and carry > 0)
                t = i
                first_test = True
                while True:
                    nxt = succ_hit[t] if live else NONE
                    P.br("D_walk" if first_test else "D_hop", nxt != NONE)
                    first_test = False
                    if nxt == NONE:
                        break
                    t = nxt
            if live:
                carry = 0
        out[shape] = P
    return out


# ----------------------------------------------------------------------------- one capture block
def band_partition_check(sb, fb):
    """Non-literal bands identical (same k range, dst, word, in order) and every fold literal band the union
    of consecutive stock literal bands (same letter, contiguous k and dst)."""
    def split(bands):
        k0, out = 0, []
        for kend, dst, wd, a in bands:
            out.append((k0, kend, dst, wd, a))
            k0 = kend
        return out
    S, F = split(sb), split(fb)
    nonlit_ok = [b for b in S if len(b[3]) > 1] == [b for b in F if len(b[3]) > 1]
    lit_s = {b[0]: b for b in S if len(b[3]) == 1}
    ok, merged = True, 0
    for k0, kend, dst, _wd, a in (b for b in F if len(b[3]) == 1):
        k, d, parts = k0, dst, 0
        while k < kend:
            b = lit_s.get(k)
            if b is None or b[2] != d or b[4] != a:
                ok = False
                break
            d += b[1] - b[0]
            k = b[1]
            parts += 1
        ok = ok and k == kend
        merged += parts - 1
    return dict(nonlit_identical=nonlit_ok, lit_union_ok=ok, lit_merges=merged)


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


def run_capture(b, C, tdir):
    B = load(b)
    L = np.asarray(B.L)
    n, p = B.n, B.p
    st, lf = strips_of(L, p, 16)
    st_cap = np.asarray(B.strips, dtype=np.int64)
    strips_ok = st.shape == st_cap.shape and bool((st == st_cap).all())
    thin = np.ones(n, bool)
    for f, _t, w, _c in st.tolist():
        thin[f:f + w] = False
    thin_ok = bool((thin == np.asarray(B.thin)).all())
    m = int(thin.sum())
    thin_cnt = np.bincount(L[thin], minlength=256)
    rs_ref, first = ret_start_ref(L, thin)
    rs_ship = ret_start_domain_pass(st, n, first.tolist())
    rs_ok = rs_ship == rs_ref.tolist()
    ref = reference_rows(L, thin, lf)
    # ground truth links vs the tile directory (stale table from previous blocks)
    succ_true = exact_links(st)
    frm, to, w = st[:, 0].tolist(), st[:, 1].tolist(), st[:, 2].tolist()
    ns = len(st)
    tdir.fill(frm)
    probe_hits = [NONE] * ns
    stale_val = cur_val = 0
    filled = {f >> 4 for f in frm}
    for y in range(ns):
        hit, c = tdir.probe(to[y], w[y], frm, w, ns)
        if hit:
            probe_hits[y] = c
        if (to[y] >> 4) in filled:
            cur_val += 1
        elif c < ns:
            stale_val += 1                       # validation load of a stale entry: strips_raw[3c]
    tile_ok = probe_hits == succ_true
    missed = sum(1 for y in range(ns) if succ_true[y] != NONE and probe_hits[y] == NONE)
    res = dict(tag=f"{b[0]}-b{b[1]}", n=n, m=m, ns=ns, strips_ok=strips_ok, thin_ok=thin_ok, ret_start_ok=rs_ok,
               tile_ok=tile_ok, tile_missed=missed, links=sum(1 for s in succ_true if s != NONE),
               probe_current_tile=cur_val, probe_stale_valid_c=stale_val,
               lines_fill=len({f >> 9 for f in frm}), lines_probe=len({t >> 9 for t in to}),
               lines_table=((n >> 4) * 2 + 63) // 64,
               lines_union=len({f >> 9 for f in frm} | {t >> 9 for t in to}))
    arms = {}
    for arm in ("stock", "fold"):
        if arm == "stock":
            A, info = build_stock(st, n)
        else:
            A, info, _s = build_fold(st, n, tdir)
        # distinct 64 B arena lines first-written by the build (16 B nodes, slot 0 = sentinel); the table excluded
        res[f"arena_lines_{arm}"] = len({k >> 2 for k in range(A.nodes) if A.written[k]})
        import copy
        Pe = Pred()
        A2 = copy.deepcopy(A)
        eliminate_bm8_branches(A2, info["interior"], Pe)
        el = eliminate(A, info["interior"])
        el["E_gshare"], el["E_bimodal"] = Pe.miss()
        el["E_branches"] = sum(v[0] for v in Pe.site.values())
        for s_, v in Pe.site.items():
            el[f"E_site_{s_}_n"], el[f"E_site_{s_}_g"], el[f"E_site_{s_}_b"] = v
        bands, sc = seal(A, m, thin_cnt)
        rows = band_rows(bands)
        exact = rows_equal(rows, ref)
        queues = {a: [] for a in range(256)}
        trank = np.cumsum(thin) - 1
        for r in np.flatnonzero(thin).tolist():
            queues[int(L[r])].append(int(trank[r]))
        aa = aa_bands(bands, queues, rs_ref.tolist())
        arms[arm] = dict(info=info, elim=el, seal=sc, exact=exact, aa=aa, bands=bands)
    s, f = arms["stock"], arms["fold"]
    res["stock"] = {**s["info"], **s["elim"], **s["seal"], "exact": s["exact"],
                    "aa_bands": sum(len(v) for v in s["aa"].values())}
    res["fold"] = {**f["info"], **f["elim"], **f["seal"], "exact": f["exact"],
                   "aa_bands": sum(len(v) for v in f["aa"].values())}
    seq_s, seq_f = aa_hit_sequence(s["aa"], rs_ref.tolist()), aa_hit_sequence(f["aa"], rs_ref.tolist())
    res["aa_hitseq_equal"] = all(seq_s.get(a, []) == seq_f.get(a, []) for a in range(256))
    # s0 == s1 in either arm must imply no thin a-row in [lo1, hi1) (so j2_bounds cannot matter)
    viol = 0
    for a in range(256):
        lo1, hi1 = int(rs_ref[a]), int(rs_ref[a + 1])
        inside = any(lo1 <= y < hi1 for y in queues[a])
        for arm in (s, f):
            if a not in arm["aa"] and inside:
                viol += 1
    res["aa_s0s1_violations"] = viol
    res["aa_letters_only_fold"] = sum(1 for a in f["aa"] if a not in s["aa"])
    # J(a,2) + J(a,3) binary-search steps the straddling letters add in edited_length (4 searches over [lo1, hi1))
    res["aa_straddle_search_steps"] = 4 * sum(math.log2(int(rs_ref[a + 1] - rs_ref[a])) + 1
                                              for a in f["aa"] if a not in s["aa"] and rs_ref[a + 1] > rs_ref[a])
    res["rows_identical"] = rows_equal(band_rows(s["bands"]), band_rows(f["bands"]))
    res.update(band_partition_check(s["bands"], f["bands"]))
    # removed band classes
    res["removed_lit"] = s["seal"]["lit"] - f["seal"]["lit"]
    res["removed_short"] = s["seal"]["short"] - f["seal"]["short"]
    res["removed_long"] = s["seal"]["long"] - f["seal"]["long"]
    if b[0] == "x1":
        c = C[b[1]]
        sv = res["stock"]
        pairs = (("init_nodes", "init_nodes"), ("final_nodes", "final"), ("steps", "steps"), ("self_close", "sc"),
                 ("bot_wins", "lt"), ("top_wins", "gt"), ("equal", "eq"), ("puts", "puts"),
                 ("put_bytes", "put_bytes"), ("bands", "bands"), ("bands_short", "short"), ("bands_long", "long"))
        res["prod_mismatch"] = [k for k, v in pairs if int(c[k]) != sv[v]]
        res["prod_match"] = not res["prod_mismatch"]
    # branch screens
    scr = screen_build(st, n, succ_true, first.tolist())
    res["screen"] = {k: dict(zip(("gshare", "bimodal"), P.miss())) | {"branches": sum(v[0] for v in P.site.values()),
                     "sites": {s_: v for s_, v in P.site.items()}} for k, P in scr.items()}
    # chain stats
    pred = [False] * ns
    for y in range(ns):
        if succ_true[y] != NONE:
            pred[succ_true[y]] = True
    lens = []
    for h in range(ns):
        if pred[h]:
            continue
        k, t = 1, h
        while succ_true[t] != NONE:
            t = succ_true[t]
            k += 1
        lens.append(k)
    res["chains"] = len(lens)
    res["chain_len_hist"] = np.bincount(np.array(lens)).tolist()
    return res


def cmd_captures():
    C = costs()
    tdir = TileDir(1 << 20, seed=7)                   # one worker's table, reused across all 16 blocks
    rows = []
    for b in blocks():
        r = run_capture(b, C, tdir)
        rows.append(r)
        s, f = r["stock"], r["fold"]
        print(f"{r['tag']} ns={r['ns']} links={r['links']} tile_ok={r['tile_ok']} miss={r['tile_missed']}"
              f" strips_ok={r['strips_ok']} thin_ok={r['thin_ok']} rs_ok={r['ret_start_ok']}"
              f" prod={r.get('prod_match')} exact={s['exact']}/{f['exact']} rows_id={r['rows_identical']}"
              f" guard={f['guard']} init {s['init_nodes']}->{f['init_nodes']} steps {s['steps']}->{f['steps']}"
              f" eq {s['eq']}->{f['eq']} puts {s['puts']}->{f['puts']} bands {s['bands']}->{f['bands']}"
              f" lit {s['lit']}->{f['lit']} widest {s['widest']}->{f['widest']} aa {s['aa_bands']}->{f['aa_bands']}"
              f" aa_eq={r['aa_hitseq_equal']} viol={r['aa_s0s1_violations']} nonlit_id={r['nonlit_identical']}"
              f" lit_union={r['lit_union_ok']} merges={r['lit_merges']}", flush=True)
    tot = {}
    for r in rows:
        t = tot.setdefault("x1" if r["tag"].startswith("x1") else "dev", {})
        for k in ("n", "m", "ns", "links", "tile_missed", "lines_fill", "lines_probe", "lines_table", "lines_union",
                  "probe_current_tile", "probe_stale_valid_c", "chains", "removed_lit", "removed_short",
                  "removed_long", "aa_letters_only_fold", "aa_s0s1_violations", "lit_merges",
                  "aa_straddle_search_steps", "arena_lines_stock", "arena_lines_fold"):
            t[k] = t.get(k, 0) + r[k]
        for k in ("strips_ok", "thin_ok", "ret_start_ok", "tile_ok", "aa_hitseq_equal", "rows_identical",
                  "nonlit_identical", "lit_union_ok"):
            t[k] = t.get(k, 0) + int(r[k])
        if "prod_match" in r:
            t["prod_match"] = t.get("prod_match", 0) + int(r["prod_match"])
        for arm in ("stock", "fold"):
            for k, v in r[arm].items():
                if isinstance(v, bool):
                    v = int(v)
                if k == "widest":
                    t[f"{arm}_widest"] = max(t.get(f"{arm}_widest", 0), v)
                else:
                    t[f"{arm}_{k}"] = t.get(f"{arm}_{k}", 0) + v
        for shape, d in r["screen"].items():
            for k in ("gshare", "bimodal", "branches"):
                t[f"scr_{shape}_{k}"] = t.get(f"scr_{shape}_{k}", 0) + d[k]
            for s_, v in d["sites"].items():
                for j, nm in enumerate(("n", "g", "b")):
                    t[f"site_{shape}_{s_}_{nm}"] = t.get(f"site_{shape}_{s_}_{nm}", 0) + v[j]
        h = t.setdefault("chain_len_hist", [])
        for i, v in enumerate(r["chain_len_hist"]):
            while len(h) <= i:
                h.append(0)
            h[i] += v
    for name, t in tot.items():
        print("TOTAL", name, " ".join(f"{k}={v}" for k, v in t.items() if k != "chain_len_hist"))
        print("TOTAL", name, "chain_len_hist", t["chain_len_hist"])
    (HERE / "out").mkdir(exist_ok=True)
    for r in rows:
        r.pop("screen_detail", None)
    (HERE / "out/cnb_check.captures.json").write_text(json.dumps(dict(blocks=rows, totals=tot), indent=1))


# ----------------------------------------------------------------------------- exhaustive / periodic suite
def check_block(L, p, limit, tdir, shift=None):
    """Stock vs fold (with the given tile directory) vs first-return reference on one block."""
    L = np.asarray(L, dtype=np.int64)
    n = len(L)
    st, lf = strips_of(L, p, limit)
    thin = np.ones(n, bool)
    for f, _t, w, _c in st.tolist():
        thin[f:f + w] = False
    m = int(thin.sum())
    if m == 0:
        return None
    thin_cnt = np.bincount(L[thin], minlength=256)
    ref = reference_rows(L, thin, lf)
    out = {}
    bl = {}
    for arm in ("stock", "fold"):
        try:
            if arm == "stock":
                A, info = build_stock(st, n)
            else:
                A, info, _ = build_fold(st, n, tdir)
            el = eliminate(A, info["interior"])
            bands, sc = seal(A, m, thin_cnt)
            bl[arm] = bands
            out[arm] = (rows_equal(band_rows(bands), ref), info, el, sc)
        except Exception as e:  # noqa: BLE001 - parity of failures is part of the check
            out[arm] = (f"error:{type(e).__name__}", None, None, None)
    links = sum(1 for s_ in exact_links(st) if s_ != NONE)
    rle_ok = part_ok = True
    if len(bl) == 2:
        rs, _first = ret_start_ref(L, thin)
        trank = np.cumsum(thin) - 1
        queues = {a: [] for a in range(256)}
        for r in np.flatnonzero(thin).tolist():
            queues[int(L[r])].append(int(trank[r]))
        aa_s, aa_f = aa_bands(bl["stock"], queues, rs.tolist()), aa_bands(bl["fold"], queues, rs.tolist())
        q_s, q_f = aa_hit_sequence(aa_s, rs.tolist()), aa_hit_sequence(aa_f, rs.tolist())
        rle_ok = all(q_s.get(a, []) == q_f.get(a, []) for a in range(256))
        for a in range(256):
            inside = any(rs[a] <= y < rs[a + 1] for y in queues[a])
            if inside and (a not in aa_s or a not in aa_f):
                rle_ok = False
        pc = band_partition_check(bl["stock"], bl["fold"])
        part_ok = pc["nonlit_identical"] and pc["lit_union_ok"]
    return dict(stock=out["stock"][0], fold=out["fold"][0], links=links, rle_ok=rle_ok, part_ok=part_ok,
                guard=bool(out["fold"][1] and out["fold"][1]["guard"]),
                absorbed=(out["fold"][1] or {}).get("absorbed", 0), ns=len(st),
                fold_steps=(out["fold"][2] or {}).get("steps"), stock_steps=(out["stock"][2] or {}).get("steps"))


def bwt_rotations(text):
    n = len(text)
    rot = sorted(range(n), key=lambda i: (text[i:] + text[:i], i))
    L = [text[(i - 1) % n] for i in rot]
    return L, rot.index(0)


def cmd_small():
    t0 = __import__("time").time()
    stats = dict(cases=0, fails=0, with_links=0, guard=0, absorbed=0, err_parity_ok=0, fold_errors=0,
                 stock_errors=0, collisions_shift=0)
    fails = []
    rng = random.Random(4011)

    def tally(r, tag):
        if r is None:
            return
        stats["cases"] += 1
        ok_s, ok_f = r["stock"], r["fold"]
        if isinstance(ok_s, str) or isinstance(ok_f, str):
            if isinstance(ok_s, str):
                stats["stock_errors"] += 1
            if isinstance(ok_f, str):
                stats["fold_errors"] += 1
            if ok_s == ok_f:
                stats["err_parity_ok"] += 1
            else:
                stats["fails"] += 1
                fails.append((tag, ok_s, ok_f))
            return
        if not (ok_s and ok_f and r["rle_ok"] and r["part_ok"]):
            stats["fails"] += 1
            fails.append((tag, ok_s, ok_f, r["rle_ok"], r["part_ok"]))
        stats["with_links"] += int(r["links"] > 0)
        stats["guard"] += int(r["guard"])
        stats["absorbed"] += r["absorbed"]

    # 1. exhaustive: every L over {0,1} for n <= 10 and {0,1,2} for n <= 6, every p, LIMIT 0..3;
    #    tile shift = floor(log2(LIMIT+1)) (one start a tile except at the p cut) and shift + 2 (collisions)
    for sigma, nmax in ((2, 10), (3, 6)):
        for n in range(1, nmax + 1):
            for Lt in product(range(sigma), repeat=n):
                for p in range(n):
                    for limit in (0, 1, 2, 3):
                        base = (limit + 1).bit_length() - 1
                        for sh in (base, base + 2):
                            tdir = TileDir(64, shift=sh, seed=rng.randrange(1 << 30))
                            r = check_block(Lt, p, limit, tdir)
                            tally(r, ("ex", sigma, Lt, p, limit, sh))
                            if r is not None and sh != base:
                                stats["collisions_shift"] += 1
    print("exhaustive done", stats, f"{__import__('time').time() - t0:.1f}s", flush=True)
    # 2. periodic and multi-cycle blocks at LIMIT 16 and small limits: u^k from rotations, and raw L with
    #    repeated long runs (any L is a valid decoder input; LF may have many cycles)
    tdir16 = TileDir(1 << 16, shift=4, seed=99)
    for _ in range(400):
        ul = rng.randrange(1, 7)
        u = [rng.randrange(3) for _ in range(ul)]
        k = rng.randrange(2, 9)
        runs = []
        for c in u * k:
            runs += [c] * rng.choice((1, 2, 17, 18, 20, 33))
        L, p = bwt_rotations(runs)
        for limit in (16, 3, 1):
            tdir = tdir16 if limit == 16 else TileDir(1 << 16, shift=(limit + 1).bit_length() - 1, seed=rng.randrange(99))
            tally(check_block(L, p, limit, tdir), ("periodic", tuple(u), k, limit))
            pp = rng.randrange(len(L))
            tally(check_block(L, pp, limit, tdir), ("periodic-p", tuple(u), k, limit, pp))
    for _ in range(300):
        n = rng.randrange(40, 400)
        L = []
        while len(L) < n:
            L += [rng.randrange(4)] * rng.choice((1, 3, 17, 19, 25, 40))
        L = L[:n]
        p = rng.randrange(n)
        for limit in (16, 2):
            tdir = tdir16 if limit == 16 else TileDir(1 << 16, shift=1, seed=rng.randrange(99))
            tally(check_block(L, p, limit, tdir), ("rawL", n, limit))
    # 3. constant and two-symbol constant blocks (the whole block one strip around p; I_y = D_y)
    for n in range(2, 80):
        for c in (0, 1):
            for p in (0, n // 2, n - 1):
                tally(check_block([c] * n, p, 16, tdir16), ("const", n, p))
                tally(check_block([c] * (n // 2) + [1 - c] * (n - n // 2), p, 16, tdir16), ("two", n, p))
    stats["seconds"] = round(__import__("time").time() - t0, 1)
    print("SMALL", " ".join(f"{k}={v}" for k, v in stats.items()))
    for f in fails[:10]:
        print("FAIL", f)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/cnb_check.small.json").write_text(json.dumps(dict(stats=stats, fails=[str(f) for f in fails[:50]]),
                                                              indent=1))


def cmd_bwt():
    """Exhaustive valid BWT blocks: every text over {0,1} of length <= 12 and {0,1,2} of length <= 7 (periodic
    texts included: their LF has several cycles), the true primary and every other p, LIMIT 0..3, tile shift
    floor(log2(LIMIT+1)) with a stale random table; counts fold-active cases separately."""
    t0 = __import__("time").time()
    rng = random.Random(4012)
    st = dict(cases=0, fails=0, fold_active=0, absorbed=0, guard=0, periodic_texts=0, primary_cases=0)
    fails = []
    for sigma, nmax in ((2, 12), (3, 7)):
        for n in range(2, nmax + 1):
            for t in product(range(sigma), repeat=n):
                per = any(n % q == 0 and t[:q] * (n // q) == t for q in range(1, n))
                st["periodic_texts"] += int(per)
                L, p0 = bwt_rotations(list(t))
                ps = (p0,) if n > 9 else tuple(range(n))
                for p in ps:
                    for limit in (0, 1, 2, 3):
                        tdir = TileDir(64, shift=(limit + 1).bit_length() - 1, seed=rng.randrange(1 << 30))
                        r = check_block(L, p, limit, tdir)
                        if r is None:
                            continue
                        st["cases"] += 1
                        st["primary_cases"] += int(p == p0)
                        if r["stock"] is not True or r["fold"] is not True or not r["rle_ok"] or not r["part_ok"]:
                            st["fails"] += 1
                            fails.append((t, p, limit, r))
                        st["guard"] += int(r["guard"])
                        st["absorbed"] += r["absorbed"]
                        st["fold_active"] += int(r["absorbed"] > 0)
    st["seconds"] = round(__import__("time").time() - t0, 1)
    print("BWT", " ".join(f"{k}={v}" for k, v in st.items()))
    for f in fails[:10]:
        print("FAIL", f)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/cnb_check.bwt.json").write_text(json.dumps(dict(stats=st, fails=[str(f) for f in fails[:50]]), indent=1))


if __name__ == "__main__":
    {"captures": cmd_captures, "small": cmd_small, "bwt": cmd_bwt}[sys.argv[1] if len(sys.argv) > 1 else "captures"]()
