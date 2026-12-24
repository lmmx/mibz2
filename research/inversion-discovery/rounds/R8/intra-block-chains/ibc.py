"""R8 intra-block-chains: shared kernels (build-free analysis; ANALYSIS ORACLES sa, lcp, isa used for counting only).

Conventions (tools/blocks.py): F = sorted(L); psi[j] = L-row of F-row j's occurrence; x_0 = p, x_{t+1} = psi[x_t];
T[t] = F[x_t]; sa[x_t] = t. psi is an interval exchange whose pieces are the F-images of the maximal L-runs, in
F-order = byte-major, L-position order inside a byte (stable). For F-row y in piece k:
    psi(y) = Lstart[k] + (y - Fstart[k]).
The select of the B2 law (R5 parse-vs-ranks) at a first visit q is psi(x_{q-1}) with x_{q-1} in an unvisited piece.

Mechanism inputs: maximal runs (start, width, byte) only -> pieces -> sub-pieces -> 16-B lines.
Decode-order model: tau[t] = decode time of text position t (distinct ints); "decoded before" = smaller tau.
"""
from __future__ import annotations

import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

# ---------------------------------------------------------------------------------------------- pieces and lines
# line formats: (slots, offset bits b_o (line width <= 2^b_o - 1), L-delta bits b_l, flag bits)
# bits: Fbase 20 + Lbase 20 + slots*b_o (o1..o_{K-1}, oEnd) + (slots-1)*b_l + flags <= 128
FORMATS = {
    "F4": (4, 9, 16, 4),    # 20+20+36+48+4 = 128; one anchor flag per slot
    "F4b": (4, 10, 15, 3),  # 20+20+40+45+3 = 128
    "F5": (5, 8, 11, 4),    # 20+20+40+44+4 = 128 (4 interior compares + end: outside the <= 3-4 window)
    "F3": (3, 16, 20, 0),   # 20+20+48+40 = 128 (5.33 B/run ceiling)
}


def fmt_bits(f):
    k, bo, bl, fl = FORMATS[f]
    return 20 + 20 + k * bo + (k - 1) * bl + fl


def pieces(b):
    """F-order pieces of psi from maximal runs: Fstart, Lstart, width, byte, run index (L-order)."""
    st, ln, by = b.runs()
    ford = np.argsort(by, kind="stable")
    w = ln[ford].astype(np.int64)
    Fs = np.concatenate(([0], np.cumsum(w)[:-1])).astype(np.int64)
    Ls = st[ford].astype(np.int64)
    return Fs, Ls, w, by[ford], ford


def check_psi(b, Fs, Ls, w):
    """assert psi(y) = Lstart[k] + (y - Fstart[k]) on every row (exact identity)"""
    k = np.repeat(np.arange(len(Fs)), w)
    y = np.arange(b.n)
    got = Ls[k] + (y - Fs[k])
    assert (got == b.psi()).all()


def subpieces(Fs, Ls, w, by, wmax):
    """split pieces wider than wmax into consecutive chunks (an IET piece may be cut anywhere; exact)"""
    cnt = (w + wmax - 1) // wmax
    par = np.repeat(np.arange(len(w)), cnt)
    first = np.concatenate(([0], np.cumsum(cnt)[:-1]))
    j = np.arange(len(par)) - first[par]
    sF = Fs[par] + j * wmax
    sL = Ls[par] + j * wmax
    sw = np.minimum(wmax, w[par] - j * wmax)
    return sF, sL, sw, by[par], par


def pack_lines(sF, sL, sw, sby, fmt):
    """greedy F-order packing: a line takes consecutive sub-pieces while: <= slots, same byte bucket,
    line width <= 2^b_o - 1, L-delta from the line's first L-start <= 2^b_l - 1.
    Returns line_of[sub-piece], slot_of[sub-piece], line_start_sub (array of first sub-piece per line)."""
    k, bo, bl, _ = FORMATS[fmt]
    wlim = (1 << bo) - 1
    llim = (1 << bl) - 1
    m = len(sF)
    F = sF.tolist(); Lw = sL.tolist(); W = sw.tolist(); by = sby.tolist()
    line_of = [0] * m
    slot_of = [0] * m
    starts = []
    i = 0
    ln = 0
    while i < m:
        starts.append(i)
        f0, l0, b0 = F[i], Lw[i], by[i]
        line_of[i] = ln; slot_of[i] = 0
        j = i + 1
        s = 1
        while j < m and s < k and by[j] == b0 and F[j] + W[j] - f0 <= wlim and Lw[j] - l0 <= llim:
            line_of[j] = ln; slot_of[j] = s
            s += 1; j += 1
        i = j
        ln += 1
    return np.array(line_of, np.int64), np.array(slot_of, np.int64), np.array(starts, np.int64)


