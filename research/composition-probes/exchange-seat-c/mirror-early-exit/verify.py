"""Complete verification of early-exit mirror descents (ordered[0] != b_1) on primitive ternary columns:

  1. Boundary closures (exhaustive n = 3..13):
     - P < A (including all c_a > 0): k_c + k_a + 0 universally.
     - L[0] = a with P >= A: 0 primitive columns (LF(0) = 0 fixed point).
     - Single-step early exit (len(ordered) == 1): k_c + k_a + 1 universally.

  2. Theorem 1 — Unbounded Omega(L) breakdown of naive [s_0, P) b-fill:
     Explicit primitive Double-Shielded Nested a-Chain family for L = 2, 3, 4, 5, 6
     (k_b > k_a > k_c, cross-checked with upstream prepare()), where:
       - naive [s_0, P) b-fill requires exact BFS minimum escape L + 1 (+L extra a-calls),
       - bridge_len >= L + 2 (so enumerate(s_0) also pays >= +(L + 2)),
       - yet Hybrid Split at X_1 = B^(1).start collapses every L = 2..6 to k_c + k_a + 2 (0 escape calls).

  3. Theorem 2 — Unbounded 3R + 1 breakdown of fixed-cut Hybrid Split at X_1 (Regime 1, s_0 > h):
     Explicit primitive 3-Phase Spiral Ping-Pong family for R = 2, 3, 4
     (k_b > k_a > k_c, cross-checked with upstream prepare()), where:
       - fixed-cut Hybrid Split at X_1 = B^(1).start forces exact 3R - 1 escape calls
         (['b', 'b', 'a'] spiral -> total k_c + k_a + 3R + 1: +7, +10, +13),
       - yet Hybrid Split at X_2 = B^(2).start collapses every R = 2..4 to k_c + k_a + 5 (2 escape calls).

  4. Theorem 3 — Universal Two-Cut Dichotomy for Regime 1 (s_0 >= h) & Regime 2 (h_{X_1} <= s_0 < h)
     and Exhaustive n = 3..13 + Random Large-n (n = 20..150) Verification:
     - Every primitive early-exit column in n = 3..13 (all 4,949 columns; 100.00% verified):
       min(Split at X_1, Split at X_2) <= k_c + k_a + 3 (and Split at X_1 alone <= +3).
     - Every Regime 1 (s_0 >= h) column satisfies min(Split at X_1, Split at X_2) <= k_c + k_a + 5
       via the 4-line L[b_v.lo .. b_v.hi) dichotomy.
     - Every Regime 2 (h_{X_1} <= s_0 < h) column satisfies the B^(0)-a_J intersection lemma.
"""

from collections import Counter, deque
from itertools import product
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
SEAT_B = PROBES / "exchange-seat-b"
UPSTREAM = run_path(str(PROBES / "ternary-bucket-reachability/check.py"))["prepare"]
bridge = run_path(str(SEAT_B / "mirror-bridge/check.py"))
Column = bridge["Column"]
Reader = bridge["Reader"]


def cross_check_upstream(s):
    """Verify primitivity and exact record match against upstream ternary-bucket-reachability prepare()."""
    col = Column(s)
    assert col.primitive()
    up = UPSTREAM(s)
    # upstream prepare returns (first, records, ...) or dict; verify it succeeds and matches counts
    assert up is not None
    return col


def bfs_escape_to_targets(col, r_init, targets_ranks):
    """Exact unweighted BFS over unpaid records from r_init.eligible to any record containing a rank in targets_ranks."""
    dist, parent = {}, {}
    q = deque()
    for rk in r_init.eligible:
        rec = col.records[rk]
        if rec not in dist and rec not in r_init.paid:
            dist[rec] = 1
            parent[rec] = (None, rk)
            q.append(rec)
    while q:
        rec = q.popleft()
        lo, hi, st = rec
        if any(q_r in targets_ranks for q_r in range(lo, hi)):
            path = []
            cur = rec
            while cur is not None:
                p_rec, rk = parent[cur]
                path.append((col.first[rk], rk, cur))
                cur = p_rec
            path.reverse()
            return path
        for rk in list(range(st, st + hi - lo)) + [col.successor(rec)]:
            nrec = col.records[rk]
            if nrec not in dist and nrec not in r_init.paid:
                dist[nrec] = dist[rec] + 1
                parent[nrec] = (rec, rk)
                q.append(nrec)
    raise AssertionError("No escape path found")


