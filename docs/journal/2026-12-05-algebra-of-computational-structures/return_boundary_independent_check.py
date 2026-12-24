"""Independent check of the return-boundary theorem for families of derived BWTs.

Run:  python3 docs/journal/2026-12-05-algebra-of-computational-structures/return_boundary_independent_check.py
      (add --max-n 10 for the full exhaustive run; the default is 8)

Standard library only. This is written separately from return_boundary_checks.py and shares
no code with it. It computes every canonical derived column directly, by spelling each
excursion and sorting the derived word's rotations, and compares it with the gap formula
from collective-derivation-and-implicit-family-discussion.md:

    F_W(j) = #{gaps g in W's interval before j : |H(P_g)| < |W| <= |P_g|}
    L_W(j) = F_W(previous visit to W before j in text order)

where P_g is the common prefix of the rotations at rows g and g+1, and H(P) is the longest
prefix of P that occurs again wholly inside P at a positive offset.

Checks:
  1. The worked examples aacabab / aacacab (same rotation order, different columns at `a`).
  2. Exhaustively, every primitive binary and ternary text up to --max-n: every nonempty
     context section's canonical column equals the formula.
  3. Doublet families: for sigma distinct letters, every cyclic arrangement of the doublets
     cc gives the same canonical family indexed by row intervals, so (sigma-1)! distinct
     necklaces are indistinguishable from their families alone.
"""

import argparse
import itertools
import math


def rot_sort(T):
    n = len(T)
    TT = T + T
    return sorted(range(n), key=lambda i: TT[i : i + n])


def primitive(S):
    n = len(S)
    return not any(n % p == 0 and S == S[:p] * (n // p) for p in range(1, n))


def occs(T, w):
    n = len(T)
    TT = T + T
    return [i for i in range(n) if TT[i : i + len(w)] == w]


def family_direct(T):
    """{row interval: (a representative context, canonical column)} by direct derivation."""
    n = len(T)
    TT = T + T
    SA = rot_sort(T)
    rank = {p: r for r, p in enumerate(SA)}
    sections = {}
    for p in range(n):
        for L in range(1, n + 1):
            w = TT[p : p + L]
            sections.setdefault(tuple(sorted(rank[q] for q in occs(T, w))), w)
    fam = {}
    for rows, w in sections.items():
        o = occs(T, w)
        k = len(o)
        R = [TT[o[j] : o[j] + ((o[(j + 1) % k] - o[j]) % n or n)] for j in range(k)]
        code = {r: i for i, r in enumerate(sorted(set(R), key=lambda r: r + w))}
        order = sorted(range(k), key=lambda j: rank[o[j]])
        fam[rows] = (w, tuple(code[R[(j - 1) % k]] for j in order))
    return fam, SA


def H(P):
    for L in range(len(P), 0, -1):
        if P.find(P[:L], 1) != -1:
            return P[:L]
    return ""


def family_formula(T, fam_direct, SA):
    n = len(T)
    TT = T + T
    rots = [TT[p : p + n] for p in SA]
    gaps = []
    for g in range(n - 1):
        a, b = rots[g], rots[g + 1]
        i = 0
        while a[i] == b[i]:
            i += 1
        gaps.append((i, len(H(a[:i]))))  # (|P_g|, |H(P_g)|)
    out = {}
    for rows, (w, _) in fam_direct.items():
        lo = rows[0]
        F = {j: sum(1 for g in range(lo, j) if gaps[g][1] < len(w) <= gaps[g][0]) for j in rows}
        inv = {SA[r]: r for r in rows}
        col = []
        for j in rows:
            q = (SA[j] - 1) % n
            while q not in inv:
                q = (q - 1) % n
            col.append(F[inv[q]])
        out[rows] = (w, tuple(col))
    return out


def check_examples():
    res = {}
    for T in ("aacabab", "aacacab"):
        fam, SA = family_direct(T)
        col = next(c for (w, c) in fam.values() if w == "a")
        res[T] = (tuple(SA), "".join(map(str, col)))
    assert res["aacabab"] == ((0, 5, 3, 1, 6, 4, 2), "1120"), res
    assert res["aacacab"] == ((0, 5, 3, 1, 6, 4, 2), "1220"), res
    return res


def check_exhaustive(max_n):
    columns = texts = bad = 0
    for n in range(2, max_n + 1):
        for alph in ("ab", "abc"):
            for t in itertools.product(alph, repeat=n):
                T = "".join(t)
                if len(set(T)) < 2 or not primitive(T):
                    continue
                fam, SA = family_direct(T)
                form = family_formula(T, fam, SA)
                texts += 1
                for k in fam:
                    columns += 1
                    bad += fam[k][1] != form[k][1]
    return texts, columns, bad


def check_doublets(max_sigma):
    out = []
    for sigma in range(2, max_sigma + 1):
        letters = "abcdefgh"[:sigma]
        fams = set()
        necklaces = set()
        for perm in itertools.permutations(letters[1:]):
            T = "".join(c + c for c in (letters[0],) + perm)
            necklaces.add(min(T[i:] + T[:i] for i in range(len(T))))
            fam, _ = family_direct(T)
            fams.add(tuple(sorted((rows, col) for rows, (_, col) in fam.items())))
        assert len(necklaces) == math.factorial(sigma - 1)
        assert len(fams) == 1, sigma
        out.append((sigma, len(necklaces)))
    return out


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--max-n", type=int, default=8)
    ap.add_argument("--max-sigma", type=int, default=6)
    a = ap.parse_args()
    print("examples:", check_examples())
    texts, columns, bad = check_exhaustive(a.max_n)
    print(
        f"exhaustive (binary and ternary, n <= {a.max_n}): {texts} texts, "
        f"{columns} columns, {bad} mismatches"
    )
    assert bad == 0
    for sigma, k in check_doublets(a.max_sigma):
        print(f"doublets sigma={sigma}: {k} distinct necklaces, 1 canonical family")
