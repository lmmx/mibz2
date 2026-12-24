"""Exhaustive small-string test of the per-position crossing laws used by parse-vs-ranks (pure Python).

For every primitive string over sigma symbols up to length N (cyclic rotations, distinct), with x_t = row of
rotation t, L[i] = T[sa[i]-1], maximal L runs:
  cB(q) = [x_q and x_{b+1} lie in different L runs], b = nearest EARLIER position (< q-1) whose row is below x_{q-1}
          (only if T[b] == T[q-1]; else the below side is unavailable: cost 1); cA symmetric (above).
Checks, q = 1..n-1:
  A  heads force: x_q a run head => cB(q) = 1;  x_q a run tail => cA(q) = 1      (Lemma X at offset 1)
  N  nesting: for every earlier s < q-1 with T[s..] sharing >= 1 symbol with T[q-1..] and row below x_{q-1},
     the pair (x_{s+1}, x_q) crosses whenever cB(q) = 1 (so cB lower-bounds any below-phrase covering q); same above
  FV first-visit law, pointwise: min(cB(q), cA(q)) == 1  iff  no t in 1..q-1 has x_t in x_q's run
     and in sum: sum_q min(cB, cA) == r - [x_0 is a width-1 run]
  W  #width-1 rows among x_1..x_{n-1} <= sum_q min(cB, cA)
  (reported: S vs H = #heads among x_1..x_{n-1}, which differs from S by the primary-row boundary term)
"""
import itertools
import sys


def rows_of(T):
    n = len(T)
    rots = sorted(range(n), key=lambda i: T[i:] + T[:i])
    return rots


def check(T):
    n = len(T)
    sa = rows_of(T)
    if len({tuple(T[i:] + T[:i]) for i in range(n)}) < n:
        return None  # periodic: skip (R1 Q1 contract reduces to the root)
    isa = [0] * n
    for r, s in enumerate(sa):
        isa[s] = r
    L = [T[(sa[r] - 1) % n] for r in range(n)]
    runid = [0] * n
    for r in range(1, n):
        runid[r] = runid[r - 1] + (L[r] != L[r - 1])
    head = [r == 0 or L[r] != L[r - 1] for r in range(n)]
    tail = [r == n - 1 or L[r] != L[r + 1] for r in range(n)]
    S = 0
    H = 0
    W = 0
    for q in range(1, n):
        y = isa[q - 1]
        below = [isa[s] for s in range(q - 1) if isa[s] < y]
        above = [isa[s] for s in range(q - 1) if isa[s] > y]
        c = T[q - 1]
        cb = ca = 1
        if below:
            xb = max(below)
            b = sa[xb]
            if T[b] == c:
                cb = int(runid[isa[b + 1]] != runid[isa[q]])
        if above:
            xa = min(above)
            a = sa[xa]
            if T[a] == c:
                ca = int(runid[isa[a + 1]] != runid[isa[q]])
        if head[isa[q]] and cb != 1:
            return "A-head", T, q
        if tail[isa[q]] and ca != 1:
            return "A-tail", T, q
        for s in range(q - 1):
            if T[s] != c:
                continue
            if isa[s] < y and cb == 1 and runid[isa[s + 1]] == runid[isa[q]]:
                return "N-below", T, q, s
            if isa[s] > y and ca == 1 and runid[isa[s + 1]] == runid[isa[q]]:
                return "N-above", T, q, s
        # first-visit law, pointwise: min(cb, ca) == 1 iff q is the first time >= 1 at which x_q's run is visited
        fv = all(runid[isa[t]] != runid[isa[q]] for t in range(1, q))
        if (min(cb, ca) == 1) != fv:
            return "FV-pointwise", T, q
        S += min(cb, ca)
        H += head[isa[q]]
        W += head[isa[q]] and tail[isa[q]]
    if W > S:
        return "W", T
    r = runid[n - 1] + 1
    single0 = (head[isa[0]] and tail[isa[0]])
    if S != r - single0:
        return "FV-sum", T, S, r, single0
    return (S, H)


def main(N, sig):
    tested = 0
    eq = 0
    diffs = {}
    for n in range(2, N + 1):
        for T in itertools.product(range(sig), repeat=n):
            T = list(T)
            res = check(T)
            if res is None:
                continue
            if isinstance(res[0], str):
                print("FAIL", res)
                return
            tested += 1
            S, H = res
            if S == H:
                eq += 1
            else:
                diffs[S - H] = diffs.get(S - H, 0) + 1
                if len(diffs) < 4 and diffs[S - H] == 1:
                    print("S != H example", "".join(map(str, T)), S, H)
    print(f"sigma {sig} n <= {N}: {tested} primitive strings; laws A, N, W, FV (pointwise + sum r - [x_0 singleton]) hold; S == H on {eq}; S - H histogram {dict(sorted(diffs.items()))}")


if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]))
