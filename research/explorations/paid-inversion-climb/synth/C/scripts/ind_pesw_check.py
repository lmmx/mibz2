#!/usr/bin/env python3
"""ind_pesw_check.py: independent adversarial check of IND-1 PES-W (INV1/induction.md), build-free.

Written by the checker, independent of ind_pesw.py (which reads each next tail's width and word from
memory after the stores, so its `exact True` does not exercise a register cache). This script:

  1. BM8: a byte-accurate model of the shipped eliminate_narrow_bm8_avx2
     (src/open/endpoint/out_scratch_flat.rs:2060-2187 at pin 10ffe9de12b6): real flat tape (v[..256]
     identity, stop 256, words (len << 19) | pos, FLAT_ESC escapes), real 32 B inline stores with their
     junk tails, put_cold_bm8 / put semantics (:2683-2740, :87-118), the range guard, x == y, failure.
     Cross-checked against ind_elimsim.eliminate (steps and final pieces) on every capture.
  2. PES-W with a REAL TailWindow: per side D node ids of the prev chain plus the head's cached
     (width, word), refilled after the step's stores, used for the next tails. Two collision rules:
       spec : the inventor's census rule (ind_pesw.py: shifted window != true window, or P in the
              shifted window), reload on it; the cached head is not otherwise corrected.
       fixed: runtime-implementable rules: C1 = base in W_s[1..D-1] (branch, reload side s);
              C2 = W_t[0] == P for t in {0, 1} (select: cached head := (w, word), no branch);
              back (W_s[0] == base) and x == y exit to the shipped code, then reload.
     Both use the unified predicated update (hoisted anchors, DUMMY unlink) and the branch-free join
     (32 B loads always; cold guard first; junk stores at stop on empty steps; second store at
     stop + (both ? m : 0), which keeps every store inside limit + 32).
     Every step of `fixed` asserts that each window equals the true prev walk and each cached head
     equals memory; every block compares the whole arena (both sides' links, widths, words), the
     live tape [0, stop), stop, failed, steps and remaining rows with BM8.
  3. Census: kinds, C1 / C2 / back rates, the eq-with-x == prev(y,1) case the spec rule misses,
     store-to-load forwarding hazards (u32 link-word load of the spec vs two u16 loads), stores.

Inputs: the 16 captures (../../captures, pin 10ffe9de12b6) and the exhaustive small suite of
research/explorations/bulk-operation-synthesis/blocks.py (every binary column n <= 8, ternary n <= 6,
limit 1 and 2, several primaries), plus seeded random, periodic and multi-cycle blocks.

    python3 ind_pesw_check.py            # everything, about 2-4 minutes
    python3 ind_pesw_check.py captures   # captures only
    python3 ind_pesw_check.py small      # small suites only
    python3 ind_pesw_check.py cex        # the smallest and the first capture counterexample to the spec rule
"""
import random
import sys
from pathlib import Path
from types import SimpleNamespace

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ind_elimsim as E  # noqa: E402  (validated node build; tuple-word replay used as a cross-check)
from load import blocks, load  # noqa: E402

ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT / "research/explorations/bulk-operation-synthesis"))

FLAT_SPACE = 1 << 19
FLAT_MASK = FLAT_SPACE - 1
FLAT_ESC = 8191
INLINE = 16


# ----------------------------------------------------------------------------------------- tape
def tape_new(limit):
    v = bytearray(limit + 32)
    v[:256] = bytes(range(256))
    return v


def _rd(v, a, k):
    assert 0 <= a and a + k <= len(v), ("tape read out of bounds", a, k, len(v))
    return bytes(v[a:a + k])


def _wr(v, a, data):
    assert 0 <= a and a + len(data) <= len(v), ("tape write out of bounds", a, len(data), len(v))
    v[a:a + len(data)] = data


def tget(v, x):
    p, n = x & FLAT_MASK, x >> 19
    if n >= FLAT_ESC:
        n = int.from_bytes(_rd(v, p - 4, 4), "little")
    return p, n


def put_safe(v, limit, stop, x, y):
    """FlatSlice::put (:87-118)."""
    if x == 0:
        return y, stop, False
    if y == 0:
        return x, stop, False
    a, m = tget(v, x)
    b, n = tget(v, y)
    ln = m + n
    prefix = 4 if ln >= FLAT_ESC else 0
    new = stop + ln + prefix
    if new > limit:
        return 0, stop, True
    p = stop + prefix
    if prefix:
        _wr(v, p - 4, ln.to_bytes(4, "little"))
    if m <= INLINE and n <= INLINE:
        u, w = _rd(v, a, INLINE), _rd(v, b, INLINE)
        _wr(v, p, u)
        _wr(v, p + m, w)
    else:
        u, w = _rd(v, a, m), _rd(v, b, n)
        _wr(v, p, u)
        _wr(v, p + m, w)
    return (min(ln, FLAT_ESC) << 19) | p, new, False


