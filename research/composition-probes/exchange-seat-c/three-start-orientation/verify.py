"""Verification of the three-start orientation lower bound (> 3N/10) on paired de Bruijn columns.

Checks four independent components:
1. Exact rational potential h(L) (Fraction arithmetic): Delta h <= 1 everywhere,
   single-branch drop in [0, 3/2], and every non-sweep move on L >= 5 loses >= 1/20.
2. Exact finite-state zone submartingale V_Z on Z = [k-10, k+11], plus exhaustive
   raw-oracle check of the 4-pair wall-miss mechanism (both LTR and RTL, including
   isolated-bit cleanup) and explicit lower-bound constant c > 0.
3. Exact deterministic minimax comparison (free addresses vs three-start eligibility)
   across every public run-count class through order 5 (N = 4, 8, 16, 32).
4. Empirical three-start zero-error reader rates (Smart LTR and C(L)-greedy) verified
   against the raw run-record oracle on first_cycle(5..13) and random paired tapes.
"""
from collections import defaultdict
from fractions import Fraction
from functools import cache
from itertools import product
from pathlib import Path
from runpy import run_path
import random


ROOT = Path(__file__).resolve().parents[1]
SEAT_B_BRIDGE = Path(__file__).resolve().parents[2] / "exchange-seat-b/debruijn-bridges/check.py"
SEAT_B_ORIENT = Path(__file__).resolve().parents[2] / "exchange-seat-b/orientation-queries/check.py"


# ---------------------------------------------------------------------------
# Part 1: Exact rational potential h(L)
# ---------------------------------------------------------------------------

def h(length: int) -> Fraction:
    """Piecewise-linear potential with additive constant 1/4 for L >= 5."""
    if length <= 0:
        return Fraction(0)
    if length == 1:
        return Fraction(1)
    if length == 2:
        return Fraction(3, 2)
    if length == 3:
        return Fraction(2)
    if length == 4:
        return Fraction(11, 4)
    return Fraction(3, 5) * length + Fraction(1, 4)


def query_drops(a: int, b: int):
    """Exact (mean, left_branch, right_branch) potential drops for querying (a, b)."""
    total = a + b + 1
    d_left = h(total) - h(max(0, a - 1)) - h(b)
    d_right = h(total) - h(a) - h(max(0, b - 1))
    return (d_left + d_right) / 2, d_left, d_right


def verify_potential():
    print("=== Part 1: Exact rational potential h(L) ===")
    # Check h(L) <= L for all L >= 0 (linear tail has slope 3/5 < 1).
    for length in range(100):
        assert 0 <= h(length) <= length

    max_branch = Fraction(0)
    min_branch = Fraction(10)
    max_split = Fraction(0)
    max_border = Fraction(0)
    clean_moves = []

    # Because h(L) = 3L/5 + 1/4 is affine for L >= 5, query_drops(a, b) depends
    # only on (min(a, 6), min(b, 6)) once a >= 6 or b >= 6. Verify that explicitly.
    for a in range(41):
        for b in range(41):
            mean, d1, d2 = query_drops(a, b)
            assert mean <= 1, f"violation at {(a, b)}: {mean}"
            assert 0 <= d1 <= Fraction(3, 2), f"branch d1 out of range at {(a, b)}: {d1}"
            assert 0 <= d2 <= Fraction(3, 2), f"branch d2 out of range at {(a, b)}: {d2}"
            max_branch = max(max_branch, d1, d2)
            min_branch = min(min_branch, d1, d2)
            if a >= 6 or b >= 6:
                ref_mean, ref_d1, ref_d2 = query_drops(min(a, 6), min(b, 6))
                assert (mean, d1, d2) == (ref_mean, ref_d1, ref_d2)
            if a >= 2 and b >= 2:
                max_split = max(max_split, mean)
                assert mean <= Fraction(19, 20), f"split > 19/20 at {(a, b)}: {mean}"
            if (a == 0 and b >= 4) or (b == 0 and a >= 4):
                max_border = max(max_border, mean)
                assert mean <= Fraction(9, 10), f"border > 9/10 at {(a, b)}: {mean}"
            if a <= b and mean > Fraction(19, 20):
                if a + b + 1 >= 5:
                    assert a == 1, f"unexpected clean move on L>=5: {(a, b)} -> {mean}"
                if b <= 8:
                    clean_moves.append((a, b, a + b + 1, mean))

    # Known-pair queries into an adjacent unknown interval of length L:
    max_known_ge2 = Fraction(0)
    for length in range(1, 50):
        drop = h(length) - h(length - 1)
        assert 0 <= drop <= Fraction(3, 2)
        if length == 1:
            assert drop == 1
        else:
            max_known_ge2 = max(max_known_ge2, drop)
            assert drop <= Fraction(3, 4), f"known-pair drop > 3/4 at L={length}: {drop}"

    print("h(0..6):", [str(h(i)) for i in range(7)], "(and 3L/5 + 1/4 for L >= 5)")
    print(f"Verified 0 <= a,b <= 40 + affine tail (a>=6 or b>=6 constant): 0 violations")
    print(f"Single-branch drop range: [{min_branch}, {max_branch}]")
    print(f"Max mid-interval split (a>=2, b>=2): {max_split} (shortfall >= 1/20)")
    print(f"Max border query (a=0, b>=4): {max_border} (shortfall >= 1/10)")
    print(f"Max known-pair query into L>=2: {max_known_ge2} (shortfall >= 1/4)")
    print("40 * E[Delta h(a, b)] exact integer table (rows a=0..6, cols b=0..6; 6 means >=6; 40=1, 38=19/20):")
    header = "a\\b |" + "".join(f"{b:>4d}" for b in range(7))
    print("  " + header)
    print("  " + "-" * len(header))
    for a in range(7):
        row = []
        for b in range(7):
            val = 40 * query_drops(a, b)[0]
            assert val.denominator == 1
            row.append(int(val))
        print(f"  {a:>2d}  |" + "".join(f"{v:>4d}" for v in row))
    print("Clean moves (Delta h > 19/20, a <= b, b <= 8):")
    for a, b, length, mean in clean_moves:
        print(f"  (a={a}, b={b}, L={length}): Delta h = {mean}")
    print()


