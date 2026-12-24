#!/usr/bin/env python3
"""jlr_check.py: independent adversarial check of candidate join-log-replay-V4 (C / b-seed-dyn-rope-elim-fused-sealwire,
candidate 2). Build-free: Python 3 + numpy on the shared captures; nothing compiled.

The inventor's rope_elim.py works on abstract handles (atoms 1..256, joins > 256) and never models tape offsets,
the 32-byte overshoot stores, FLAT_ESC prefixes or the LIMIT failure, so its "creation-order identity" is a tautology
of its own join(). This script models the shipped BM8 kernel BYTE FOR BYTE (out_scratch_flat.rs:2060-2187 at pin
10ffe9de12b6, with put_cold_bm8 :2683-2734, copy_avx2_no_memmove :2652-2671, and the safe put_cold/FlatSlice::put
fallback :86-118, :2629-2645) and V4 exactly as specified (branch-free select, unconditional log slot, cnt/stop/failed
arithmetic, FLAT_ESC side table, replay of the log in creation order through the shipped join code), and checks:

  E1 exactness on the 16 captures: (left, steps, failed, stop), every arena slot (prev/next both sides, width, word)
     and the WHOLE tape buffer (word bytes and overshoot garbage) equal between shipped BM8 and V4;
  E2 exactness on synthetic stress: periodic / repetitive texts (BWT, strips, arena, the shipped node build), random
     arenas in the style of narrow_tests with pre-existing long and escaped words, and tapes from roomy to too full
     (failure at the LIMIT cut must happen on the same step);
  H  store-to-load forwarding hazards of the replay: for every 32-byte source load (and cold chunk load) the youngest
     join whose stores overlap the window, so the share of joins whose sources sit in still-buffered stores;
  B  branch streams in program order (from the shipped assembly, objdump of pic_call at the pin) for the shipped loop,
     the V4 loop and the V4 replay, predicted by gshare-14 (callgrind's family), gshare-16/16 and a TAGE-lite
     (bimodal + 4 tagged tables, histories 5/15/44/130): forwarding misses removed, history interference on the
     remaining loop branches, and the replay's own guard and copy-loop misses;
  C  counts for pricing (joins inline/cold, cold bytes, chunks, log stores), x1 and held out.

    python3 jlr_check.py            # all 16 captures + stress, about 3-6 minutes; writes out/jlr_check.json
    python3 jlr_check.py --quick    # captures only, gshare only

Pins: decoder origin/master 10ffe9de12b6 (semantics); captures per ../../../captures/MANIFEST.json.
"""
import json
import random
import sys
from collections import Counter
from pathlib import Path
from types import SimpleNamespace

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402
import derive  # noqa: E402  (strips(L, p): the census strip definition, LIMIT 16, cut at p)
sys.path.insert(0, str(HERE))
from rope_elim import arena as node_build  # noqa: E402  (shipped node build; re-validated below)

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
FLAT_SPACE = 1 << 19
FLAT_MASK = FLAT_SPACE - 1
FLAT_ESC = 8191
M32 = 0xFFFFFFFF
CERTIFIED_WIDTH = 32_768
X1 = dict(steps=2_668_970, puts=1_647_746, put_bytes=32_908_218)


# ---------------------------------------------------------------- tape primitives (byte-exact)
def get_len(v, w):
    p, n = w & FLAT_MASK, w >> 19
    if n >= FLAT_ESC:
        return p, int.from_bytes(v[p - 4:p], "little")
    return p, n


def safe_put(v, limit, stop, x, y, mem=None):
    """FlatSlice::put (:86-118): (word, stop, failed)."""
    if x == 0:
        return y, stop, False
    if y == 0:
        return x, stop, False
    a, m = get_len(v, x)
    b, n = get_len(v, y)
    ln = m + n
    prefix = 4 if ln >= FLAT_ESC else 0
    st = stop + ln + prefix
    if st > limit:
        return 0, stop, True
    p = stop + prefix
    if prefix:
        v[p - 4:p] = ln.to_bytes(4, "little")
    if m <= 16 and n <= 16:
        u = v[a:a + 16]
        w = v[b:b + 16]
        v[p:p + 16] = u
        v[p + m:p + m + 16] = w
        if mem is not None:
            mem += [("L", a, 16), ("L", b, 16), ("S", p, 16), ("S", p + m, 16)]
    else:
        v[p:p + m] = v[a:a + m]
        v[p + m:p + m + n] = v[b:b + n]
        if mem is not None:
            mem += [("L", a, m), ("S", p, m), ("L", b, n), ("S", p + m, n)]
    return ((min(ln, FLAT_ESC) << 19) | p) & M32, st, False


def copy_nm(v, dst, src, ln, mem, br, tag):
    """copy_avx2_no_memmove (:2652-2671)."""
    br.append((tag + "le32", ln <= 32))
    if ln <= 32:
        u = v[src:src + 32]
        v[dst:dst + 32] = u
        mem += [("L", src, 32), ("S", dst, 32)]
        return
    i = 0
    while i + 32 <= ln:
        u = v[src + i:src + i + 32]
        v[dst + i:dst + i + 32] = u
        mem += [("L", src + i, 32), ("S", dst + i, 32)]
        i += 32
        br.append((tag + "loop", i + 32 <= ln))
    u = v[src + ln - 32:src + ln]
    v[dst + ln - 32:dst + ln] = u
    mem += [("L", src + ln - 32, 32), ("S", dst + ln - 32, 32)]


