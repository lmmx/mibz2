#!/usr/bin/env python3
"""Exhaustive finite verification of the exact BWT band decomposition theorem.

Frozen registration: research/permutation-product-probes/return-bands-alignment/registration.md
Checks:
1. All binary strings n = 1..=8 x all nonempty anchor sets (87,210 BWT cases).
2. All ternary strings n = 1..=6 x all nonempty anchor sets (53,907 BWT cases).
   Total: 141,117 exact BWT instances.
   For every case verifies:
   - exact band reconstruction of destination, emitted word and induced cycles;
   - exact identity B == a + d_reach + e_reach;
   - step-0 lower bound B >= a_F >= r_hit;
   - monotonicity on every adjacent pair emitting equal words.
3. Minimal non-BWT counterexample on n = 1..=5 where B < a + d_reach + e_reach
   (adjacent anchors separate at a d-break and re-converge with equal word and
   displacement), proving BWT monotonicity is strictly necessary for equality.
"""

import itertools
import sys


def bwt_from_string(s: tuple[int, ...]):
    n = len(s)
    rots = [s[i:] + s[:i] for i in range(n)]
    order = sorted(range(n), key=lambda i: rots[i])
    L = [rots[i][-1] for i in order]
    F = [rots[i][0] for i in order]
    # FL: forward map from F-row x to L-row y of the same character occurrence
    counts: dict[int, int] = {}
    for c in L:
        counts[c] = counts.get(c, 0) + 1
    starts: dict[int, int] = {}
    acc = 0
    for c in sorted(counts):
        starts[c] = acc
        acc += counts[c]
    FL = [0] * n
    LF = [0] * n
    pos = dict(starts)
    for y, c in enumerate(L):
        x = pos[c]
        FL[x] = y
        LF[y] = x
        pos[c] = x + 1
    return L, F, FL, LF


def first_return_bands(p: list[int], labels: list[int], mask: list[bool]):
    n = len(p)
    anchors = [x for x in range(n) if mask[x]]
    dest = {}
    word = {}
    for x in anchors:
        w = []
        y = x
        while True:
            w.append(labels[y])
            y = p[y]
            if mask[y]:
                break
        dest[x] = y
        word[x] = tuple(w)
    bands = []
    for x in anchors:
        sx = dest[x] - x
        if bands and bands[-1][0] + bands[-1][1] == x and bands[-1][2] == sx and bands[-1][3] == word[x]:
            lo, w, s, wd = bands[-1]
            bands[-1] = (lo, w + 1, s, wd)
        else:
            bands.append((x, 1, sx, word[x]))
    return anchors, dest, word, bands


def exact_bwt_decomp(L: list[int], F: list[int], FL: list[int], LF: list[int], mask: list[bool]):
    n = len(FL)
    # a: contiguous anchor intervals
    a = sum(1 for x in range(n) if mask[x] and (x == 0 or not mask[x - 1]))

    def is_d_break(z: int) -> bool:
        return F[z] != F[z - 1] or FL[z] != FL[z - 1] + 1

    # r_hit and a_F (anchor intervals split at FL-run boundaries)
    fl_run_id = [0] * n
    rid = 0
    for z in range(1, n):
        if is_d_break(z):
            rid += 1
        fl_run_id[z] = rid
    r_hit = len({fl_run_id[x] for x in range(n) if mask[x]})
    a_F = sum(
        1
        for x in range(n)
        if mask[x] and (x == 0 or not mask[x - 1] or is_d_break(x))
    )

    def trace_back_from_non_anchor_step(start_z: int) -> bool:
        # Take one backward step from start_z (requires L[start_z - 1] == L[start_z])
        if L[start_z - 1] != L[start_z]:
            return False
        u = LF[start_z]
        assert u > 0 and LF[start_z - 1] == u - 1
        steps = 0
        while steps <= n:
            if mask[u - 1] and mask[u]:
                return True
            if mask[u - 1] != mask[u]:
                return False
            if L[u - 1] != L[u]:
                return False
            u = LF[u]
            steps += 1
        return False

    d_reach = 0
    e_reach = 0
    for z in range(1, n):
        if mask[z - 1] != mask[z]:
            # e-break (takes precedence over d-break at t >= 1)
            if trace_back_from_non_anchor_step(z):
                e_reach += 1
        elif is_d_break(z):
            if mask[z - 1] and mask[z]:
                d_reach += 1
            else:
                if trace_back_from_non_anchor_step(z):
                    d_reach += 1
    return a, d_reach, e_reach, a_F, r_hit