def copy_avx2(v, dst, src, ln):
    if ln <= 32:
        _wr(v, dst, _rd(v, src, 32))
    else:
        i = 0
        while i + 32 <= ln:
            _wr(v, dst + i, _rd(v, src + i, 32))
            i += 32
        _wr(v, dst + ln - 32, _rd(v, src + ln - 32, 32))


def put_cold(v, limit, stop, wx, wy):
    """put_cold_bm8 (:2683-2740), shared by both kernels."""
    m, pa = wx >> 19, wx & FLAT_MASK
    if m >= FLAT_ESC:
        if pa < 4 or pa > len(v):
            return put_safe(v, limit, stop, wx, wy)
        m = int.from_bytes(_rd(v, pa - 4, 4), "little")
    n, pb = wy >> 19, wy & FLAT_MASK
    if n >= FLAT_ESC:
        if pb < 4 or pb > len(v):
            return put_safe(v, limit, stop, wx, wy)
        n = int.from_bytes(_rd(v, pb - 4, 4), "little")
    total = m + n
    prefix = 4 if total >= FLAT_ESC else 0
    p = stop + prefix
    end = p + total
    if end > limit:
        return 0, stop, True
    if pa > limit or pb > limit or pa + m > p or pb + n > p or p > FLAT_MASK:
        return put_safe(v, limit, stop, wx, wy)
    if prefix:
        _wr(v, p - 4, total.to_bytes(4, "little"))
    copy_avx2(v, p, pa, m)
    copy_avx2(v, p + m, pb, n)
    return (min(total, FLAT_ESC) << 19) | p, end, False


# ---------------------------------------------------------------------------------------- arena
class Arena:
    """Narrow arena fields plus an access log (byte address, size) per step for forwarding."""
    __slots__ = ("pv", "nx", "wd", "wo", "log")

    def __init__(self, prev, nxt, width, word):
        self.pv = [list(prev[0]), list(prev[1])]
        self.nx = [list(nxt[0]), list(nxt[1])]
        self.wd = list(width)
        self.wo = list(word)
        self.log = None

    def L(self, kind, addr, size):
        if self.log is not None:
            self.log.append((kind, addr, size))

    # u16 halves at 16 id + 4 side (+0 prev, +2 next); width u32 at +8; word u32 at +12
    def prev(self, i, s):
        self.L("ld", 16 * i + 4 * s, 2)
        return self.pv[s][i]

    def next(self, i, s):
        self.L("ld", 16 * i + 4 * s + 2, 2)
        return self.nx[s][i]

    def link(self, i, s):                 # one u32 load of both halves (the spec's hoisted load)
        self.L("ld", 16 * i + 4 * s, 4)
        return self.pv[s][i], self.nx[s][i]

    def set_prev(self, i, s, v):
        self.L("st", 16 * i + 4 * s, 2)
        self.pv[s][i] = v

    def set_next(self, i, s, v):
        self.L("st", 16 * i + 4 * s + 2, 2)
        self.nx[s][i] = v

    def set_link(self, i, s, p, n):       # one u32 store
        self.L("st", 16 * i + 4 * s, 4)
        self.pv[s][i] = p
        self.nx[s][i] = n

    def width(self, i):
        self.L("ld", 16 * i + 8, 4)
        return self.wd[i]

    def word(self, i):
        self.L("ld", 16 * i + 12, 4)
        return self.wo[i]

    def ww(self, i):                      # one u64 load (width, word)
        self.L("ld", 16 * i + 8, 8)
        return self.wd[i], self.wo[i]

    def set_width(self, i, v):
        self.L("st", 16 * i + 8, 4)
        self.wd[i] = v

    def set_word(self, i, v):
        self.L("st", 16 * i + 12, 4)
        self.wo[i] = v

    def set_ww(self, i, w, o):            # one u64 store
        self.L("st", 16 * i + 8, 8)
        self.wd[i] = w
        self.wo[i] = o

    def state(self):
        return (self.pv[0], self.pv[1], self.nx[0], self.nx[1], self.wd, self.wo)


def words_int(word):
    """ind_elimsim words (tuples) to flat-tape words: atoms flat_atom(c) = (1 << 19) | c, gaps 0."""
    out = []
    for t in word:
        if len(t) == 0:
            out.append(0)
        else:
            assert len(t) == 1
            out.append((1 << 19) | t[0])
    return out