def build(b, fmt="F4", check=True):
    Fs, Ls, w, by, ford = pieces(b)
    if check:
        check_psi(b, Fs, Ls, w)
    k, bo, bl, _ = FORMATS[fmt]
    wmax = (1 << bo) - 1
    sF, sL, sw, sby, par = subpieces(Fs, Ls, w, by, wmax)
    line_of, slot_of, lstart = pack_lines(sF, sL, sw, sby, fmt)
    return dict(Fs=Fs, Ls=Ls, w=w, by=by, ford=ford, sF=sF, sL=sL, sw=sw, sby=sby, par=par,
                line_of=line_of, slot_of=slot_of, lstart=lstart, fmt=fmt)


def piece_of_rows(sF, rows):
    return np.searchsorted(sF, rows, side="right") - 1


# ---------------------------------------------------------------------------------------------- decode orders
def seg_equal(n, C):
    """M1: C equal text segments (idealised: anchors at KNOWN text offsets j n / C)."""
    a = (np.arange(C, dtype=np.int64) * n) // C
    return a


def seg_anchor_rows(b, K, rng_seed=None):
    """M2: anchors = p plus K-1 width-1 runs at row quantiles (known ROWS, unknown text offsets).
    Returns (text starts sorted, processing order of segments = anchor row order with the root first, anchor rows)."""
    st, ln, by = b.runs()
    w1 = st[ln == 1]
    targets = (np.arange(1, K, dtype=np.int64) * b.n) // K
    idx = np.searchsorted(w1, targets)
    idx = np.clip(idx, 0, len(w1) - 1)
    rows = np.unique(w1[idx])
    rows = rows[rows != b.p]
    rows = np.concatenate(([b.p], rows))           # root first (time 0)
    tpos = b.sa[rows].astype(np.int64)
    assert tpos[0] == 0
    order_text = np.argsort(tpos, kind="stable")
    a = tpos[order_text]                            # segment text starts, ascending
    # processing rank of each text-ordered segment: anchor index in row order (root = 0)
    proc_rank = np.empty(len(rows), np.int64)
    proc_rank[order_text] = np.arange(len(rows))    # proc_rank[anchor idx] = text seg index
    seg_of_anchor = proc_rank                       # anchor i (row order, root first) -> text segment
    return a, seg_of_anchor, rows


def tau_lockstep(n, a):
    """byte-lockstep, one lane per segment: tau = loc * K + seg (distinct)"""
    K = len(a)
    seg = np.searchsorted(a, np.arange(n), side="right") - 1
    loc = np.arange(n) - a[seg]
    return loc * K + seg, seg, loc


def tau_listsched(n, a, seg_proc_order, lanes):
    """byte-paced list schedule: segments taken in seg_proc_order (text-segment indices) by `lanes` lanes,
    each starting when a lane frees; tau = (start + loc) * K + seg. Returns tau, seg, loc, starts, makespan."""
    K = len(a)
    lens = np.diff(np.append(a, n))
    free = [0] * lanes
    start = np.zeros(K, np.int64)
    for sidx in seg_proc_order:
        li = min(range(lanes), key=lambda z: free[z])
        start[sidx] = free[li]
        free[li] += int(lens[sidx])
    seg = np.searchsorted(a, np.arange(n), side="right") - 1
    loc = np.arange(n) - a[seg]
    tau = (start[seg] + loc) * K + seg
    return tau, seg, loc, start, max(free)