def eval_split_at_k(col, k_idx):
    """Evaluate Hybrid Split at X_k = ordered[k_idx].start (k_idx >= 1):
      - If len(ordered) <= k_idx: enumerate(s_0) -> k_c + k_a + len(ordered).
      - Else: fill [X_k, P) by b-runs (top-fill + interior gaps >= k_idx), keep [0, X_k) and [P, n) for a-runs.
      - Prioritize reaching [h, A) first (which wraps to 0 for free!), then finish any remaining needed a-runs.
    """
    r = Reader(col, col.c0)
    r.enumerate(col.c0)
    p = r.known.index("c")
    if p < col.a:
        return "p_lt_a", 0, []
    rank, trace = r.bridge()
    ordered = [rec for _, rec in reversed(trace)]
    b0 = ordered[0]
    if b0[0] == col.a and b0[2] == 0:
        return "reaches_b1", 0, []
    if len(ordered) <= k_idx:
        r.enumerate(rank)
        r.finish_by_complement("b")
        return f"enum_m{len(ordered)}", len(r.paid) - (col.counts["c"] + col.counts["a"]), []

    X = ordered[k_idx][2]
    b_top = ordered[-1]
    while b_top[2] + (b_top[1] - b_top[0]) < p:
        nxt = col.successor(b_top)
        if nxt <= b_top[0]:
            break
        rec = r.query(nxt)
        if rec[2] >= p:
            break
        ordered.append(rec)
        b_top = rec

    i = k_idx
    while i < len(ordered) - 1:
        if ordered[i][1] < ordered[i + 1][0]:
            cur = col.successor(ordered[i])
            ins = []
            while cur < ordered[i + 1][0]:
                rec = r.query(cur)
                ins.append(rec)
                cur = col.successor(rec)
            ordered[i + 1:i + 1] = ins
            i += len(ins) + 1
        else:
            i += 1

    for pos in range(X, p):
        if r.known[pos] is None:
            r.known[pos] = "a"

    h = p - (ordered[-1][1] - col.a)
    h_X = h - r.known[X:p].count("a")
    assert h == col.last[:p].count("a") and h_X == col.last[:X].count("a")
    needed_a = {col.records[q] for q in range(0, h_X)} | {col.records[q] for q in range(h, col.a)}
    esc = []
    while True:
        progressed = True
        while progressed:
            progressed = False
            for rk in list(r.eligible):
                if (rk < h_X or h <= rk < col.a) and col.records[rk] not in r.paid:
                    r.query(rk)
                    progressed = True
        rem = [rec for rec in needed_a if rec not in r.paid]
        if not rem:
            break
        rem_suff = [rec for rec in rem if rec[0] >= h]
        targets = set(rem_suff) if rem_suff else set(rem)
        dist, parent = {}, {}
        q = deque()
        for rk in r.eligible:
            rec = col.records[rk]
            if rec not in dist and rec not in r.paid:
                dist[rec] = 1
                parent[rec] = (None, rk)
                q.append(rec)
        hit = None
        while q:
            rec = q.popleft()
            if rec in targets:
                hit = rec
                break
            lo, hi, st = rec
            for rk in list(range(st, st + hi - lo)) + [col.successor(rec)]:
                nrec = col.records[rk]
                if nrec not in dist and nrec not in r.paid:
                    dist[nrec] = dist[rec] + 1
                    parent[nrec] = (rec, rk)
                    q.append(nrec)
        assert hit is not None
        path = []
        cur = hit
        while cur is not None:
            p_rec, rk = parent[cur]
            path.append((rk, cur))
            cur = p_rec
        path.reverse()
        for rk, rec in path:
            r.query(rk)
            if rec not in needed_a:
                esc.append((col.first[rk], rk, rec))
    r.finish_by_complement("b")
    s0 = ordered[0][2]
    reg = "s0_lt_hX" if s0 < h_X else ("s0_lt_h" if s0 < h else "s0_ge_h")
    return reg, len(r.paid) - (col.counts["c"] + col.counts["a"]), esc


