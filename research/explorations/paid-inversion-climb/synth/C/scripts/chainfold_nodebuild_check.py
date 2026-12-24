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
import random
import sys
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