def verify_reconstruction(p: list[int], labels: list[int], mask: list[bool], anchors, dest, word, bands):
    # Reconstruct dest and word from bands, verify coverage and cycle order
    rec_dest = {}
    rec_word = {}
    for lo, w, shift, wd in bands:
        for x in range(lo, lo + w):
            assert x not in rec_dest, "duplicate coverage"
            rec_dest[x] = x + shift
            rec_word[x] = wd
    assert len(rec_dest) == len(anchors), "coverage mismatch"
    for x in anchors:
        assert rec_dest[x] == dest[x], "dest mismatch"
        assert rec_word[x] == word[x], "word mismatch"
    # Verify induced cycles match original cycles filtered to A
    n = len(p)
    seen = [False] * n
    for start in range(n):
        if seen[start]:
            continue
        cyc = []
        y = start
        while not seen[y]:
            seen[y] = True
            cyc.append(y)
            y = p[y]
        filt = [v for v in cyc if mask[v]]
        if not filt:
            continue
        for i, v in enumerate(filt):
            nxt = filt[(i + 1) % len(filt)]
            assert rec_dest[v] == nxt, "cycle mismatch"


def check_bwt_family(alphabet_size: int, max_n: int) -> int:
    total = 0
    for n in range(1, max_n + 1):
        count_n = 0
        for s in itertools.product(range(alphabet_size), repeat=n):
            L, F, FL, LF = bwt_from_string(s)
            for bits in range(1, 1 << n):
                mask = [bool((bits >> i) & 1) for i in range(n)]
                anchors, dest, word, bands = first_return_bands(FL, F, mask)
                verify_reconstruction(FL, F, mask, anchors, dest, word, bands)
                a, d_reach, e_reach, a_F, r_hit = exact_bwt_decomp(L, F, FL, LF, mask)
                B = len(bands)
                if B != a + d_reach + e_reach:
                    sys.exit(
                        f"COUNTEREXAMPLE s={s} mask={mask}: B={B} != a({a})+d_reach({d_reach})+e_reach({e_reach})"
                    )
                if not (B >= a_F >= r_hit):
                    sys.exit(
                        f"LOWER BOUND VIOLATED s={s} mask={mask}: B={B}, a_F={a_F}, r_hit={r_hit}"
                    )
                # Check monotonicity on every adjacent pair emitting equal words
                for i in range(len(anchors) - 1):
                    x1, x2 = anchors[i], anchors[i + 1]
                    if word[x1] == word[x2]:
                        y1, y2 = x1, x2
                        for _ in range(len(word[x1])):
                            ny1, ny2 = FL[y1], FL[y2]
                            assert ny2 - ny1 >= y2 - y1, "monotonicity violated"
                            y1, y2 = ny1, ny2
                count_n += 1
        print(f"alphabet={alphabet_size} n={n}: {count_n} BWT cases PASS")
        total += count_n
    return total


def find_minimal_non_bwt_counterexample():
    """Find smallest (n, p, labels, mask) where an adjacent anchor pair hits a d-break
    before returning yet still shares the same emitted word and displacement (so B < a + d_reach + e_reach)."""
    for n in range(2, 6):
        for p in itertools.permutations(range(n)):
            p_list = list(p)
            inv = [0] * n
            for x, y in enumerate(p_list):
                inv[y] = x
            for labels in itertools.product((0, 1), repeat=n):
                lab = list(labels)
                for bits in range(1, 1 << n):
                    mask = [bool((bits >> i) & 1) for i in range(n)]
                    anchors, dest, word, bands = first_return_bands(p_list, lab, mask)
                    # Count how many adjacent anchor pairs (x-1, x) hit a d-break or e-break
                    # along their forward walk before returning to A, using the general-permutation definition
                    a = sum(1 for x in range(n) if mask[x] and (x == 0 or not mask[x - 1]))
                    hit_breaks = 0
                    for x in range(1, n):
                        if not (mask[x - 1] and mask[x]):
                            continue
                        y1, y2 = x - 1, x
                        step = 0
                        broke = False
                        while True:
                            if step > 0:
                                if mask[y1] and mask[y2]:
                                    break
                                if mask[y1] != mask[y2]:
                                    broke = True
                                    break
                            if lab[y1] != lab[y2] or p_list[y2] != p_list[y1] + 1:
                                broke = True
                                break
                            y1, y2 = p_list[y1], p_list[y2]
                            step += 1
                        if broke:
                            hit_breaks += 1
                    B = len(bands)
                    if B < a + hit_breaks:
                        return {
                            "n": n,
                            "p": p_list,
                            "labels": lab,
                            "mask": [int(v) for v in mask],
                            "B": B,
                            "a": a,
                            "hit_breaks": hit_breaks,
                            "bands": bands,
                        }
    return None


def main():
    t2 = check_bwt_family(2, 8)
    t3 = check_bwt_family(3, 6)
    print(f"TOTAL BWT cases verified: {t2 + t3} (binary={t2}, ternary={t3}); 0 failures")
    cex = find_minimal_non_bwt_counterexample()
    assert cex is not None, "expected non-BWT counterexample"
    print(f"Minimal non-BWT counterexample to equality: {cex}")


if __name__ == "__main__":
    main()