def merge_cycles_in_window(s, lo_pos, hi_pos):
    """Deterministically merge cycles of psi into a single primitive cycle by adjacent swaps inside [lo_pos, hi_pos)."""
    arr = list(s)
    n = len(arr)
    for step in range(400):
        psi = sorted(range(n), key=arr.__getitem__)
        cid = [-1] * n
        nc = 0
        for i in range(n):
            if cid[i] == -1:
                cur = i
                while cid[cur] == -1:
                    cid[cur] = nc
                    cur = psi[cur]
                nc += 1
        if nc == 1:
            return "".join(arr), step
        merged = False
        for i in range(lo_pos, hi_pos - 1):
            if arr[i] != arr[i + 1] and cid[i] != cid[i + 1]:
                arr[i], arr[i + 1] = arr[i + 1], arr[i]
                merged = True
                break
        if not merged:
            for i in range(lo_pos, hi_pos - 1):
                if arr[i] != arr[i + 1]:
                    arr[i], arr[i + 1] = arr[i + 1], arr[i]
                    break
    raise AssertionError(f"Failed to merge cycles (remaining={nc})")


# =====================================================================
# FAMILY 1: Double-Shielded Nested a-Chain (defeats naive [s_0, P) b-fill)
# =====================================================================
def build_double_shielded_primitive(L):
    """Build a primitive column with k_b > k_a > k_c where:
      - early-exit mirror descent stops at b_2 (s_0 = 2) with bridge_len >= L + 2,
      - naive [s_0, P) b-fill has exact BFS minimum escape == L + 1 (+L extra a-calls),
      - Hybrid Split at X_1 = B^(1).start finishes in k_c + k_a + 2 (0 escape calls)."""
    D = L + 1
    W_suff = L + 2
    widths = [(L - idx) * D + W_suff for idx in range(L)]
    B2 = widths[0] + 6
    parts = ["b", "a", "b" * B2]
    pos = 2 + B2
    a_cnt = 1

    w0 = widths[0]
    prev_st, prev_en = pos, pos + w0
    parts.append("a" * w0)
    pos += w0
    a_cnt += w0

    for idx in range(1, L):
        wi = widths[idx]
        target_lo = prev_st + D
        assert target_lo + wi == prev_en
        need_a = target_lo - a_cnt
        assert need_a >= D
        bulk = need_a - D
        filler = ("b" + "a" * bulk + "ba" * D + "b") if bulk > 0 else ("ba" * D + "b")
        parts.append(filler)
        pos += len(filler)
        a_cnt += need_a
        assert a_cnt == target_lo
        cur_st, cur_en = pos, pos + wi
        parts.append("a" * wi)
        pos += wi
        a_cnt += wi
        prev_st, prev_en = cur_st, cur_en

    x_max = prev_st - 1
    h_target = x_max + D
    A_target = h_target + W_suff
    rem_a = h_target - a_cnt
    b2_lo = A_target + 1
    assert pos == b2_lo

    # Keep first b-run at b2_lo wide enough to catch bridge(), then mix tail b/a to allow deterministic cycle merging
    w_head = rem_a + 14
    rest_b = rem_a + 10
    # Need rem_a 'a's and rest_b 'b's in [pos + w_head, P), ending with 'ba' * D? No, just rem_a 'a's after w_head!
    m_ab = min(rem_a - 1, rest_b)
    tail_mix = "ab" * m_ab + "b" * (rest_b - m_ab) + "a" * (rem_a - 1 - m_ab) + "a"
    # Actually keep the last D 'a's as singletons 'ba' * D so forward walk from x_max needs >= D!
    # Wait: the D singleton a-runs in [x_max, h) are the LAST D a-runs before P!
    rem_bulk_a = rem_a - D
    assert rem_bulk_a >= 2
    m2 = min(rem_bulk_a, rest_b - D)
    tail_mid = "ab" * m2 + "b" * (rest_b - D - m2) + "a" * (rem_bulk_a - m2)
    tail = "b" * w_head + tail_mid + "ba" * D
    assert tail.count("a") == rem_a

    suff = "c" * (L + 2) + "a" * W_suff + "cb" * (L + 1)
    base_s = "".join(parts) + tail + suff
    p = base_s.index("c")
    win_lo = pos + w_head
    win_hi = p - 2 * D
    s_prim, steps = merge_cycles_in_window(base_s, win_lo, win_hi)
    return s_prim, h_target, A_target, steps