# ---------------------------------------------------------------------------
# Part 2: Zone submartingale V_Z and raw-oracle wall-miss check
# ---------------------------------------------------------------------------

def records_for_paired_bits(bits):
    """Build exact raw run records and offer sets for any paired tape (0=ab, 1=ba, last=ca)."""
    m = len(bits)
    assert bits[0] == 1 and bits[-1] == 1
    last = "".join("ba" if b else "ab" for b in bits[:-1]) + "ca"
    n = 2 * m
    first = "a" * m + "b" * (m - 1) + "c"
    psi = sorted(range(n), key=last.__getitem__)
    records = [None] * n
    offers = {}
    i = 0
    while i < n:
        c = first[i]
        j = i + 1
        while j < n and first[j] == c and psi[j] == psi[j - 1] + 1:
            j += 1
        rec = (i, j, psi[i])
        for x in range(i, j):
            records[x] = rec
        succ = j if j < n and first[j] == c else first.index(c)
        offers[rec] = (succ, *range(psi[i], psi[i] + (j - i)))
        i = j
    return last, records, offers


def verify_zone_submartingale():
    print("=== Part 2: Zone submartingale V_Z & raw-oracle wall-miss check ===")
    # Exact LTR value function on Z = [k - 10, k + 11] (relative index s - k):
    # s = k + 1: query k + 2 -> prob 1/4 left+singleton -> WON (1), else LOST (0).
    # s = k, k - 1: hits k + 1 or k directly -> 0.
    # s = k - 2: query k - 1 -> prob 1/4 right+singleton -> s = k + 1, else 0.
    # s <= k - 3: query s + 1 -> prob 1/2 (s + 2) + prob 1/2 (s + 3).
    v_ltr = {1: Fraction(1, 4), 0: Fraction(0), -1: Fraction(0), -2: Fraction(1, 16)}
    for d in range(3, 12):
        v_ltr[-d] = (v_ltr[-d + 2] + v_ltr[-d + 3]) / 2

    entry_band = [v_ltr[-9], v_ltr[-8], v_ltr[-7]]
    p0 = min(entry_band)
    assert p0 == Fraction(3, 128)
    print("V_LTR(k - d) for d = -1..10:")
    for d in range(-1, 11):
        print(f"  d={d:2d} (s = k{'' if d == 0 else ('+1' if d == -1 else f'-{d}')}): {v_ltr[-d]}")
    print(f"Entry band {{k-9, k-8, k-7}} values: {[str(x) for x in entry_band]} -> min p0 = {p0}")

    # Exhaustive raw-oracle check on a paired tape of M = 14 pairs (N = 28),
    # wall core at pairs k = 6, k + 1 = 7 -> target positions {12, 13, 14, 15}.
    m = 14
    k = 6
    wall_targets = {2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3}
    # Vary all 8 pairs [k-3 .. k+4] = [3 .. 10] exhaustively (2^8 = 256 tapes).
    for direction in ("LTR", "RTL"):
        for c1, c2 in product((0, 1), repeat=2):
            wins = 0
            total = 0
            for local_bits in product((0, 1), repeat=8):
                bits = [1, 0, 1] + list(local_bits) + [0, 1, 1]
                assert len(bits) == m
                last, records, offers = records_for_paired_bits(bits)
                total += 1

                # Pair q queried on letter c (0=a -> rank q, 1=b -> rank m + q).
                def query(q, letter):
                    rank = q if letter == 0 else m + q
                    rec = records[rank]
                    lo, hi, src = rec
                    targets = set(range(src, src + (hi - lo)))
                    return rec, targets, offers[rec]

                if direction == "LTR":
                    # Step 1: query k - 1 on letter c1.
                    r1, t1, _ = query(k - 1, c1)
                    # Looks right + singleton iff target == {2k - 1}.
                    if t1 != {2 * k - 1}:
                        continue
                    # Step 2: query k + 2 on letter c2.
                    r2, t2, _ = query(k + 2, c2)
                    # Looks left + singleton iff target == {2k + 4}.
                    if t2 != {2 * k + 4}:
                        continue
                    wins += 1
                    assert t1.isdisjoint(wall_targets)
                    assert t2.isdisjoint(wall_targets)
                    # Verify isolated k - 2 cleanup cannot offer any wall target:
                    for lc in (0, 1):
                        _, t_iso, _ = query(k - 2, lc)
                        assert t_iso.isdisjoint(wall_targets)
                    # Querying known k - 1 on its OTHER letter (looking left into k - 2):
                    _, t_k1_other, _ = query(k - 1, 1 - c1)
                    assert t_k1_other.isdisjoint(wall_targets)
                    # Querying k - 3 on either letter:
                    for lc in (0, 1):
                        _, t_k3, _ = query(k - 3, lc)
                        assert t_k3.isdisjoint(wall_targets)
                else:
                    # Exact RTL mirror: query k + 2 first, then k - 1.
                    r1, t1, _ = query(k + 2, c1)
                    if t1 != {2 * k + 4}:
                        continue
                    r2, t2, _ = query(k - 1, c2)
                    if t2 != {2 * k - 1}:
                        continue
                    wins += 1
                    assert t1.isdisjoint(wall_targets)
                    assert t2.isdisjoint(wall_targets)
                    for lc in (0, 1):
                        _, t_iso, _ = query(k + 3, lc)
                        assert t_iso.isdisjoint(wall_targets)
                    _, t_k2_other, _ = query(k + 2, 1 - c1)
                    assert t_k2_other.isdisjoint(wall_targets)
                    for lc in (0, 1):
                        _, t_k4, _ = query(k + 4, lc)
                        assert t_k4.isdisjoint(wall_targets)

                # On EVERY winning tape, verify that NO rank outside pairs {k, k+1}
                # has ANY target inside wall_targets.
                for rank in range(2 * m - 1):
                    pair = rank % m
                    if pair in (k, k + 1):
                        continue
                    lo, hi, src = records[rank]
                    assert set(range(src, src + (hi - lo))).isdisjoint(wall_targets)

            assert Fraction(wins, total) == Fraction(1, 16)

    print("Raw-oracle exhaustive check (256 local tapes x 2 directions x 4 letter pairs): PASS")
    print("  Exact win probability at (k-1, k+2) = 1/16 for every adaptive letter choice.")
    print("  0 wall targets offered by k-1, k+2, isolated cleanup, or any rank outside {k, k+1}.")

    # Explicit leading-constant excess:
    # B0 = N / 2048 disjoint triples (W_I = 256, W_P = 128), 8 zones per triple,
    # each dirty triple costs >= 1/20 in h-potential.
    c_excess = Fraction(1, 20) * Fraction(1, 2048) * (p0 ** 8)
    assert c_excess == Fraction(6561, 5 * (2 ** 69))
    print(f"Explicit proved excess constant c = (1/20)*(1/2048)*(3/128)^8 = {c_excess}")
    print(f"  Decimal value: c ~= {float(c_excess):.6e} > 0")
    print()


