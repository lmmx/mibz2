"""Exhaustive checks of T1 and T2 (README section 1), standard library only.

T1: for S' inside a row interval I, the first return of LF to S' (landing row and word) equals
    the first return to S' of T_I, the first return to I, with T_I's words concatenated.
T2: K minus the marked row lies inside S', where S' is the rows of I in runs of the derived
    column (maximal blocks of consecutive I-rows with equal return words) at most `limit` wide,
    and K the rows of the pieces R ∩ I of L's maximal runs R at most `limit` wide.

Every column over 2 letters up to length 10 and over 3 letters up to length 7 (BWT or not: LF
is a permutation of any column), every primary row p, every interval [lo, hi) whose ends are
F-bucket boundaries, every limit in {1, 2, 3}.
Usage: python3 -I lemmas.py
"""
import itertools


def lf_of(l):
    counts = {}
    for b in l:
        counts[b] = counts.get(b, 0) + 1
    base, acc = {}, 0
    for b in sorted(counts):
        base[b] = acc
        acc += counts[b]
    out = []
    for b in l:
        out.append(base[b])
        base[b] += 1
    bounds = [0]
    for b in sorted(counts):
        bounds.append(bounds[-1] + counts[b])
    return out, bounds


def first_return(lf, l, keep, x):
    """Landing row and word (bytes read backwards from x) of the first return to `keep`."""
    word = [l[x]]
    y = lf[x]
    steps = 1
    while not keep[y]:
        word.append(l[y])
        y = lf[y]
        steps += 1
        if steps > len(l):
            return None
    return y, tuple(word)


def check(l, stats):
    n = len(l)
    lf, bounds = lf_of(l)
    for lo, hi in itertools.combinations(bounds, 2):
        inside = [lo <= x < hi for x in range(n)]
        # T_I on I, with words
        ti = {x: first_return(lf, l, inside, x) for x in range(lo, hi)}
        # derived-column runs: consecutive I rows with equal return words
        blocks, start = [], lo
        for x in range(lo + 1, hi + 1):
            if x == hi or ti[x] is None or ti[x - 1] is None or ti[x][1] != ti[x - 1][1]:
                blocks.append((start, x))
                start = x
        for limit in (1, 2, 3):
            sp = [False] * n
            for a, b in blocks:
                if b - a <= limit:
                    for x in range(a, b):
                        sp[x] = True
            # T1
            for x in range(n):
                if not sp[x]:
                    continue
                direct = first_return(lf, l, sp, x)
                # through T_I
                word, y, ok = (), x, True
                for _ in range(n + 1):
                    r = ti[y]
                    if r is None:
                        ok = False
                        break
                    y, w = r
                    word += w
                    if sp[y]:
                        break
                via = (y, word) if ok else None
                stats["t1"] += 1
                if direct != via:
                    stats["t1_fail"] += 1
            # T2: maximal runs of L split at lo and hi
            runs, s = [], 0
            for x in range(1, n + 1):
                if x == n or l[x] != l[x - 1]:
                    runs.append((s, x))
                    s = x
            for p in range(n):
                k = [False] * n
                for a, b in runs:
                    cuts = [a] + [c for c in (lo, hi) if a < c < b] + [b]
                    for u, v in zip(cuts, cuts[1:]):
                        if lo <= u < hi and v - u <= limit:
                            for x in range(u, v):
                                k[x] = True
                k[p] = True
                stats["t2"] += 1
                if any(k[x] and not sp[x] for x in range(n) if x != p):
                    stats["t2_fail"] += 1


def main():
    stats = {"columns": 0, "t1": 0, "t1_fail": 0, "t2": 0, "t2_fail": 0}
    for sigma, top in ((2, 10), (3, 7)):
        for n in range(1, top + 1):
            for l in itertools.product(range(sigma), repeat=n):
                stats["columns"] += 1
                check(l, stats)
        print(f"alphabet {sigma} up to length {top}: {stats}", flush=True)
    print("T1", "PASS" if stats["t1_fail"] == 0 else "FAIL", "T2", "PASS" if stats["t2_fail"] == 0 else "FAIL")


if __name__ == "__main__":
    main()