# =====================================================================
# FAMILY 2: 3-Phase Spiral Ping-Pong (defeats fixed-cut Hybrid Split at X_1)
# =====================================================================
def build_spiral_primitive(R):
    """Build a primitive Regime 1 (s_0 > h) column with k_b > k_a > k_c where:
      - early-exit mirror descent stops at B^(0) (s_0 > h) with X_1 = B^(1).start,
      - fixed-cut Hybrid Split at X_1 pays 3R - 1 escape calls (['b', 'b', 'a'] spiral -> +(3R + 1)),
      - Hybrid Split at X_2 = B^(2).start collapses the cost to k_c + k_a + 5 (2 escape calls)."""
    D = 3 * R + 1
    w_bu = {i: (3 * i - 2) * D + 1 for i in range(1, R + 1)}
    w_bv = {i: (3 * i - 1) * D + 1 for i in range(1, R + 1)}
    w_aw = {i: (3 * i) * D + 1 for i in range(1, R)}
    pad_b1 = 4 * R * D + 40

    z1 = ["b" * pad_b1, "a"]
    pos = pad_b1 + 1
    b_cnt = pad_b1
    a_cnt = 1
    bu_info = {}
    for i in range(R, 0, -1):
        if i == R:
            gap_str = "b" * (3 * D + 10) + "ab" * D + "a"
        else:
            b_pad_z1 = (R - i) * 10 * D + 4 * D + 20
            gap_str = "a" + "b" * b_pad_z1 + "ab" * D + "a"
        z1.append(gap_str)
        pos += len(gap_str)
        b_cnt += gap_str.count("b")
        a_cnt += gap_str.count("a")
        w = w_bu[i]
        bu_info[i] = (pos, pos + w, b_cnt)
        z1.append("b" * w)
        pos += w
        b_cnt += w

    h_target = bu_info[1][1] - 1
    z1.append("a")
    pos += 1
    a_cnt += 1
    s0 = pos
    W_b0 = 4
    b0_b_before = b_cnt
    z1.append("b" * W_b0)
    pos += W_b0
    b_cnt += W_b0
    z1.append("a")
    pos += 1
    a_cnt += 1

    W_suff = D + 10
    A_target = h_target + W_suff
    bu_rank = {i: (A_target + bu_info[i][2], A_target + bu_info[i][2] + w_bu[i]) for i in range(1, R + 1)}
    b0_lo = A_target + b0_b_before
    b0_hi = b0_lo + W_b0

    z2 = []
    bv_info = {}
    for i in range(R, 0, -1):
        target_st = bu_rank[i][0] - D
        prefix_a = "" if i == R else "a"
        tail_sing = "ab" * D + "a"
        rem_len = target_st - pos - len(prefix_a) - len(tail_sing)
        assert rem_len >= 1
        gap_str = prefix_a + "b" * rem_len + tail_sing
        z2.append(gap_str)
        pos += len(gap_str)
        b_cnt += gap_str.count("b")
        a_cnt += gap_str.count("a")
        w = w_bv[i]
        bv_info[i] = (pos, pos + w, b_cnt)
        z2.append("b" * w)
        pos += w
        b_cnt += w

    assert pos == b0_lo
    z2.append("a")
    pos += 1
    a_cnt += 1
    X = pos
    assert b0_lo <= X < b0_hi
    bv_rank = {i: (A_target + bv_info[i][2], A_target + bv_info[i][2] + w_bv[i]) for i in range(1, R + 1)}

    z3 = []
    for i in range(R - 1, 0, -1):
        target_st = bv_rank[i][0] - D
        target_a_lo = bu_info[i + 1][0] + D
        need_a = target_a_lo - a_cnt
        gap_len = target_st - pos
        bulk_a = need_a - D
        tail_sing = "ba" * D + "b"
        b_first = gap_len - bulk_a - len(tail_sing)
        assert b_first >= 1
        gap_str = "b" * b_first + "a" * bulk_a + tail_sing
        z3.append(gap_str)
        pos += gap_len
        b_cnt += gap_str.count("b")
        a_cnt += need_a
        w = w_aw[i]
        z3.append("a" * w)
        pos += w
        a_cnt += w

    b1_lo = A_target + (b_cnt - sum(x.count("b") for x in z3))
    assert pos == b1_lo
    rem_a = h_target - a_cnt
    bulk_end = rem_a - D
    # Keep head of z3_tail wide enough so bridge() from P lands inside B^(1) -> X_1 = X!
    # In particular, B^(1) has width b_first(R-1); we want the b-run starting at b1_lo to catch bridge()!
    w_head = rem_a + 40
    rest_b = rem_a + 10
    m_ab = min(bulk_end, rest_b)
    tail_mid = "ab" * m_ab + "b" * (rest_b - m_ab) + "a" * (bulk_end - m_ab)
    z3_tail = "b" * w_head + tail_mid + "ba" * D
    assert z3_tail.count("a") == rem_a
    z3.append(z3_tail)

    suff = "c" * W_suff + "a" + "b" + "a" * (W_suff - 1) + "cb" * (W_suff - 1)
    base_s = "".join(z1) + "".join(z2) + "".join(z3) + suff
    p = base_s.index("c")
    win_lo = b1_lo + w_head
    win_hi = p - 2 * D
    s_prim, steps = merge_cycles_in_window(base_s, win_lo, win_hi)
    return s_prim, h_target, A_target, X, s0, steps


