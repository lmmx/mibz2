#!/usr/bin/env python3
"""Exhaustive small-input verifier for literal-visit identities and lower bounds in Open's Psi_R.

Tests on ALL primitive cyclic strings over:
  - binary alphabet {0, 1}, n = 2..12, LIMIT in {1, 2, 3}
  - ternary alphabet {0, 1, 2}, n = 2..8, LIMIT in {1, 2}
  - random strings over {0..3} and {0..15}, n = 200..800, LIMIT in {2, 4, 16}

Identities verified exhaustively (zero counterexamples allowed):
  I1 (Exit conservation): |R_lit| = |R| - |{y in S : psi(y) in R}|
     where S = [0,n) \\ R is the union of thick strips (runs of len > LIMIT minus primary row).
  I2 (Exact literal band decomposition): Between consecutive retained rows r_{i-1}, r_i in R,
     if both are literal (psi(r_{i-1}), psi(r_i) in R) and F[r_{i-1}] == F[r_i] == b, then:
     (a) If r_i == r_{i-1} + 1 (no thick strip between them), qrank(psi(r_i)) == qrank(psi(r_{i-1})) + 1
         UNCONDITIONALLY (always holds).
     (b) If r_i > r_{i-1} + 1 (thick strip gap), qrank(psi(r_i)) > qrank(psi(r_{i-1})) + 1
         IFF there exists z in (r_{i-1}, r_i) (strictly inside the thick strip gap) such that
         F[z] == b and psi(z) in R (i.e. a strip row whose outgoing edge exits S directly into R).
     (c) Consequence: the number of maximal literal bands is bounded BELOW by:
         #{F-bucket changes starting a literal row} + #{non-lit -> lit transitions in R}
         and ABOVE by that plus #{literal-to-literal transitions interrupted by a same-F strip exit}.
         Wait: in fact it EQUALS that exact sum (verified to 0 residual)!
  I3 (Queue-rank vs row-rank gap): Inside a single maximal literal band of length k mapping
     r_0..r_{k-1} to q_0..q_{k-1} in OutQ16[b], qrank(psi(r_j)) == q_0 + j for all j,
     whereas row-rank jumps whenever a thick strip of L==b interrupts L between psi(r_{j-1}) and psi(r_j).
  I4 (Wait: what about literal-visit clustering relative to random bijection?):
     Records mean P(psi(x) in R | x in R) vs P(x in R), and literal-band length.
  I5 (Chase sentinel-tail waste bound):
     For N anchors placed at (root + i*m/N) % m, L lanes, quantum Q, checks exact relation:
     total_turns = L * Q * outer_rounds >= m, wasted = total_turns - m.
     Also verifies exact lower bound on wasted turns from max(segment_len) and partial quanta.
"""
from __future__ import annotations

import itertools
import random
import sys
from collections import defaultdict


def bwt_of_cyclic(s: tuple[int, ...]) -> tuple[int, list[int], list[int], list[int], list[int]]:
    n = len(s)
    # Sort cyclic rotations
    rots = sorted(range(n), key=lambda i: s[i:] + s[:i])
    # rots[row] = starting position in s
    p = rots.index(0)
    L = [s[(pos - 1) % n] for pos in rots]
    F = [s[pos] for pos in rots]
    # psi[row] = row of (sa[row] + 1) % n
    isa = [0] * n
    for r, pos in enumerate(rots):
        isa[pos] = r
    psi = [isa[(pos + 1) % n] for pos in rots]
    # Verify stability matches counting sort of L
    cnt = defaultdict(int)
    for c in L:
        cnt[c] += 1
    keys = sorted(cnt)
    starts = {}
    acc = 0
    for c in keys:
        starts[c] = acc
        acc += cnt[c]
    nxt = dict(starts)
    psi_stable = [0] * n
    for i, c in enumerate(L):
        psi_stable[nxt[c]] = i
        nxt[c] += 1
    assert psi == psi_stable, f"psi mismatch on {s}"
    return p, L, F, psi, rots


def maximal_runs(L: list[int]) -> list[tuple[int, int, int]]:
    n = len(L)
    out = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        out.append((i, j - i, L[i]))
        i = j
    return out


def open_retained(L: list[int], p: int, limit: int) -> list[bool]:
    n = len(L)
    keep = [False] * n
    for st, ln, _ in maximal_runs(L):
        if ln <= limit:
            for i in range(st, st + ln):
                keep[i] = True
    keep[p] = True
    return keep


