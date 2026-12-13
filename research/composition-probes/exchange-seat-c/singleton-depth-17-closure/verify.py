"""Verify Round 11 adaptive <= 17 theorems, unified non-clairvoyant reader, and 301-col STAR-CEGAR fork.

Cross-checks against the published oracle (`exchange-seat-b/bucket-access/check.py`):
1. Exact 3-Shape Classification of Class(H=(43,29,1), K=(14,15,1)) + Call-1 b_15-Wrap Theorem.
2. Unified non-clairvoyant legal adaptive reader (never inspects L; only oracle replies):
   - 2,000 random Shape 1 (L[0]=b, L[72]=a) pairs
   - 2,000 random Shape 2 (L[0]=b, L[72]=b) pairs
   - 1,000 random Shape 3 (L[0]=c, L[72]=b) pairs
   - 1,000 exact class-wide backtracking twin checks (zero-delta / full-delta propagated)
   - All 116 pairs of Seat B's four columns (all 29 b-primaries), 0 twins
   - 20 explicit d >= 5 left-chain columns (b_12 -> b_10 -> b_9 -> b_8 -> b_1), 0 twins
3. Exact minimax STAR-CEGAR(17) on the blocked-42 d=3 World A + World C multi-world fork (q=64),
   verified against Seat B's official `decide` and complete backtracking twin-finder over the full
   73-row public class, exposing the F(b_k) indirect b_k-jump mechanism.
"""

from collections import Counter, defaultdict
from pathlib import Path
from runpy import run_path
import random

PROBES = Path(__file__).resolve().parents[2]
BA = run_path(str(PROBES / "exchange-seat-b/bucket-access/check.py"))
prepare = BA["prepare"]
decide = BA["decide"]

A, B, N = 43, 29, 73
KA, KB = 14, 15
FIRST = "a" * A + "b" * B + "c"


def offers_of(rec):
    lo, hi, st = rec
    nxt = hi if hi < N and FIRST[hi] == FIRST[lo] else FIRST.index(FIRST[lo])
    return set(range(st, st + hi - lo)) | {nxt}


def label_rank(L, x):
    _, recs, _, _ = prepare(L)
    lo, hi, st = recs[x]
    sym = FIRST[lo]
    if sym == "c":
        return f"c@{st}"
    idx = 0
    pos = FIRST.index(sym)
    while pos <= lo:
        idx += 1
        pos = recs[pos][1]
    return f"{sym}_{idx}[{lo},{hi})@[{st},{st + hi - lo})"


def build_shape1(b_lens, a_lens, c_gap):
    """Shape 1: L[0]=b, L[72]=a. c occupies interior gap c_gap in 1..14."""
    assert len(b_lens) == KB and sum(b_lens) == B and all(x >= 1 for x in b_lens)
    assert len(a_lens) == KA and sum(a_lens) == A and all(x >= 1 for x in a_lens)
    parts = []
    ai = 0
    for bi in range(KB):
        parts.append("b" * b_lens[bi])
        if bi < KA:
            if bi + 1 == c_gap:
                parts.append("c")
            else:
                parts.append("a" * a_lens[ai])
                ai += 1
        else:
            parts.append("a" * a_lens[ai])
            ai += 1
    L = "".join(parts)
    assert len(L) == N
    return L


def build_shape2(b_lens, a_lens, c_gap, c_side):
    """Shape 2: L[0]=b, L[72]=b. c adjacent to a-run in gap c_gap (1..14), side L or R."""
    assert len(b_lens) == KB and sum(b_lens) == B and all(x >= 1 for x in b_lens)
    assert len(a_lens) == KA and sum(a_lens) == A and all(x >= 1 for x in a_lens)
    parts = []
    for i in range(KB):
        g = i + 1
        if g == c_gap and c_side == "L":
            parts.append("c")
        parts.append("b" * b_lens[i])
        if g == c_gap and c_side == "R":
            parts.append("c")
        if i < KA:
            parts.append("a" * a_lens[i])
    L = "".join(parts)
    assert len(L) == N
    return L


def build_shape3(b_lens, a_lens):
    """Shape 3: L[0]=c, L[72]=b."""
    assert len(b_lens) == KB and sum(b_lens) == B and all(x >= 1 for x in b_lens)
    assert len(a_lens) == KA and sum(a_lens) == A and all(x >= 1 for x in a_lens)
    parts = ["c"]
    for i in range(KB):
        parts.append("b" * b_lens[i])
        if i < KA:
            parts.append("a" * a_lens[i])
    L = "".join(parts)
    assert len(L) == N
    return L


def random_shape1(rng):
    for _ in range(500):
        bl = [1] * KB
        for _ in range(B - KB):
            bl[rng.randrange(KB)] += 1
        al = [1] * KA
        al[-1] = 2
        for _ in range(A - KA - 1):
            al[rng.randrange(KA)] += 1
        L = build_shape1(bl, al, rng.randint(1, KA))
        if prepare(L) is not None:
            return L
    raise RuntimeError("failed to sample Shape 1")


def random_shape2(rng):
    for _ in range(500):
        bl = [1] * KB
        for _ in range(B - KB):
            bl[rng.randrange(KB)] += 1
        al = [1] * KA
        for _ in range(A - KA):
            al[rng.randrange(KA)] += 1
        cg = rng.randint(1, KB - 1)
        cs = rng.choice(("L", "R"))
        if cg == 1 and cs == "L":
            continue
        L = build_shape2(bl, al, cg, cs)
        if prepare(L) is not None:
            return L
    raise RuntimeError("failed to sample Shape 2")


