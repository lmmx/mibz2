"""C1: exhaustive small-case check of the stable letter-matching lemma.

For every cyclic text over 2 letters up to length 10 and over 3 letters up to length 7, and
every row set S, the k-th row of S \\ A with L = c (row order) must map under LF to the k-th
row of S \\ B with F = c, where A = {r in S : LF(r) not in S} and B = S \\ LF(S).

Two LF maps are checked: LF_std, the order-preserving map computed from L alone (stable
counting), on every text; and LF_rot, the rotation map (row of rotation i to row of rotation
i - 1, rows sorted by rotation then index), on primitive texts, where it must equal LF_std.

Usage: python3 -I c1_lemma.py
"""
import itertools


def lf_std(L):
    n = len(L)
    base = {}
    acc = 0
    for c in sorted(set(L)):
        base[c] = acc
        acc += L.count(c)
    seen = dict.fromkeys(base, 0)
    lf = [0] * n
    for r, c in enumerate(L):
        lf[r] = base[c] + seen[c]
        seen[c] += 1
    return lf


def check(L, F, lf, n):
    bad = 0
    sets = 0
    for mask in range(1 << n):
        S = [r for r in range(n) if mask >> r & 1]
        inS = [bool(mask >> r & 1) for r in range(n)]
        image = set(lf[r] for r in S)
        A = {r for r in S if not inS[lf[r]]}
        sa = [r for r in S if r not in A]
        sb = [s for s in S if s in image]
        for c in set(L):
            left = [r for r in sa if L[r] == c]
            right = [s for s in sb if F[s] == c]
            if len(left) != len(right) or any(lf[r] != s for r, s in zip(left, right)):
                bad += 1
                break
        sets += 1
    return sets, bad


def main():
    totals = {"texts": 0, "primitive": 0, "sets": 0, "bad_std": 0, "bad_rot": 0, "rot_ne_std": 0}
    for q, top in ((2, 10), (3, 7)):
        for n in range(1, top + 1):
            for w in itertools.product(range(q), repeat=n):
                rots = sorted(range(n), key=lambda i: (w[i:] + w[:i], i))
                row = {i: r for r, i in enumerate(rots)}
                L = [w[(i - 1) % n] for i in rots]
                F = [w[i] for i in rots]
                std = lf_std(L)
                primitive = len(set(w[i:] + w[:i] for i in range(n))) == n
                totals["texts"] += 1
                sets, bad = check(L, F, std, n)
                totals["sets"] += sets
                totals["bad_std"] += bad
                if primitive:
                    totals["primitive"] += 1
                    rot = [row[(i - 1) % n] for i in rots]
                    if rot != std:
                        totals["rot_ne_std"] += 1
                    _, bad = check(L, F, rot, n)
                    totals["bad_rot"] += bad
    for k, v in totals.items():
        print(f"{k}\t{v}")
    ok = totals["bad_std"] == 0 and totals["bad_rot"] == 0 and totals["rot_ne_std"] == 0
    print("C1", "PASS" if ok else "FAIL")


if __name__ == "__main__":
    main()