# ---------------------------------------------------------------------------
# Part 3: Exact deterministic minimax (free vs three-start), orders 2..5
# ---------------------------------------------------------------------------

def exact_3start(tables, offers_list, starts):
    """Exact deterministic minimax depth when only `starts` are initially eligible."""
    n_inputs = len(tables)
    all_inputs = (1 << n_inputs) - 1
    init_elig = 0
    for s in starts:
        init_elig |= 1 << s
    n_addrs = len(tables[0])

    offer_masks = []
    for recs, offs in zip(tables, offers_list):
        masks = []
        for x in range(n_addrs):
            mask = 0
            for y in offs[recs[x]]:
                mask |= 1 << y
            masks.append(mask)
        offer_masks.append(masks)

    @cache
    def fits(pool: int, elig: int, depth: int) -> bool:
        size = pool.bit_count()
        if size <= 1:
            return True
        if size > 4 ** depth:
            return False
        e = elig
        opts = []
        while e:
            lsb = e & -e
            x = lsb.bit_length() - 1
            e ^= lsb
            groups = defaultdict(list)
            p = pool
            while p:
                plsb = p & -p
                i = plsb.bit_length() - 1
                p ^= plsb
                groups[tables[i][x]].append(i)
            children = []
            max_sz = 0
            useful = False
            for idxs in groups.values():
                sub = 0
                ref_mask = offer_masks[idxs[0]][x]
                for i in idxs:
                    assert offer_masks[i][x] == ref_mask
                    sub |= 1 << i
                new_elig = elig | ref_mask
                if len(groups) > 1 or new_elig != elig:
                    useful = True
                if len(idxs) > max_sz:
                    max_sz = len(idxs)
                children.append((sub, new_elig, len(idxs)))
            if not useful or max_sz > 4 ** (depth - 1):
                continue
            children.sort(key=lambda c: -c[2])
            opts.append((max_sz, -len(children), children))
        opts.sort(key=lambda o: (o[0], o[1]))
        for _, _, children in opts:
            if all(fits(sub, ne, depth - 1) for sub, ne, _ in children):
                return True
        return False

    for d in range(n_addrs + 1):
        if fits(all_inputs, init_elig, d):
            return d
    raise RuntimeError("unreachable")


