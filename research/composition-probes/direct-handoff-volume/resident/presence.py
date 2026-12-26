#!/usr/bin/env python3
"""Compare each extent's private page masks with its own earlier map sample."""

import argparse
from collections import Counter
from dataclasses import dataclass
from itertools import product
from pathlib import Path

import account
from account import PAGE, harness, local

LIVE = harness.TAGS[2:-1]


@dataclass(frozen=True)
class Extent:
    """Counts are pages. Shared boundary pages belong to the payload."""

    payload: int
    excess: int
    present: int
    excess_present: int
    swapped: int

    @property
    def total_present(self):
        """Number present anywhere in this allocation."""
        return self.present + self.excess_present


def partition(mark, payload, flags):
    """Reconcile per VMA so errors in adjacent maps cannot cancel."""
    assert 0 < payload <= mark.size <= mark.cap
    assert all(b in (0, 1, 2) for b in flags)
    addr = mark.ptr
    first = addr // PAGE
    last = (addr + mark.size - 1) // PAGE + 1
    stop = (addr + payload - 1) // PAGE + 1 - first
    n = last - first
    assert n == len(flags) and 1 <= stop <= n
    cursor = first
    for m in mark.maps:
        assert m.lo % PAGE == m.hi % PAGE == m.rss % PAGE == m.swap % PAGE == 0
        a, b = max(first, m.lo // PAGE), min(last, m.hi // PAGE)
        if a >= b:
            continue
        assert cursor == a, "hole or overlap"
        segment = flags[a - first : b - first]
        other = (m.hi - m.lo) // PAGE - (b - a)
        unseen_resident = m.rss // PAGE - segment.count(2)
        unseen_swapped = m.swap // PAGE - segment.count(1)
        assert min(unseen_resident, unseen_swapped) >= 0, "flags exceed map totals"
        assert unseen_resident + unseen_swapped <= other, "unexplained map totals"
        cursor = b
    assert cursor == last
    return Extent(stop, n - stop, flags.count(2, 0, stop), flags.count(2, stop), flags.count(1))


def shrink(before, after, part):
    """Intersect disappeared space with the wholly surplus pages of the Vec."""
    assert before.ptr == after.ptr and before.size >= after.size
    lost = account.vanished(before, after)[0] // PAGE
    lo = (before.ptr // PAGE + part.payload) * PAGE
    hi = lo + part.excess * PAGE
    remains = account.ranges(after.maps, [(lo, hi)])[0] // PAGE if lo < hi else 0
    gone = part.excess - remains
    assert 0 <= gone <= lost
    return lost, gone, lost - gone


def inspect(scratch, key, expected):
    """An output must match the original length, byte oracle and calculated budget."""
    job = scratch / "out/presence" / "-".join(key)
    assert {p.name for p in job.iterdir()} == {"samples", *LIVE}
    marks = account.verify(scratch, *key, expected, samples_dir=job / "samples")
    records = {}
    for tag in LIVE:
        mark = marks[tag]
        entry = partition(mark, expected[0], (job / tag).read_bytes())
        records[tag] = entry
        print(
            "live",
            *key,
            tag,
            entry.payload,
            entry.excess,
            entry.present,
            entry.excess_present,
            entry.swapped,
        )
    before, after = marks["carry"], marks["shrunk"]
    lost = shrink(before, after, records["carry"])
    print("shrink", *key, records["carry"].excess, *lost)
    return records, lost


def report(scratch, names, arms, layouts):
    """Use the original forecasts, with a separate zero prediction for ×4 tails."""
    count = Counter()

    def check(claim, ok):
        count[(claim, "met" if ok else "miss")] += 1

    print("live input arm layout tag payload surplus payload_present surplus_present swapped")
    print("shrink input arm layout surplus lost lost_in_surplus lost_elsewhere")
    for name in names:
        expected = account.facts(scratch, name)
        for arm, layout in product(arms, layouts):
            s, lost = inspect(scratch, (name, arm, layout), expected)
            check("initial", s["reserved"].total_present <= 16)
            for tag in LIVE:
                v = s[tag]
                check("no_swap", v.swapped == 0)
                if tag != "reserved":
                    check("full_payload", v.present == v.payload)
                if tag in ("reserved", "work", "carry"):
                    check("small_tail", v.excess_present <= 4)
                    if name == account.X4:
                        check("zero_tail_x4", v.excess_present == 0)
                else:
                    assert v.excess == v.excess_present == 0
            check("no_more_tail", s["carry"].excess_present <= s["work"].excess_present)
            check("unchanged_payload", s["work"].present == s["shrunk"].present)
            if name == account.X4:
                check("extent_x4", abs(lost[0] - s["carry"].excess) <= 1)
    for (claim, status), n in sorted(count.items()):
        print("decision", claim, status, n)


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("--arms", choices=harness.ARMS, nargs="+", default=harness.ARMS)
    cli.add_argument("--layouts", choices=local.LAYOUTS, nargs="+", default=local.LAYOUTS)
    cli.add_argument("--names", choices=harness.FILES, nargs="+", default=harness.FILES)
    args = cli.parse_args()
    report(args.scratch.resolve(), args.names, args.arms, args.layouts)