# ------------------------------------------------------------------------------------------ BM8
def bm8(A, v, limit, n, logsteps=False):
    """eliminate_narrow_bm8_avx2. Returns dict(steps, left, stop, failed, oor, kinds, logs)."""
    left, taken, stop, failed, oor = n, 0, 256, False, False
    x, y = A.prev(0, 0), A.prev(0, 1)
    aw, bw = A.width(x), A.width(y)
    wx, wy = A.word(x), A.word(y)
    logs = [] if logsteps else None
    while left != 0 and not failed:
        w = min(aw, bw)
        if (w - 1) % (1 << 32) >= left:
            oor = True
            break
        left -= w
        taken += 1
        if logsteps:
            A.log = []
        if x == y:
            px, py = A.prev(x, 0), A.prev(x, 1)
            A.set_next(px, 0, 0)
            A.set_next(py, 1, 0)
            x, y = px, py
            aw, bw = A.width(x), A.width(y)
            wx, wy = A.word(x), A.word(y)
            if logsteps:
                logs.append(("sc", A.log))
            continue
        if wx == 0:
            word = wy
        elif wy == 0:
            word = wx
        else:
            m, nn = wx >> 19, wy >> 19
            p = stop
            end = p + m + nn
            if m <= 32 and nn <= 32 and end <= limit:
                pa, pb = wx & FLAT_MASK, wy & FLAT_MASK
                u, t = _rd(v, pa, 32), _rd(v, pb, 32)
                _wr(v, p, u)
                _wr(v, p + m, t)
                stop = end
                word = ((m + nn) << 19) | p
            else:
                word, stop, failed = put_cold(v, limit, stop, wx, wy)
        if aw < bw:
            k = "lt"
            px = A.prev(x, 0)
            A.set_next(px, 0, 0)
            ny = A.next(y, 0)
            A.set_prev(x, 0, y)
            A.set_next(x, 0, ny)
            A.set_next(y, 0, x)
            A.set_prev(ny, 0, x)
            A.set_width(x, aw)
            A.set_word(x, word)
            bw -= aw
            if ny == 0:
                wx = word
            else:
                x = px
                aw, wx = A.width(x), A.word(x)
        elif aw > bw:
            k = "gt"
            py = A.prev(y, 1)
            A.set_next(py, 1, 0)
            nx = A.next(x, 1)
            A.set_prev(y, 1, x)
            A.set_next(y, 1, nx)
            A.set_next(x, 1, y)
            A.set_prev(nx, 1, y)
            A.set_width(y, bw)
            A.set_word(y, word)
            aw -= bw
            if nx == 0:
                wy = word
            else:
                y = py
                bw, wy = A.width(y), A.word(y)
        else:
            k = "eq"
            px = A.prev(x, 0)
            A.set_next(px, 0, 0)
            py0, ny0 = A.prev(y, 0), A.next(y, 0)
            A.set_prev(x, 0, py0)
            A.set_next(x, 0, ny0)
            A.set_next(py0, 0, x)
            A.set_prev(ny0, 0, x)
            py1 = A.prev(y, 1)
            A.set_next(py1, 1, 0)
            A.set_width(x, aw)
            A.set_word(x, word)
            if ny0 == 0:
                wx = word
            else:
                x = px
                aw, wx = A.width(x), A.word(x)
            y = py1
            bw, wy = A.width(y), A.word(y)
        if logsteps:
            logs.append((k, A.log))
    A.log = None
    A.pv[0][0] = x
    A.pv[1][0] = y
    if x:
        A.wd[x] = aw
    if y:
        A.wd[y] = bw
    return dict(steps=taken, left=left, stop=stop, failed=failed, oor=oor, logs=logs)


# ---------------------------------------------------------------------------------------- PES-W
def walk(A, s, t, k):
    out = []
    for _ in range(k):
        t = A.pv[s][t]
        out.append(t)
    return out