def put_cold_bm8(v, L, limit, stop, wx, wy, mem, br):
    """put_cold_bm8 (:2683-2734)."""
    m, pa = wx >> 19, wx & FLAT_MASK
    br.append(("c_mesc", m >= FLAT_ESC))
    if m >= FLAT_ESC:
        if pa < 4 or pa > L:
            w, s, f = safe_put(v, limit, stop, wx, wy, mem)
            return w, s, f
        m = int.from_bytes(v[pa - 4:pa], "little")
        mem.append(("L", pa - 4, 4))
    n, pb = wy >> 19, wy & FLAT_MASK
    br.append(("c_nesc", n >= FLAT_ESC))
    if n >= FLAT_ESC:
        if pb < 4 or pb > L:
            w, s, f = safe_put(v, limit, stop, wx, wy, mem)
            return w, s, f
        n = int.from_bytes(v[pb - 4:pb], "little")
        mem.append(("L", pb - 4, 4))
    total = m + n
    prefix = 4 if total >= FLAT_ESC else 0
    p = stop + prefix
    end = p + total
    br.append(("c_end", end > limit))
    if end > limit:
        return 0, stop, True
    bad = pa > limit or pb > limit or pa + m > p or pb + n > p or p > FLAT_MASK
    br.append(("c_chk", bad))
    if bad:
        w, s, f = safe_put(v, limit, stop, wx, wy, mem)
        return w, s, f
    br.append(("c_pfx", prefix != 0))
    if prefix:
        v[p - 4:p] = total.to_bytes(4, "little")
        mem.append(("S", p - 4, 4))
    copy_nm(v, p, pa, m, mem, br, "cpa_")
    copy_nm(v, p + m, pb, n, mem, br, "cpb_")
    return ((min(total, FLAT_ESC) << 19) | p) & M32, end, False


def join_bm8(v, L, limit, stop, wx, wy, mem, br, pfx=""):
    """The BM8 join section (:2097-2113), branch order of the shipped assembly: n > 32, m > 32, end > limit."""
    m, n = wx >> 19, wy >> 19
    p = stop
    end = p + m + n
    br.append((pfx + "jn", n > 32))
    if n <= 32:
        br.append((pfx + "jm", m > 32))
        if m <= 32:
            br.append((pfx + "je", end > limit))
            if end <= limit:
                pa, pb = wx & FLAT_MASK, wy & FLAT_MASK
                u = v[pa:pa + 32]
                t = v[pb:pb + 32]
                v[p:p + 32] = u
                v[p + m:p + m + 32] = t
                mem += [("L", pa, 32), ("L", pb, 32), ("S", p, 32), ("S", p + m, 32)]
                return (((m + n) << 19) | p) & M32, end, False, True
    w, s, f = put_cold_bm8(v, L, limit, stop, wx, wy, mem, br)
    return w, s, f, False


