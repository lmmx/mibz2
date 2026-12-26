#!/usr/bin/env python3
"""Bound page occupancy on address ranges, with no sampling of other processes."""

import argparse
from collections import Counter
from dataclasses import dataclass
from itertools import product
from pathlib import Path
import re
import sys

import harness
from harness import inputs, local, stage

sys.path.insert(0, str(stage.HERE / "retire"))
from reader import budget

PAGE = 4096
NAMES = "Size Rss Private_Dirty AnonHugePages Swap KernelPageSize MMUPageSize".split()
HEADER = re.compile(r"^([0-9a-f]+)-([0-9a-f]+)\s+[rwx-]{3}[sp] ")
X4, SMALL, X1, DISTINCT = harness.FILES


@dataclass(frozen=True)
class Region:
    """A half-open interval in bytes. The order of resident pages is unknown."""

    lo: int
    hi: int
    rss: int
    dirty: int
    huge: int = 0
    swap: int = 0

    def __post_init__(self):
        """Enforce ordinary nonnegative byte counts, excluding double charging."""
        assert self.lo < self.hi
        assert 0 <= self.dirty <= self.rss <= self.hi - self.lo
        assert 0 <= self.huge <= self.hi - self.lo and self.swap >= 0


@dataclass(frozen=True)
class Mark:
    """The log starts with a fault reading and ends with another after smaps."""

    ptr: int
    size: int
    cap: int
    minor: int
    major: int
    minor_after: int
    major_after: int
    maps: tuple

    def total(self, key):
        """Sum a field only over disjoint mappings."""
        return sum(getattr(m, key) for m in self.maps)


def parse(path):
    """Consume the complete private sample. Paths and absolute addresses are not emitted."""
    rows = path.read_bytes().decode("ascii", "replace").splitlines()
    assert rows and rows[0].startswith("begin " + path.name + " ")
    assert rows[-1].startswith("end " + path.name + " ")
    before = list(map(int, rows[0].split()[2:]))
    after = list(map(int, rows[-1].split()[2:]))
    assert len(before) == 5 and len(after) == 2
    assert all(0 <= b <= a for b, a in zip(before[3:], after, strict=True))
    regions, fields, window = [], {}, None

    def emit():
        if window is not None:
            assert set(fields) == set(NAMES)
            lo, hi = window
            assert fields["Size"] == hi - lo and lo % PAGE == hi % PAGE == 0
            assert fields["KernelPageSize"] == fields["MMUPageSize"] == PAGE
            assert not regions or regions[-1].hi <= lo
            assert all(v % PAGE == 0 for v in fields.values())
            regions.append(
                Region(
                    lo,
                    hi,
                    fields["Rss"],
                    fields["Private_Dirty"],
                    fields["AnonHugePages"],
                    fields["Swap"],
                )
            )

    for row in rows[1:-1]:
        if match := HEADER.match(row):
            emit()
            window = tuple(int(v, 16) for v in match.groups())
            fields.clear()
        else:
            k, rest = row.split(":", 1)
            assert window is not None and k not in fields
            if k in NAMES:
                n, unit = rest.split()
                assert unit == "kB"
                fields[k] = int(n) * 1024
    emit()
    assert regions
    return Mark(*before, *after, tuple(regions))


def ranges(maps, mask, invert=False):
    """For a union of disjoint masks return affected bytes, RSS and dirty intervals."""
    assert all(a < b and (i == 0 or mask[i - 1][1] <= a) for i, (a, b) in enumerate(mask))
    cursor = total = low = high = dl = dh = 0
    for m in maps:
        while cursor < len(mask) and mask[cursor][1] <= m.lo:
            cursor += 1
        i, cut = cursor, 0
        while i < len(mask) and mask[i][0] < m.hi:
            a, b = mask[i]
            cut += min(m.hi, b) - max(m.lo, a)
            i += 1
        length = m.hi - m.lo
        assert 0 <= cut <= length
        d = length - cut if invert else cut
        total += d
        low += max(0, m.rss - (length - d))
        high += min(m.rss, d)
        dl += max(0, m.dirty - (length - d))
        dh += min(m.dirty, d)
    assert 0 <= low <= high <= total and 0 <= dl <= dh <= total
    assert dl <= low and dh <= high
    return total, low, high, dl, dh