def random_shape3(rng):
    for _ in range(500):
        bl = [1] * KB
        for _ in range(B - KB):
            bl[rng.randrange(KB)] += 1
        al = [1] * KA
        for _ in range(A - KA):
            al[rng.randrange(KA)] += 1
        L = build_shape3(bl, al)
        if prepare(L) is not None:
            return L
    raise RuntimeError("failed to sample Shape 3")


def find_exact_twin(L, queried_ranks, node_limit=500000):
    """Exact complete backtracking twin finder in Class(H=(43,29,1), K=(14,15,1))
    with zero-delta and full-delta interval propagation.
    """
    _, recs, _, _ = prepare(L)
    seen_runs = {recs[x]: FIRST[recs[x][0]] for x in queried_ranks}
    fixed = [None] * N
    forbid = [set() for _ in range(N)]
    rc_by_pos = defaultdict(list)
    for (lo, hi, st), sym in seen_runs.items():
        w = hi - lo
        for p in range(st, st + w):
            fixed[p] = sym
        if st > 0:
            forbid[st - 1].add(sym)
        if st + w < N:
            forbid[st + w].add(sym)
        rc_by_pos[st].append((sym, lo - FIRST.index(sym)))
        rc_by_pos[st + w].append((sym, hi - FIRST.index(sym)))

    for sym, tot in (("a", A), ("b", B), ("c", 1)):
        pts = [(0, 0), (N, tot)]
        for p, lst in rc_by_pos.items():
            for s, cnt in lst:
                if s == sym:
                    pts.append((p, cnt))
        pts = sorted(set(pts))
        for (p1, c1), (p2, c2) in zip(pts, pts[1:]):
            if c1 == c2:
                for p in range(p1, p2):
                    forbid[p].add(sym)
            elif c2 - c1 == p2 - p1:
                for p in range(p1, p2):
                    fixed[p] = sym
    for p in range(N):
        if fixed[p] is None and len(forbid[p]) == 2:
            fixed[p] = next(s for s in ("a", "b", "c") if s not in forbid[p])

    sym_idx = {"a": 0, "b": 1, "c": 2}
    rem_fixed = [[0, 0, 0] for _ in range(N + 1)]
    rem_runs = [[0, 0, 0] for _ in range(N + 1)]
    next_rc = [[None, None, None] for _ in range(N + 1)]
    for p in range(N - 1, -1, -1):
        rem_fixed[p] = rem_fixed[p + 1][:]
        if fixed[p] is not None:
            rem_fixed[p][sym_idx[fixed[p]]] += 1
        rem_runs[p] = rem_runs[p + 1][:]
        if fixed[p] is not None and (
            p == 0
            or (fixed[p - 1] is not None and fixed[p - 1] != fixed[p])
            or (fixed[p] in forbid[p - 1])
        ):
            rem_runs[p][sym_idx[fixed[p]]] += 1
        next_rc[p] = next_rc[p + 1][:]
        for sym, cnt in rc_by_pos[p]:
            next_rc[p][sym_idx[sym]] = (p, cnt)

    buf = [None] * N
    nodes = [0]

    def bt(p, ca, cb, cc, ra, rb, rc, prev_ch, diff):
        nodes[0] += 1
        if nodes[0] > node_limit:
            return "LIMIT"
        if p in rc_by_pos:
            cnts = (ca, cb, cc)
            for sym, req in rc_by_pos[p]:
                if cnts[sym_idx[sym]] != req:
                    return None
        if p == N:
            if not diff or (ca, cb, cc) != (A, B, 1) or (ra, rb, rc) != (KA, KB, 1):
                return None
            cand = "".join(buf)
            return cand if prepare(cand) is not None else None
        rem = N - p
        ra_l, rb_l, rc_l = KA - ra, KB - rb, 1 - rc
        rr = rem_runs[p]
        if ra_l < rr[0] or rb_l < rr[1] or rc_l < rr[2]:
            return None
        na, nb, nc = A - ca, B - cb, 1 - cc
        rf = rem_fixed[p]
        if na < rf[0] or nb < rf[1] or nc < rf[2]:
            return None
        if na > 0 and prev_ch != "a" and ra_l == 0:
            return None
        if nb > 0 and prev_ch != "b" and rb_l == 0:
            return None
        if nc > 0 and prev_ch != "c" and rc_l == 0:
            return None
        if na < ra_l or nb < rb_l or nc < rc_l:
            return None
        if ra_l + rb_l + rc_l > rem:
            return None
        if rb_l > na + nc + (0 if prev_ch == "b" else 1):
            return None
        if ra_l > nb + nc + (0 if prev_ch == "a" else 1):
            return None
        cnts = (ca, cb, cc)
        for si in range(3):
            nrc = next_rc[p][si]
            if nrc is not None:
                delta = nrc[1] - cnts[si]
                if delta < 0 or delta > nrc[0] - p:
                    return None
        if fixed[p] is not None:
            choices = (fixed[p],)
        elif not diff:
            choices = tuple(ch for ch in ("a", "b", "c") if ch != L[p]) + (L[p],)
        else:
            choices = (L[p],) + tuple(ch for ch in ("a", "b", "c") if ch != L[p])
        for ch in choices:
            if ch in forbid[p]:
                continue
            buf[p] = ch
            res = bt(
                p + 1,
                ca + (ch == "a"),
                cb + (ch == "b"),
                cc + (ch == "c"),
                ra + (ch == "a" and prev_ch != "a"),
                rb + (ch == "b" and prev_ch != "b"),
                rc + (ch == "c" and prev_ch != "c"),
                ch,
                diff or (ch != L[p]),
            )
            if res is not None:
                return res
        return None

    res = bt(0, 0, 0, 0, 0, 0, 0, None, False)
    return res, nodes[0]