def pesw(A, v, limit, n, D, rule, census, u32link=False, logsteps=False):
    """PES-W with a register TailWindow of depth D. rule 'spec' or 'fixed' (see module doc).
    The arena gets one DUMMY node (id = len) that is removed before return."""
    dummy = len(A.wd)
    for s in (0, 1):
        A.pv[s].append(0)
        A.nx[s].append(0)
    A.wd.append(0)
    A.wo.append(0)
    left, taken, stop, failed, oor = n, 0, 256, False, False
    x, y = A.prev(0, 0), A.prev(0, 1)
    aw, bw = A.width(x), A.width(y)
    wx, wy = A.word(x), A.word(y)
    logs = [] if logsteps else None

    def reload(t, tail):
        Wt = walk(A, t, tail, D)
        return Wt, A.ww(Wt[0])

    W = [None, None]
    HD = [None, None]
    W[0], HD[0] = reload(0, x)
    W[1], HD[1] = reload(1, y)
    while left != 0 and not failed:
        w = min(aw, bw)
        if (w - 1) % (1 << 32) >= left:
            oor = True
            break
        left -= w
        taken += 1
        if logsteps:
            A.log = []
        if x == y:                                     # rare exit: shipped self-close, then reload
            census["sc"] += 1
            px, py = A.prev(x, 0), A.prev(x, 1)
            A.set_next(px, 0, 0)
            A.set_next(py, 1, 0)
            x, y = px, py
            aw, bw = A.width(x), A.width(y)
            wx, wy = A.word(x), A.word(y)
            W[0], HD[0] = reload(0, x)
            W[1], HD[1] = reload(1, y)
            if logsteps:
                logs.append(("sc", A.log))
            continue
        lt, gt = aw < bw, aw > bw
        eq = not lt and not gt
        s = 1 if gt else 0
        P, base = (y, x) if gt else (x, y)
        pP = W[s][0]                                   # prev(P, s): the side-s window head
        if rule == "fixed":
            assert pP == A.pv[s][P]
        census["kind"][0 if lt else 1 if gt else 2] += 1
        # join operands and both 32 B loads, every step
        m, nn = wx >> 19, wy >> 19
        pa, pb = wx & FLAT_MASK, wy & FLAT_MASK
        assert pa <= limit and pb <= limit
        u, tt = _rd(v, pa, 32), _rd(v, pb, 32)
        both = wx != 0 and wy != 0
        end = stop + m + nn
        cold = both and (m > 32 or nn > 32 or end > limit)
        if pP == base:                                 # rare exit: back case, shipped code per kind
            census["back"] += 1
            if not both:
                word = wy if wx == 0 else wx
            elif not cold:
                _wr(v, stop, u)
                _wr(v, stop + m, tt)
                word = ((m + nn) << 19) | stop
                stop = end
            else:
                word, stop, failed = put_cold(v, limit, stop, wx, wy)
            if lt:
                px = A.prev(x, 0); A.set_next(px, 0, 0); ny = A.next(y, 0)
                A.set_prev(x, 0, y); A.set_next(x, 0, ny); A.set_next(y, 0, x); A.set_prev(ny, 0, x)
                A.set_width(x, aw); A.set_word(x, word); bw -= aw
                if ny == 0:
                    wx = word
                else:
                    x = px; aw, wx = A.width(x), A.word(x)
            elif gt:
                py = A.prev(y, 1); A.set_next(py, 1, 0); nx = A.next(x, 1)
                A.set_prev(y, 1, x); A.set_next(y, 1, nx); A.set_next(x, 1, y); A.set_prev(nx, 1, y)
                A.set_width(y, bw); A.set_word(y, word); aw -= bw
                if nx == 0:
                    wy = word
                else:
                    y = py; bw, wy = A.width(y), A.word(y)
            else:
                px = A.prev(x, 0); A.set_next(px, 0, 0)
                py0, ny0 = A.prev(y, 0), A.next(y, 0)
                A.set_prev(x, 0, py0); A.set_next(x, 0, ny0); A.set_next(py0, 0, x); A.set_prev(ny0, 0, x)
                py1 = A.prev(y, 1); A.set_next(py1, 1, 0)
                A.set_width(x, aw); A.set_word(x, word)
                if ny0 == 0:
                    wx = word
                else:
                    x = px; aw, wx = A.width(x), A.word(x)
                y = py1; bw, wy = A.width(y), A.word(y)
            W[0], HD[0] = reload(0, x)
            W[1], HD[1] = reload(1, y)
            if logsteps:
                logs.append(("back", A.log))
            continue
        # hoisted anchor loads (before any store)
        if u32link:
            pb_, nb_ = A.link(base, s)
        else:
            pb_, nb_ = A.prev(base, s), A.next(base, s)
        Qa = pb_ if eq else base                       # = gt ? x : (eq ? prev(y,0) : y)
        nq = nb_                                       # = gt ? next(x,1) : next(y,0)
        # spec rule needs the pre-step walks (oracle); fixed rule uses only window registers
        if rule in ("spec", "spec_c2"):
            pre = [walk(A, 0, x, D + 1), walk(A, 1, y, D + 1)]
        c1 = base in W[s][1:D]                         # runtime C1 (fixed rule)
        # join: cold guard first, then branch-free inline path (junk stores when not both)
        if cold:
            word, stop, failed = put_cold(v, limit, stop, wx, wy)
            census["cold"] += 1
        else:
            p2 = stop + m if both else stop
            _wr(v, stop, u)
            _wr(v, p2, tt)
            census["stores32"] += 2
            if not both:
                census["junk32"] += 2
            word = (((m + nn) << 19) | stop) if both else (wy if wx == 0 else wx)
            stop = end if both else stop
        # unified side-s move, no kind branch
        A.set_next(pP, s, 0)
        A.set_link(P, s, Qa, nq)
        A.set_next(Qa, s, P)
        A.set_prev(nq, s, P)                           # nq == 0 writes the sentinel (as shipped)
        A.set_ww(P, w, word)
        A.set_next(W[1][0] if eq else dummy, 1, 0)     # eq: py1 = prev(y,1) = W1[0]
        census["c1"] += c1
        c2 = [W[0][0] == P, W[1][0] == P]
        census["c2_hold"] += (c2[0] and gt) + (c2[1] and lt)
        census["c2_eq_adv"] += (c2[1] and eq)
        adv0, adv1 = (lt or eq), (gt or eq)
        if rule in ("fixed", "spec_c2"):
            for t in (0, 1):
                if c2[t]:
                    HD[t] = (w, word)                 # select, no branch
        if c2[1] and eq and census.get("first_c2_eq") is None:
            census["first_c2_eq"] = dict(step=taken, x=x, y=y, aw=aw, bw=bw, w=w, new_word=word,
                                         cached_head=HD[1], memory_head=(A.wd[x], A.wo[x]))
        # next tails from the window registers
        if adv0:
            x2, (aw2, wx2) = W[0][0], HD[0]
        else:
            x2, aw2, wx2 = x, aw - bw, wx
        if adv1:
            y2, (bw2, wy2) = W[1][0], HD[1]
        else:
            y2, bw2, wy2 = y, bw - aw, wy
        x, y, aw, bw, wx, wy = x2, y2, aw2, bw2, wx2, wy2
        # window shift and refill (loads after the stores)
        for t, adv in ((0, adv0), (1, adv1)):
            if adv:
                last = W[t][D - 1]
                W[t] = W[t][1:] + [A.prev(last, t)]
                HD[t] = A.ww(W[t][0])
        if rule in ("spec", "spec_c2"):
            post = [walk(A, 0, x, D), walk(A, 1, y, D)]
            p0 = pre[0][1:1 + D] if adv0 else pre[0][0:D]
            p1 = pre[1][1:1 + D] if adv1 else pre[1][0:D]
            if p0 != post[0] or p1 != post[1] or P in p0 or P in p1:
                census["coll_spec"] += 1
                W[0], HD[0] = reload(0, x)
                W[1], HD[1] = reload(1, y)
        else:
            if c1:
                W[s], HD[s] = reload(s, x if s == 0 else y)
            # exactness of the representation, every step
            assert W[0] == walk(A, 0, x, D) and W[1] == walk(A, 1, y, D), ("window", taken)
            assert HD[0] == (A.wd[W[0][0]], A.wo[W[0][0]]) and HD[1] == (A.wd[W[1][0]], A.wo[W[1][0]]), \
                ("cached head", taken)
        if logsteps:
            logs.append((("lt", "gt", "eq")[0 if lt else 1 if gt else 2], A.log))
    A.log = None
    A.pv[0][0] = x
    A.pv[1][0] = y
    if x:
        A.wd[x] = aw
    if y:
        A.wd[y] = bw
    for s in (0, 1):
        assert A.nx[s][dummy] == 0 and A.pv[s][dummy] == 0
        A.pv[s].pop()
        A.nx[s].pop()
    A.wd.pop()
    A.wo.pop()
    return dict(steps=taken, left=left, stop=stop, failed=failed, oor=oor, logs=logs)


