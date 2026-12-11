"""Verify unbounded linear primary-only excess over the two-cheapest budget.

Construction:
    Given any binary column U in {a, c}^M with U[0] = 'c', k_a 'a's, and
    k_c = M - k_a 'c's, define the ternary column of length n = k_a + M(M+3)/2:

        L(U) = c^{k_a + 1} b^1 U[1] b^2 U[2] ... b^{M - 1} U[M - 1] b^M

    Run counts: K = (k_a, M, k_c), two-cheapest budget B(K) = M, primary q = k_a.

Checks performed:
  1. Exact single-cycle bijection L(U) <-> U across every binary word U of
     length M = 3..10 (both primitive and non-primitive) against the journal
     oracle `ternary-bucket-reachability/check.py`.
  2. Forced M-call zero-information bridge B_1 -> ... -> B_M from q = k_a.
  3. Exact minimax (both Seat B's bitmask `decide` and an independent set-based
     minimax solver) plus pairwise distinguishing depth on:
       - the 6-column inclusion-minimal excess-3 certificate (n = 57, K = (3,9,6));
       - the 7-column balanced excess-3 certificate (n = 70, K = (5,10,5));
       - the 16-column order-4 de Bruijn excess-5 family (n = 160, K = (8,16,8)).
  4. Full order-2..5 binary de Bruijn lifts (1, 2, 16, 2048 columns): 100%
     primitive, 2m forced bridge calls, and post-bridge branching factor <= 2
     at every rank in A u C, certifying excess >= 2^{d-1} - d (11 at order 5).
"""
from collections import defaultdict
from functools import cache
from itertools import combinations, product
from pathlib import Path
from runpy import run_path

ROOT = Path(__file__).resolve().parents[2]
ORACLE = run_path(str(ROOT / "ternary-bucket-reachability/check.py"))
prepare, after_reply = ORACLE["prepare"], ORACLE["after_reply"]
SEAT_B_ACC = run_path(str(ROOT / "exchange-seat-b/bucket-access/check.py"))
decide = SEAT_B_ACC["decide"]
distance = run_path(str(ROOT / "exchange-seat-b/bucket-access/witness.py"))["distance"]
cycles = run_path(str(ROOT / "exchange-seat-b/debruijn-bridges/check.py"))["cycles"]


def build_column(U):
    assert U[0] == "c"
    M = len(U)
    ka = U.count("a")
    parts = ["c" * (ka + 1)]
    for j in range(1, M):
        parts.append("b" * j)
        parts.append(U[j])
    parts.append("b" * M)
    return "".join(parts)


def is_primitive_binary(U):
    M = len(U)
    psi = sorted(range(M), key=U.__getitem__)
    x, seen = 0, 0
    while True:
        x = psi[x]
        seen += 1
        if x == 0:
            break
    return seen == M


def fast_ternary_primitive_and_records(last):
    """Independent O(n) cycle and record builder (used for large n = 576)."""
    n = len(last)
    first = "".join(sorted(last))
    cursor = {c: first.index(c) for c in "abc"}
    records = [None] * n
    counts = defaultdict(int)
    psi = [0] * n
    i = 0
    while i < n:
        ch = last[i]
        j = i + 1
        while j < n and last[j] == ch:
            j += 1
        w = j - i
        lo = cursor[ch]
        hi = lo + w
        rec = (lo, hi, i)
        for r in range(lo, hi):
            records[r] = rec
            psi[r] = i + (r - lo)
        cursor[ch] = hi
        counts[ch] += 1
        i = j
    x, seen = 0, 0
    while True:
        x = psi[x]
        seen += 1
        if x == 0:
            break
    if seen != n:
        return None
    return first, records, dict(counts)


def verify_forced_bridge(first, pool, q, M):
    """Verify the first M calls from q are uniquely forced and identical across pool."""
    recs0 = pool[0][1]
    elig, cov = {q}, set()
    for step in range(1, M + 1):
        avail = elig - cov
        run_set = {recs0[x] for x in avail}
        assert len(run_set) == 1, f"step {step}: expected 1 uncovered run, got {run_set}"
        rec = next(iter(run_set))
        lo, hi, start = rec
        assert first[lo] == "b" and hi - lo == step
        assert all(recs[lo] == rec for _, recs in pool), f"step {step}: columns differ"
        elig, cov = after_reply(first, rec, elig, cov)
    # After M forced calls, B is fully covered and C is newly opened.
    assert all(x in cov for x in range(len(first)) if first[x] == "b")
    assert all(x in elig for x in range(len(first)) if first[x] == "c")
    return elig, cov