# ---------------------------------------------------------------- the elimination, shipped BM8 and V4
def eliminate(A, rows, v, limit, stop0, mode, rec=True, trace=None):
    """A = (prev0, prev1, nxt0, nxt1, width, word) lists (copied here). mode 'bm8' or 'v4'.
    Returns dict with final state, joins (creation order) and branch streams."""
    prev = [list(A[0]), list(A[1])]
    nxt = [list(A[2]), list(A[3])]
    width, word = list(A[4]), list(A[5])
    L = len(v)
    left, taken = rows, 0
    stop, failed = stop0, False
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]
    wx, wy = word[x], word[y]
    br = []          # loop branch stream (program order)
    joins = []       # (wx, wy, h, stop_before, inline, mem events) in creation order
    log = []         # v4: (wx, wy, h, stop_before)
    side = {}        # v4: FLAT_ESC totals of words created in-loop, by position
    log_stores = 0
    slow_n = side_reads = pre_reads = 0
    first_fail_step = None
    while left != 0 and not failed:
        w = min(aw, bw)
        if rec:
            br.append(("range", ((w - 1) & M32) >= left))
        if ((w - 1) & M32) >= left:
            break
        left -= w
        taken += 1
        if rec:
            br.append(("self", x == y))
        if x == y:
            px, py = prev[0][x], prev[1][x]
            if trace is not None:
                trace.append(("K", "self", x, px, py))
            nxt[0][px] = 0
            nxt[1][py] = 0
            x, y = px, py
            aw, bw = width[x], width[y]
            wx, wy = word[x], word[y]
            if rec:
                br.append(("done", left == 0))
            continue
        if mode == "bm8":
            if rec:
                br.append(("fx", wx == 0))
            if wx == 0:
                wd = wy
            else:
                if rec:
                    br.append(("fy", wy == 0))
                if wy == 0:
                    wd = wx
                else:
                    mem = []
                    sb = stop
                    wd, stop, failed, inl = join_bm8(v, L, limit, stop, wx, wy, mem, br if rec else [])
                    if trace is not None:
                        trace.append(("J", mem))
                    if not failed:
                        joins.append((wx, wy, wd, sb, inl, mem))
                    elif first_fail_step is None:
                        first_fail_step = taken
        else:  # V4: branch-free select, unconditional log slot, deferred tape writes
            sel = wx != 0 and wy != 0
            m, n = wx >> 19, wy >> 19
            s = m + n
            slow = sel and s >= FLAT_ESC
            if rec:
                br.append(("v_esc", slow))
            if slow:   # the rare predictable branch: true lengths from the side table (or a pre-existing prefix)
                slow_n += 1

                def tl(h):
                    nonlocal side_reads, pre_reads
                    p_ = h & FLAT_MASK
                    if p_ in side:
                        side_reads += 1
                        return side[p_]
                    pre_reads += 1     # escaped word made before this elimination: its prefix is on the tape
                    return int.from_bytes(v[p_ - 4:p_], "little")
                tm = tl(wx) if m >= FLAT_ESC else m
                tn = tl(wy) if n >= FLAT_ESC else n
                total = tm + tn
                prefix = 4 if total >= FLAT_ESC else 0
                p = stop + prefix
                h = ((min(total, FLAT_ESC) << 19) | p) & M32
                nstop = p + total
                if prefix:
                    side[p] = total
            else:
                h = ((s << 19) | stop) & M32
                nstop = stop + s
            wd = h if sel else (wx | wy)
            if trace is not None:
                trace.append(("G", len(log)))
            log_stores += 1
            if sel:
                log.append((wx, wy, h, stop))
                stop = nstop
            failed = stop > limit
            if failed and first_fail_step is None:
                first_fail_step = taken
        if rec:
            br.append(("lt", aw < bw))
            if aw >= bw:
                br.append(("eq", aw == bw))
        if aw < bw:
            px = prev[0][x]
            nxt[0][px] = 0
            ny = nxt[0][y]
            if trace is not None:
                trace.append(("K", "lt", x, px, y, ny))
            prev[0][x] = y
            nxt[0][x] = ny
            nxt[0][y] = x
            prev[0][ny] = x
            width[x] = aw
            word[x] = wd
            bw -= aw
            if rec:
                br.append(("b_lt", ny == 0))
            if ny == 0:
                wx = wd
            else:
                x = px
                aw, wx = width[x], word[x]
        elif aw > bw:
            py = prev[1][y]
            nxt[1][py] = 0
            nx = nxt[1][x]
            if trace is not None:
                trace.append(("K", "gt", y, py, x, nx))
            prev[1][y] = x
            nxt[1][y] = nx
            nxt[1][x] = y
            prev[1][nx] = y
            width[y] = bw
            word[y] = wd
            aw -= bw
            if rec:
                br.append(("b_gt", nx == 0))
            if nx == 0:
                wy = wd
            else:
                y = py
                bw, wy = width[y], word[y]
        else:
            px = prev[0][x]
            nxt[0][px] = 0
            py0, ny0 = prev[0][y], nxt[0][y]
            prev[0][x] = py0
            nxt[0][x] = ny0
            nxt[0][py0] = x
            prev[0][ny0] = x
            py1 = prev[1][y]
            nxt[1][py1] = 0
            if trace is not None:
                trace.append(("K", "eq", x, px, y, py0, ny0, py1))
            width[x] = aw
            word[x] = wd
            if rec:
                br.append(("b_eq", ny0 == 0))
            if ny0 == 0:
                wx = wd
            else:
                x = px
                aw, wx = width[x], word[x]
            y = py1
            bw, wy = width[y], word[y]
        if rec:
            br.append(("done", left == 0))
            if left != 0:
                br.append(("fail", failed))
    prev[0][0] = x
    prev[1][0] = y
    if x != 0:
        width[x] = aw
    if y != 0:
        width[y] = bw
    rbr = []
    replay_ok = None
    if mode == "v4" and not failed:
        st = stop0
        replay_ok = True
        for (lx, ly, h, sb) in log:
            if st != sb:
                replay_ok = False
            mem = []
            if rec:
                rbr.append(("r_loop", True))
            w2, st, f, inl = join_bm8(v, L, limit, st, lx, ly, mem, rbr if rec else [], pfx="r_")
            if trace is not None:
                trace.append(("R", mem))
            if f or w2 != h:
                replay_ok = False
            joins.append((lx, ly, w2, sb, inl, mem))
        if rec:
            rbr.append(("r_loop", False))
        if st != stop:
            replay_ok = False
    return dict(left=left, taken=taken, stop=stop, failed=failed, prev=prev, nxt=nxt, width=width, word=word,
                joins=joins, br=br, rbr=rbr, log_len=len(log), log_stores=log_stores, replay_ok=replay_ok,
                fail_step=first_fail_step, slow=slow_n, side_reads=side_reads, pre_reads=pre_reads)


def compare(a, b, va, vb):
    """Observable equality: on failure the construction returns None and rebuilds (out_scratch_flat.rs:686-688,
    :437-445), so only (failed, left, steps, failing step) are observable; on success everything is."""
    if (a["failed"], a["left"], a["taken"]) != (b["failed"], b["left"], b["taken"]):
        return "state"
    if a["failed"]:
        return "ok" if a["fail_step"] == b["fail_step"] else "fail_step"
    if a["stop"] != b["stop"]:
        return "stop"
    for k in ("prev", "nxt"):
        if a[k] != b[k]:
            return k
    if a["width"] != b["width"] or a["word"] != b["word"]:
        return "width/word"
    if va != vb:
        return "tape"
    return "ok"