def extract_strategy(cols, primary, budget):
    partitions = [defaultdict(int) for _ in range(N)]
    masks = {}
    for i, (_, records) in enumerate(cols):
        for x, rec in enumerate(records):
            partitions[x][rec] |= 1 << i
            if rec not in masks:
                low, high, start = rec
                span = (1 << (high - low)) - 1
                nxt = high if high < N and FIRST[high] == FIRST[low] else FIRST.index(FIRST[low])
                masks[rec] = (span << low, (span << start) | (1 << nxt))
    memo = {}

    def solve(pool, eligible, covered, left):
        if pool.bit_count() <= 1:
            return -1
        if left == 0:
            return None
        key = (pool, eligible, covered, left)
        if key in memo:
            return memo[key]
        available = eligible & ~covered
        while available:
            one = available & -available
            available ^= one
            x = one.bit_length() - 1
            ok = True
            for rec, group in partitions[x].items():
                reply = pool & group
                if reply:
                    domain, offers = masks[rec]
                    if solve(reply, eligible | offers, covered | domain, left - 1) is None:
                        ok = False
                        break
            if ok:
                memo[key] = x
                return x
        memo[key] = None
        return None

    full = (1 << len(cols)) - 1
    if solve(full, 1 << primary, 0, budget) is None:
        return None
    traces = {}

    def walk(pool, eligible, covered, left, path):
        if pool.bit_count() == 1:
            traces[pool.bit_length() - 1] = list(path)
            return
        x = solve(pool, eligible, covered, left)
        for rec, group in partitions[x].items():
            reply = pool & group
            if reply:
                domain, offers = masks[rec]
                walk(reply, eligible | offers, covered | domain, left - 1, path + [x])

    walk(full, 1 << primary, 0, budget, [])
    return traces


class Oracle:
    """Strict legal-reader oracle: exposes only (lo, hi, start) of eligible ranks."""

    def __init__(self, L, q):
        _, self._recs, _, _ = prepare(L)
        self.elig = {q}
        self.cov = set()
        self.queried = []
        self.runs = {}

    def query(self, x):
        assert x in self.elig, f"ILLEGAL query {x}"
        if x in self.cov:
            return self._recs[x]
        rec = self._recs[x]
        lo, hi, st = rec
        self.queried.append(x)
        self.cov.update(range(lo, hi))
        self.elig |= offers_of(rec)
        self.runs[rec] = FIRST[lo]
        return rec

    def known_run_at_rank(self, x):
        for rec in self.runs:
            if rec[0] <= x < rec[1]:
                return rec
        return None

    def count(self):
        return len(self.queried)