def independent_minimax(first, pool, q):
    """Independent set-based exact minimax (mirrors Seat B's seed_witness.py)."""
    n = len(first)
    recs_list = [recs for _, recs in pool]

    @cache
    def need(idxs, elig, cov):
        if len(idxs) <= 1:
            return 0
        # Deduplicate available ranks by run record on idxs[0] only if all match;
        # more simply, test every uncovered eligible rank.
        best = 10**9
        for x in sorted(elig - cov):
            groups = defaultdict(list)
            for i in idxs:
                groups[recs_list[i][x]].append(i)
            if len(groups) == 1 and next(iter(groups))[0] in cov:
                continue
            worst = 0
            for rec, grp in groups.items():
                lo, hi, start = rec
                nxt = hi if hi < n and first[hi] == first[lo] else first.index(first[lo])
                n_elig = elig | frozenset(range(start, start + hi - lo)) | {nxt}
                n_cov = cov | frozenset(range(lo, hi))
                if n_elig == elig and n_cov == cov:
                    # Query made no progress on this branch
                    worst = 10**9
                    break
                val = 1 + need(tuple(grp), n_elig, n_cov)
                if val > worst:
                    worst = val
                    if worst >= best:
                        break
            if worst < best:
                best = worst
        return best

    return need(tuple(range(len(pool))), frozenset({q}), frozenset())


def check_bijection():
    print("=== 1. Exact single-cycle bijection L(U) <-> U (all binary U, M = 3..10) ===")
    total_checked = 0
    total_prim = 0
    for M in range(3, 11):
        m_tot = m_prim = 0
        for tail in product("ac", repeat=M - 1):
            if "a" not in tail:
                continue
            U = "c" + "".join(tail)
            if "c" not in U[1:]:
                continue
            m_tot += 1
            bin_prim = is_primitive_binary(U)
            last = build_column(U)
            data = prepare(last)
            tern_prim = data is not None
            assert bin_prim == tern_prim, f"bijection mismatch on {U}: {bin_prim} vs {tern_prim}"
            if tern_prim:
                m_prim += 1
                ka, kc = U.count("a"), U.count("c")
                assert tuple(data[2][c] for c in "abc") == (ka, M, kc)
        total_checked += m_tot
        total_prim += m_prim
        print(f"  M={M:2d}: checked {m_tot:3d} binary columns, {m_prim:2d} primitive (100% bijection match)")
    print(f"  TOTAL: {total_checked} binary columns checked, {total_prim} primitive, 0 mismatches.\n")


def check_small_certificates():
    print("=== 2. Small excess-3 certificates (exact minimax + independent solver) ===")
    for ka, kc in [(3, 6), (4, 5), (5, 5)]:
        M = ka + kc
        pool = []
        Us = []
        first = None
        for a_pos in combinations(range(1, M), ka):
            U = "".join("a" if j in a_pos else "c" for j in range(M))
            if not is_primitive_binary(U):
                continue
            last = build_column(U)
            data = prepare(last)
            assert data is not None
            first = data[0]
            pool.append((last, data[1]))
            Us.append(U)
        q = ka
        verify_forced_bridge(first, pool, q, M)
        max_pair = max(len(distance(first, r1, r2, q)) for (_, r1), (_, r2) in combinations(pool, 2))
        extra = 0
        while not decide(first, pool, q, M + extra):
            extra += 1
        indep = independent_minimax(first, pool, q)
        assert indep == M + extra, f"solver mismatch: {indep} vs {M + extra}"
        print(f"  K=({ka},{M},{kc}) n={len(first)} budget={M} q={q}: |pool|={len(pool)}, "
              f"max_pair={max_pair} (pair_excess={max_pair-M}), exact_minimax={M+extra} (EXCESS={extra})")

        # Shrink to an inclusion-minimal certificate with the same minimax!
        sub = list(range(len(pool)))
        for i in range(len(pool) - 1, -1, -1):
            cand = [j for j in sub if j != i]
            if len(cand) >= 2 and not decide(first, [pool[j] for j in cand], q, M + extra - 1):
                sub = cand
        sub_pool = [pool[j] for j in sub]
        assert independent_minimax(first, sub_pool, q) == M + extra
        for j in sub:
            cand = [pool[i] for i in sub if i != j]
            assert decide(first, cand, q, M + extra - 1), "not inclusion-minimal"
        # Check distinct marked rotations at q
        rots = {prepare(last)[3][q] for last, _ in sub_pool}
        assert len(rots) == len(sub_pool)
        print(f"    Inclusion-minimal certificate: {len(sub)} columns (removing any drops minimax <= {M+extra-1}):")
        for j in sub:
            print(f"      U={Us[j]}  L={pool[j][0]}")
    print()


