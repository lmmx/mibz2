#!/usr/bin/env python3
"""Rebuild each free-list exchange and the exact initialized length of each vector."""

from collections import Counter
from dataclasses import dataclass
from itertools import product
from pathlib import Path
import sys

from recycle import GRID, local
from regrow import certified, check, growth, inputs, need


@dataclass
class Job:
    """An assignment and the carrier's preceding use, in recorded order."""

    assigned: int
    planner: int
    carrier: int
    previous: int
    incoming: tuple[int, int]
    published: int = -1
    pickup: int = -1
    finisher: int = -1
    returned: int = -1
    outgoing: tuple[int, int] = (0, 0)
    required: int = 0
    filled: int = 0


def publication(fields, job, row, length, capacity):
    """Recompute the expected postcondition from the prior certified plan."""
    assert len(fields) == 12
    assert fields[:6] == [str(row[k]) for k in ("bit", "end", "level", "crc", "len", "route")]
    witness = tuple(map(int, fields[6:]))
    requested = need(row)
    before, available = job.incoming
    if requested:
        assert witness == (before, available, row["tape"] // 2, requested, length, capacity)
        assert length == max(requested, before)
        assert capacity >= available
        assert (capacity > available) == (requested > available)
        job.required = requested
        job.filled = length - before
    else:
        assert length == row["pre"] and not any(witness)
    job.outgoing = (length, capacity)


def verify(rows, width, lines):
    """Check all four transitions against the actual free stack, priority and ownership."""
    workers = min(width, 10)
    assert lines[0] == f"epoch 0 {workers}"
    assert lines[-1] == f"checked {width} {sum(r['len'] for r in rows)}"
    assert len(lines) == len(rows) * 4 + 2
    pending, free, jobs = set(), [], []
    busy = [None] * workers
    front = created = 0
    for seq, line in enumerate(lines[1:-1]):
        f = line.split()
        step, w, i, length, capacity = map(int, f[:5])
        assert 0 <= w < workers and 0 <= i < len(rows) and 0 <= length <= capacity
        assert len(f) == (17 if step == 1 else 5)
        sizes = length, capacity
        if step == 0:
            assert busy[w] is None and i == len(jobs)
            assert front not in pending and i - front < 4 * workers
            if free:
                previous = free.pop()
                older = jobs[previous]
                assert 0 <= older.returned < seq and sizes == older.outgoing
                carrier = older.carrier
            else:
                assert sizes == (0, 0)
                previous = -1
                carrier = created
                created += 1
            busy[w] = (0, i)
            jobs.append(Job(seq, w, carrier, previous, sizes))
        elif step == 1:
            assert busy[w] == (0, i) and i not in pending and i >= front
            j = jobs[i]
            assert j.planner == w and j.published == -1
            publication(f[5:], j, rows[i], length, capacity)
            j.published = seq
            busy[w] = None
            pending.add(i)
        elif step == 2:
            assert busy[w] is None and i == front and i in pending
            j = jobs[i]
            assert j.outgoing == sizes and j.finisher == -1
            pending.remove(i)
            front += 1
            j.pickup, j.finisher = seq, w
            busy[w] = (2, i)
        else:
            assert step == 3 and busy[w] == (2, i)
            j = jobs[i]
            assert j.finisher == w and j.outgoing == sizes and j.returned == -1
            j.returned = seq
            free.append(i)
            busy[w] = None
        assert 0 <= front <= len(jobs) <= front + 4 * workers
    assert not pending and not any(busy) and front == len(rows) == len(jobs)
    assert len(free) == created and sorted(jobs[i].carrier for i in free) == list(range(created))
    assert created <= min(len(rows), 5 * workers)
    assert all(j.assigned < j.published < j.pickup < j.returned for j in jobs)
    if width == 1:
        assert created == 1
        for j, (_, before, b, n, after) in zip(jobs, growth(rows), strict=True):
            assert (j.incoming[0], j.required, j.filled, j.outgoing[0]) == (before, b, n, after)
    return jobs


def trace_path(root, layout, arm, name, width):
    """Path to the one recorded decode for this case."""
    return root / "out" / f"recycle-{layout}-{arm}" / f"{name}-{width}"


def read(root, layout, arm, name, width):
    """Check observed plan data and return the full log in block order."""
    rows = certified(root, name, arm, layout)
    path = trace_path(root, layout, arm, name, width)
    return rows, verify(rows, width, path.read_text().splitlines())


def analyze(rows, jobs):
    """Split the observed extension and fixed-order high-water arithmetic."""
    t = Counter()
    high, other, final = {}, {}, {}
    for r, j in zip(rows, jobs, strict=True):
        t["n"] += 1
        b = j.carrier
        final[b] = j.outgoing[1]
        prior = jobs[j.previous] if j.previous >= 0 else None
        if prior is not None:
            t["recycled"] += 1
            if prior.finisher != j.planner:
                t["reassigned"] += 1
                t["reassigned_bytes"] += j.incoming[0]
        if j.finisher != j.planner:
            t["moved"] += 1
            t["moved_payload"] += check.payload(r)
            t["moved_output"] += r["len"]
            t["moved_program"] += int(j.required > 0)
            t["moved_tape"] += r["tape"]
        if not j.required:
            other[b] = max(other.get(b, 0), j.outgoing[0])
            continue
        t["program"] += 1
        first = b not in high
        high[b] = max(high.get(b, 0), j.required)
        if j.filled:
            t["extensions"] += 1
            t["fill"] += j.filled
            t["first_program" if first else "again"] += j.filled
            if j.incoming[1] >= j.required:
                t["fits"] += j.filled
                t["fit_count"] += 1
            else:
                t["grow"] += j.filled
                t["grow_count"] += 1
            if prior is None:
                t["fresh"] += j.filled
            elif prior.required:
                t["program_before"] += j.filled
            elif j.incoming[0] <= 4096:
                t["short"] += j.filled
                t["short_count"] += 1
                if not first:
                    t["short_again"] += j.filled
            else:
                t["large"] += j.filled
    t["carriers"] = len(final)
    t["program_carriers"] = len(high)
    t["end_cap"] = sum(final.values())
    t["high"] = sum(high.values())
    t["other"] = sum(other.values())
    t["merged"] = sum(max(high.get(b, 0), other.get(b, 0)) for b in final)
    t["extra"] = t["high"] + t["other"] - t["merged"]
    t["avoid"] = t["fill"] - t["high"]
    assert t["n"] == t["carriers"] + t["recycled"] and t["carriers"] > 0
    assert t["fill"] == t["fresh"] + t["short"] + t["large"] + t["program_before"]
    assert t["fill"] == t["grow"] + t["fits"] and t["fill"] > 0
    assert t["fill"] == t["first_program"] + t["again"]
    assert t["fresh"] <= t["first_program"] <= t["high"]
    assert t["short_again"] <= min(t["short"], t["again"])
    assert t["fit_count"] + t["grow_count"] == t["extensions"]
    assert 0 <= t["extra"] <= min(t["other"], t["high"])
    assert 0 <= t["moved_program"] <= t["program"]
    assert sum(bool(r["tape"]) for r in rows) == t["program"]
    return t


COLUMNS = {
    "length": "n program carriers extensions fill fresh short_count short large program_before",
    "history": "program_carriers first_program again short_again",
    "capacity": "grow_count grow fit_count fits end_cap high other merged extra avoid",
    "exchange": "moved moved_program moved_output moved_payload moved_tape recycled reassigned reassigned_bytes",
}


def report(root):
    """Apply every frozen prediction by case and retain the missed ones."""
    results = {}
    verdict = Counter()

    def record(label, key, met):
        verdict[key, "met" if met else "miss"] += 1
        if not met:
            print("miss", label, key)

    for group, cols in COLUMNS.items():
        print(group, "layout arm file request", cols)
    print("share layout arm file request fits short avoid bytes_per_program")
    print("receipt layout arm file request sha256")
    for layout, arm in product(local.LAYOUTS, local.ARMS):
        for item, w in GRID:
            label = f"{layout} {arm} {item} {w}"
            rows, jobs = read(root, layout, arm, item, w)
            t = analyze(rows, jobs)
            results[layout, arm, item, w] = t
            for group, cols in COLUMNS.items():
                print(group, label, *(t[k] for k in cols.split()))
            fit, short, avoid = (t[k] / t["fill"] for k in ("fits", "short", "avoid"))
            per = t["fill"] / t["program"]
            print("share", label, *(f"{x:.7f}" for x in (fit, short, avoid, per)))
            print("receipt", label, inputs.digest(trace_path(root, layout, arm, item, w)))
            if w == 1:
                record(
                    label, "serial", not t["moved"] and not t["reassigned"] and t["carriers"] == 1
                )
                if item == "wikidata-x4":
                    record(label, "serial_fit", fit >= 0.85)
            elif item == "wikidata-x4":
                record(label, "mass", 50000000 <= t["fill"] <= 175000000)
                record(label, "below_serial", t["fill"] < results[layout, arm, item, 1]["fill"])
                record(label, "short_share", short > 0.65)
                record(label, "fit_share", fit > 0.60)
                record(label, "avoid_share", avoid >= 0.75)
                record(label, "stock", t["high"] < 20000000)
                record(label, "move", t["moved"] > 0)
                record(label, "reassign", t["reassigned"] > 0)
            elif item == "held-256":
                x = results[layout, arm, "wikidata-x4", w]
                record(label, "held_less", t["fill"] * x["program"] < x["fill"] * t["program"])
            elif item == "wikidata-distinct":
                record(label, "distinct_per", per < 120000)
    for (name, result), count in sorted(verdict.items()):
        print("decision", name, result, count)
    minimum = min(
        t["avoid"] for (_, _, item, w), t in results.items() if item == "wikidata-x4" and w == 10
    )
    print("complete", len(results), "cases", sum(t["n"] for t in results.values()), "blocks")
    print("ten minimum", minimum, "paper", minimum >= 25000000)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