def run_unified_reader(L, q):
    """Explicit, 100% non-clairvoyant legal adaptive reader (never reads L)."""
    O = Oracle(L, q)

    def finish_all_b_plus_tail(branch):
        while True:
            b_avail = [x for x in O.elig if A <= x < A + B and x not in O.cov]
            if not b_avail:
                break
            O.query(min(b_avail))
        end_b = any(st + hi - lo == N for (lo, hi, st), sym in O.runs.items() if sym == "b")
        if end_b:
            if 72 not in O.cov:
                O.query(72)
            return O.count(), branch + "_endb", O.queried
        if 42 in O.elig:
            if 42 not in O.cov:
                O.query(42)
            if 72 not in O.cov:
                O.query(72)
            return O.count(), branch + "_enda_42", O.queried
        while 42 not in O.cov:
            a_avail = [x for x in O.elig if x < A and x not in O.cov]
            O.query(max(a_avail))
        if 72 not in O.cov:
            O.query(72)
        return O.count(), branch + "_enda_slow", O.queried

    # Call 1: query q
    r0 = O.query(q)
    if r0[2] + (r0[1] - r0[0]) == N:
        return finish_all_b_plus_tail("C1_end73")
    if r0[1] == A + B:
        # Theorem 1b: q in b_15 and end_L < 73 => Shape 1 forced at Call 1!
        # b_15.nxt = 43 = b_1 -> a_1..a_14 -> c = exact 17 calls!
        O.query(A)
        a_cur = 0
        while True:
            rec = O.query(a_cur)
            nxt = rec[1] if rec[1] < A else 0
            if nxt in O.cov:
                break
            a_cur = nxt
        O.query(72)
        return O.count(), "T1_b15_wrap_17", O.queried

    # Left-descent from q (Lemma 3)
    chain = [r0]
    while True:
        lo, hi, st = chain[-1]
        if st + (hi - lo) == N:
            return finish_all_b_plus_tail("C1_end73")
        if st < A:
            break
        chain.append(O.query(st))

    d = len(chain)
    bt = chain[-1]
    bt_lo, bt_hi, bt_st = bt
    bt_end = bt_st + (bt_hi - bt_lo)

    if bt_end >= A:
        return finish_all_b_plus_tail("C3a_straddle42")
    if bt_lo == A and bt_st > 0:
        return finish_all_b_plus_tail("C3a_L0nota_16")

    if d == 1:
        a_cur = bt_st
        while True:
            rec = O.query(a_cur)
            nxt = rec[1] if rec[1] < A else 0
            if nxt in O.cov:
                break
            a_cur = nxt
        r14 = O.known_run_at_rank(42)
        if r14[2] + (r14[1] - r14[0]) == N:
            O.query(72)
            return O.count(), "C2_d1_enda", O.queried
        e = r14[2] + (r14[1] - r14[0])
        O.query(e - 1)
        O.query(72)
        return O.count(), "C2_d1_endb", O.queried

    b_j2 = chain[-2]
    b_j2_lo, b_j2_hi, b_j2_st = b_j2

    a_first = O.query(bt_st)
    af_lo, af_hi, af_st = a_first

    if af_st < A:
        cur_a = a_first
        hit_42_early = False
        while True:
            alo, ahi, ast = cur_a
            aend = ast + (ahi - alo)
            if 42 in O.elig and 42 not in O.cov:
                hit_42_early = True
                break
            if aend >= b_j2_st - 1:
                break
            nxt_a = ahi if ahi < A else 0
            if nxt_a in O.cov:
                break
            cur_a = O.query(nxt_a)

        if hit_42_early or 42 in O.elig:
            r14 = O.query(42)
            r14_end = r14[2] + (r14[1] - r14[0])

            if r14_end == N:
                # Theorem 2A: L[72]=a, L[42]=a (d and j_2 cancel to <= 17!)
                if 72 not in O.cov:
                    O.query(72)
                c_st = O.known_run_at_rank(72)[2]
                A_before = b_j2_st - (b_j2_lo - A) - (1 if c_st < b_j2_st else 0)
                while True:
                    a_need = [x for x in O.elig if x < A_before and x not in O.cov]
                    if not a_need:
                        break
                    O.query(min(a_need))
                k_a_before = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before)
                j2_idx = k_a_before + (1 if c_st < b_j2_st else 0) + 1
                target_b_runs = 14 - j2_idx  # skip b_15
                cur_rank = b_j2_hi
                b_done = 0
                while b_done < target_b_runs and cur_rank < A + B:
                    r = O.known_run_at_rank(cur_rank)
                    if r is None:
                        r = O.query(cur_rank)
                    b_done += 1
                    cur_rank = r[1]
                return O.count(), "T2A_enda_L42a", O.queried
            else:
                # Theorem 2B: L[72]=b, L[42]=a (skip b_14 if j_d<14, else skip a_{j_2-1}/b_r)
                r15 = O.query(r14_end - 1)
                rc = O.query(72)
                c_st = rc[2]
                A_before = b_j2_st - (b_j2_lo - A) - (1 if c_st < b_j2_st else 0)
                A_before_bt = bt_st - (bt_lo - A) - (1 if c_st < bt_st else 0)
                b14_already = any(hi == r15[0] for (lo, hi, st), sym in O.runs.items() if sym == "b")
                if not b14_already:
                    while True:
                        a_need = [x for x in O.elig if x < A_before and x not in O.cov]
                        if not a_need:
                            break
                        O.query(min(a_need))
                    k_a_before = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before)
                    j2_idx = k_a_before + 1
                    target_b_runs = 13 - j2_idx  # skip b_14
                    cur_rank = b_j2_hi
                    b_done = 0
                    while b_done < target_b_runs and cur_rank < r15[0]:
                        r = O.known_run_at_rank(cur_rank)
                        if r is None:
                            r = O.query(cur_rank)
                        b_done += 1
                        cur_rank = r[1]
                    return O.count(), "T2B_endb_skip_b14", O.queried
                else:
                    b14_rec = next(rec for rec, sym in O.runs.items() if sym == "b" and rec[1] == r15[0])
                    cur_rank = b_j2_hi
                    b_between = 0
                    while cur_rank < b14_rec[0]:
                        r = O.known_run_at_rank(cur_rank)
                        if r is None:
                            r = O.query(cur_rank)
                        b_between += 1
                        cur_rank = r[1]
                    j2_idx = 13 - b_between
                    while True:
                        a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                        if not a_need:
                            break
                        O.query(min(a_need))
                    k_a_before_bt = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before_bt)
                    j1_idx = k_a_before_bt + 1
                    if cur_a[1] < A_before:
                        while True:
                            a_need = [x for x in O.elig if x < af_lo and x not in O.cov]
                            if not a_need:
                                break
                            O.query(min(a_need))
                        have_a = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before)
                        while have_a < j2_idx - 2:
                            a_need = [x for x in O.elig if x < A_before and x not in O.cov]
                            if not a_need:
                                break
                            O.query(min(a_need))
                            have_a += 1
                    elif af_lo > A_before_bt:
                        k_a_mid = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and af_lo <= lo and hi <= A_before)
                        r_idx = j2_idx - k_a_mid
                        target_b = max(0, r_idx - j1_idx - 1)  # skip b_r
                        cur_b = bt_hi
                        bdone = 0
                        while bdone < target_b and cur_b < b_j2_lo:
                            r = O.known_run_at_rank(cur_b)
                            if r is None:
                                r = O.query(cur_b)
                            bdone += 1
                            cur_b = r[1]
                    return O.count(), "T2B_endb_b14in", O.queried
        else:
            # Theorem 3a: L[42]=b_k (or c), start_L(a_first) < 43 -> max_elig_a jump + contiguous walk + exact b_v-skip
            a_avail = [x for x in O.elig if x < A and x not in O.cov]
            av = O.query(max(a_avail))
            cur_high = av
            while cur_high[1] < A:
                nxt = cur_high[1]
                r = O.known_run_at_rank(nxt)
                if r is None:
                    r = O.query(nxt)
                cur_high = r
            r14 = cur_high
            r14_end = r14[2] + (r14[1] - r14[0])
            if r14_end == N:
                if 72 not in O.cov:
                    O.query(72)
                c_st = O.known_run_at_rank(72)[2]
                A_before = b_j2_st - (b_j2_lo - A) - (1 if c_st < b_j2_st else 0)
                while True:
                    a_need = [x for x in O.elig if x < A_before and x not in O.cov]
                    if not a_need:
                        break
                    O.query(min(a_need))
                k_a_before = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before)
                k_a_high = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and lo >= av[0])
                m_miss_a = KA - k_a_before - k_a_high
                c_in_mid = 1 if (b_j2_st < c_st < av[2]) else 0
                target_b_runs = max(0, m_miss_a + c_in_mid - 1)  # skip b_v
                cur_rank = b_j2_hi
                b_done = 0
                while b_done < target_b_runs and cur_rank < A + B:
                    r = O.known_run_at_rank(cur_rank)
                    if r is None:
                        r = O.query(cur_rank)
                    b_done += 1
                    cur_rank = r[1]
                return O.count(), "T3_enda_L42b", O.queried
            else:
                r15 = O.query(r14_end - 1)
                O.query(72)
                c_st = O.known_run_at_rank(72)[2]
                A_before = b_j2_st - (b_j2_lo - A) - (1 if c_st < b_j2_st else 0)
                A_before_bt = bt_st - (bt_lo - A) - (1 if c_st < bt_st else 0)
                while True:
                    a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                    if not a_need:
                        break
                    O.query(min(a_need))
                k_a_before_bt = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before_bt)
                k_a_mid = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and af_lo <= lo and hi <= A_before)
                k_a_high = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and lo >= av[0])
                bv_end = av[2] - (1 if c_st == av[2] - 1 else 0)
                bv_rec = next((rec for rec, sym in O.runs.items() if sym == "b" and rec[2] + (rec[1] - rec[0]) == bv_end), None)
                if bv_rec is not None and af_lo > A_before_bt:
                    cur_rank = b_j2_hi
                    b_between = 0
                    while cur_rank < bv_rec[0]:
                        r = O.known_run_at_rank(cur_rank)
                        if r is None:
                            r = O.query(cur_rank)
                        b_between += 1
                        cur_rank = r[1]
                    v_idx = 15 - k_a_high
                    j2_idx = v_idx - 1 - b_between
                    j1_idx = k_a_before_bt + 1
                    r_idx = j2_idx - k_a_mid
                    target_b = max(0, r_idx - j1_idx - 1)  # skip b_r
                    cur_b = bt_hi
                    bdone = 0
                    while bdone < target_b and cur_b < b_j2_lo:
                        r = O.known_run_at_rank(cur_b)
                        if r is None:
                            r = O.query(cur_b)
                        bdone += 1
                        cur_b = r[1]
                    return O.count(), "T3_endb_L42b_skipbr", O.queried
                B_between = (af_st - af_lo - (1 if c_st < af_st else 0)) - (bt_hi - A)
                if af_lo > A_before_bt and (af_lo - A_before_bt == 1 or B_between == 1):
                    k_a_before = k_a_before_bt + 1 + k_a_mid
                else:
                    while True:
                        a_need = [x for x in O.elig if x < A_before and x not in O.cov]
                        if not a_need:
                            break
                        O.query(min(a_need))
                    k_a_before = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before)
                m_miss_a = KA - k_a_before - k_a_high
                target_b_runs = max(0, m_miss_a - 1)  # skip b_v
                cur_rank = b_j2_hi
                b_done = 0
                while b_done < target_b_runs and cur_rank < r15[0]:
                    r = O.known_run_at_rank(cur_rank)
                    if r is None:
                        r = O.query(cur_rank)
                    b_done += 1
                    cur_rank = r[1]
                return O.count(), "T3_endb_L42b", O.queried
    else:
        # Theorem 3b: RA_GE_43 (start_L(a_first) >= 43, automatically j_1 >= 2)
        cur_b = bt_hi
        hit_42_b = False
        while cur_b < A + B:
            r = O.known_run_at_rank(cur_b)
            if r is None:
                r = O.query(cur_b)
            r_end = r[2] + (r[1] - r[0])
            if r_end == N:
                return finish_all_b_plus_tail("T3_RA_hit73")
            if r[2] < A <= r_end:
                hit_42_b = True
                break
            if r[2] >= A:
                break
            cur_b = r[1]

        if hit_42_b:
            r14 = O.query(42)
            r14_end = r14[2] + (r14[1] - r14[0])
            if r14_end == N:
                O.query(72)
                c_st = O.known_run_at_rank(72)[2]
                A_before_bt = bt_st - (bt_lo - A) - (1 if c_st < bt_st else 0)
                while True:
                    a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                    if not a_need:
                        break
                    O.query(min(a_need))
                k_a_before_bt = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before_bt)
                j1_idx = k_a_before_bt + (1 if c_st < bt_st else 0) + 1
                target_b = 14 - j1_idx  # skip b_15
                cb = bt_hi
                bd = 0
                while bd < target_b and cb < A + B:
                    r = O.known_run_at_rank(cb)
                    if r is None:
                        r = O.query(cb)
                    bd += 1
                    cb = r[1]
                return O.count(), "T3_RA_hit42b_enda", O.queried
            else:
                r15 = O.query(r14_end - 1)
                O.query(72)
                c_st = O.known_run_at_rank(72)[2]
                A_before_bt = bt_st - (bt_lo - A) - (1 if c_st < bt_st else 0)
                b14_already = any(hi == r15[0] for (lo, hi, st), sym in O.runs.items() if sym == "b")
                if not b14_already:
                    while True:
                        a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                        if not a_need:
                            break
                        O.query(min(a_need))
                    k_a_before_bt = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before_bt)
                    j1_idx = k_a_before_bt + 1
                    target_b = 13 - j1_idx  # skip b_14
                    cb = bt_hi
                    bd = 0
                    while bd < target_b and cb < r15[0]:
                        r = O.known_run_at_rank(cb)
                        if r is None:
                            r = O.query(cb)
                        bd += 1
                        cb = r[1]
                    return O.count(), "T3_RA_hit42b_endb_sb14", O.queried
                else:
                    b14_rec = next(rec for rec, sym in O.runs.items() if sym == "b" and rec[1] == r15[0])
                    cb = bt_hi
                    b_between = 0
                    while cb < b14_rec[0]:
                        r = O.known_run_at_rank(cb)
                        if r is None:
                            r = O.query(cb)
                        b_between += 1
                        cb = r[1]
                    j1_idx = 13 - b_between
                    have_a = 0
                    while have_a < j1_idx - 2:  # skip a_{j_1-1}
                        a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                        if not a_need:
                            break
                        O.query(min(a_need))
                        have_a += 1
                    return O.count(), "T3_RA_hit42b_endb_sa", O.queried

        cur_a = a_first
        while cur_a[1] < A:
            cur_a = O.query(cur_a[1])
        r14 = cur_a
        r14_end = r14[2] + (r14[1] - r14[0])
        if r14_end == N:
            O.query(72)
            c_st = O.known_run_at_rank(72)[2]
            A_before_bt = bt_st - (bt_lo - A) - (1 if c_st < bt_st else 0)
            k_a_high = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and lo >= af_lo)
            br_end = af_st - (1 if c_st == af_st - 1 else 0)
            br_rec = next((rec for rec, sym in O.runs.items() if sym == "b" and rec[2] + (rec[1] - rec[0]) == br_end), None)
            if br_rec is not None:
                cb = bt_hi
                b_between = 0
                while cb < br_rec[0]:
                    r = O.known_run_at_rank(cb)
                    if r is None:
                        r = O.query(cb)
                    b_between += 1
                    cb = r[1]
                r_idx = 16 - k_a_high - (1 if c_st > br_end else 0)
                j1_idx = r_idx - 1 - b_between
                tot_a_before = j1_idx - 1 - (1 if c_st < bt_st else 0)
                need_a = tot_a_before - (0 if c_st == bt_st - 1 else 1)
                have_a = 0
                while have_a < need_a:
                    a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                    if not a_need:
                        break
                    O.query(min(a_need))
                    have_a += 1
                return O.count(), "T3_RAge43_enda_skipa", O.queried
            while True:
                a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                if not a_need:
                    break
                O.query(min(a_need))
            k_a_before = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before_bt)
            m_miss_a = KA - k_a_before - k_a_high
            c_in_mid = 1 if (bt_st < c_st < af_st) else 0
            target_b_runs = max(0, m_miss_a + c_in_mid - 1)  # skip b_r
            cb = bt_hi
            bd = 0
            while bd < target_b_runs and cb < A + B:
                r = O.known_run_at_rank(cb)
                if r is None:
                    r = O.query(cb)
                bd += 1
                cb = r[1]
            return O.count(), "T3_RAge43_enda", O.queried
        else:
            r15 = O.query(r14_end - 1)
            O.query(72)
            c_st = O.known_run_at_rank(72)[2]
            A_before_bt = bt_st - (bt_lo - A) - (1 if c_st < bt_st else 0)
            k_a_high = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and lo >= af_lo)
            br_end = af_st - (1 if c_st == af_st - 1 else 0)
            br_rec = next((rec for rec, sym in O.runs.items() if sym == "b" and rec[2] + (rec[1] - rec[0]) == br_end), None)
            if br_rec is not None:
                cb = bt_hi
                b_between = 0
                while cb < br_rec[0]:
                    r = O.known_run_at_rank(cb)
                    if r is None:
                        r = O.query(cb)
                    b_between += 1
                    cb = r[1]
                r_idx = 15 - k_a_high
                j1_idx = r_idx - 1 - b_between
                need_a = max(0, j1_idx - 2)  # skip a_{j_1-1}
                have_a = 0
                while have_a < need_a:
                    a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                    if not a_need:
                        break
                    O.query(min(a_need))
                    have_a += 1
                return O.count(), "T3_RAge43_endb_skipa", O.queried
            while True:
                a_need = [x for x in O.elig if x < A_before_bt and x not in O.cov]
                if not a_need:
                    break
                O.query(min(a_need))
            k_a_before = sum(1 for (lo, hi, st), sym in O.runs.items() if sym == "a" and hi <= A_before_bt)
            m_miss_a = KA - k_a_before - k_a_high
            target_b_runs = max(0, m_miss_a - 1)  # skip b_r
            cb = bt_hi
            bd = 0
            while bd < target_b_runs and cb < r15[0]:
                r = O.known_run_at_rank(cb)
                if r is None:
                    r = O.query(cb)
                bd += 1
                cb = r[1]
            return O.count(), "T3_RAge43_endb", O.queried