def check_debruijn_family():
    print("=== 3. De Bruijn linear-growth family (d = 2..5, K = (m, 2m, m), excess >= m - d) ===")
    for d in [2, 3, 4, 5]:
        N = 1 << d
        m = N // 2
        M = 2 * m
        expected_count = 1 << (m - d)
        pool = []
        first = None
        for word in cycles(d):
            cyclic = word + word
            rows = sorted(range(N), key=lambda i: cyclic[i:i + d])
            U = "".join("a" if word[i - 1] == "a" else "c" for i in rows)
            assert U[0] == "c" and U[-1] == "a"
            last = build_column(U)
            if d <= 4:
                data = prepare(last)
                assert data is not None
                f, recs, counts, _ = data
                # Cross-check fast builder against journal oracle
                f2, r2, c2 = fast_ternary_primitive_and_records(last)
                assert f == f2 and recs == r2 and dict(counts) == c2
            else:
                res = fast_ternary_primitive_and_records(last)
                assert res is not None
                f, recs, counts = res
            assert tuple(counts[c] for c in "abc") == (m, M, m)
            if first is None:
                first = f
            else:
                assert first == f
            pool.append((last, recs))
        assert len(pool) == expected_count
        q = m
        n = len(first)
        assert n == 2 * m * m + 4 * m
        verify_forced_bridge(first, pool, q, M)
        # Check post-bridge branching <= 2 at every rank in A u C (and 1 on C_0 and A_0)
        max_branch_a = max(len({recs[x] for _, recs in pool}) for x in range(n) if first[x] == "a")
        max_branch_c = max(len({recs[x] for _, recs in pool}) for x in range(n) if first[x] == "c")
        c0_branch = len({recs[n - M] for _, recs in pool})
        a0_branch = len({recs[0] for _, recs in pool})
        assert max_branch_a <= 2 and max_branch_c <= 2 and c0_branch == 1 and a0_branch == 1
        info_lb = m - d
        line = (f"  d={d} (m={m:2d}, n={n:3d}, K=({m},{M},{m}), budget={M:2d}, q={q:2d}): "
                f"primitive={len(pool):4d}/{expected_count:<4d}, forced={M:2d}, "
                f"max_branch=(A:{max_branch_a}, C:{max_branch_c}), proven_excess>={info_lb:2d}")
        if d <= 4 and len(pool) >= 2:
            max_pair = max(len(distance(first, r1, r2, q)) for (_, r1), (_, r2) in combinations(pool, 2))
            extra = 0
            while not decide(first, pool, q, M + extra):
                extra += 1
            indep = independent_minimax(first, pool, q)
            assert indep == M + extra
            # Also check post-bridge cost if all of A u C were gifted free
            all_ac = [x for x in range(n) if first[x] in "ac"]
            free_ac_extra = 0
            while not decide(first, pool, q, free_ac_extra, starts=all_ac):
                free_ac_extra += 1
            line += (f", max_pair={max_pair} (pair_ex={max_pair-M}), "
                     f"exact_minimax={M+extra} (EXCESS={extra}, free_AC_calls={free_ac_extra})")
        print(line)


if __name__ == "__main__":
    check_bijection()
    check_small_certificates()
    check_debruijn_family()