# ---------------------------------------------------------------- inputs
def arena_from_strips(strips, n):
    B = SimpleNamespace(strips=strips, n=n)
    prev, nxt, width, word, ns = node_build(B)
    word = [0 if w == 0 else (FLAT_SPACE | (w - 1)) for w in word]   # node build atoms are byte + 1
    return (prev[0], prev[1], nxt[0], nxt[1], width, word), ns, max(width[1:]) if len(width) > 1 else 0


def fresh_tape(tape_len, seed):
    rng = np.random.default_rng(seed)
    v = bytearray(rng.integers(0, 256, tape_len, dtype=np.uint8).tobytes())
    v[0:256] = bytes(range(256))
    limit = min(tape_len - 32, FLAT_SPACE)
    return v, limit


def bwt(text: bytes):
    """bzip2-style BWT of a block (rotation sort, stable on equal rotations): (L, primary)."""
    n = len(text)
    a = np.frombuffer(text, dtype=np.uint8).astype(np.int64)
    rank = a.copy()
    k = 1
    sa = np.arange(n)
    while True:
        key2 = rank[(np.arange(n) + k) % n]
        sa = np.lexsort((np.arange(n), key2, rank))
        r2 = np.empty(n, np.int64)
        prev_pair = (rank[sa][:-1] != rank[sa][1:]) | (key2[sa][:-1] != key2[sa][1:])
        r2[sa] = np.concatenate([[0], np.cumsum(prev_pair)])
        rank = r2
        if k >= n or rank.max() == n - 1:
            break
        k *= 2
    L = a[(sa - 1) % n].astype(np.uint8)
    p = int(np.flatnonzero(sa == 0)[0])
    return L, p


def walk_ok(L, p, text):
    order = np.argsort(L, kind="stable")
    o = order.tolist()
    r = o[p]
    out = bytearray()
    for _ in range(len(L)):
        out.append(int(L[r]))
        r = o[r]
    return bytes(out) == text[1:] + text[:1] or bytes(out) == text


# ---------------------------------------------------------------- predictors
def pc_of(name, _cache={}):
    v = _cache.get(name)
    if v is None:
        h = 2166136261
        for ch in name.encode():
            h = ((h ^ ch) * 16777619) & 0xFFFFFFFF
        v = _cache[name] = h
    return v


class GShare:
    def __init__(self, table_bits=14, hist_bits=14):
        self.t = bytearray([1]) * (1 << table_bits)
        self.tm = (1 << table_bits) - 1
        self.hm = (1 << hist_bits) - 1
        self.g = 0

    def step(self, pc, taken):
        i = (pc ^ self.g) & self.tm
        c = self.t[i]
        miss = (c >= 2) != taken
        self.t[i] = min(3, c + 1) if taken else max(0, c - 1)
        self.g = ((self.g << 1) | taken) & self.hm
        return miss


class TageLite:
    """Bimodal base + 4 tagged tables (2^11 entries, 10-bit tags, 3-bit counters, 2-bit useful), geometric
    histories 5/15/44/130, incrementally folded; allocation on mispredict into a longer table, periodic u reset."""
    H = (5, 15, 44, 130)
    TB, TG = 11, 10

    def __init__(self):
        self.base = bytearray([2]) * (1 << 13)
        n = 1 << self.TB
        self.ctr = [[0] * n for _ in self.H]
        self.tag = [[-1] * n for _ in self.H]
        self.u = [[0] * n for _ in self.H]
        self.g = 0
        self.fi = [0] * len(self.H)
        self.ft = [0] * len(self.H)
        self.ft2 = [0] * len(self.H)
        self.count = 0

    @staticmethod
    def _fold(f, w, L, newbit, oldbit):
        f = (f << 1) | newbit
        f ^= oldbit << (L % w)
        f ^= f >> w
        return f & ((1 << w) - 1)

    def step(self, pc, taken):
        TB, TG = self.TB, self.TG
        idx, tg = [], []
        for i in range(len(self.H)):
            idx.append((pc ^ (pc >> TB) ^ self.fi[i] ^ (i * 0x5A5)) & ((1 << TB) - 1))
            tg.append((pc ^ self.ft[i] ^ (self.ft2[i] << 1)) & ((1 << TG) - 1))
        prov = alt = -1
        for i in range(len(self.H) - 1, -1, -1):
            if self.tag[i][idx[i]] == tg[i]:
                if prov < 0:
                    prov = i
                elif alt < 0:
                    alt = i
                    break
        bi = pc & ((1 << 13) - 1)
        bpred = self.base[bi] >= 2
        if prov >= 0:
            pred = self.ctr[prov][idx[prov]] >= 0
            apred = (self.ctr[alt][idx[alt]] >= 0) if alt >= 0 else bpred
        else:
            pred = apred = bpred
        miss = pred != taken
        # update
        if prov >= 0:
            c = self.ctr[prov][idx[prov]]
            self.ctr[prov][idx[prov]] = min(3, c + 1) if taken else max(-4, c - 1)
            if pred != apred:
                uu = self.u[prov][idx[prov]]
                self.u[prov][idx[prov]] = min(3, uu + 1) if not miss else max(0, uu - 1)
        else:
            c = self.base[bi]
            self.base[bi] = min(3, c + 1) if taken else max(0, c - 1)
        if miss and prov < len(self.H) - 1:
            for i in range(prov + 1, len(self.H)):
                if self.u[i][idx[i]] == 0:
                    self.tag[i][idx[i]] = tg[i]
                    self.ctr[i][idx[i]] = 0 if taken else -1
                    break
            else:
                for i in range(prov + 1, len(self.H)):
                    self.u[i][idx[i]] = max(0, self.u[i][idx[i]] - 1)
        self.count += 1
        if self.count % 262144 == 0:
            for uu in self.u:
                for j in range(len(uu)):
                    uu[j] >>= 1
        # history
        nb = int(taken)
        for i, L in enumerate(self.H):
            ob = (self.g >> (L - 1)) & 1
            self.fi[i] = self._fold(self.fi[i], TB, L, nb, ob)
            self.ft[i] = self._fold(self.ft[i], TG, L, nb, ob)
            self.ft2[i] = self._fold(self.ft2[i], TG - 1, L, nb, ob)
        self.g = ((self.g << 1) | nb) & ((1 << 131) - 1)
        return miss