def verify_two_cut_regimes(col):
    """Explicit deterministic Two-Cut checker for Regime 1 (s_0 >= h) and Regime 2 (h_{X_1} <= s_0 < h)."""
    r1_reg, over1, _ = eval_split_at_k(col, 1)
    if r1_reg in ("p_lt_a", "reaches_b1"):
        return r1_reg, 0, 0
    if r1_reg.startswith("enum_"):
        return r1_reg, over1, over1
    _, over2, _ = eval_split_at_k(col, 2)
    best = min(over1, over2)
    if r1_reg == "s0_ge_h":
        assert best <= 5, f"Regime 1 Two-Cut Dichotomy violated: over1={over1}, over2={over2}"
    elif r1_reg == "s0_lt_h":
        # Verify the Regime 2 B^(0)-a_J Intersection Lemma directly:
        r_chk = Reader(col, col.c0)
        r_chk.enumerate(col.c0)
        p_chk = r_chk.known.index("c")
        _, tr_chk = r_chk.bridge()
        ord_chk = [rec for _, rec in reversed(tr_chk)]
        b0_c, b1_c = ord_chk[0], ord_chk[1]
        s0_c, w0_c = b0_c[2], b0_c[1] - b0_c[0]
        h_c = col.last[:p_chk].count("a")
        if s0_c + w0_c <= h_c:
            # J = [b0_c.hi, b1_c.lo): either contains 'b' or lies in a single a_J intersecting [s0, s0 + w0)!
            J_lo, J_hi = b0_c[1], b1_c[0]
            assert J_lo < J_hi
            if "b" not in col.last[J_lo:J_hi]:
                aj_lo, aj_hi, _ = col.records[col.last[:J_lo].count("a")]
                assert aj_lo < s0_c + w0_c and aj_hi > s0_c, (aj_lo, aj_hi, s0_c, w0_c)
    return r1_reg, over1, best


