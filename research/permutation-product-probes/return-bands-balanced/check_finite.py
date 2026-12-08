#!/usr/bin/env python3
"""Exhaustive finite verification of Nishimoto-Tabei d-balancing on labelled first-return bands.

Part A of registration.md.

Tests:
1. All 86,870 binary (BWT, A) cases (n = 1..=8) and all 54,894 ternary (BWT, A)
   cases (n = 1..=6) for d in {1, 2} under FIFO split order.
2. All 125,162 general (p, L, A) cases (n = 1..=5, every permutation, binary
   labelling, and nonempty anchor mask) for d = 1 under FIFO, LIFO, and
   heaviest-first split orders.
3. 400 deterministic seeded general/multicycle permutations (n in {50, 200, 1000},
   seed = 20261130) for d in {1, 2, 4, 8} under FIFO, LIFO, and heaviest-first.

Checks Claims 1-5 of registration.md with zero tolerance for failure.
"""

from __future__ import annotations

import bisect
import itertools
import random
import sys
from collections import deque


def build_bwt_fl(s: tuple[int, ...]) -> tuple[list[int], list[int]]:
    """Return (FL, F_byte) for the standard BWT of string s (rotations sorted)."""
    n = len(s)
    rots = sorted(range(n), key=lambda i: s[i:] + s[:i])
    l_col = [s[(i - 1) % n] for i in rots]
    f_col = [s[i] for i in rots]
    # Build FL: for each c in sorted order, positions in L
    pos_by_c: dict[int, list[int]] = {}
    for y, ch in enumerate(l_col):
        pos_by_c.setdefault(ch, []).append(y)
    fl: list[int] = []
    for ch in sorted(pos_by_c):
        fl.extend(pos_by_c[ch])
    return fl, f_col


def first_return_bands(
    p: list[int], labels: list[int], anchors: list[int]
) -> tuple[
    list[tuple[int, int, int, tuple[int, ...]]], dict[int, tuple[int, tuple[int, ...]]], int
]:
    """Build maximal contiguous labelled first-return bands on anchor set A.

    Returns (bands, exact_map, a_components) where each band is
    (in_start, length, shift, word) and exact_map[x] = (R(x), W(x)).
    """
    in_a = set(anchors)
    exact: dict[int, tuple[int, tuple[int, ...]]] = {}
    for x in anchors:
        w = []
        y = x
        while True:
            w.append(labels[y])
            y = p[y]
            if y in in_a:
                break
        exact[x] = (y, tuple(w))

    bands: list[tuple[int, int, int, tuple[int, ...]]] = []
    a_comp = 0
    prev = -2
    for x in anchors:
        if x != prev + 1:
            a_comp += 1
        dest, w = exact[x]
        sh = dest - x
        if bands and x == prev + 1 and bands[-1][2] == sh and bands[-1][3] == w:
            s0, l0, sh0, w0 = bands[-1]
            bands[-1] = (s0, l0 + 1, sh0, w0)
        else:
            bands.append((x, 1, sh, w))
        prev = x
    return bands, exact, a_comp


def interior_starts(in_starts: list[int], out_lo: int, out_hi: int) -> list[int]:
    """Return sorted input-band starts strictly inside (out_lo, out_hi)."""
    i = bisect.bisect_right(in_starts, out_lo)
    j = bisect.bisect_left(in_starts, out_hi)
    return in_starts[i:j]