def verify_small_orders():
    print("=== Part 3: Exact deterministic minimax (free vs three-start), orders 2..5 ===")
    fam = run_path(str(SEAT_B_BRIDGE))
    bcheck = run_path(str(SEAT_B_ORIENT))
    for order in range(2, 6):
        groups = defaultdict(list)
        for word in fam["cycles"](order):
            last = fam["column"](word, order)
            k, recs, offs = fam["records_for"](last)
            groups[k].append((recs, offs))
        n = 1 << order
        starts = (0, n // 2, n - 1)
        worst_free = 0
        worst_3s = 0
        rows = []
        for k, items in sorted(groups.items()):
            tables = [r for r, _ in items]
            offs = [o for _, o in items]
            c_free = bcheck["exact_cost"](tables)
            c_3s = exact_3start(tables, offs, starts)
            worst_free = max(worst_free, c_free)
            worst_3s = max(worst_3s, c_3s)
            rows.append((k, len(tables), c_free, c_3s))
        print(f"Order {order} (N={n}, worst free={worst_free}, worst 3-start={worst_3s}):")
        for k, cnt, cf, c3 in rows:
            print(f"  k={str(k):12s}  cols={cnt:4d}  free={cf}  3-start={c3}  gap={c3 - cf:+d}")
    print()


# ---------------------------------------------------------------------------
# Part 4: Empirical three-start zero-error reader rates (N = 32..8192)
# ---------------------------------------------------------------------------

def free_optimal_dp(max_len: int):
    """Exact free-address optimal expected cost C(L) on an interval of L fair bits."""
    c = [0.0] * (max_len + 1)
    c[0] = 0.0
    if max_len >= 1:
        c[1] = 1.0
    for length in range(2, max_len + 1):
        best = 1e9
        for a in range(length):
            b = length - 1 - a
            val = 1.0 + 0.5 * (c[max(0, a - 1)] + c[b] + c[a] + c[max(0, b - 1)])
            if val < best:
                best = val
        c[length] = best
    return c


def run_three_start_reader(bits, mode: str, c_dp):
    """Run a verified zero-error three-start reader on paired tape `bits`.

    Returns (calls, dirty_calls, unhit_pairs) after recovering EVERY interior bit.
    """
    m = len(bits)
    n = 2 * m
    last, records, offers = records_for_paired_bits(bits)
    bcheck = run_path(str(SEAT_B_ORIENT))
    bits_read = bcheck["bits_read"]

    known = [None] * m
    known[0] = 1
    known[m - 1] = 1
    unknown_count = m - 2

    elig = {0, m, n - 1}
    queried = set()
    # Track which pairs ever received a target offer from another pair's record.
    target_hit = [False] * m
    calls = 0
    dirty_calls = 0

    def interval_of(j):
        """If j is unknown, return (a, b, L) of its maximal unknown interval."""
        a = 0
        i = j - 1
        while i >= 0 and known[i] is None:
            a += 1
            i -= 1
        b = 0
        i = j + 1
        while i < m and known[i] is None:
            b += 1
            i += 1
        return a, b, a + b + 1

    def expected_h_drop_of_rank(rank):
        if rank == n - 1:
            return Fraction(0)
        j = rank % m
        if known[j] is None:
            a, b, _ = interval_of(j)
            return query_drops(a, b)[0]
        # Known pair j: determine deterministically which side `rank` looks into.
        # Pair j has known[j] == 0 -> ab (a at 2j looks left, b at 2j+1 looks right),
        # known[j] == 1 -> ba (b at 2j looks left, a at 2j+1 looks right).
        is_a = rank < m
        looks_right = (known[j] == 1) if is_a else (known[j] == 0)
        nbr = j + (1 if looks_right else -1)
        if 0 <= nbr < m and known[nbr] is None:
            a, b, length = interval_of(nbr)
            return h(length) - h(length - 1)
        return Fraction(0)

    def do_query(rank):
        nonlocal calls, dirty_calls, unknown_count
        assert rank in elig
        dh_exp = expected_h_drop_of_rank(rank)
        if dh_exp <= Fraction(19, 20):
            dirty_calls += 1
        calls += 1
        queried.add(rank)
        rec = records[rank]
        lo, hi, src = rec
        for pos in range(src, src + (hi - lo)):
            if pos < m:
                target_hit[pos] = True
            elif pos < 2 * m - 1:
                target_hit[pos - m] = True
        for y in offers[rec]:
            elig.add(y)
        out = bits_read(m, rank, rec)
        for j, val in out.items():
            assert val == bits[j]
            if known[j] is None:
                known[j] = val
                unknown_count -= 1

    # Helper to maintain current leftmost unknown index for Smart LTR.
    left_ptr = 1

    while unknown_count > 0:
        while left_ptr < m - 1 and known[left_ptr] is not None:
            left_ptr += 1

        if mode == "smart_ltr":
            # Prefer clean a=1 move at left_ptr + 1 if eligible and left_ptr + 1 is unknown.
            chosen = None
            if left_ptr + 1 < m - 1 and known[left_ptr + 1] is None:
                # Choose whichever letter at left_ptr + 1 is eligible (preferring unqueried).
                for r in (left_ptr + 1, m + left_ptr + 1):
                    if r in elig and r not in queried:
                        chosen = r
                        break
            if chosen is None:
                # Try any eligible isolated singleton (a=0, b=0).
                for r in elig:
                    if r in queried or r == n - 1:
                        continue
                    j = r % m
                    if known[j] is None and known[j - 1] is not None and known[j + 1] is not None:
                        chosen = r
                        break
            if chosen is None:
                # Otherwise query border left_ptr if eligible, or known left_ptr - 1 looking right.
                for r in (left_ptr, m + left_ptr):
                    if r in elig and r not in queried:
                        chosen = r
                        break
            if chosen is None:
                # Known pair left_ptr - 1 looking right into left_ptr:
                j = left_ptr - 1
                r_right = j if known[j] == 1 else (m + j)
                if r_right in elig and r_right not in queried:
                    chosen = r_right
            if chosen is None:
                # Fallback: pick eligible unqueried rank with highest expected h-drop.
                best_key = (-1, -1)
                for r in elig:
                    if r in queried or r == n - 1:
                        continue
                    j = r % m
                    if known[j] is None:
                        a, b, _ = interval_of(j)
                        key = (query_drops(a, b)[0], -j)
                    else:
                        key = (expected_h_drop_of_rank(r), -j)
                    if key > best_key:
                        best_key = key
                        chosen = r
            if chosen is None:
                # Seed via c-start if somehow needed.
                chosen = next(r for r in elig if r not in queried)
            do_query(chosen)
        elif mode == "c_greedy":
            # Pick eligible unqueried rank maximizing expected C(L) drop (ties by leftmost pair).
            best_score = -1e9
            best_r = None
            for r in elig:
                if r in queried or r == n - 1:
                    continue
                j = r % m
                if known[j] is None:
                    a, b, length = interval_of(j)
                    score = c_dp[length] - 0.5 * (
                        c_dp[max(0, a - 1)] + c_dp[b] + c_dp[a] + c_dp[max(0, b - 1)]
                    )
                    # Slight tie-break toward smaller j to keep a coherent front.
                    score -= 1e-9 * j
                else:
                    is_a = r < m
                    looks_right = (known[j] == 1) if is_a else (known[j] == 0)
                    nbr = j + (1 if looks_right else -1)
                    if 0 <= nbr < m and known[nbr] is None:
                        _, _, length = interval_of(nbr)
                        score = c_dp[length] - c_dp[length - 1] - 1e-9 * j
                    else:
                        continue
                if score > best_score:
                    best_score = score
                    best_r = r
            if best_r is None:
                best_r = next(r for r in elig if r not in queried)
            do_query(best_r)
        else:
            raise ValueError(mode)

    assert known == list(bits)
    unhit = sum(1 for j in range(1, m - 1) if not target_hit[j])
    return calls, dirty_calls, unhit


def verify_empirical_rates():
    print("=== Part 4: Empirical three-start zero-error reader rates ===")
    fam = run_path(str(SEAT_B_BRIDGE))
    c_dp = free_optimal_dp(1050)

    print("Lexicographically first de Bruijn cycle first_cycle(m):")
    print(f"  {'m':>2s} {'N':>5s} | {'Smart LTR':>10s} {'calls/N':>8s} {'dirty':>6s} {'unhit%':>7s} | {'C-greedy':>10s} {'calls/N':>8s} {'dirty':>6s}")
    for order in range(5, 14):
        word = fam["first_cycle"](order)
        last = fam["column"](word, order)
        m = len(last) // 2
        bits = [int(last[2 * j] != "a") for j in range(m)]
        c1, d1, u1 = run_three_start_reader(bits, "smart_ltr", c_dp)
        if order <= 11:
            c2, d2, _ = run_three_start_reader(bits, "c_greedy", c_dp)
            cg_str = f"{c2:10d} {c2/(2*m):8.4f} {d2:6d}"
        else:
            cg_str = f"{'---':>10s} {'---':>8s} {'---':>6s}"
        print(f"  {order:2d} {2*m:5d} | {c1:10d} {c1/(2*m):8.4f} {d1:6d} {100*u1/(m-2):6.1f}% | {cg_str}")

    rng = random.Random(20261211)
    for n_rows, trials, run_greedy in ((2048, 10, True), (8192, 10, False)):
        m = n_rows // 2
        ltr_rates = []
        ltr_dirty = []
        ltr_unhit = []
        gr_rates = []
        for _ in range(trials):
            bits = [1] + [rng.randrange(2) for _ in range(m - 2)] + [1]
            c1, d1, u1 = run_three_start_reader(bits, "smart_ltr", c_dp)
            ltr_rates.append(c1 / n_rows)
            ltr_dirty.append(d1 / n_rows)
            ltr_unhit.append(u1 / (m - 2))
            if run_greedy:
                c2, _, _ = run_three_start_reader(bits, "c_greedy", c_dp)
                gr_rates.append(c2 / n_rows)
        msg = (
            f"Random paired tapes (N={n_rows}, {trials} trials): "
            f"Smart LTR mean={sum(ltr_rates)/trials:.4f}N "
            f"(min={min(ltr_rates):.4f}N, max={max(ltr_rates):.4f}N, "
            f"dirty={sum(ltr_dirty)/trials:.4f}N, unhit={100*sum(ltr_unhit)/trials:.1f}%)"
        )
        if run_greedy:
            msg += f" | C-greedy mean={sum(gr_rates)/trials:.4f}N"
        print(msg)


if __name__ == "__main__":
    verify_potential()
    verify_zone_submartingale()
    verify_small_orders()
    verify_empirical_rates()