def new_census():
    return dict(sc=0, back=0, kind=[0, 0, 0], c1=0, c2_hold=0, c2_eq_adv=0, coll_spec=0, cold=0,
                stores32=0, junk32=0)


# ----------------------------------------------------------------------------- forwarding census
def forwarding(logs, k_back):
    """Store-to-load forwarding classes for loads, against stores of the same step (earlier in
    program order) and of the previous k_back steps. A load is 'fwd_ok' if the youngest older
    overlapping store contains it, 'fwd_fail' if the youngest overlapping store only partially
    covers it (Skylake cannot forward; the load waits for the store to commit)."""
    ok = fail = loads = 0
    hist = []
    for _k, acc in logs:
        cur = []
        for kind, a, sz in acc:
            if kind == "st":
                cur.append((a, sz))
                continue
            loads += 1
            hit = None
            for st in reversed(cur):
                if st[0] < a + sz and a < st[0] + st[1]:
                    hit = st
                    break
            if hit is None:
                for prevstep in reversed(hist):
                    for st in reversed(prevstep):
                        if st[0] < a + sz and a < st[0] + st[1]:
                            hit = st
                            break
                    if hit is not None:
                        break
            if hit is None:
                continue
            if hit[0] <= a and a + sz <= hit[0] + hit[1]:
                ok += 1
            else:
                fail += 1
        hist.append(cur)
        if len(hist) > k_back:
            hist.pop(0)
    return loads, ok, fail


# --------------------------------------------------------------------------------- run one block
def arena_of(B):
    prev, nxt, width, word, _kind, _ns = E.arena(B)
    return prev, nxt, width, words_int(word)


def compare(a, b):
    return a.state() == b.state()


def run_block(prev, nxt, width, word, n, limit, D, rules=("fixed", "spec"), logsteps=False,
              u32link=False):
    A0 = Arena(prev, nxt, width, word)
    v0 = tape_new(limit)
    r0 = bm8(A0, v0, limit, n, logsteps=logsteps)
    out = dict(bm8=r0)
    for rule in rules:
        A1 = Arena(prev, nxt, width, word)
        v1 = tape_new(limit)
        c = new_census()
        try:
            r1 = pesw(A1, v1, limit, n, D, rule, c, u32link=u32link, logsteps=logsteps)
            same = (compare(A0, A1) and v0[:r0["stop"]] == v1[:r1["stop"]]
                    and all(r0[k] == r1[k] for k in ("steps", "left", "stop", "failed", "oor")))
            err = None
        except AssertionError as e:
            r1, same, err = None, False, repr(e)
        out[rule] = dict(r=r1, same=same, census=c, err=err)
    return out