# ---------------------------------------------------------------------------------------------- restricted LZ
class LcpRMQ:
    def __init__(self, lcp):
        self.lv = ct.sparse_table(lcp.astype(np.int32))

    def q(self, lo, hi):
        return ct.rmq(self.lv, lo, hi)


def nearest_smaller(key_rank):
    """PSV/NSV in rank order of a distinct int key"""
    lv = ct.sparse_table(key_rank)
    psv, nsv = ct.psv_nsv(key_rank, lv)
    del lv
    return psv, nsv


def lpf_from_ns(sa, rmq, psv, nsv, cap_t, n, rank_mask=None):
    """capped longest allowed factor per text position from nearest-allowed ranks.
    cap: min(rotation lcp, n - max(s, t), cap_t[t]). Returns LPF[t], SRC[t] (text pos, -1)."""
    N = len(sa)
    k = np.arange(N, dtype=np.int64)
    a = sa.astype(np.int64)
    l1 = np.zeros(N, np.int64)
    s = np.flatnonzero(psv >= 0)
    if rank_mask is not None:
        s = s[rank_mask[s]]
    l1[s] = rmq.q(psv[s] + 1, k[s]).astype(np.int64)
    s1 = np.where(psv >= 0, a[np.maximum(psv, 0)], -1)
    l1 = np.minimum(l1, n - np.maximum(s1, a))
    l2 = np.zeros(N, np.int64)
    s = np.flatnonzero(nsv >= 0)
    if rank_mask is not None:
        s = s[rank_mask[s]]
    l2[s] = rmq.q(k[s] + 1, nsv[s]).astype(np.int64)
    s2 = np.where(nsv >= 0, a[np.maximum(nsv, 0)], -1)
    l2 = np.minimum(l2, n - np.maximum(s2, a))
    take1 = l1 >= l2
    lr = np.where(take1, l1, l2)
    src = np.where(take1, s1, s2)
    lr = np.maximum(lr, 0)
    LPF = np.empty(N, np.int64)
    LPF[a] = lr
    SRC = np.empty(N, np.int64)
    SRC[a] = np.where(lr > 0, src, -1)
    LPF = np.minimum(LPF, cap_t)
    return LPF, SRC


def greedy_segments(LPF, SRC, a, n):
    """greedy parse inside each segment (forced cut at segment ends); returns phrase starts, lengths, sources"""
    ends = np.append(a[1:], n)
    Ll = LPF.tolist()
    st = []
    for s0, e0 in zip(a.tolist(), ends.tolist()):
        t = s0
        while t < e0:
            st.append(t)
            t += max(1, Ll[t])
    st = np.array(st, np.int64)
    nxt = np.append(st[1:], n)
    ln = nxt - st
    src = SRC[st]
    src = np.where(LPF[st] > 0, src, -1)
    return st, ln, src


# ---------------------------------------------------------------------------------------------- B2 census
def lru_misses(lines, size, ways=4, line=64):
    nsets = size // (line * ways)
    sets = [[] for _ in range(nsets)]
    miss = 0
    for ln in lines:
        s = sets[ln % nsets]
        if ln in s:
            if s[0] != ln:
                s.remove(ln); s.insert(0, ln)
        else:
            miss += 1
            s.insert(0, ln)
            if len(s) > ways:
                s.pop()
    return miss


def gallop_lines(la, lb):
    """table lines touched searching from line la (state known, not reloaded) to target line lb.
    |d| <= 3: linear scan la+-1 .. lb; else galloping (la +- 1, 2, 4, ..) then binary search."""
    if la == lb:
        return [lb]
    d = lb - la
    sg = 1 if d > 0 else -1
    ad = abs(d)
    if ad <= 3:
        return [la + sg * j for j in range(1, ad + 1)]
    out = []
    step = 1
    lo = 0
    while step < ad:
        out.append(la + sg * step)
        lo = step
        step *= 2
    hi = min(step, ad + 1)  # target in (lo, hi]
    # binary search in (lo, hi)
    L, H = lo, hi
    while H - L > 1:
        mid = (L + H) // 2
        out.append(la + sg * mid)
        if mid <= ad:
            L = mid
        else:
            H = mid
    if out[-1] != lb:
        out.append(lb)
    return out
