#!/usr/bin/env python3
"""Exhaustive finite verification of Claims 1, 2, and 3 (Part A).

Frozen registration: registration.md (commit 58582fa2a398ed63deb3e058002fd9b53975de75).
"""
from collections import Counter
from itertools import combinations, product
import random


def is_primitive(s):
    n = len(s)
    for p in range(1, n):
        if n % p == 0 and s == s[:p] * (n // p):
            return False
    return True


def build_bwt(s):
    """Build exact BWT (L, F, FL, LF, orig_ptr) for cyclic string s (tuple of ints)."""
    n = len(s)
    rots = sorted(range(n), key=lambda i: s[i:] + s[:i])
    orig_ptr = rots.index(0)
    F = [s[i] for i in rots]
    L = [s[(i - 1) % n] for i in rots]
    # Build FL and LF from F/L ranks
    counts = Counter(L)
    starts = {}
    acc = 0
    for c in sorted(counts):
        starts[c] = acc
        acc += counts[c]
    pos = dict(starts)
    FL = [0] * n
    LF = [0] * n
    for y, b in enumerate(L):
        x = pos[b]
        FL[x] = y
        LF[y] = x
        pos[b] = x + 1
    return L, F, FL, LF, orig_ptr


def kgram_intervals(F, FL, max_k=3):
    """Return dict: kgram_tuple -> (lo, hi), verifying contiguity."""
    n = len(F)
    out = {}
    for k in range(1, min(max_k, n) + 1):
        prev_key = None
        run_lo = 0
        seen = set()
        for x in range(n + 1):
            if x < n:
                y = x
                chars = []
                for _ in range(k):
                    chars.append(F[y])
                    y = FL[y]
                key = tuple(chars)
            else:
                key = None
            if key != prev_key:
                if prev_key is not None:
                    assert prev_key not in seen, f"Non-contiguous k-gram {prev_key}"
                    seen.add(prev_key)
                    out[prev_key] = (run_lo, x)
                run_lo = x
                prev_key = key
    return out


def prefix_free_antichain(words):
    """Reduce collection of tuples to its minimal prefix-free antichain."""
    uniq = sorted(set(words), key=lambda w: (len(w), w))
    kept = []
    for w in uniq:
        if not any(len(p) < len(w) and w[: len(p)] == p for p in kept):
            kept.append(w)
    return kept


def return_words_stats(F, FL, mask, orig_ptr):
    """Walk the single cycle from orig_ptr; return (U_1, dict_bytes, L_1, R_emit, words)."""
    n = len(F)
    assert mask[orig_ptr]
    words = []
    cur = orig_ptr
    steps = 0
    while True:
        w = []
        y = cur
        while True:
            w.append(F[y])
            y = FL[y]
            steps += 1
            if mask[y]:
                break
        words.append(tuple(w))
        cur = y
        if cur == orig_ptr:
            break
    assert steps == n, f"Not single cycle or bad mask: steps={steps}, n={n}"
    cnt = Counter(words)
    L_1 = 0
    U_1 = 0
    R_emit = 0
    dict_bytes = 0
    for w, c in cnt.items():
        lw = len(w)
        if lw == 1:
            L_1 += c
        else:
            dict_bytes += lw
            if c == 1:
                U_1 += lw
            else:
                R_emit += lw * c
    assert L_1 + U_1 + R_emit == n
    return U_1, dict_bytes, L_1, R_emit, words


def exact_bands_and_decomp(L, F, FL, LF, mask):
    """Compute exact (B_0, a, d_reach, e_reach) and verify B_0 == a + d_reach + e_reach."""
    n = len(L)
    a = sum(1 for x in range(n) if mask[x] and (x == 0 or not mask[x - 1]))

    def trace_back(z):
        if L[z - 1] != L[z]:
            return False
        u = LF[z]
        for _ in range(n + 1):
            if mask[u - 1] and mask[u]:
                return True
            if mask[u - 1] != mask[u]:
                return False
            if L[u - 1] != L[u]:
                return False
            u = LF[u]
        return False

    d_reach = 0
    e_reach = 0
    for z in range(1, n):
        if mask[z - 1] != mask[z]:
            if trace_back(z):
                e_reach += 1
        elif F[z] != F[z - 1] or FL[z] != FL[z - 1] + 1:
            if mask[z - 1] and mask[z]:
                d_reach += 1
            elif trace_back(z):
                d_reach += 1

    # Direct band count from exact (shift, word)
    prev_x = None
    prev_sig = None
    B_0 = 0
    for x in range(n):
        if not mask[x]:
            continue
        w = []
        y = x
        while True:
            w.append(F[y])
            y = FL[y]
            if mask[y]:
                break
        sig = (y - x, tuple(w))
        if prev_x is None or prev_x + 1 != x or sig != prev_sig:
            B_0 += 1
        prev_x = x
        prev_sig = sig

    assert B_0 == a + d_reach + e_reach, f"B_0={B_0} != {a}+{d_reach}+{e_reach}"
    return B_0, a, d_reach, e_reach


def primitive_necklaces(alpha, n):
    """Generate canonical primitive strings (one per cyclic equivalence class)."""
    seen = set()
    for s in product(range(alpha), repeat=n):
        if not is_primitive(s):
            continue
        canon = min(s[i:] + s[:i] for i in range(n))
        if canon not in seen:
            seen.add(canon)
            yield canon


def check_claim1():
    print("=== Claim 1: Prefix-free K-interval disjointness & a / e_reach bounds ===")
    total_cases = 0
    max_a_ratio = 0.0
    max_e_over_a = 0.0
    antichain_reductions = 0
    for name, alpha, ns in [("binary", 2, range(2, 9)), ("ternary", 3, range(2, 6))]:
        sub_cases = 0
        for n in ns:
            for s in primitive_necklaces(alpha, n):
                L, F, FL, LF, orig_ptr = build_bwt(s)
                ivs = kgram_intervals(F, FL, max_k=3)
                words = sorted(ivs.keys())
                for K in (2, 3):
                    for W in combinations(words, K):
                        W_min = prefix_free_antichain(W)
                        if len(W_min) < len(W):
                            antichain_reductions += 1
                        # Verify pairwise disjointness of W_min intervals
                        ranges = sorted(ivs[w] for w in W_min)
                        for (lo1, hi1), (lo2, hi2) in zip(ranges, ranges[1:]):
                            assert hi1 <= lo2, f"Overlap in antichain {W_min}: {ranges}"
                        mask_full = [False] * n
                        for w in W:
                            lo, hi = ivs[w]
                            for x in range(lo, hi):
                                mask_full[x] = True
                        mask_min = [False] * n
                        for w in W_min:
                            lo, hi = ivs[w]
                            for x in range(lo, hi):
                                mask_min[x] = True
                        assert mask_full == mask_min
                        orig_in_union = mask_min[orig_ptr]
                        union_sum = sum(hi - lo for lo, hi in ranges)
                        mask_min[orig_ptr] = True
                        m_size = sum(mask_min)
                        expected_m = union_sum if orig_in_union else union_sum + 1
                        assert m_size == expected_m
                        B_0, a, d_reach, e_reach = exact_bands_and_decomp(L, F, FL, LF, mask_min)
                        Kp = len(W_min)
                        assert a <= Kp + 1, f"a={a} > K'+1={Kp+1}"
                        assert e_reach <= 2 * a <= 2 * (Kp + 1)
                        if a > 0:
                            max_e_over_a = max(max_e_over_a, e_reach / a)
                        max_a_ratio = max(max_a_ratio, a / (Kp + 1))
                        sub_cases += 1
                        total_cases += 1
        print(f"  {name} (n={ns.start}..={ns.stop-1}, K in {{2,3}}): {sub_cases:,} cases PASS (0 failures)")
    print(
        f"  Claim 1 TOTAL: {total_cases:,} cases PASS (0 failures), "
        f"antichain_reductions={antichain_reductions:,}, max a/(K'+1)={max_a_ratio:.4f}, "
        f"max e_reach/a={max_e_over_a:.4f}"
    )


def check_claim2():
    print("\n=== Claim 2: Unconditional 1-gram U_1 and dict_bytes monotonicity ===")
    total_cases = 0
    strict_u1_drops = 0
    strict_dict_drops = 0

    # Exhaustive all nonempty A_1 containing orig_ptr
    for name, alpha, ns in [("binary-all-A1", 2, range(2, 8)), ("ternary-all-A1", 3, range(2, 6))]:
        sub = 0
        for n in ns:
            for s in primitive_necklaces(alpha, n):
                L, F, FL, LF, orig_ptr = build_bwt(s)
                ivs1 = kgram_intervals(F, FL, max_k=1)
                other = [x for x in range(n) if x != orig_ptr]
                for bits in range(1 << len(other)):
                    mask1 = [False] * n
                    mask1[orig_ptr] = True
                    for idx, x in enumerate(other):
                        if (bits >> idx) & 1:
                            mask1[x] = True
                    u1_1, d_1, _, _, _ = return_words_stats(F, FL, mask1, orig_ptr)
                    for (c,), (lo, hi) in ivs1.items():
                        mask2 = list(mask1)
                        for x in range(lo, hi):
                            mask2[x] = True
                        u1_2, d_2, _, _, _ = return_words_stats(F, FL, mask2, orig_ptr)
                        assert u1_2 <= u1_1, f"Claim 2 U1 FAIL: {s} {mask1} c={c}: {u1_1}->{u1_2}"
                        assert d_2 <= d_1, f"Claim 2 dict FAIL: {s} {mask1} c={c}: {d_1}->{d_2}"
                        if u1_2 < u1_1:
                            strict_u1_drops += 1
                        if d_2 < d_1:
                            strict_dict_drops += 1
                        sub += 1
                        total_cases += 1
        print(f"  {name} (n={ns.start}..={ns.stop-1}): {sub:,} (BWT, A_1, c) cases PASS (0 failures)")

    # Larger exhaustive k-gram A_1
    for name, alpha, n in [("binary-n8-kgram-A1", 2, 8), ("ternary-n6-kgram-A1", 3, 6)]:
        sub = 0
        for s in primitive_necklaces(alpha, n):
            L, F, FL, LF, orig_ptr = build_bwt(s)
            ivs = kgram_intervals(F, FL, max_k=3)
            ivs1 = {k: v for k, v in ivs.items() if len(k) == 1}
            for u, (ulo, uhi) in ivs.items():
                mask1 = [False] * n
                for x in range(ulo, uhi):
                    mask1[x] = True
                mask1[orig_ptr] = True
                u1_1, d_1, _, _, _ = return_words_stats(F, FL, mask1, orig_ptr)
                for (c,), (lo, hi) in ivs1.items():
                    mask2 = list(mask1)
                    for x in range(lo, hi):
                        mask2[x] = True
                    u1_2, d_2, _, _, _ = return_words_stats(F, FL, mask2, orig_ptr)
                    assert u1_2 <= u1_1
                    assert d_2 <= d_1
                    if u1_2 < u1_1:
                        strict_u1_drops += 1
                    if d_2 < d_1:
                        strict_dict_drops += 1
                    sub += 1
                    total_cases += 1
        print(f"  {name}: {sub:,} cases PASS (0 failures)")

    # 500 deterministic seeded larger BWTs
    rng = random.Random(20261130)
    seeded_cases = 0
    for idx in range(500):
        n = 50 if idx < 300 else 200
        alpha = 4 if idx % 2 == 0 else 16
        while True:
            if idx % 5 == 0:
                # Structured repeated-pattern + noise string
                pat_len = rng.randint(3, 8)
                pats = [[rng.randrange(alpha) for _ in range(pat_len)] for _ in range(3)]
                arr = []
                while len(arr) < n:
                    if rng.random() < 0.7:
                        arr.extend(rng.choice(pats))
                    else:
                        arr.append(rng.randrange(alpha))
                s = tuple(arr[:n])
            else:
                s = tuple(rng.randrange(alpha) for _ in range(n))
            if is_primitive(s):
                break
        L, F, FL, LF, orig_ptr = build_bwt(s)
        ivs = kgram_intervals(F, FL, max_k=3)
        ivs1 = {k: v for k, v in ivs.items() if len(k) == 1}
        ivs2 = {k: v for k, v in ivs.items() if len(k) == 2}
        ivs3 = {k: v for k, v in ivs.items() if len(k) == 3}
        top2 = max(ivs2.items(), key=lambda kv: (kv[1][1] - kv[1][0], kv[0]))[1]
        top3 = max(ivs3.items(), key=lambda kv: (kv[1][1] - kv[1][0], kv[0]))[1]
        masks = []
        # 1. orig_ptr only
        m0 = [False] * n
        m0[orig_ptr] = True
        masks.append(m0)
        # 2. top_2gram
        m1 = [False] * n
        for x in range(top2[0], top2[1]):
            m1[x] = True
        m1[orig_ptr] = True
        masks.append(m1)
        # 3. top_3gram
        m2 = [False] * n
        for x in range(top3[0], top3[1]):
            m2[x] = True
        m2[orig_ptr] = True
        masks.append(m2)
        # 4 & 5. random 10% and 25% masks
        for p in (0.10, 0.25):
            mr = [rng.random() < p for _ in range(n)]
            mr[orig_ptr] = True
            masks.append(mr)
        for mask1 in masks:
            u1_1, d_1, _, _, _ = return_words_stats(F, FL, mask1, orig_ptr)
            for (c,), (lo, hi) in ivs1.items():
                mask2 = list(mask1)
                for x in range(lo, hi):
                    mask2[x] = True
                u1_2, d_2, _, _, _ = return_words_stats(F, FL, mask2, orig_ptr)
                assert u1_2 <= u1_1
                assert d_2 <= d_1
                if u1_2 < u1_1:
                    strict_u1_drops += 1
                if d_2 < d_1:
                    strict_dict_drops += 1
                seeded_cases += 1
                total_cases += 1
    print(f"  seeded-500 (n in {{50,200}}, alpha in {{4,16}}): {seeded_cases:,} cases PASS (0 failures)")
    print(
        f"  Claim 2 TOTAL: {total_cases:,} cases PASS (0 failures), "
        f"strict_u1_drops={strict_u1_drops:,}, strict_dict_drops={strict_dict_drops:,}"
    )


def check_claim3():
    print("\n=== Claim 3: Context-dependent non-monotonicity for k >= 2 (k = 2 witnesses) ===")
    for name, alpha, ns in [("binary", 2, range(2, 13)), ("ternary", 3, range(2, 9))]:
        tested = 0
        u1_inc = 0
        dict_inc = 0
        both_inc = 0
        min_u1 = None
        min_dict = None
        min_both = None
        for n in ns:
            for canon in primitive_necklaces(alpha, n):
                # Check all n rotations only until we find min_both (or always for n <= 8)
                # Actually orig_ptr choice matters; test rotation 0 for speed on large n,
                # and all n rotations when searching for exact minimal n.
                L, F, FL, LF, _ = build_bwt(canon)
                ivs = kgram_intervals(F, FL, max_k=3)
                ivs_u = sorted(ivs.items())
                ivs2 = sorted((k, v) for k, v in ivs.items() if len(k) == 2)
                rot_ptrs = range(n) if (min_both is None or n <= 7) else (0,)
                for orig_ptr in rot_ptrs:
                    for u, (ulo, uhi) in ivs_u:
                        mask1 = [False] * n
                        for x in range(ulo, uhi):
                            mask1[x] = True
                        mask1[orig_ptr] = True
                        u1_1, d_1, _, _, w1 = return_words_stats(F, FL, mask1, orig_ptr)
                        for w, (wlo, whi) in ivs2:
                            if w == u:
                                continue
                            mask2 = list(mask1)
                            for x in range(wlo, whi):
                                mask2[x] = True
                            if mask2 == mask1:
                                continue
                            u1_2, d_2, _, _, w2 = return_words_stats(F, FL, mask2, orig_ptr)
                            tested += 1
                            if u1_2 > u1_1:
                                u1_inc += 1
                                if min_u1 is None:
                                    min_u1 = (n, canon, orig_ptr, L, F, FL, u, w, u1_1, u1_2, d_1, d_2, w1, w2)
                            if d_2 > d_1:
                                dict_inc += 1
                                if min_dict is None:
                                    min_dict = (n, canon, orig_ptr, L, F, FL, u, w, u1_1, u1_2, d_1, d_2, w1, w2)
                            if u1_2 > u1_1 and d_2 > d_1:
                                both_inc += 1
                                if min_both is None:
                                    min_both = (n, canon, orig_ptr, L, F, FL, u, w, u1_1, u1_2, d_1, d_2, w1, w2)
        print(
            f"  {name} (n={ns.start}..={ns.stop-1}): tested={tested:,}, "
            f"U1_increases={u1_inc:,}, dict_increases={dict_inc:,}, both_increases={both_inc:,}"
        )
        for label, wit in [("min U1-increase", min_u1), ("min dict-increase", min_dict), ("min BOTH-increase", min_both)]:
            if wit is None:
                print(f"    {label}: none in range")
            else:
                n, canon, orig_ptr, L, F, FL, u, w, u1_1, u1_2, d_1, d_2, w1, w2 = wit
                s_str = "".join(str(c) for c in canon)
                u_str = "".join(str(c) for c in u)
                w_str = "".join(str(c) for c in w)
                w1_s = ["".join(str(c) for c in x) for x in w1]
                w2_s = ["".join(str(c) for c in x) for x in w2]
                print(
                    f"    {label}: n={n}, canon={s_str}, orig_ptr={orig_ptr}, u='{u_str}', w='{w_str}', "
                    f"U1: {u1_1}->{u1_2} (+{u1_2-u1_1}), dict: {d_1}->{d_2} ({d_2-d_1:+d})"
                )
                print(f"      L={L} F={F} FL={FL}")
                print(f"      words_before={w1_s}")
                print(f"      words_after ={w2_s}")


if __name__ == "__main__":
    check_claim1()
    check_claim2()
    check_claim3()