# ------------------------------------------------------------------------------------ small blocks
def strips_lim(L, p, lim):
    n = len(L)
    cnt = np.bincount(np.asarray(L, dtype=np.int64), minlength=256)
    at = np.concatenate([[0], np.cumsum(cnt)[:-1]]).astype(np.int64)
    v, i = [], 0
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        c, w = int(L[i]), j - i
        to = int(at[c])
        at[c] += w
        if w > lim:
            if i <= p < j:
                k = p - i
                if k > 0:
                    v.append((i, to, k, c))
                if k + 1 < w:
                    v.append((p + 1, to + k + 1, w - k - 1, c))
            else:
                v.append((i, to, w, c))
        i = j
    return np.array(v, dtype=np.int64).reshape(-1, 4)


def bwt(t):
    n = len(t)
    tt = t + t
    order = sorted(range(n), key=lambda i: tt[i:i + n])
    L = [t[(i - 1) % n] for i in order]
    return L, order.index(0)


def small_cases(rng):
    import blocks as SB  # bulk-operation-synthesis/blocks.py
    for b in SB.exhaustive_suite():
        yield b.name, list(b.col), b.primary, b.limit
    for b in SB.fixed_suite():
        yield b.name, list(b.col), b.primary, b.limit
    # seeded random / periodic / multi-cycle texts through a real rotation sort
    def fib(k):
        a, b = [0], [0, 1]
        while len(b) < k:
            a, b = b, b + a
        return b[:k]

    def thue(k):
        return [bin(i).count("1") & 1 for i in range(k)]

    texts = []
    for q, reps in ((3, 7), (5, 11), (7, 9), (2, 40), (13, 6)):
        base = [rng.randrange(3) for _ in range(q)]
        texts.append((f"periodic_q{q}x{reps}", base * reps))
    texts += [("fib233", fib(233)), ("thue256", thue(256)), ("fib610", fib(610))]
    for i in range(60):
        n = rng.randrange(20, 400)
        q = rng.choice((2, 3, 4, 8))
        t, c = [], 0
        while len(t) < n:                        # run-structured random text: long L runs
            c = rng.randrange(q)
            t += [c] * rng.choice((1, 1, 2, 3, 5, 8, 17, 30))
        texts.append((f"rand{i}_n{len(t)}_q{q}", t[:n]))
    for name, t in texts:
        L, p = bwt(t)
        for lim in (1, 2, 4, 16):
            yield f"{name}_l{lim}", L, p, lim
        yield f"{name}_pmid_l1", L, len(L) // 2, 1   # arbitrary primary: multi-cycle walks


def run_small(D_list=(1, 2, 3, 4)):
    rng = random.Random(4011)
    cases = list(small_cases(rng))
    tot = dict(cases=0, steps=0, sc=0, back=0, c2_eq_adv=0)
    bad = {("fixed", D): [] for D in D_list}
    bad.update({("spec", D): [] for D in D_list})
    errs = []
    for name, L, p, lim in cases:
        st = strips_lim(L, p, lim)
        n = len(L)
        B = SimpleNamespace(strips=st, n=n)
        try:
            prev, nxt, width, word = arena_of(B)
        except AssertionError:
            continue
        tot["cases"] += 1
        for D in D_list:
            for limit in (4096, 300):            # roomy tape, and a tape that can fail
                o = run_block(prev, nxt, width, word, n, limit, D, rules=("fixed", "spec", "spec_c2"))
                if D == D_list[0] and limit == 4096:
                    tot["steps"] += o["bm8"]["steps"]
                    tot["sc"] += o["fixed"]["census"]["sc"]
                    tot["back"] += o["fixed"]["census"]["back"]
                    tot["c2_eq_adv"] += o["fixed"]["census"]["c2_eq_adv"]
                for rule in ("fixed", "spec", "spec_c2"):
                    if not o[rule]["same"]:
                        bad.setdefault((rule, D), []).append((name, tuple(L), p, lim, limit, o[rule]["err"]))
                        if o[rule]["err"] and rule == "fixed":
                            errs.append((name, D, limit, o[rule]["err"]))
    print(f"small suites: {tot['cases']} blocks, {tot['steps']} BM8 steps at D=1 "
          f"(self-close {tot['sc']}, back {tot['back']}, eq with x == prev(y,1) {tot['c2_eq_adv']})")
    for D in D_list:
        sb = bad.get(("spec", D), [])
        small = min(sb, key=lambda r: (len(r[1]), r[1], r[2])) if sb else None
        print(f"   D={D}: fixed rule mismatches {len(bad.get(('fixed', D), []))}; spec rule mismatches "
              f"{len(sb)} (block x tape runs); spec rule + C2 select mismatches {len(bad.get(('spec_c2', D), []))}" +
              (f"; smallest spec failure: L={small[1]} p={small[2]} LIMIT={small[3]}" if small else ""))
    for e in errs[:5]:
        print("   fixed-rule assertion:", e)
    return bad