def run_pred(make, streams):
    """streams: list of branch lists run back to back on one predictor (per block). Returns Counter of misses by
    branch name and Counter of executions."""
    P = make()
    miss, ex = Counter(), Counter()
    for s in streams:
        for name, t in s:
            ex[name] += 1
            if P.step(pc_of(name), bool(t)):
                miss[name] += 1
    return miss, ex


# ---------------------------------------------------------------- store-forwarding hazards of the replay
def hazards(joins, tape_len):
    """For every load of every join, in creation (= replay) order: the age in joins of the youngest join whose stores
    overlap the load window (0 = an earlier store of the same join), and whether one single store holds the whole
    window (forwardable). Returns per-join minimum ages (blocked loads only) and load counts."""
    own_j = np.full(tape_len + 64, -1, np.int64)
    own_s = np.full(tape_len + 64, -1, np.int64)
    s_iv = []
    sid = 0
    per_join_min_blocked = []
    per_join_min_any = []
    loads = 0
    fwdable = 0
    for j, (_wx, _wy, _h, _sb, _inl, mem) in enumerate(joins):
        mb, ma = 10 ** 9, 10 ** 9
        for kind, a, ln in mem:
            if kind == "L":
                loads += 1
                wj = own_j[a:a + ln]
                jy = int(wj.max())
                if jy < 0:
                    continue
                d = j - jy
                ma = min(ma, d)
                ids = np.unique(own_s[a:a + ln])
                single = len(ids) == 1 and ids[0] >= 0 and s_iv[ids[0]][0] <= a and a + ln <= s_iv[ids[0]][1]
                if single:
                    fwdable += 1
                else:
                    mb = min(mb, d)
            else:
                own_j[a:a + ln] = j
                own_s[a:a + ln] = sid
                s_iv.append((a, a + ln))
                sid += 1
        per_join_min_blocked.append(mb)
        per_join_min_any.append(ma)
    return np.array(per_join_min_blocked), np.array(per_join_min_any), loads, fwdable


# ---------------------------------------------------------------- per block
def run_block(B, tag, name, preds, tape_len=FLAT_SPACE + 64, seed=1):
    A, ns, widest = arena_from_strips([tuple(int(t) for t in r) for r in B.strips], B.n)
    assert widest <= CERTIFIED_WIDTH
    va, limit = fresh_tape(tape_len, seed)
    vb = bytearray(va)
    a = eliminate(A, B.n, va, limit, 256, "bm8")
    b = eliminate(A, B.n, vb, limit, 256, "v4")
    verdict = compare(a, b, va, vb)
    J = a["joins"]
    inl = sum(1 for j in J if j[4])
    cold = len(J) - inl
    cold_bytes = sum(((j[0] >> 19) if j[0] >> 19 < FLAT_ESC else 0) + ((j[1] >> 19) if j[1] >> 19 < FLAT_ESC else 0)
                     for j in J if not j[4])
    put_bytes = sum(((j[2] >> 19)) for j in J)
    chunks_cold = sum(sum(1 for e in j[5] if e[0] == "S") for j in J if not j[4])
    steps = a["taken"]
    empty = sum(1 for k, t in a["br"] if k == "fx" and t) + sum(1 for k, t in a["br"] if k == "fy" and t)
    # operand ages (creation index distance) and STLF hazards
    pos2j = {j[2] & FLAT_MASK: i for i, j in enumerate(J)}
    age = Counter()
    for i, j in enumerate(J):
        ds = [i - pos2j[o & FLAT_MASK] for o in (j[0], j[1]) if (o >> 19) > 1 or (o & FLAT_MASK) >= 256
              if (o & FLAT_MASK) in pos2j]
        age[min(ds) if ds else 0] += 1   # 0 = both operands atoms
    mb, ma, loads, fwdable = hazards(J, tape_len)
    hz = {f"blocked_le{K}": int((mb <= K).sum()) for K in (0, 1, 2, 4, 8, 16, 32)}
    hz.update({f"any_le{K}": int((ma <= K).sum()) for K in (0, 1, 2, 4, 8, 16, 32)})
    hz["loads"] = loads
    hz["forwardable_loads_from_buffered"] = fwdable
    out = dict(block=name, tag=tag, n=B.n, ns=ns, steps=steps, joins=len(J), inline=inl, cold=cold,
               cold_bytes=cold_bytes, put_bytes=put_bytes, cold_store_ops=chunks_cold, empty_steps=empty,
               log_stores=b["log_stores"], log_len=b["log_len"], final_stop=a["stop"], exact=verdict,
               replay_ok=b["replay_ok"], operand_age={str(k): v for k, v in sorted(age.items()) if k <= 8},
               operand_age_le1=sum(v for k, v in age.items() if 1 <= k <= 1),
               operand_age_le4=sum(v for k, v in age.items() if 1 <= k <= 4), hazards=hz)
    # branch prediction: shipped loop stream vs V4 loop then replay
    sim = {}
    for pname, mk in preds.items():
        m0, e0 = run_pred(mk, [a["br"]])
        m1, e1 = run_pred(mk, [b["br"], b["rbr"]])
        sim[pname] = dict(shipped_miss=dict(m0), v4_miss=dict(m1))
    sim["exec_shipped"] = dict(Counter(k for k, _ in a["br"]))
    sim["exec_v4"] = dict(Counter(k for k, _ in b["br"] + b["rbr"]))
    out["branches"] = sim
    return out