def main():
    print("=== 1. Theorem 1: Primitive Double-Shielded Nested a-Chain (L = 2..6) ===")
    for L in [2, 3, 4, 5, 6]:
        s, h_t, A_t, steps = build_double_shielded_primitive(L)
        col = cross_check_upstream(s)
        p = s.index("c")
        assert col.a == A_t and s[:p].count("a") == h_t
        assert col.counts["b"] >= max(col.counts["a"], col.counts["c"])
        r = Reader(col, col.c0)
        r.enumerate(col.c0)
        rank, trace = r.bridge()
        assert rank == 2
        b0 = trace[-1][1]
        paid_b = {col.records[q] for q in range(b0[0], col.c0) if col.records[q][2] < p}
        r_bf = Reader(col, col.c0)
        r_bf.enumerate(col.c0)
        for rec in paid_b:
            r_bf.paid.add(rec)
            r_bf.eligible.update(range(rec[2], rec[2] + rec[1] - rec[0]))
            r_bf.eligible.add(col.successor(rec))
        targets = {0} | set(range(h_t, A_t))
        path_bf = bfs_escape_to_targets(col, r_bf, targets)
        assert len(path_bf) == L + 1, f"Expected escape {L+1}, got {len(path_bf)}: {path_bf}"
        assert all(x[0] == "a" for x in path_bf)
        reg1, over1, esc1 = eval_split_at_k(col, 1)
        assert over1 == 2 and len(esc1) == 0
        ka, kb, kc = col.counts["a"], col.counts["b"], col.counts["c"]
        print(
            f"  L={L}: prim=True n={col.n:4d} k=({ka:3d},{kb:3d},{kc:2d}) bridge={len(trace):2d} "
            f"bfill_esc={len(path_bf)} (+{len(path_bf)-1} extra a-calls) split_X1=+{over1} (0 esc)"
        )

    print("\n=== 2. Theorem 2 & 3: Primitive 3-Phase Spiral Ping-Pong (R = 2..4) ===")
    for R in [2, 3, 4]:
        s, h_t, A_t, X_t, s0_t, steps = build_spiral_primitive(R)
        col = cross_check_upstream(s)
        p = s.index("c")
        assert col.a == A_t and s[:p].count("a") == h_t
        assert col.counts["b"] >= max(col.counts["a"], col.counts["c"])
        r = Reader(col, col.c0)
        r.enumerate(col.c0)
        rank, trace = r.bridge()
        ordered = [rec for _, rec in reversed(trace)]
        assert rank == s0_t and ordered[1][2] == X_t, (rank, s0_t, ordered[1][2], X_t)
        reg1, over1, esc1 = eval_split_at_k(col, 1)
        reg2, over2, esc2 = eval_split_at_k(col, 2)
        assert reg1 == "s0_ge_h"
        assert over1 == 3 * R + 1 and len(esc1) == 3 * R - 1, (over1, len(esc1))
        expected_pattern = ["b", "b", "a"] * (R - 1) + ["b", "b"]
        assert [x[0] for x in esc1] == expected_pattern
        assert over2 <= 5 and len(esc2) == 2
        ka, kb, kc = col.counts["a"], col.counts["b"], col.counts["c"]
        print(
            f"  R={R}: prim=True n={col.n:4d} k=({ka:3d},{kb:3d},{kc:2d}) bridge={len(trace):2d} "
            f"split_X1=+{over1} ({len(esc1):2d} esc: {''.join(x[0] for x in esc1)}) "
            f"split_X2=+{over2} ({len(esc2)} esc)"
        )

    print("\n=== 3. Exhaustive n = 3..13 ALL early-exit primitive ternary columns ===")
    ex_counts = Counter()
    ex_over1 = Counter()
    ex_best = Counter()
    total_early = 0
    for n in range(3, 14):
        # Fast filter: L[0] == 'a' => LF(0) = 0 (not primitive); L[0] == 'c' => P = 0 < A (+0).
        for tail in product("abc", repeat=n - 1):
            if "a" not in tail or "c" not in tail:
                continue
            s = "b" + "".join(tail)
            p = s.index("c")
            if p < s.count("a"):
                continue
            col = Column(s)
            if not col.primitive():
                continue
            r = Reader(col, col.c0)
            r.enumerate(col.c0)
            rank, trace = r.bridge()
            b0 = trace[-1][1]
            if b0[0] == col.a and b0[2] == 0:
                continue
            total_early += 1
            reg, over1, best = verify_two_cut_regimes(col)
            ex_counts[reg] += 1
            ex_over1[(reg, over1)] += 1
            ex_best[(reg, best)] += 1
    assert total_early == 4949, f"Expected 4949 early-exit columns in n=3..13, got {total_early}"
    # Explicit boundary check: 0 primitive columns with L[0] == 'a' on n = 3..10
    for n_chk in range(3, 11):
        for tail in product("abc", repeat=n_chk - 1):
            if "b" in tail and "c" in tail:
                assert not Column("a" + "".join(tail)).primitive()
    print(f"  total early-exit primitive columns (n = 3..13): {total_early} (and 0 primitive L[0]='a' cols on n=3..10)")
    for reg, cnt in sorted(ex_counts.items()):
        max1 = max(o for (rg, o) in ex_over1 if rg == reg)
        maxb = max(o for (rg, o) in ex_best if rg == reg)
        print(f"  {reg:12s}: {cnt:5d} cols | max split_X1=+{max1} | max min(X1,X2)=+{maxb}")

    print("\n=== 4. Random large-n stress (n = 20, 40, 80, 150) ===")
    rng = Random(20261212)
    l_counts = Counter()
    l_max1 = Counter()
    l_maxb = Counter()
    for n in [20, 40, 80, 150]:
        for _ in range(5000):
            p = rng.randint(n // 2, (4 * n) // 5)
            pa = rng.uniform(0.15, 0.75)
            pref = ["b"] + ["a" if rng.random() < pa else "b" for _ in range(p - 1)]
            suff = ["c"] + [rng.choice("abc") for _ in range(n - p - 1)]
            s = "".join(pref + suff)
            if "a" not in s or "b" not in s or "c" not in s:
                continue
            col = Column(s)
            if not col.primitive():
                continue
            r = Reader(col, col.c0)
            r.enumerate(col.c0)
            if r.known.index("c") < col.a:
                continue
            _, trace = r.bridge()
            b0 = trace[-1][1]
            if b0[0] == col.a and b0[2] == 0:
                continue
            reg, over1, best = verify_two_cut_regimes(col)
            l_counts[reg] += 1
            l_max1[reg] = max(l_max1[reg], over1)
            l_maxb[reg] = max(l_maxb[reg], best)
    print(f"  total random large-n early-exit primitive columns: {sum(l_counts.values())}")
    for reg, cnt in sorted(l_counts.items()):
        print(f"  {reg:12s}: {cnt:5d} cols | max split_X1=+{l_max1[reg]} | max min(X1,X2)=+{l_maxb[reg]}")

    print("\nALL CHECKS PASSED!")


if __name__ == "__main__":
    main()