def verify_section1_and_2():
    print("=== SECTION 1: UNIFIED NON-CLAIRVOYANT ADAPTIVE READER (5,000 RANDOM PAIRS) ===")
    rng = random.Random(20261211)
    by_shape = {}
    branch_stats = Counter()
    over17 = Counter()
    twins_checked = 0
    twins_found = 0
    max_twin_nodes = 0

    for label, gen, n_cols in [
        ("Shape 1 (L[0]=b, L[72]=a)", random_shape1, 400),
        ("Shape 2 (L[0]=b, L[72]=b)", random_shape2, 400),
        ("Shape 3 (L[0]=c, L[72]=b)", random_shape3, 200),
    ]:
        ok = tot = 0
        shape_twins_checked = 0
        for _ in range(n_cols):
            L = gen(rng)
            for q in rng.sample(range(A, A + B), 5):
                calls, br, qr = run_unified_reader(L, q)
                tot += 1
                branch_stats[(br, calls <= 17)] += 1
                if calls <= 17:
                    ok += 1
                else:
                    over17[(br, calls)] += 1
                if shape_twins_checked < 350 and br not in ("C1_end73_endb", "C2_d1_enda", "C2_d1_endb"):
                    tw, nodes = find_exact_twin(L, qr, node_limit=150000)
                    twins_checked += 1
                    shape_twins_checked += 1
                    max_twin_nodes = max(max_twin_nodes, nodes)
                    if tw is not None:
                        twins_found += 1
                        raise AssertionError(f"Twin/limit found in {label} {br}: {tw}")
        by_shape[label] = (ok, tot)
        print(f"  {label:28s}: {ok:4d} / {tot:4d} <= 17 ({100*ok/tot:6.2f}%)")

    tot_ok = sum(ok for ok, _ in by_shape.values())
    tot_all = sum(tot for _, tot in by_shape.values())
    print(f"  TOTAL (all 3 shapes)        : {tot_ok:4d} / {tot_all:4d} <= 17 ({100*tot_ok/tot_all:6.2f}%)")
    print(f"  Exact class-wide twin checks: {twins_checked} checked, {twins_found} twins/limits (max nodes={max_twin_nodes})")
    assert twins_found == 0
    print("\n  Per-branch breakdown:")
    for br in sorted({b for b, _ in branch_stats}):
        ok = branch_stats[(br, True)]
        bad = branch_stats[(br, False)]
        print(f"    {br:25s}: {ok:4d} / {ok + bad:4d} <= 17 ({100*ok/(ok + bad):6.2f}%)")
    print("\n  Over-17 residual breakdown:")
    for (br, c), cnt in sorted(over17.items()):
        print(f"    {br:25s} calls={c}: {cnt}")

    # Assert 100% proved branches
    for proved_br in (
        "C1_end73_endb",
        "C2_d1_enda",
        "C2_d1_endb",
        "C3a_straddle42_enda_42",
        "C3a_straddle42_endb",
        "C3a_L0nota_16_endb",
        "T1_b15_wrap_17",
        "T2A_enda_L42a",
        "T2B_endb_skip_b14",
        "T3_RA_hit42b_enda",
        "T3_RA_hit42b_endb_sa",
        "T3_RA_hit42b_endb_sb14",
    ):
        assert branch_stats[(proved_br, False)] == 0, f"Proved branch {proved_br} exceeded 17!"

    print("\n=== SECTION 2: SEAT B'S 4-COLUMN FAMILY (116 PAIRS) & EXPLICIT d >= 5 CHAINS (20 COLS) ===")
    sb_max = 0
    sb_nodes = 0
    sb_tot = 0
    for c_pos in (53, 57, 61, 65):
        base = "b" * 15 + "a" * 15 + "b" + "a" * 15 + "ba" * 12 + "baa"
        L = base[:c_pos] + "c" + base[c_pos + 1 :]
        assert prepare(L) is not None
        for q in range(A, A + B):
            calls, br, qr = run_unified_reader(L, q)
            sb_tot += 1
            sb_max = max(sb_max, calls)
            assert calls <= 17
            tw, nodes = find_exact_twin(L, qr, node_limit=150000)
            assert tw is None
            sb_nodes = max(sb_nodes, nodes)
    print(f"  Seat B 4 cols x 29 primaries: {sb_tot}/{sb_tot} <= 17 (max_calls={sb_max}), 0 class-wide twins (max_nodes={sb_nodes})")

    rng_d5 = random.Random(555)
    d5_cols = []
    for _ in range(30000):
        bl = [1, 1, 1, 1, 1, 1, 1, 6, 5, 3, 1, 1, 1, 1, 1]
        for _ in range(3):
            bl[rng_d5.randrange(7, 15)] += 1
        a1_7 = [1] * 7
        for _ in range(36 - 7):
            a1_7[rng_d5.randrange(7)] += 1
        al = a1_7 + [1, 1, 1, 1, 1, 1, 1]
        cg = rng_d5.choice((11, 12, 13, 14))
        cs = rng_d5.choice(("L", "R"))
        L = build_shape2(bl, al, cg, cs)
        if prepare(L) is not None:
            _, recs, _, _ = prepare(L)
            q = A + sum(bl[:11])
            cur = q
            depth = 1
            while recs[cur][2] >= A and recs[cur][2] + (recs[cur][1] - recs[cur][0]) < N:
                cur = recs[cur][2]
                depth += 1
            if depth >= 5:
                d5_cols.append((L, q, depth))
                if len(d5_cols) >= 20:
                    break
    assert len(d5_cols) == 20
    d5_max = 0
    d5_nodes = 0
    for L, q, depth in d5_cols:
        calls, br, qr = run_unified_reader(L, q)
        d5_max = max(d5_max, calls)
        assert calls <= 17
        tw, nodes = find_exact_twin(L, qr, node_limit=150000)
        assert tw is None
        d5_nodes = max(d5_nodes, nodes)
    print(f"  Explicit d >= 5 chains (b_12->b_10->b_9->b_8->b_1): 20/20 <= 17 (max_calls={d5_max}), 0 twins (max_nodes={d5_nodes})")