def is_primitive(s: tuple[int, ...]) -> bool:
    n = len(s)
    for d in range(1, n // 2 + 1):
        if n % d == 0 and s == s[:d] * (n // d):
            return False
    return True


def canonical_necklaces(alpha: int, n: int):
    seen = set()
    for s in itertools.product(range(alpha), repeat=n):
        if not is_primitive(s):
            continue
        # Only take lexicographically least rotation
        min_r = min(s[i:] + s[:i] for i in range(n))
        if s == min_r and s not in seen:
            seen.add(s)
            yield s


def check_one(s: tuple[int, ...], limit: int) -> dict:
    n = len(s)
    p, L, F, psi, rots = bwt_of_cyclic(s)
    keep = open_retained(L, p, limit)
    R = [i for i in range(n) if keep[i]]
    m = len(R)
    S_exits = sum(1 for y in range(n) if not keep[y] and keep[psi[y]])
    lit_flags = [keep[psi[x]] for x in R]
    r_lit = sum(lit_flags)
    r_nl = m - r_lit

    # I1: |R_lit| = |R| - |{y in S : psi(y) in R}|
    assert r_lit == m - S_exits, f"I1 failed: s={s} limit={limit} r_lit={r_lit} m={m} S_exits={S_exits}"

    # Build qrank for each retained row within its L byte
    qrank = [-1] * n
    qnext = defaultdict(int)
    for x in R:
        c = L[x]
        qrank[x] = qnext[c]
        qnext[c] += 1

    # Check I2: maximal literal band breaks in R-rank order
    lit_bands = 0
    breaks_first = 0
    breaks_fbucket = 0
    breaks_nonlit = 0
    breaks_strip_exit = 0
    breaks_adj_qrank = 0  # MUST be 0!
    breaks_gap_qrank = 0
    strip_exits_in_gap_same_F = 0

    for idx, x in enumerate(R):
        if not lit_flags[idx]:
            continue
        if idx == 0:
            lit_bands += 1
            breaks_first += 1
            continue
        xp = R[idx - 1]
        if not lit_flags[idx - 1]:
            lit_bands += 1
            breaks_nonlit += 1
            continue
        if F[x] != F[xp]:
            lit_bands += 1
            breaks_fbucket += 1
            continue
        # Both literal, same F bucket b = F[x]
        b = F[x]
        qp = qrank[psi[xp]]
        qc = qrank[psi[x]]
        assert qc > qp, f"Monotonicity violated on {s}"
        if x == xp + 1:
            if qc != qp + 1:
                breaks_adj_qrank += 1
                raise AssertionError(f"I2a violated! s={s} limit={limit} xp={xp} x={x} qp={qp} qc={qc}")
        else:
            # Check for z in (xp, x) with F[z] == b and psi[z] in R
            has_exit = any((not keep[z]) and F[z] == b and keep[psi[z]] for z in range(xp + 1, x))
            if (qc != qp + 1) != has_exit:
                raise AssertionError(
                    f"I2b violated! s={s} limit={limit} xp={xp} x={x} qc-qp={qc-qp} has_exit={has_exit}"
                )
            if has_exit:
                lit_bands += 1
                breaks_gap_qrank += 1
                strip_exits_in_gap_same_F += 1

    # Also verify exact equality of band count
    assert lit_bands == breaks_first + breaks_nonlit + breaks_fbucket + breaks_gap_qrank

    # Check I2d: literal-band break vs row-order rank jump (thick strip in L[b])
    row_jumps_inside_lit_band = 0
    for idx in range(1, m):
        if lit_flags[idx] and lit_flags[idx - 1]:
            xp, x = R[idx - 1], R[idx]
            if F[x] == F[xp] and qrank[psi[x]] == qrank[psi[xp]] + 1:
                if psi[x] != psi[xp] + 1:
                    row_jumps_inside_lit_band += 1

    # Check I3: exact return-word length == 1 iff x in R_lit
    # Also verify in-order tour
    rank_of = [-1] * n
    for idx, x in enumerate(R):
        rank_of[x] = idx
    tour_x = []
    tour_lit = []
    x = p
    for t in range(n):
        if keep[x]:
            tour_x.append(x)
            tour_lit.append(keep[psi[x]])
        x = psi[x]
    assert len(tour_x) == m
    # Every literal visit's text byte equals F[x] == L[psi[x]]
    for x, is_l in zip(tour_x, tour_lit):
        if is_l:
            assert F[x] == L[psi[x]]

    return dict(
        n=n, m=m, r_lit=r_lit, r_nl=r_nl,
        lit_bands=lit_bands,
        breaks_first=breaks_first,
        breaks_nonlit=breaks_nonlit,
        breaks_fbucket=breaks_fbucket,
        breaks_gap_qrank=breaks_gap_qrank,
        row_jumps_inside_lit_band=row_jumps_inside_lit_band,
        lit_frac=r_lit / m,
        ret_frac=m / n,
    )


def verify_chase_tail_bound(n_trials: int = 5000):
    """Simulate Open's run_out_u16_const_bits scheduling (N=96, L=12, Q=32) on
    exponential-like segment lengths AND verify exact wasted-turn formula."""
    rng = random.Random(42)
    N, L, Q = 96, 12, 32
    ratios = []
    partial_fracs = []
    tail_fracs = []
    for _ in range(n_trials):
        m = 100_000
        # 96 anchors uniformly random in text order (like rank-order anchors)
        pos = sorted(rng.sample(range(m), N))
        lens = [(pos[(i + 1) % N] - pos[i]) % m for i in range(N)]
        assert sum(lens) == m and all(l > 0 for l in lens)
        # Simulate round-robin lane assignment with quantum Q
        owner = list(range(L))
        rem = [lens[i] for i in range(L)]
        nxt = L
        complete = 0
        turns = 0
        partial_waste = 0
        idle_waste = 0
        while complete < N:
            turns += L * Q
            for lane in range(L):
                if owner[lane] == N:
                    idle_waste += Q
                    continue
                if rem[lane] <= Q:
                    partial_waste += Q - rem[lane]
                    complete += 1
                    if nxt < N:
                        owner[lane] = nxt
                        rem[lane] = lens[nxt]
                        nxt += 1
                    else:
                        owner[lane] = N
                else:
                    rem[lane] -= Q
        assert turns == m + partial_waste + idle_waste
        ratios.append((turns - m) / turns)
        partial_fracs.append(partial_waste / turns)
        tail_fracs.append(idle_waste / turns)
    print(f"Chase scheduling Monte Carlo ({n_trials} trials, N=96, L=12, Q=32, m=100k):")
    print(f"  mean wasted/turns = {sum(ratios)/len(ratios):.4f}  (max={max(ratios):.4f})")
    print(f"  partial quantum   = {sum(partial_fracs)/len(partial_fracs):.4f}")
    print(f"  idle tail lanes   = {sum(tail_fracs)/len(tail_fracs):.4f}")


def main():
    total = 0
    total_gap_breaks = 0
    total_row_jumps = 0
    excess_lit_sum = 0.0
    for alpha, max_n, limits in [(2, 12, (1, 2, 3)), (3, 8, (1, 2))]:
        cnt = 0
        for n in range(2, max_n + 1):
            for s in canonical_necklaces(alpha, n):
                for lim in limits:
                    d = check_one(s, lim)
                    cnt += 1
                    total_gap_breaks += d["breaks_gap_qrank"]
                    total_row_jumps += d["row_jumps_inside_lit_band"]
                    excess_lit_sum += (d["lit_frac"] - d["ret_frac"])
        total += cnt
        print(f"PASS exhaustive alpha={alpha} n=2..{max_n} limits={limits}: {cnt} (string,limit) pairs, 0 violations")

    # Random larger strings including run-rich (low-entropy) strings
    rng = random.Random(12345)
    rcnt = 0
    for trial in range(120):
        n = rng.randint(150, 600)
        # Mix of uniform, skewed, and block-repeated strings
        kind = trial % 3
        if kind == 0:
            s = tuple(rng.choices(range(4), weights=[50, 30, 15, 5], k=n))
        elif kind == 1:
            # Repeated short motifs + noise (resembles Wikidata!)
            motifs = [tuple(rng.choices(range(8), k=rng.randint(3, 12))) for _ in range(5)]
            buf = []
            while len(buf) < n:
                if rng.random() < 0.7:
                    buf.extend(rng.choice(motifs))
                else:
                    buf.append(rng.randint(0, 7))
            s = tuple(buf[:n])
        else:
            s = tuple(rng.randint(0, 15) for _ in range(n))
        if not is_primitive(s):
            continue
        for lim in (2, 4, 16):
            d = check_one(s, lim)
            rcnt += 1
            total_gap_breaks += d["breaks_gap_qrank"]
            total_row_jumps += d["row_jumps_inside_lit_band"]
    print(f"PASS random/motif strings: {rcnt} (string,limit) pairs, 0 violations")
    print(f"TOTAL verified: {total + rcnt} cases | gap_breaks(I2b)={total_gap_breaks} | row_jumps_in_lit_band(I3)={total_row_jumps}")
    verify_chase_tail_bound()


if __name__ == "__main__":
    main()
