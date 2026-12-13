"""What b enumeration and legal a-rank probes reveal about a single c."""

from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
UPSTREAM = run_path(str(PROBES / "exchange-seat-a/singleton-c/census.py"))
PREPARE = UPSTREAM["prepare"]


def gaps(holes):
    """Consecutive non-b intervals and the ordinal of each first hole."""
    intervals = []
    for ordinal, position in enumerate(holes):
        if ordinal == 0 or holes[ordinal - 1] + 1 != position:
            intervals.append((position, position + 1, ordinal))
        else:
            u, _, h = intervals[-1]
            intervals[-1] = (u, position + 1, h)
    return intervals


def inspect_gap(interval, rank, record):
    u, v, h = interval
    assert h <= rank < h + v - u - 1
    low, high, target = record
    assert low <= rank < high and u <= target < target + high - low <= v
    if (target, target + high - low) == (u, v):
        assert low in (h - 1, h)
        return "before" if low == h - 1 else "after"
    if target == u:
        return target + high - low
    assert target + high - low == v
    return target - 1


def class_for(n, bpos, ka):
    pool = []
    for z in range(n):
        if z in bpos:
            continue
        last = "".join("b" if j in bpos else "c" if j == z else "a" for j in range(n))
        if UPSTREAM["runs"](last)[0] == ka:
            data = PREPARE(last)
            if data:
                pool.append((z, data[1]))
    return pool


def check_families():
    for n in range(8, 53):
        a = n - 3
        pool = class_for(n, {0, a}, 3)
        assert [z for z, _ in pool] == [z for z in range(2, a - 1) if z % 2 == a % 2]
        for z, records in pool:
            assert records[0] == (0, z - 1, 1)
    print("Stretched family: exact candidate sets and rank-0 replies at lengths 8 through 52.")

    for t in range(3, 49, 3):
        bpos = set(range(t)) | {2 * t, 2 * t + 3}
        pool = dict(class_for(2 * t + 6, bpos, 3))
        z1, z2 = 2 * t + 1, 2 * t + 4
        assert z1 in pool and z2 in pool
        assert all(pool[z1][q] == pool[z2][q] == (0, t, t) for q in range(t))
        for z, records in pool.items():
            first = inspect_gap((t, 2 * t, 0), 0, records[0])
            if isinstance(first, int):
                assert first == z
                continue
            assert first == "after" and records[0][1] == t
            second = inspect_gap((2 * t + 1, 2 * t + 3, t), t, records[t])
            if second == "after":
                second = 2 * t + 4
            assert second == z
    print("Two-call obstruction: both columns valid and strategy correct on full groups at t=3,6,...,48.")


def census(n):
    groups = defaultdict(list)
    for bits in product("ab", repeat=n - 2):
        if "b" not in bits:
            continue
        last = UPSTREAM["bwt"]("".join(bits) + "ac")
        assert last[-1] == "a"
        bpos = tuple(i for i, c in enumerate(last) if c == "b")
        a = n - len(bpos) - 1
        if bpos[-1] >= a:
            groups[bpos, UPSTREAM["runs"](last)[0]].append((last, PREPARE(last)[1]))

    counts = Counter()
    for (bpos, ka), pool in groups.items():
        a = n - len(bpos) - 1
        offered = [q for q in bpos if q < a]
        if all(any(q >= a - last[bpos[-1] + 1:].count("a") for q in offered) for last, _ in pool):
            continue
        holes = [i for i in range(n) if i not in bpos]
        intervals = gaps(holes)
        parity = sum(z - i for i, z in enumerate(holes)) % 2
        counts["groups"] += 1
        for last, records in pool:
            z = last.index("c")
            assert holes.index(z) % 2 == parity
            for u, v, h in intervals:
                if u <= z < v:
                    change = -1 if v - u == 1 else int(u < z < v - 1)
                    assert ka == len(intervals) + change
                expected = "before" if z < u else "after" if z >= v else z
                for rank in range(h, h + v - u - 1):
                    assert inspect_gap((u, v, h), rank, records[rank]) == expected
                    counts["gap checks"] += 1
        if len(pool) == 1:
            counts["zero"] += 1
        elif any(len({r[q] for _, r in pool}) == len(pool) for q in offered):
            counts["one"] += 1
        else:
            counts["two or more"] += 1
            signatures = {tuple(r[q] for q in offered) for _, r in pool}
            if len(signatures) < len(pool):
                counts["static collision"] += 1
    assert counts["groups"] == sum(counts[k] for k in ("zero", "one", "two or more"))
    return counts


if __name__ == "__main__":
    check_families()
    print(" n   groups    zero     one    >=2   static collision    gap checks")
    for size in (8, 10, 12, 14, 16, 18):
        result = census(size)
        print(f"{size:2} {result['groups']:8} {result['zero']:7} {result['one']:7} "
              f"{result['two or more']:6} {result['static collision']:18} {result['gap checks']:13}")