# -------------------------------------------------------------------------------------- captures
def run_captures(D_list=(1, 2, 3, 4)):
    agg = {}
    for b in blocks():
        B = load(b)
        prev, nxt, width, word = arena_of(B)
        # cross-check the BM8 model against the validated tuple replay
        ref = E.arena(B)
        P0 = [l[:] for l in ref[0]]
        N0 = [l[:] for l in ref[1]]
        W0 = ref[2][:]
        O0 = ref[3][:]
        st_ref, _p, _pb = E.eliminate(P0, N0, W0, O0, B.n)
        fin_ref = E.final_pieces(P0, N0, W0, O0)
        g = b[0]
        a = agg.setdefault(g, dict(steps=0, kind=[0, 0, 0], sc=0, back=0, cold=0, junk32=0, stores32=0,
                                   c1={D: 0 for D in D_list}, c2_hold=0, c2_eq_adv=0,
                                   spec={D: 0 for D in D_list}, specbad={D: 0 for D in D_list},
                                   fixedbad={D: 0 for D in D_list}, specc2bad={D: 0 for D in D_list},
                                   model_ok=True, small_tape_ok=True,
                                   fw={}))
        for D in D_list:
            log = (D == 2)
            o = run_block(prev, nxt, width, word, B.n, FLAT_SPACE, D, logsteps=log,
                          rules=("fixed", "spec", "spec_c2"))
            r0 = o["bm8"]
            if D == D_list[0]:
                # BM8 model vs ind_elimsim: steps and final top list (widths; words compared as bytes)
                A0 = Arena(prev, nxt, width, word)
                v0 = tape_new(FLAT_SPACE)
                bm8(A0, v0, FLAT_SPACE, B.n)
                fin = []
                i = A0.nx[0][0]
                while i:
                    wv = A0.wo[i]
                    pp, ln = tget(v0, wv)
                    fin.append((i, A0.wd[i], tuple(v0[pp:pp + ln]) if wv else ()))
                    i = A0.nx[0][i]
                a["model_ok"] &= (r0["steps"] == st_ref and fin == fin_ref)
                c = o["fixed"]["census"]
                a["steps"] += r0["steps"]
                for k in range(3):
                    a["kind"][k] += c["kind"][k]
                for k in ("sc", "back", "cold", "junk32", "stores32", "c2_hold", "c2_eq_adv"):
                    a[k] += c[k]
            a["c1"][D] += o["fixed"]["census"]["c1"]
            a["spec"][D] += o["spec"]["census"]["coll_spec"]
            a["specbad"][D] += (not o["spec"]["same"])
            a["specc2bad"][D] += (not o["spec_c2"]["same"])
            if D == 2 and not o["spec"]["same"] and a.get("first_bad") is None:
                a["first_bad"] = (f"{g}-b{b[1]}", o["spec"]["census"].get("first_c2_eq"))
            a["fixedbad"][D] += (not o["fixed"]["same"])
            if log:
                # forwarding census: BM8, PES-W with two u16 link loads, PES-W with the spec's u32 load
                o32 = run_block(prev, nxt, width, word, B.n, FLAT_SPACE, D, rules=("fixed",), logsteps=True,
                                u32link=True)
                for name, logs in (("bm8", r0["logs"]), ("pesw_u16", o["fixed"]["r"]["logs"]),
                                   ("pesw_u32", o32["fixed"]["r"]["logs"])):
                    for kb in (1, 2):
                        ld, ok, fail = forwarding(logs, kb)
                        f = a["fw"].setdefault((name, kb), [0, 0, 0])
                        f[0] += ld
                        f[1] += ok
                        f[2] += fail
                    st = sum(1 for _k, acc in logs for kind, _a, _s in acc if kind == "st")
                    f = a["fw"].setdefault((name, "arena_stores"), [0])
                    f[0] += st
            # a small tape (4096 B, production's minimum): both kernels must fail identically
            if D == 2:
                os_ = run_block(prev, nxt, width, word, B.n, 4096, D, rules=("fixed",))
                a["small_tape_ok"] &= os_["fixed"]["same"]
        print(f"{g}-b{b[1]}: steps {r0['steps']}  done", flush=True)
    for g, a in agg.items():
        s = a["steps"]
        print(f"\n{g}: steps {s}; BM8 model == ind_elimsim (steps, final pieces) {a['model_ok']}; "
              f"lt/gt/eq {a['kind'][0] / s:.4f}/{a['kind'][1] / s:.4f}/{a['kind'][2] / s:.4f}; "
              f"self-close {a['sc']} back {a['back']} cold {a['cold'] / s:.4f}")
        print("   fixed rule exact (whole arena, live tape, stop, failed, steps): " +
              " ".join(f"D={D} {'True' if a['fixedbad'][D] == 0 else 'FALSE x' + str(a['fixedbad'][D])}"
                       for D in D_list) + f"; 4096 B tape (failures) exact {a['small_tape_ok']}")
        print("   spec rule exact: " + " ".join(f"D={D} {a['specbad'][D] == 0} (bad blocks {a['specbad'][D]})"
                                               for D in D_list) +
              "; spec rule + C2 select exact: " + " ".join(f"D={D} {a['specc2bad'][D] == 0}" for D in D_list))
        if a.get("first_bad"):
            print(f"   first spec-rule failure: {a['first_bad'][0]}, first eq step with x == prev(y,1): {a['first_bad'][1]}")
        print("   C1 (branch, reload) per step: " + " ".join(f"D={D} {a['c1'][D] / s:.4f}" for D in D_list) +
              "; spec census rule per step: " + " ".join(f"D={D} {a['spec'][D] / s:.4f}" for D in D_list))
        print(f"   C2 (select): P == W_t[0] on the non-advancing side {a['c2_hold'] / s:.4f}/step; "
              f"eq with x == prev(y,1) (missed by the spec rule) {a['c2_eq_adv'] / s:.4f}/step "
              f"({a['c2_eq_adv']} steps)")
        print(f"   32 B stores {a['stores32'] / s:.3f}/step, of which junk (empty step) {a['junk32'] / s:.3f}/step")
        for name in ("bm8", "pesw_u16", "pesw_u32"):
            st = a["fw"][(name, "arena_stores")][0]
            line = f"   {name:9s} arena stores {st / s:.3f}/step;"
            for kb in (1, 2):
                ld, ok, fail = a["fw"][(name, kb)]
                line += (f"  window {kb} step(s): loads {ld / s:.3f}/step, forwarded {ok / s:.3f}, "
                         f"forwarding failures {fail / s:.4f}/step")
            print(line)
    return agg


