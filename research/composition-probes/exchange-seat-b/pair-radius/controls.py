"""Independent finite checks of the pair reductions using the published oracle."""
from collections import defaultdict
from itertools import combinations, groupby, product
from pathlib import Path
from runpy import run_path

ROOT = Path(__file__).resolve().parents[2]
model = run_path(str(ROOT / "ternary-bucket-reachability/check.py"))
distance = run_path(str(ROOT / "exchange-seat-b/bucket-access/witness.py"))["distance"]
decide = run_path(str(ROOT / "exchange-seat-b/bucket-access/check.py"))["decide"]


def prefix_pairs(length):
    classes = defaultdict(list)
    for letters in product("abc", repeat=length):
        last = "".join(letters)
        if len(set(last)) < 3:
            continue
        b = tuple(x for x, c in enumerate(last) if c == "b")
        start_a, start_c = last.count("a"), length - last.count("c")
        if b[0] < start_a or start_c not in b:
            continue
        data = model["prepare"](last)
        if data is None:
            continue
        first, records, runs, _ = data
        counts = tuple(runs[c] for c in "abc")
        if counts[1] < max(counts):
            continue
        classes[first, counts, b].append((last, records))
    count = maximum = 0
    for (first, k, b), entries in classes.items():
        budget = k[0] + k[2]
        for (last, left), (_, right) in combinations(entries, 2):
            prefix_runs = sum(1 for _ in groupby(last[:b[0]]))
            bound = k[1] + prefix_runs + 1
            assert bound <= budget + 2
            for q, letter in enumerate(first):
                if letter == "b":
                    d = len(distance(first, left, right, q))
                    assert d <= bound
                    count += 1
                    maximum = max(maximum, d - budget)
    return count, maximum


def main():
    for n in (8, 9, 10, 11):
        print("prefix lemma, length, pair/primary tests, largest nonnegative excess", n, *prefix_pairs(n))
    fork = run_path(str(ROOT / "ternary-adaptive-fork/check.py"))
    pool = fork["columns"]((7, 10, 3), (2, 5, 2))
    first = "a" * 7 + "b" * 10 + "c" * 3
    pairwise = fork["pair_depth"](first, pool, 12)
    adaptive = fork["exact_depth"](first, pool, 12, 7)
    print("aide full class, columns, pair, adaptive", len(pool), pairwise, adaptive)
    assert (len(pool), pairwise, adaptive) == (1192, 4, 6)

    lift = run_path(str(ROOT / "exchange-seat-c/unbounded-excess/verify.py"))
    for d in (2, 3, 4):
        n = 1 << d
        q = n // 2
        cols = []
        for w in lift["cycles"](d):
            cyclic = w + w
            rows = sorted(range(n), key=lambda i: cyclic[i:i+d])
            binary = "".join("a" if w[i-1] == "a" else "c" for i in rows)
            last = lift["build_column"](binary)
            first, table, _, _ = model["prepare"](last)
            cols.append((last, table))
        pairs = [len(distance(first, a, b, q)) for (_, a), (_, b) in combinations(cols, 2)]
        if pairs:
            assert set(pairs) == {n + 1}
            first_c = first.index("c")
            tail = first_c - 1
            for (_, a), (_, b) in combinations(cols, 2):
                assert len(distance(first, a, b, first_c)) == 2
                assert 1 + len(distance(first, a, b, tail)) == 3
            print("paired lifts with a c start or a tail after one call: exact depths 2, 3;",
                  len(pairs), "pairs")
        cost = next(t for t in range(2 * n) if decide(first, cols, q, t))
        print("bridge order, columns, pair costs, exact identification from zero", d, len(cols),
              sorted(set(pairs)), cost)
        assert cost == {2: 0, 3: 9, 4: 21}[d]


if __name__ == "__main__":
    main()
