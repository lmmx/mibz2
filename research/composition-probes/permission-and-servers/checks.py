"""After the screen, verify the one-spare-permission boundary."""

from itertools import product
from pathlib import Path
import sys
from sites import LIMIT, POLICIES, census, prices, trace


def big(scan, cost):
    return scan, cost, 1, LIMIT, False


def tiny(cost=1):
    return 1, cost, 1, 1, True


def margin(jobs):
    to_big = None
    gaps = []
    for scan, service, *_, short in reversed(jobs):
        if short and to_big is not None:
            gaps.append(to_big - service)
            to_big += scan
        if not short:
            to_big = scan
    return min(gaps, default=0)


def witnesses():
    for h in (20, 100, 1_000_000):
        # One surplus permission. The blocked small issue can use an extra site.
        a = [big(1, h)] * 7 + [tiny(), big(h, 1)]
        assert margin(a) > 0
        for m in POLICIES:
            expected = h + 10 if m in ("Local", "Both") else 2 * h + 2
            assert trace(a, 7, 8, m)[-1][3] == expected
        # Two surplus permissions. The small job misses the local trigger.
        b = [big(1, h)] + [big(1, 12)] * 6 + [tiny(), big(2, 4), big(h, 1)]
        assert margin(b) == 1
        for m in POLICIES:
            expected = h + 16 if m in ("Both", "Wake") else 2 * h + 2
            assert trace(b, 7, 9, m)[-1][3] == expected
        print("H", h, "one spare saves", h - 8, "two spare loses", h - 14)


def check(jobs, k, p, factor):
    local = trace(jobs, k, p, "Local", factor)
    both = trace(jobs, k, p, "Both", factor)
    assert local == both
    for (issue, start, _, _, here), job in zip(local, jobs, strict=True):
        if job[-1] and not here:
            assert issue == start


def run(root, ext):
    witnesses()
    n = 0
    for parts in product((tiny(), big(1, 1), big(2, 12)), repeat=6):
        for staff in (1, 2):
            for permits in range(1, staff + 2):
                check(parts, staff, permits, 2)
                n += 1
    print("short cases", n)
    # Also force the tag limit with a very late first result.
    long = [big(1, 1000)] + [tiny()] * 33 + [big(2, 3)]
    check(long, 2, 3, 4)
    assert trace(long, 2, 3, "Both", 4)[16][0] >= 1002
    print("tag limit checked")
    sizes, short = census(root, ext)
    gaps = []
    panels = 0
    for cell, rnd in product(("C8", "T8", "C32", "T32"), range(13, 17)):
        s, d, r, _ = prices(root / f"{rnd}-{cell}.gz", int(cell[1:]))
        jobs = list(zip(s, d, r, sizes, short, strict=True))
        gaps.append(margin(jobs))
        for staff in (6, 7, 8):
            for permits in range(6, staff + 2):
                for factor in ((1, 2, 4) if staff == 7 else (1,)):
                    check(jobs, staff, permits, factor)
                    panels += 1
    assert min(gaps) == 87_239 and panels == 240
    print("min gap ns", min(gaps), "pairs with all events identical", panels)


if __name__ == "__main__":
    run(*map(Path, sys.argv[1:]))