# ------------------------------------------------------------------------------- counterexamples
def bands(A, v):
    """Final pieces in side-0 order: (width, spelled word bytes)."""
    out, i, seen = [], A.pv[0][0], 0
    while i != 0 and seen <= len(A.wd):
        p, ln = tget(v, A.wo[i]) if A.wo[i] else (0, 0)
        out.append((A.wd[i], list(v[p:p + ln])))
        i, seen = A.pv[0][i], seen + 1
    return out[::-1]


def run_cex():
    """The smallest spec-rule counterexample (exhaustive small suite) and the first capture one."""
    for L, p, lim in (((1, 0, 0), 0, 1), ((0, 1, 0, 0), 0, 1)):
        st = strips_lim(list(L), p, lim)
        n = len(L)
        prev, nxt, width, word = arena_of(SimpleNamespace(strips=st, n=n))
        res = {}
        for rule in ("bm8", "spec", "spec_c2", "fixed"):
            A = Arena(prev, nxt, width, word)
            v = tape_new(4096)
            c = new_census()
            r = bm8(A, v, 4096, n) if rule == "bm8" else pesw(A, v, 4096, n, 2, rule, c)
            res[rule] = (bands(A, v), c.get("first_c2_eq"))
        print(f"L={L} p={p} LIMIT={lim} strips (from, to, w, byte) {st.tolist()}")
        print(f"   first eq step with x == prev(y,1): {res['spec'][1]}")
        for rule in ("bm8", "spec", "spec_c2", "fixed"):
            print(f"   {rule:8s} bands (width, word): {res[rule][0]}")
    B = load(("dev", 25))
    prev, nxt, width, word = arena_of(B)
    res = {}
    for rule in ("bm8", "spec"):
        A = Arena(prev, nxt, width, word)
        v = tape_new(FLAT_SPACE)
        c = new_census()
        r = bm8(A, v, FLAT_SPACE, B.n) if rule == "bm8" else pesw(A, v, FLAT_SPACE, B.n, 2, rule, c)
        res[rule] = (bands(A, v), c.get("first_c2_eq"))
    b0, b1 = res["bm8"][0], res["spec"][0]
    diff = [i for i, (a, b) in enumerate(zip(b0, b1)) if a != b]
    mass = lambda bs: sum(w * (len(wd) + 1) for w, wd in bs)
    print(f"dev-b25 D=2: first eq step with x == prev(y,1): {res['spec'][1]}")
    print(f"   bands shipped {len(b0)} spec {len(b1)}, differing {len(diff)}; output mass sum w*(len+1): "
          f"shipped {mass(b0)} (n {B.n}), spec {mass(b1)}")
    if diff:
        i = diff[0]
        print(f"   first differing band {i}: shipped width {b0[i][0]} word length {len(b0[i][1])}; "
              f"spec width {b1[i][0]} word length {len(b1[i][1])}")


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    if what == "cex":
        run_cex()
    if what in ("all", "captures"):
        run_captures()
    if what in ("all", "small"):
        run_small()