def verify_section3_star_cegar():
    print("\n=== SECTION 3: EXACT MINIMAX STAR-CEGAR(17) ON BLOCKED-42 d=3 MULTI-WORLD FORK (q=64) ===")
    rng = random.Random(7)
    found = None
    for _ in range(400):
        b25 = [1, 1, 1, 1]
        for _ in range(2):
            b25[rng.randrange(4)] += 1
        b1_5 = [2] + b25
        a1_4 = [1, 1, 1, 1]
        for _ in range(18):
            a1_4[rng.randrange(4)] += 1
        b8_10 = [1, 1, 1]
        for _ in range(3):
            b8_10[rng.randrange(3)] += 1
        b7_10 = [2] + b8_10
        G_C = b1_5 + [5] + b7_10 + [1, 3, 2, 2, 1]

        best_C = []
        for a11_14 in ([2, 2, 2, 2], [1, 3, 2, 2], [2, 1, 3, 2], [2, 2, 1, 3], [1, 2, 2, 3], [3, 1, 2, 2]):
            cluster = []
            for cg in (12, 13, 14):
                for cs in ("L", "R"):
                    bl = G_C[:]
                    bl[cg - 1] -= 1
                    L = build_shape2(bl, a1_4 + [8, 1, 1, 1, 1, 1] + a11_14, cg, cs)
                    if prepare(L) is not None:
                        cluster.append(L)
            if len(cluster) > len(best_C):
                best_C = cluster
        if len(best_C) < 4:
            continue

        bl_A = b1_5 + [5] + b7_10 + [1, 2, 2, 2, 1]
        wA = []
        for cg in (11, 12, 13, 14):
            for a11_14 in ([2, 2, 2, 2], [1, 3, 2, 2], [2, 1, 3, 2], [2, 2, 1, 3], [1, 2, 3, 2], [3, 1, 2, 2]):
                L = build_shape1(bl_A, a1_4 + [3, 6, 1, 1, 1, 1] + a11_14, cg)
                if prepare(L) is not None:
                    wA.append(L)
        if len(wA) >= 6:
            all_C = list(best_C)
            for a11_14 in ([2, 2, 2, 2], [1, 3, 2, 2], [2, 1, 3, 2], [2, 2, 1, 3], [1, 2, 2, 3], [3, 1, 2, 2]):
                for cg in (12, 13, 14):
                    for cs in ("L", "R"):
                        bl = G_C[:]
                        bl[cg - 1] -= 1
                        L = build_shape2(bl, a1_4 + [8, 1, 1, 1, 1, 1] + a11_14, cg, cs)
                        if prepare(L) is not None and L not in all_C:
                            all_C.append(L)
            found = (wA, best_C, all_C)
            break

    assert found is not None
    wA, best_C, all_C = found
    # Verify World A kills b-first at >= 18: every col in wA shares identical b_1..b_11 and has after_b >= 3
    # (every b-run avoids [lo_F(a_13), 43), so walking all 15 b-runs still requires >= 3 post-b calls to reach c!)
    b_pref_sigs = {tuple(prepare(L)[1][x] for x in range(A, 65)) for L in wA}
    assert len(b_pref_sigs) == 1
    min_post_b = 99
    for L in wA:
        _, recs, _, _ = prepare(L)
        boff = set()
        for x in range(A, A + B):
            boff |= offers_of(recs[x])
        x = max(p for p in boff if p < A)
        steps = 0
        while True:
            lo, hi, _ = recs[x]
            steps += 1
            if hi == A:
                break
            x = hi
        min_post_b = min(min_post_b, steps)
    print(f"  World A core: {len(wA)} cols sharing b_1..b_11; min post-b steps to a_14 = {min_post_b} (so b-first >= {KB + min_post_b} calls before c!)")
    assert min_post_b >= 3, "World A must defeat b-first at >= 18!"

    print(f"  World C fixed-a c-twin cluster: {len(best_C)} cols sharing all 14 a-runs and b_1..b_11, b_6=[38,43) blocking a_13,a_14")
    r64 = prepare(wA[0])[1][64]
    r56 = prepare(wA[0])[1][56]
    r44 = prepare(wA[0])[1][44]
    pool_L = list(dict.fromkeys(wA[:12] + best_C + all_C[:25]))
    pool_L = [L for L in pool_L if prepare(L)[1][64] == r64 and prepare(L)[1][56] == r56 and prepare(L)[1][44] == r44]
    cols = [(L, prepare(L)[1]) for L in pool_L]
    core_n = len(cols)
    print(f"  Initial core pool at q=64: {core_n} cols (World A={sum(L[-1]=='a' for L in pool_L)}, World C={sum(L[-1]=='b' for L in pool_L)})")

    iters = 0
    max_nodes = 0
    while True:
        iters += 1
        traces = extract_strategy(cols, 64, 17)
        assert traces is not None, f"Counterexample at iter {iters}!"
        new_twins = []
        seen_set = {L for L, _ in cols}
        for idx in list(range(core_n)) + list(range(core_n, len(cols))):
            if idx == core_n and new_twins:
                break
            L = cols[idx][0]
            tw, nodes = find_exact_twin(L, traces[idx], node_limit=150000)
            max_nodes = max(max_nodes, nodes)
            assert tw != "LIMIT"
            if tw is not None and tw not in seen_set:
                seen_set.add(tw)
                new_twins.append(tw)
                if len(new_twins) >= 20:
                    break
        if not new_twins:
            break
        for tw in new_twins:
            cols.append((tw, prepare(tw)[1]))

    assert decide(FIRST, cols, 64, 17) is True
    print(f"  STAR-CEGAR(17) converged in {iters} iterations: pool={len(cols)} cols, decide(17)=True, 0 remaining class-wide twins (max_nodes={max_nodes})!")
    for idx in (0, 7, 8):
        L = cols[idx][0]
        print(f"    trace col {idx:2d} (L[72]={L[-1]}): {len(traces[idx])} calls -> {[label_rank(L, x) for x in traces[idx]]}")


if __name__ == "__main__":
    verify_section1_and_2()
    verify_section3_star_cegar()
    print("\nALL CHECKS PASSED!")
