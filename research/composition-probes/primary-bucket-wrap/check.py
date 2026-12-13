"""Exact record-call comparisons for one extra primary-bucket tail offer."""
from collections import defaultdict
from functools import cache
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[1]
lift = run_path(str(PROBES / "exchange-seat-c/unbounded-excess/verify.py"))
prepare = lift["prepare"]
decide = lift["decide"]


def coordinate_depth(vectors):
    """Minimum worst-case depth when any single bit may be read."""
    width = len(vectors[0])
    ones = [sum(1 << i for i, row in enumerate(vectors) if row[j])
            for j in range(width)]

    @cache
    def affordable(pool, calls):
        size = pool.bit_count()
        if size <= 1:
            return True
        if size > 2**calls:
            return False
        choices = []
        for one in ones:
            left = pool & one
            left_size = left.bit_count()
            largest = max(left_size, size - left_size)
            if largest < size and largest <= 2**(calls - 1):
                choices.append((largest, left))
        for _, left in sorted(choices):
            if affordable(left, calls - 1) and affordable(pool ^ left, calls - 1):
                return True
        return False

    population = (1 << len(vectors)) - 1
    return next(k for k in range(width + 1) if affordable(population, k))


def after_primary(first, columns, q, budget, wrap):
    """Debit the forced primary call, then solve each actual reply branch."""
    if len(columns) <= 1:
        return True
    if budget < 1:
        return False
    groups = defaultdict(list)
    for last, records in columns:
        groups[records[q]].append((last, records))
    for record, group in groups.items():
        eligible, _ = lift["after_reply"](first, record, {q}, set())
        if wrap:
            eligible.add(first.rindex(first[q]))
        # decide may repeat the known primary reply, which adds no new offer.
        if not decide(first, group, q, budget - 1, starts=eligible):
            return False
    return True


def two_bucket_reconstruction(first, records, q):
    """Read primary and tail, then use offered c and a starts on the lifts."""
    eligible = {q}
    covered = set()
    calls = 0

    def query(x):
        nonlocal eligible, covered, calls
        assert x in eligible - covered
        record = records[x]
        eligible, covered = lift["after_reply"](first, record, eligible, covered)
        calls += 1
        return record

    query(q)
    tail = first.rindex(first[q])
    eligible.add(tail)
    query(tail)
    last = ["b"] * len(first)
    for letter in "ca":
        x = first.index(letter)
        while x < len(first) and first[x] == letter:
            lo, hi, source = query(x)
            last[source:source + hi - lo] = [letter] * (hi - lo)
            x = hi
    return "".join(last), calls


def check_lifts(order):
    m = 2**(order - 1)
    M = 2 * m
    pool = []
    vectors = []
    for word in lift["cycles"](order):
        doubled = word + word
        rows = sorted(range(M), key=lambda r: doubled[r:r + order])
        binary = "".join("a" if word[r - 1] == "a" else "c" for r in rows)
        last = lift["build_column"](binary)
        first, records, _ = lift["fast_ternary_primitive_and_records"](last)
        replay, calls = two_bucket_reconstruction(first, records, m)
        assert replay == last and calls == M + 2
        c_start = len(first) - M
        assert records[m] == (m, m + 1, m + 1)
        assert records[c_start - 1] == (c_start - M, c_start, c_start)
        vector = tuple(binary[2*j] == "c" for j in range(m))
        for j in range(1, m):
            c_index = 2*j if vector[j] else 2*j + 1
            gap = m + c_index * (c_index + 3) // 2
            assert records[c_start + m + j] == (c_start + m + j, c_start + m + j + 1, gap)
        vectors.append(vector)
        if order <= 4:
            pool.append((last, records))
    assert len(vectors) == len(set(vectors)) == 2**(m - order)
    depth = coordinate_depth(vectors)
    if order <= 4:
        for wrap, exact in [(False, M + depth), (True, 2 + depth)]:
            assert not after_primary(first, pool, m, exact - 1, wrap)
            assert after_primary(first, pool, m, exact, wrap)
    print(order, len(vectors), len(first), depth, M + depth, 2 + depth, calls, flush=True)


def explicit_class(words, counts, primary, expected):
    pool = []
    for last in words:
        first, records, runs, _ = prepare(last)
        pool.append((last, records))
        assert tuple(runs[c] for c in "abc") == counts
    depths = tuple(next(k for k in range(sum(counts) + 1)
                        if after_primary(first, pool, primary, k, wrap))
                   for wrap in (False, True))
    assert depths == expected
    print("explicit class", first, "q", primary, "budget", sum(counts) - max(counts),
          "forward", depths[0], "wrap", depths[1])


def off_family():
    explicit_class(("bbaaaabccabb", "bbaaaabccbba", "bbaaaaccbabb",
                    "bbaabccaaabb", "bbaabccbbaaa", "bbccaabaaabb"),
                   (2, 3, 1), 5, (4, 3))
    explicit_class(("babaacaaaaca", "babaacaacaaa", "bacaaaaabaca",
                    "bacaacaabaaa", "bacabaaaaaca", "cabaabaaaaca"),
                   (4, 2, 2), 0, (5, 5))


if __name__ == "__main__":
    print("order columns rows coordinate_depth forward after_first_wrap two_bucket_replay")
    for d in (3, 4, 5):
        check_lifts(d)
    off_family()