def vanished(before, after):
    """Select previously mapped space that is absent in the second sample."""
    return ranges(before.maps, [(m.lo, m.hi) for m in after.maps], True)


def destination(mark, length):
    """Bound the fully covered pages and include partial pages in an outer range."""
    a = mark.ptr
    b = a + length
    assert 0 < length <= mark.size and mark.size <= mark.cap
    core = (a + PAGE - 1) // PAGE * PAGE, b // PAGE * PAGE
    extent = a // PAGE * PAGE, (b + PAGE - 1) // PAGE * PAGE
    assert extent[0] <= core[0] < core[1] <= extent[1]
    inner = ranges(mark.maps, [core])
    outer = ranges(mark.maps, [extent])
    assert inner[0] == core[1] - core[0] and outer[0] == extent[1] - extent[0]
    return inner, outer


def verify(scratch, name, arm, layout, expected, *, samples_dir=None):
    """All nine snapshots must refer to one complete public call and its verification."""
    size, estimate = expected
    path = samples_dir or scratch / "out/resident" / f"{name}-{arm}-{layout}"
    assert {p.name for p in path.iterdir()} == {*harness.TAGS, "log"}
    assert (path / "log").read_text() == f"{name}.bz2 10 eligible {size}\n"
    samples = {tag: parse(path / tag) for tag in harness.TAGS}
    snaps = list(samples.values())
    for a, b in zip(snaps, snaps[1:]):
        assert a.minor_after <= b.minor and a.major_after <= b.major
    assert len({row.ptr for row in snaps[2:-1]}) == 1
    for i, row in enumerate(snaps):
        want = 0 if i in (0, 1, 8) else (estimate if i < 5 else size)
        assert row.size == row.cap == want
    assert estimate >= size
    for row in snaps[2:-1]:
        destination(row, row.size)
    return samples


def values(snapshots):
    """Keep the return boundary, verification and freeing separate."""
    s = snapshots
    start, reserve, epoch, end = (s[t] for t in ("entry", "reserved", "work", "returned"))
    output = end.size
    nominal = (output + PAGE - 1) // PAGE
    faults = end.minor - start.minor
    major = end.major - start.major
    return dict(
        pages=nominal,
        minor=faults,
        excess=faults - nominal,
        major=major,
        entry=start.minor - s["initial"].minor,
        reserve=reserve.minor - start.minor,
        epoch=epoch.minor - reserve.minor,
        after=end.minor - epoch.minor,
        observed=sum(m.minor_after - m.minor for m in s.values()),
        max_huge=max(m.total("huge") for m in s.values()),
        max_swap=max(m.total("swap") for m in s.values()),
    )


def facts(scratch, name):
    """Revalidate source hashes and independently recompute the speculative budget."""
    src = inputs.compressed(stage.ROOT / "corpora", scratch / "guards", scratch / "inputs", name)
    raw = scratch / "inputs" / (name + ".raw")
    manifest = (stage.HERE / "results-S/manifest.txt").read_text().splitlines()
    row = next(line.split() for line in manifest if line.startswith(name + " "))
    for i, path in enumerate((src, raw), 1):
        assert path.stat().st_size == int(row[i]) and inputs.digest(path) == row[i + 2]
    return raw.stat().st_size, budget(scratch, name, src)


def bound_status(low, high, target, at_least):
    """A range crossing the threshold is unresolved, never a positive result."""
    assert low <= high
    if at_least:
        return "met" if low >= target else ("miss" if high < target else "unknown")
    return "met" if high <= target else ("miss" if low > target else "unknown")


def order_status(left, right):
    """Compare two possible intervals without assuming that either endpoint was attained."""
    assert left[1] <= left[2] and right[1] <= right[2]
    return "met" if left[1] > right[2] else ("miss" if left[2] <= right[1] else "unknown")