def production_check(r, cc):
    return {k: (r[k], int(cc[k2])) for k, k2 in (("steps", "steps"), ("joins", "puts"), ("put_bytes", "put_bytes"))
            if r[k] != int(cc[k2])}


# ---------------------------------------------------------------- synthetic stress for exactness
def stress(seed=7, n_texts=60, n_random=400):
    rng = random.Random(seed)
    res = Counter()
    notes = []
    esc_cases = 0
    fail_cases = 0
    # (a) texts through BWT -> strips (LIMIT 16, cut at p) -> shipped node build -> both eliminations
    texts = []
    for per in (1, 2, 3, 5, 7, 12, 31, 64, 200, 1000):
        for reps in (40, 150, 700):
            if per * reps > 120_000:
                continue
            unit = bytes(rng.randrange(97, 100) for _ in range(per))
            texts.append(unit * reps + bytes([rng.randrange(100, 120)]))
    for _ in range(n_texts):
        n = rng.randrange(200, 30000)
        alpha = rng.choice([2, 3, 4, 26])
        runlen = rng.choice([1, 5, 20, 40])
        t = bytearray()
        while len(t) < n:
            t += bytes([97 + rng.randrange(alpha)]) * rng.randrange(1, runlen + 1)
        if rng.random() < 0.5 and len(t) > 100:      # repeats -> long words
            k = rng.randrange(1, 8)
            t = t[: len(t) // k] * k
        texts.append(bytes(t))
    for t in texts:
        if len(t) < 2:
            continue
        L, p = bwt(t)
        st = derive.strips(L, p)
        if len(st) == 0:
            res["text_no_strips"] += 1
            continue
        A, ns, widest = arena_from_strips([tuple(int(z) for z in r) for r in st], len(L))
        if widest > CERTIFIED_WIDTH:
            res["text_spirals_skip"] += 1
            continue
        for tl in (FLAT_SPACE + 64, 4096 + 32 + rng.randrange(0, 4096), 4096 + 32, 20000):
            va, limit = fresh_tape(tl, rng.randrange(1 << 30))
            vb = bytearray(va)
            a = eliminate(A, len(L), va, limit, 256, "bm8", rec=False)
            b = eliminate(A, len(L), vb, limit, 256, "v4", rec=False)
            v = compare(a, b, va, vb)
            res["text_" + v] += 1
            res["text_slow_ok_replayed"] += int(b["slow"] > 0 and not b["failed"])
            res["text_side_reads_replayed"] += int(b["side_reads"] > 0 and not b["failed"])
            if a["failed"]:
                fail_cases += 1
            if any((j[2] >> 19) >= FLAT_ESC for j in a["joins"]):
                esc_cases += 1
            if v != "ok":
                notes.append(("text", len(t), tl, v))
    # (b) random arenas as in narrow_tests: words of every length (atoms, empty, inline, long, escaped) made by the
    #     safe put BEFORE the elimination, tapes from roomy to too full
    for it in range(n_random):
        tl = rng.choice([4096 + 32, 6000, 20000, 70000, FLAT_SPACE + 64])
        v0, limit = fresh_tape(tl, rng.randrange(1 << 30))
        stop = 256
        pool = [FLAT_SPACE | rng.randrange(256) for _ in range(8)]
        if rng.random() < 0.6:
            w = pool[0]
            for _ in range(14):
                w2, s2, f = safe_put(v0, limit, stop, w, w)
                if f:
                    break
                w, stop = w2, s2
                pool.append(w)
            for _ in range(16):
                w2, s2, f = safe_put(v0, limit, stop, rng.choice(pool), rng.choice(pool))
                if f:
                    break
                stop = s2
                pool.append(w2)
        k = rng.randrange(2, 120)
        wmax = rng.choice([1, 3, 10, 50, 300])
        width = [0] + [1 + rng.randrange(wmax) for _ in range(k)]
        word = [0] + [0 if rng.randrange(4) == 0 else rng.choice(pool) for _ in range(k)]
        rows = sum(width)
        N = k + 1
        prev = [[0] * N, [0] * N]
        nxt = [[0] * N, [0] * N]
        for side in (0, 1):
            order = list(range(1, N))
            rng.shuffle(order)
            pp = 0
            for idn in order:
                nxt[side][pp] = idn
                prev[side][idn] = pp
                pp = idn
            nxt[side][pp] = 0
            prev[side][0] = pp
        A = (prev[0], prev[1], nxt[0], nxt[1], width, word)
        va, vb = bytearray(v0), bytearray(v0)
        a = eliminate(A, rows, va, limit, stop, "bm8", rec=False)
        b = eliminate(A, rows, vb, limit, stop, "v4", rec=False)
        v = compare(a, b, va, vb)
        res["rand_" + v] += 1
        res["rand_slow_ok_replayed"] += int(b["slow"] > 0 and not b["failed"])
        res["rand_side_reads_replayed"] += int(b["side_reads"] > 0 and not b["failed"])
        res["rand_pre_reads_replayed"] += int(b["pre_reads"] > 0 and not b["failed"])
        if a["failed"]:
            fail_cases += 1
        if any((j[2] >> 19) >= FLAT_ESC for j in a["joins"]) or any((w >> 19) >= FLAT_ESC for w in word):
            esc_cases += 1
        if v != "ok":
            notes.append(("rand", it, tl, v))
    # (c) escape-targeted arenas: few nodes, pool words of 2-6 KiB (doublings of an atom plus joins), so in-loop joins
    #     cross FLAT_ESC (8191 B) and later joins consume them while the 512 KiB tape still holds everything: this is
    #     the only family that exercises V4's side table on a successful (replayed) elimination
    for it in range(n_random):
        tl = FLAT_SPACE + 64
        v0, limit = fresh_tape(tl, rng.randrange(1 << 30))
        stop = 256
        w = FLAT_SPACE | rng.randrange(256)
        pool = []
        for d in range(13):                 # 2, 4, ..., 8192 bytes
            w2, s2, f = safe_put(v0, limit, stop, w, w)
            w, stop = w2, s2
            if 1024 <= (1 << (d + 1)) <= 4096:
                pool.append(w)
        for _ in range(4):
            w2, s2, f = safe_put(v0, limit, stop, rng.choice(pool), FLAT_SPACE | rng.randrange(256))
            if not f:
                stop = s2
                pool.append(w2)
        pool += [FLAT_SPACE | rng.randrange(256) for _ in range(3)]
        k = rng.randrange(2, 12)
        width = [0] + [1 + rng.randrange(rng.choice([1, 3, 20])) for _ in range(k)]
        word = [0] + [0 if rng.randrange(5) == 0 else rng.choice(pool) for _ in range(k)]
        rows = sum(width)
        N = k + 1
        prev = [[0] * N, [0] * N]
        nxt = [[0] * N, [0] * N]
        for side in (0, 1):
            order = list(range(1, N))
            rng.shuffle(order)
            pp = 0
            for idn in order:
                nxt[side][pp] = idn
                prev[side][idn] = pp
                pp = idn
            nxt[side][pp] = 0
            prev[side][0] = pp
        A = (prev[0], prev[1], nxt[0], nxt[1], width, word)
        va, vb = bytearray(v0), bytearray(v0)
        a = eliminate(A, rows, va, limit, stop, "bm8", rec=False)
        b = eliminate(A, rows, vb, limit, stop, "v4", rec=False)
        v = compare(a, b, va, vb)
        res["esc_" + v] += 1
        res["esc_slow_ok_replayed"] += int(b["slow"] > 0 and not b["failed"])
        res["esc_side_reads_replayed"] += int(b["side_reads"] > 0 and not b["failed"])
        res["esc_failed"] += int(a["failed"])
        if v != "ok":
            notes.append(("esc", it, tl, v))
    return dict(results=dict(res), escaped_cases=esc_cases, failure_cases=fail_cases, mismatches=notes[:20])


def strips_lim(L, p, lim):
    """derive.strips with the strip threshold as a parameter (thick = run width > lim; the primary row is cut out)."""
    n = len(L)
    cnt = [0] * 256
    for c in L:
        cnt[c] += 1
    at, acc = [0] * 256, 0
    for c in range(256):
        at[c], acc = acc, acc + cnt[c]
    v, i = [], 0
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        c, w = L[i], j - i
        to = at[c]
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
    return v


def exhaustive_small():
    """E3: the exhaustive small-block suite of #4010 (every binary column n<=8 and ternary n<=6, primaries at start,
    middle, end and all primaries for n<=6, strip limits 1 and 2; plus the 40-block fixed suite with the Lean
    witnesses). Most columns are not BWTs of any text: their LF permutation has several cycles, which the
    elimination meets as self-closing steps and leftovers. Each block runs shipped BM8 and V4 on a fresh tape
    (garbage beyond the identity table) and on the minimum tape FlatSlice::create accepts."""
    sys.path.insert(0, str(INV.parents[1] / "explorations/bulk-operation-synthesis"))
    import blocks as SB  # noqa: E402
    suite = SB.exhaustive_suite() + SB.fixed_suite()
    res = Counter()
    notes = []
    for bi, blk in enumerate(suite):
        L = list(blk.col)
        st = strips_lim(L, blk.primary, blk.limit)
        if not st:
            res["no_strips"] += 1
            continue
        A, ns, widest = arena_from_strips(st, len(L))
        for tl in (FLAT_SPACE + 64, 4096 + 32):
            va, limit = fresh_tape(tl, bi * 7 + tl)
            vb = bytearray(va)
            tr = []
            a = eliminate(A, len(L), va, limit, 256, "bm8", rec=False, trace=tr)
            b = eliminate(A, len(L), vb, limit, 256, "v4", rec=False)
            v = compare(a, b, va, vb)
            res[v] += 1
            res["with_self_steps"] += int(any(t[0] == "K" and t[1] == "self" for t in tr)) if tl == 4096 + 32 else 0
            res["nonjoin_steps"] += sum(1 for t in tr if t[0] == "K") - len(a["joins"]) if tl == 4096 + 32 else 0
            res["left_gt0"] += int(a["left"] > 0) if tl == 4096 + 32 else 0
            res["joins"] += len(a["joins"]) if tl == 4096 + 32 else 0
            if v != "ok":
                notes.append((blk.name, tl, v))
    return dict(blocks=len(suite), results=dict(res), mismatches=notes[:20])


def main():
    if "--small" in sys.argv:
        r = exhaustive_small()
        print("exhaustive small suite:", json.dumps(r))
        (HERE / "out").mkdir(exist_ok=True)
        (HERE / "out/jlr_check_small.json").write_text(json.dumps(r, indent=1) + "\n")
        return
    quick = "--quick" in sys.argv
    preds = {"gshare14": lambda: GShare(14, 14), "gshare16": lambda: GShare(16, 16)}
    if not quick:
        preds["tage_lite"] = TageLite
    costs = {}
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    for r in lines[1:]:
        f = dict(zip(hdr, r.split("\t")))
        costs[int(f["block"])] = f
    res = []
    for b in blocks():
        name = f"{b[0]}-b{b[1]}"
        B = load(b)
        r = run_block(B, b[0], name, preds)
        if b[0] == "x1":
            r["production_mismatch"] = production_check(r, costs[b[1]])
        hz = r["hazards"]
        print(f"{name}: steps {r['steps']} joins {r['joins']} (inline {r['inline']} cold {r['cold']}) exact {r['exact']} "
              f"replay {r['replay_ok']} prod {r.get('production_mismatch', '-')} | age1 {r['operand_age_le1']} "
              f"age<=4 {r['operand_age_le4']} | blocked<=1 {hz['blocked_le1']} <=4 {hz['blocked_le4']} "
              f"<=8 {hz['blocked_le8']}", flush=True)
        res.append(r)
    pooled = {}
    for tag in ("x1", "dev"):
        rs = [r for r in res if r["tag"] == tag]
        agg = {k: sum(r[k] for r in rs) for k in ("steps", "joins", "inline", "cold", "cold_bytes", "put_bytes",
                                                   "cold_store_ops", "empty_steps", "log_stores", "operand_age_le1",
                                                   "operand_age_le4")}
        agg["hazards"] = {k: sum(r["hazards"][k] for r in rs) for k in rs[0]["hazards"]}
        agg["exact"] = Counter(r["exact"] for r in rs)
        br = {}
        for pname in preds:
            s0, s1 = Counter(), Counter()
            for r in rs:
                s0.update(r["branches"][pname]["shipped_miss"])
                s1.update(r["branches"][pname]["v4_miss"])
            br[pname] = dict(shipped=dict(s0), v4=dict(s1))
        e0, e1 = Counter(), Counter()
        for r in rs:
            e0.update(r["branches"]["exec_shipped"])
            e1.update(r["branches"]["exec_v4"])
        br["exec_shipped"], br["exec_v4"] = dict(e0), dict(e1)
        agg["branches"] = br
        pooled[tag] = agg
    st = stress(n_texts=20 if quick else 60, n_random=100 if quick else 400)
    print("stress:", json.dumps(st))
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/jlr_check.json").write_text(json.dumps(dict(blocks=res, pooled=pooled, stress=st), indent=1,
                                                        default=lambda o: dict(o) if isinstance(o, Counter) else str(o)))
    for tag, agg in pooled.items():
        print(f"[{tag}] steps {agg['steps']} joins {agg['joins']} inline {agg['inline']} cold {agg['cold']} "
              f"cold_bytes {agg['cold_bytes']} put_bytes {agg['put_bytes']} empty {agg['empty_steps']} "
              f"exact {dict(agg['exact'])}")
        print(f"   operand age 1 (previous join): {agg['operand_age_le1']} ({agg['operand_age_le1'] / agg['joins']:.3f}); "
              f"age 1-4: {agg['operand_age_le4']} ({agg['operand_age_le4'] / agg['joins']:.3f})")
        print(f"   hazards (joins with a blocked load whose youngest writer is <= K joins back): "
              + ", ".join(f"K={K} {agg['hazards'][f'blocked_le{K}']} ({agg['hazards'][f'blocked_le{K}'] / agg['joins']:.3f})"
                          for K in (0, 1, 2, 4, 8, 16, 32))
              + f"; loads {agg['hazards']['loads']}")
        for pname in preds:
            s0, s1 = agg["branches"][pname]["shipped"], agg["branches"][pname]["v4"]
            tot0, tot1 = sum(s0.values()), sum(s1.values())
            fwd = s0.get("fx", 0) + s0.get("fy", 0)
            print(f"   {pname}: shipped {tot0} ({tot0 / agg['steps']:.3f}/step; fwd {fwd} = {fwd / agg['steps']:.3f}/step) "
                  f"| v4 {tot1} ({tot1 / agg['steps']:.3f}/step) | net removed {tot0 - tot1} ({(tot0 - tot1) / agg['steps']:.3f}/step)")
            print(f"      shipped by branch {dict(sorted(s0.items()))}")
            print(f"      v4 by branch      {dict(sorted(s1.items()))}")


if __name__ == "__main__":
    main()