def balance_bands(
    bands0: list[tuple[int, int, int, tuple[int, ...]]],
    d: int,
    order: str = "fifo",
) -> tuple[list[tuple[int, int, int, tuple[int, ...]]], int, int, int, bool]:
    """Run exact d-balancing with trigger c(J) >= 2d + 1, split at q_{d+1}.

    Returns (final_bands_sorted_by_in_start, S0, S_final, splits, had_cascade).
    """
    # Input starts maintained sorted (small/medium n in Python)
    in_starts = [b[0] for b in bands0]
    # Output intervals keyed by out_lo: (in_start, length, shift, word)
    out_intervals: dict[int, tuple[int, int, int, tuple[int, ...]]] = {}
    out_keys: list[int] = []
    for s, ln, sh, w in bands0:
        out_lo = s + sh
        out_intervals[out_lo] = (s, ln, sh, w)
        out_keys.append(out_lo)
    out_keys.sort()

    s0 = 0
    initially_heavy: set[int] = set()
    heavy_q: deque[int] = deque()
    heavy_set: set[int] = set()
    for out_lo in out_keys:
        _, ln, _, _ = out_intervals[out_lo]
        c = len(interior_starts(in_starts, out_lo, out_lo + ln))
        s0 += c
        if c >= 2 * d + 1:
            initially_heavy.add(out_lo)
            heavy_q.append(out_lo)
            heavy_set.add(out_lo)

    splits = 0
    had_cascade = False

    def pop_next() -> int:
        if order == "fifo":
            k = heavy_q.popleft()
            heavy_set.discard(k)
            return k
        if order == "lifo":
            k = heavy_q.pop()
            heavy_set.discard(k)
            return k
        if order == "heaviest":
            best_k = -1
            best_c = -1
            for k in heavy_q:
                if k not in out_intervals:
                    continue
                _, ln_k, _, _ = out_intervals[k]
                ck = len(interior_starts(in_starts, k, k + ln_k))
                if ck > best_c or (ck == best_c and k < best_k):
                    best_c = ck
                    best_k = k
            heavy_q.remove(best_k)
            heavy_set.discard(best_k)
            return best_k
        raise ValueError(order)

    while heavy_q:
        out_lo = pop_next()
        if out_lo not in out_intervals:
            continue
        in_lo, ln, sh, w = out_intervals[out_lo]
        qs = interior_starts(in_starts, out_lo, out_lo + ln)
        if len(qs) < 2 * d + 1:
            continue
        q_split = qs[d]  # (d+1)-st strict internal start (0-indexed d)
        len_left = q_split - out_lo
        len_right = ln - len_left
        p_split = in_lo + len_left  # == q_split - sh

        # Replace out_lo with left and right output intervals
        out_intervals[out_lo] = (in_lo, len_left, sh, w)
        out_intervals[q_split] = (p_split, len_right, sh, w)
        bisect.insort(out_keys, q_split)

        # Insert new input start p_split
        idx_p = bisect.bisect_left(in_starts, p_split)
        assert idx_p == len(in_starts) or in_starts[idx_p] != p_split
        in_starts.insert(idx_p, p_split)
        splits += 1

        # Right half may still have >= 2d + 1 internal starts
        if len(interior_starts(in_starts, q_split, q_split + len_right)) >= 2 * d + 1:
            if q_split not in heavy_set:
                heavy_q.append(q_split)
                heavy_set.add(q_split)

        # Find output interval containing p_split
        oi = bisect.bisect_right(out_keys, p_split) - 1
        assert oi >= 0
        m_lo = out_keys[oi]
        _, m_ln, _, _ = out_intervals[m_lo]
        if m_lo < p_split < m_lo + m_ln:
            cm = len(interior_starts(in_starts, m_lo, m_lo + m_ln))
            if cm >= 2 * d + 1:
                if m_lo not in initially_heavy and m_lo in out_intervals:
                    # Could be an original light band (or a child created light) pushed heavy
                    had_cascade = True
                if m_lo not in heavy_set:
                    heavy_q.append(m_lo)
                    heavy_set.add(m_lo)

    final_bands = sorted(out_intervals.values(), key=lambda b: b[0])
    final_in_starts = [b[0] for b in final_bands]
    s_final = 0
    for in_lo, ln, sh, _ in final_bands:
        out_lo = in_lo + sh
        c = len(interior_starts(final_in_starts, out_lo, out_lo + ln))
        assert c <= 2 * d, f"post-check failed: c={c} > 2d={2 * d}"
        s_final += c
    return final_bands, s0, s_final, splits, had_cascade