def report(scratch, names, arms, layouts):
    """Show spans, resident bounds and unadjusted fault counts before applying forecasts."""
    checks = Counter()
    record = {}

    def count(test, ok):
        status = ok if isinstance(ok, str) else ("met" if ok else "miss")
        checks[(test, status)] += 1

    print(
        "faults file arm layout pages minor excess major entry reserve epoch after observed max_huge max_swap"
    )
    print("disappear file arm layout before after bytes rss_lo rss_hi dirty_lo dirty_hi rss_change")
    print("destination file arm layout tag bytes rss_lo rss_hi dirty_lo dirty_hi whole_pages_bytes")
    for name in names:
        size, estimate = facts(scratch, name)
        print("capacity", name, size, estimate)
        if name == X4:
            count("capacity", estimate == 962_315_200)
        for arm, layout in product(arms, layouts):
            key = (name, arm, layout)
            s = verify(scratch, *key, (size, estimate))
            v = values(s)
            print("faults", *key, *v.values())
            count("observer", v["entry"] < 32)
            count("over_pages", v["excess"] > 0)
            count("zero_major", v["major"] == 0)
            losses = {}
            touches = {}
            for a, b in [
                ("work", "carry"),
                ("carry", "shrunk"),
                ("shrunk", "returned"),
                ("verified", "freed"),
            ]:
                losses[b] = vanished(s[a], s[b])
                print("disappear", *key, a, b, *losses[b], s[b].total("rss") - s[a].total("rss"))
            for tag in ("reserved", "work", "shrunk", "returned"):
                mark = s[tag]
                length = estimate if tag == "reserved" else size
                inner, outer = destination(mark, length)
                touches[tag] = inner, outer
                print(
                    "destination",
                    *key,
                    tag,
                    length,
                    inner[1],
                    outer[2],
                    inner[3],
                    outer[4],
                    inner[0],
                )
            count("resident_order", order_status(losses["returned"], losses["carry"]))
            if name == X4:
                if v["max_huge"] == 0:
                    count("x4_minor", 210_000 <= v["minor"] <= 240_000)
                else:
                    checks[("x4_minor", "huge")] += 1
                inside, outside = touches["reserved"]
                count("initial_at_most_MiB", bound_status(inside[1], outside[2], 1 << 20, False))
                core, _ = touches["work"]
                count("whole_dirty", bound_status(core[3], core[4], core[0], True))
                drop = losses["shrunk"]
                count("shrink_120_MB", drop[0] >= 120_000_000)
                count("shrink_at_most_MiB", bound_status(drop[1], drop[2], 1 << 20, False))
                space, lo, hi = losses["returned"][:3]
                count("last_address_x4", 40_000_000 <= space <= 75_000_000)
                count("last_20_MB_x4", bound_status(lo, hi, 20_000_000, True))
            if name == SMALL:
                lo, hi = losses["returned"][1:3]
                count("last_30_MB_prefix", bound_status(lo, hi, 30_000_000, True))
            record[key] = v, losses["returned"]
    for arm, layout in product(arms, layouts):
        match = {name: record[name, arm, layout] for name in names}
        if X4 in match and SMALL in match:
            count("prefix_over_x4", order_status(match[SMALL][1], match[X4][1]))
        if X4 in match and X1 in match:
            count("excess_less_than_double", match[X4][0]["excess"] < 2 * match[X1][0]["excess"])
    for (k, status), n in sorted(checks.items()):
        print("decision", k, status, n)


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("--arms", choices=harness.ARMS, nargs="+", default=harness.ARMS)
    cli.add_argument("--layouts", choices=local.LAYOUTS, nargs="+", default=local.LAYOUTS)
    cli.add_argument("--names", choices=harness.FILES, nargs="+", default=harness.FILES)
    args = cli.parse_args()
    report(args.scratch.resolve(), args.names, args.arms, args.layouts)
