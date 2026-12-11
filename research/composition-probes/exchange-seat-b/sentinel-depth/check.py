"""Check singleton-gap comparisons and exact costs after enumerating b."""

from collections import Counter, defaultdict
from itertools import combinations, product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
UP = run_path(str(PROBES / "exchange-seat-a/singleton-c/census.py"))


def offers(first, record):
    low, high, start = record
    successor = high if high < len(first) and first[high] == first[low] else first.index(first[low])
    return {successor, *range(start, start + high - low)}


def after_b(first, records):
    return set().union(*(offers(first, records[q]) for q, ch in enumerate(first) if ch == "b"))


def game(first, pool, eligible, budget):
    return UP["decide"](first, pool, min(eligible), budget, starts=tuple(eligible))


def within_two(first, pool, eligible):
    """At d >= 1 each branch of the first a comparison has at most one further bit."""
    if len(pool) <= 1:
        return True
    a = first.count("a")
    bpos = {i for i, ch in enumerate(pool[0][0]) if ch == "b"}
    holes = [i for i in range(len(first)) if i not in bpos]
    candidates = {holes.index(last.index("c")): records for last, records in pool}
    for q in sorted(rank for rank in eligible if rank < a):
        succeeds = True
        for before in (False, True):
            branch = [i for i in candidates if (i <= q) == before]
            if not branch:
                continue
            record = candidates[branch[0]][q]
            assert all(candidates[i][q] == record for i in branch)
            new = eligible | offers(first, record)
            assert len(first) - 1 not in new
            if len(branch) > 2 or (len(branch) == 2 and
                    not any(min(branch) <= rank < max(branch) for rank in new)):
                succeeds = False
        if succeeds:
            return True
    return False


def cycles(word):
    perm = sorted(range(len(word)), key=word.__getitem__)
    unseen = set(range(len(word)))
    lengths = []
    while unseen:
        q = min(unseen)
        length = 0
        while q in unseen:
            unseen.remove(q)
            q = perm[q]
            length += 1
        lengths.append(length)
    return lengths


def check_family(prefix, m, t, cost, expected):
    skeleton = prefix + "ba" * (m - 1) + "baa"
    pool = []
    for i in range(m - 1):
        z = len(prefix) + 2 * i + 1
        word = skeleton[:z] + "c" + skeleton[z + 1:]
        data = UP["prepare"](word)
        if data:
            first, records, counts, _ = data
            assert counts["b"] == counts["a"] + 1
            pool.append((word, records))
    assert [((last.index("c") - len(prefix) - 1) // 2) for last, _ in pool] == expected
    eligible = after_b(first, pool[0][1])
    assert all(after_b(first, records) == eligible for _, records in pool)
    a = first.count("a")
    assert not {a - 2, a - 1} & eligible
    assert not within_two(first, pool, eligible)
    assert not game(first, pool, eligible, cost - 1)
    assert game(first, pool, eligible, cost)
    for pair in combinations(pool, 2):
        assert not game(first, pair, eligible, cost - 2)
        assert game(first, pair, eligible, cost - 1)

    # All members make the same prefix-revealing reads. Verify the legal
    # route to c and, independently, the comparisons that resolve each pair.
    for last, records in pool:
        live = eligible.copy()
        for q in ((0,) if cost == 3 else (0, t)):
            assert q in live
            live |= offers(first, records[q])
        assert a - 1 in live
        live |= offers(first, records[a - 1])
        assert len(first) - 1 in live
        assert records[-1][2] == last.index("c")
    return len(skeleton)


def census(n):
    groups = defaultdict(list)
    for bits in product("ab", repeat=n - 2):
        if "b" not in bits:
            continue
        last = UP["bwt"]("".join(bits) + "ac")
        ka, kb, _ = UP["runs"](last)
        if kb != ka + 1:
            continue
        bpos = tuple(q for q, ch in enumerate(last) if ch == "b")
        a = n - len(bpos) - 1
        if bpos[-1] < a:
            continue
        tail_start = a - (n - 1 - bpos[-1])
        if any(tail_start <= q < a for q in bpos):
            continue
        first, records, _, _ = UP["prepare"](last)
        groups[first, bpos].append((last, records))
    counts = Counter()
    for (first, _), pool in groups.items():
        eligible = after_b(first, pool[0][1])
        predicted = within_two(first, pool, eligible)
        assert predicted == game(first, pool, eligible, 2)
        counts["groups"] += 1
        counts["multiple"] += len(pool) > 1
        counts["fails"] += not predicted
    return counts


if __name__ == "__main__":
    print("Three-call family: i = 0,...,6, cycles on reduced 17-rank permutation")
    print([cycles("ba" * i + "bc" + "ba" * (6 - i) + "baa") for i in range(7)])
    for t in (8, 16, 24, 32, 40, 48):
        rows = check_family("b" * t + "a" * t, 8, t, 3, [0, 2, 4, 6])
        print(f"t={t:2}, n={rows:3}: all six pairs cost 2, full group costs 3")
    print("Four-call family: i = 0,...,11, cycles at t = 15")
    base = "b" * 15 + "a" * 15 + "b" + "a" * 15
    print([cycles(base + "ba" * i + "bc" + "ba" * (11 - i) + "baa") for i in range(12)])
    for t in (15, 27, 39, 51, 63, 75):
        rows = check_family("b" * t + "a" * t + "b" + "a" * t, 13, t, 4, [3, 5, 7, 9])
        print(f"t={t:2}, n={rows:3}: all six pairs cost 3, full group costs 4")
    for n in (8, 10, 12, 14, 16, 18):
        c = census(n)
        print(f"n={n:2}: criterion agrees on {c['groups']} groups, "
              f"{c['multiple']} nontrivial, {c['fails']} fail two calls")
