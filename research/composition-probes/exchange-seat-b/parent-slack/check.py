"""Minimum distance for matching charged parents to earlier two-unit slack slots."""
from bisect import bisect_left
from itertools import groupby
from pathlib import Path
from runpy import run_path

MODEL = run_path(str(Path(__file__).resolve().parents[1] / "smart-ltr-periods/check.py"))


def supplies(bits, log):
    m = len(bits)
    records = MODEL["FAMILY"]["ORACLE"](bits)[1]
    offers = set()
    for _, rank, _, _ in log:
        if rank < m:
            lo, hi, target = records[rank]
            offers.update(range(target, min(m, target + hi - lo)))

    def potential(f):
        return 1 if f % 2 else (0 if f + 1 in offers else 2)

    groups = [(f, len(list(group))) for f, group in groupby(log, key=lambda row: row[0])]
    parents, slots = [], []
    for (f, calls), (end, _) in zip(groups, groups[1:]):
        if not 8 <= f < m - 8:
            continue
        length = end - f
        bad = f % 2 and length == 1 and f + 1 not in offers and f + 2 not in offers
        slack = potential(f) - potential(end) + 2 * bad - (4 * calls - 3 * length)
        assert slack >= 0 and slack % 2 == 0
        slots.extend([f] * (slack // 2))
        if bad and f >= 32:
            parents.append((f + 1) // 2)
    return parents, slots


def matched(parents, slots, radius):
    cursor = total = 0
    for parent in parents:
        cursor = bisect_left(slots, parent - radius, lo=cursor)
        last = min(parent + radius, 2 * parent - 2)
        if cursor < len(slots) and slots[cursor] <= last:
            cursor += 1
            total += 1
    return total


def row(n):
    bits, flips = MODEL["pattern"](n, "0", "0")
    _, log = MODEL["read"](bits, trace=True)
    parents, slots = supplies(bits, log)
    demand = len(parents)
    lo, hi = -1, len(bits)
    assert matched(parents, slots, hi) == demand
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if matched(parents, slots, mid) == demand:
            hi = mid
        else:
            lo = mid
    falls = sum(a > b for a, b in zip(bits, bits[1:]))
    assert falls < len(bits) / 4
    return (n, len(flips), falls, demand, hi, demand - matched(parents, slots, 3),
            demand - matched(parents, slots, 8), len(log))


if __name__ == "__main__":
    print("rows joins falls charges min-radius unpaid-at-3 unpaid-at-8 total-calls")
    for order in (9, 11, 13, 15, 17):
        print(*row(2 ** order))