def verify_case(
    p: list[int],
    labels: list[int],
    anchors: list[int],
    d: int,
    order: str = "fifo",
    check_cycles: bool = True,
) -> tuple[int, int, int, int, int, bool]:
    """Verify all theorem claims on one (p, labels, anchors, d, order)."""
    bands0, exact, a_comp = first_return_bands(p, labels, anchors)
    b0 = len(bands0)
    dict0 = {b[3] for b in bands0 if len(b[3]) >= 2}

    bands, s0, s_fin, splits, had_cascade = balance_bands(bands0, d, order=order)
    b_bal = len(bands)

    # Claim 1: S_final <= S0 <= B0 - a
    assert s0 <= b0 - a_comp, f"S0={s0} > B0-a={b0 - a_comp}"
    assert s_fin <= s0, f"S_final={s_fin} > S0={s0}"

    # Claim 2: exact termination bound
    assert b_bal == b0 + splits
    if s0 < 2 * d + 1:
        assert splits == 0, f"splits={splits} > 0 when S0={s0} < {2 * d + 1}"
    else:
        assert splits <= max(0, (s0 // d) - 1), f"splits={splits} > floor(S0/d)-1={(s0 // d) - 1}"
    assert b_bal <= b0 + (b0 - a_comp) // d

    # Claim 4: dictionary invariance & exact partition of A
    dict_bal = {b[3] for b in bands if len(b[3]) >= 2}
    assert dict_bal == dict0, "dictionary changed under d-balancing"

    covered: list[int] = []
    for s, ln, _, _ in bands:
        covered.extend(range(s, s + ln))
    assert covered == anchors, "band coverage mismatch"

    # Claim 3 & 4: exact band navigation, ff_max <= 2d, and cycle preservation
    lo = [b[0] for b in bands]
    dst_band = [bisect.bisect_right(lo, b[0] + b[2]) - 1 for b in bands]
    ff_max = 0
    for bi, (s, ln, sh, w) in enumerate(bands):
        for off in range(ln):
            x = s + off
            nxt = x + sh
            exp_nxt, exp_w = exact[x]
            assert nxt == exp_nxt and w == exp_w, "R(x) or W(x) mismatch"
            c = dst_band[bi]
            steps = 0
            while c + 1 < b_bal and lo[c + 1] <= nxt:
                c += 1
                steps += 1
            assert lo[c] <= nxt < lo[c] + bands[c][1]
            if steps > ff_max:
                ff_max = steps
    assert ff_max <= 2 * d, f"ff_max={ff_max} > 2d={2 * d}"

    if check_cycles:
        # Compare induced cycles on A from p vs from balanced band table
        seen_p: set[int] = set()
        for x0 in anchors:
            if x0 in seen_p:
                continue
            cyc_p = []
            cur = x0
            while True:
                cyc_p.append(cur)
                seen_p.add(cur)
                cur = exact[cur][0]
                if cur == x0:
                    break
            # Walk via band table
            cyc_b = []
            cur = x0
            bi = bisect.bisect_right(lo, cur) - 1
            while True:
                cyc_b.append(cur)
                nxt = cur + bands[bi][2]
                c = dst_band[bi]
                while c + 1 < b_bal and lo[c + 1] <= nxt:
                    c += 1
                bi = c
                cur = nxt
                if cur == x0:
                    break
            assert cyc_b == cyc_p, "cycle mismatch"

    return b0, b_bal, s0, splits, ff_max, had_cascade


def main() -> None:
    """Run all Part A finite verification suites and print summary."""
    lines: list[str] = []

    def log(msg: str) -> None:
        print(msg, flush=True)
        lines.append(msg)

    # 1. Exhaustive binary BWTs (n=1..=8) and ternary BWTs (n=1..=6)
    for name, alpha, max_n in [("binary_bwt", 2, 8), ("ternary_bwt", 3, 6)]:
        total_cases = 0
        split_cases = {1: 0, 2: 0}
        max_splits = {1: 0, 2: 0}
        cascades = {1: 0, 2: 0}
        for n in range(1, max_n + 1):
            for s in itertools.product(range(alpha), repeat=n):
                fl, f_byte = build_bwt_fl(s)
                for mask in range(1, 1 << n):
                    anchors = [i for i in range(n) if (mask >> i) & 1]
                    total_cases += 1
                    for d in (1, 2):
                        _, _, _, sp, _, casc = verify_case(
                            fl, f_byte, anchors, d, order="fifo", check_cycles=True
                        )
                        if sp > 0:
                            split_cases[d] += 1
                            if sp > max_splits[d]:
                                max_splits[d] = sp
                        if casc:
                            cascades[d] += 1
        log(
            f"{name}: cases={total_cases} PASS "
            f"(d=1: split_cases={split_cases[1]}, max_splits={max_splits[1]}, cascades={cascades[1]}; "
            f"d=2: split_cases={split_cases[2]}, max_splits={max_splits[2]}, cascades={cascades[2]})"
        )

    # 2. All general (p, L, A) cases for n = 1..=5 at d = 1 across FIFO, LIFO, heaviest
    gen_cases = 0
    gen_splits = 0
    gen_order_diffs = 0
    gen_cascades = 0
    first_cascade_small = None
    for n in range(1, 6):
        for p_tup in itertools.permutations(range(n)):
            p = list(p_tup)
            for lab_tup in itertools.product((0, 1), repeat=n):
                lab = list(lab_tup)
                for mask in range(1, 1 << n):
                    anchors = [i for i in range(n) if (mask >> i) & 1]
                    gen_cases += 1
                    res = {}
                    for order in ("fifo", "lifo", "heaviest"):
                        b0, b_bal, s0, sp, ffm, casc = verify_case(
                            p, lab, anchors, d=1, order=order, check_cycles=(order == "fifo")
                        )
                        res[order] = (b0, b_bal, s0, sp, ffm, casc)
                    if res["fifo"][3] > 0:
                        gen_splits += 1
                    if any(res[o][5] for o in res):
                        gen_cascades += 1
                        if first_cascade_small is None:
                            first_cascade_small = (n, p, lab, anchors, res)
                    if len({res[o][1] for o in res}) > 1:
                        gen_order_diffs += 1
    log(
        f"general_n1_5_d1: cases={gen_cases} PASS "
        f"(split_cases={gen_splits}, cascades={gen_cascades}, order_diffs={gen_order_diffs})"
    )

    # 3. 400 deterministic seeded general/multicycle permutations (n in {50, 200, 1000})
    rng = random.Random(20261130)
    # Build realistic block-interval permutations (few runs/bands, high variance in widths)
    # plus uniform random permutations so balancing is heavily stressed!
    seeded_total = 0
    seeded_split_cases = {1: 0, 2: 0, 4: 0, 8: 0}
    seeded_max_ratio = {1: 0.0, 2: 0.0, 4: 0.0, 8: 0.0}
    seeded_cascades = {1: 0, 2: 0, 4: 0, 8: 0}
    seeded_order_diffs = {1: 0, 2: 0, 4: 0, 8: 0}
    first_cascade_seeded = None
    first_order_diff = None

    configs = (
        [(50, "block_perm")] * 100
        + [(50, "uniform")] * 50
        + [(200, "block_perm")] * 125
        + [(200, "uniform")] * 50
        + [(1000, "block_perm")] * 75
    )
    assert len(configs) == 400

    for idx, (n, kind) in enumerate(configs):
        if kind == "uniform":
            p = list(range(n))
            rng.shuffle(p)
            labels = [rng.randrange(2) for _ in range(n)]
            k_anc = rng.randint(max(1, n // 4), n)
            anchors = sorted(rng.sample(range(n), k_anc))
        else:
            # Piecewise-shifted interval permutation with heavy skew (wide intervals + singletons)
            # Guarantees rich band structure with large c(J_j) and cascades!
            cuts = sorted(rng.sample(range(1, n), rng.randint(4, min(n - 1, max(8, n // 5)))))
            segs = []
            prev = 0
            for c in cuts + [n]:
                segs.append((prev, c))
                prev = c
            rng.shuffle(segs)
            p = [0] * n
            out_pos = 0
            for a0, b0 in segs:
                for x in range(a0, b0):
                    p[x] = out_pos
                    out_pos += 1
            labels = [0] * n
            # Choose dense or contiguous-subset anchors so wide bands exist
            if idx % 2 == 0:
                anchors = list(range(n))
            else:
                # 1 to 3 contiguous intervals
                m_target = rng.randint(n // 2, n - 1)
                start = rng.randint(0, n - m_target)
                anchors = list(range(start, start + m_target))

        seeded_total += 1
        for d in (1, 2, 4, 8):
            res = {}
            for order in ("fifo", "lifo", "heaviest"):
                b0, b_bal, s0, sp, ffm, casc = verify_case(
                    p, labels, anchors, d=d, order=order, check_cycles=(order == "fifo")
                )
                res[order] = (b0, b_bal, s0, sp, ffm, casc)
            b0, b_bal, s0, sp, _, _ = res["fifo"]
            if sp > 0:
                seeded_split_cases[d] += 1
                ratio = b_bal / b0
                if ratio > seeded_max_ratio[d]:
                    seeded_max_ratio[d] = ratio
            if any(res[o][5] for o in res):
                seeded_cascades[d] += 1
                if first_cascade_seeded is None:
                    first_cascade_seeded = (idx, n, kind, d, res)
            if len({res[o][1] for o in res}) > 1:
                seeded_order_diffs[d] += 1
                if first_order_diff is None:
                    first_order_diff = (idx, n, kind, d, {o: res[o][1] for o in res})

    log(f"seeded_400: instances={seeded_total} (x4 d x3 orders = {seeded_total * 12} runs) PASS")
    for d in (1, 2, 4, 8):
        log(
            f"  d={d}: split_cases={seeded_split_cases[d]}/400 "
            f"max_Bbal/B0={seeded_max_ratio[d]:.4f} (bound <= {1 + 1 / d:.4f}) "
            f"cascades={seeded_cascades[d]} order_diffs={seeded_order_diffs[d]}"
        )
    if first_cascade_small is not None:
        n_c, p_c, lab_c, anc_c, res_c = first_cascade_small
        log(f"minimal_small_cascade: n={n_c} p={p_c} lab={lab_c} A={anc_c}")
    else:
        log("minimal_small_cascade: none for n<=5 at d=1")
    if first_cascade_seeded is not None:
        idx_c, n_c, kind_c, d_c, res_c = first_cascade_seeded
        log(
            f"seeded_cascade_witness: idx={idx_c} n={n_c} kind={kind_c} d={d_c} "
            f"fifo=(B0={res_c['fifo'][0]}, Bbal={res_c['fifo'][1]}, splits={res_c['fifo'][3]})"
        )
    if first_order_diff is not None:
        idx_o, n_o, kind_o, d_o, b_map = first_order_diff
        log(
            f"split_order_diff_witness: idx={idx_o} n={n_o} kind={kind_o} d={d_o} "
            f"Bbal_by_order={b_map}"
        )

    # 4. Explicit minimal hand-constructed cascade witness (self-contained, verifiable by hand)
    # Construct n=10, all anchors A=[0..10), labels all 0, d=1 (trigger c >= 3):
    # Band 0: [0, 6) -> [4, 10)  (len 6, shift +4)
    # Band 1: [6, 7) -> [0, 1)   (len 1, shift -6)
    # Band 2: [7, 8) -> [1, 2)   (len 1, shift -6)
    # Band 3: [8, 9) -> [2, 3)   (len 1, shift -6)
    # Band 4: [9, 10) -> [3, 4)  (len 1, shift -6)
    # Actually let's check a concrete 2-band cascade at n=11, d=1:
    # Input starts: 0, 5, 6, 7, 8, 9, 10 (7 bands, B0=7)
    # Band 0: [0, 5) -> [6, 11): contains input starts {7, 8, 9, 10} => c = 4 >= 3 (HEAVY!)
    #   splits at q_2 = 8 => p_split = 8 - 6 = 2 (inserted into [0, 5)!)
    # Band 1: [5, 6) -> [0, 1)  (Wait: make one band map onto [0, 6) with c=2 initially,
    #   then p_split=2 pushes its c from 2 -> 3 = HEAVY!)
    # Construct n=12, A=[0..12), labels all 0, d=1:
    # Input bands:
    #   I0 = [0, 4)  -> [8, 12)  (contains {9, 10, 11}: c = 3 >= 3, HEAVY!)
    #   I1 = [4, 8)  -> [0, 4)   (contains {}: wait, make I1 map onto [0, 6)!)
    # Wait: if I0 = [0, 4) -> [8, 12) (shift +8), split at q_2 = 10 -> p = 2!
    # So we want some band I_m whose output interval is [0, 6) containing {4, 5} (c=2, LIGHT!)
    # before the split, and after inserting p = 2 it contains {2, 4, 5} (c=3, HEAVY -> CASCADE!).
    # Let's check sizes! Output intervals must partition [0, 12):
    #   I0 = [0, 4)  -> J0 = [8, 12)  (len 4)
    #   I1 = [4, 5)  -> J1 = [6, 7)   (len 1)
    #   I2 = [5, 6)  -> J2 = [7, 8)   (len 1)
    #   I3 = [6, 12) -> J3 = [0, 6)   (len 6)  -- wait, then input starts are {0, 4, 5, 6} so J0=[8,12) has c=0!
    # Make J0 = [6, 12) (len 6) containing {7, 8, 9, 10, 11}:
    #   I0 = [0, 6) -> J0 = [6, 12)  (len 6; wait need 3 singletons in [6,12)!)
    #   I1 = [6, 7) -> J1 = [0, 1)   (Wait: we need ONE interval covering [0, 6)!)
    # Just use n = 13:
    #   Input bands:
    #     I0 = [0, 4)   -> J0 = [9, 13)   (len 4; contains input starts {10, 11, 12} => c = 3, HEAVY!)
    #     I1 = [4, 5)   -> J1 = [6, 7)    (len 1)
    #     I2 = [5, 6)   -> J2 = [7, 8)    (len 1)
    #     I3 = [6, 7)   -> J3 = [8, 9)    (len 1)
    #     I4 = [7, 13)? No, input starts {10,11,12} must be separate singletons -> J4 can't cover them.
    #   Aha! Use n = 14:
    #     I0 = [0, 4)   -> J0 = [10, 14)  (len 4; contains {11, 12, 13} => c = 3, HEAVY! splits at q_2=12 => p=2)
    #     I1 = [4, 5)   -> J1 = [6, 7)    (len 1)
    #     I2 = [5, 6)   -> J2 = [7, 8)    (len 1)
    #     I3 = [6, 10)  -> J3? Make I3 = [6, 12) -> J3 = [0, 6) (len 6, contains {4, 5} => c = 2, LIGHT!)
    #     Wait, total len = 4+1+1+6 + 4 singletons = 16! Let's check n = 16:
    #     I0 = [0, 4)   -> J0 = [12, 16)  (len 4; strict interior starts {13, 14, 15}, c = 3 HEAVY -> p = 2)
    #     I1 = [4, 5)   -> J1 = [6, 7)    (len 1)
    #     I2 = [5, 6)   -> J2 = [7, 8)    (len 1)
    #     I3 = [6, 12)  -> J3 = [0, 6)    (len 6; strict interior starts {4, 5}, c = 2 LIGHT -> becomes {2, 4, 5} c = 3 CASCADE!)
    #     I4 = [12, 13) -> J4 = [8, 9)    (len 1)
    #     I5 = [13, 14) -> J5 = [9, 10)   (len 1)
    #     I6 = [14, 15) -> J6 = [10, 11)  (len 1)
    #     I7 = [15, 16) -> J7 = [11, 12)  (len 1)
    # Check disjoint union of J0..J7 = [12,16) U [6,7) U [7,8) U [0,6) U [8,9) U [9,10) U [10,11) U [11,12) = [0,16)!
    # Note: make labels distinct on adjacent bands with same shift so I4..I7 don't merge!
    p_casc = (
        [12, 13, 14, 15]  # I0 -> [12, 16)
        + [6]  # I1 -> [6, 7)
        + [7]  # I2 -> [7, 8)
        + [0, 1, 2, 3, 4, 5]  # I3 -> [0, 6)
        + [8, 9, 10, 11]  # I4..I7 -> [8, 12) (separated by alternating labels!)
    )
    lab_casc = [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1]
    b0_c, bbal_c, s0_c, sp_c, ffm_c, casc_c = verify_case(
        p_casc, lab_casc, list(range(16)), d=1, order="fifo", check_cycles=True
    )
    assert casc_c, "explicit cascade witness did not cascade!"
    log(
        f"explicit_cascade_witness: n=16 d=1 B0={b0_c} Bbal={bbal_c} S0={s0_c} "
        f"splits={sp_c} ff_max={ffm_c} cascaded={casc_c} PASS"
    )
    log("ALL PART A FINITE CHECKS PASSED (0 FAILURES)")


if __name__ == "__main__":
    main()
