#!/usr/bin/env python3
"""Find stalling fronts by interval endpoints and by a second walk of the queue."""

from collections import Counter
from dataclasses import dataclass
from itertools import product
from pathlib import Path
import sys

import replay as r
from regrow import check, inputs
import dispatch

PHASES = ("finish", "plan", "early", "late", "drain")
SUMMARY = "count vacant seen sole sole_seen vacant_program peak_free peak_seen peak_pending peak_bytes".split()
LAST = "active_plan active_finish free pending payload".split()


@dataclass
class Task:
    """The four mutex-ordered transitions for one block."""

    assigned: int
    planner: int
    published: int
    pickup: int
    finisher: int
    returned: int


def formula(jobs, window):
    """One interval at most per missing front. Keys are the states AFTER transitions."""
    intervals = {}
    n = len(jobs)
    for i, j in enumerate(jobs):
        ready = min(n, i + window)
        begin = max(jobs[i - 1].pickup if i else -1, jobs[ready - 1].assigned)
        end = j.published
        if begin < end:
            intervals[i] = ("early" if ready < n else "late", begin, end)
    return intervals


def ordered(jobs):
    """Reconstruct the mutex order with the role of each event."""
    order = [None] * (len(jobs) * 4)
    for i, j in enumerate(jobs):
        assert 0 <= j.assigned < j.published < j.pickup < j.returned < len(order)
        for kind, seq in enumerate((j.assigned, j.published, j.pickup, j.returned)):
            assert order[seq] is None
            order[seq] = (kind, i, j.planner if kind < 2 else j.finisher)
    return order


def walk(jobs, d, window, amount):
    """Take decisions using only current state. No future event affects a transition."""
    n = len(jobs)
    next_job = front = payload = 0
    live = {}
    ready = set()
    seen = set()
    states = Counter()
    blocks = {}
    checkpoints = {}
    peak = 0
    last_publication = max(j.published for j in jobs)
    for e, (kind, i, w) in enumerate(ordered(jobs)):
        assert 0 <= w < d
        seen.add(w)
        if kind in (0, 2):
            assert w not in live
            live[w] = (kind, i)
            if kind == 0:
                assert i == next_job < n and front not in ready and i - front < window
                next_job += 1
            else:
                assert i == front
                ready.remove(i)
                payload -= amount[i]
                front += 1
        else:
            assert live.pop(w) == (kind - 1, i)
            if kind == 1:
                assert front <= i < next_job and i not in ready
                payload += amount[i]
                ready.add(i)
        q = next_job - front
        assert 0 <= q <= window and payload >= 0
        peak = max(peak, q)
        # Published but unassigned jobs are exactly the unpicked jobs not planning.
        plans = q - len(ready)
        writes = len(live) - plans
        assert plans >= 0 and writes >= 0
        snapshot = (plans, writes, d - len(live), len(ready), payload)
        if e == jobs[-1].assigned:
            checkpoints["at_last_issue"] = snapshot
        if e == last_publication - 1:
            assert next_job == n and plans == 1
            checkpoints["before_last_publish"] = snapshot
        if e == jobs[-1].pickup:
            assert not plans and not ready and writes >= 1
            checkpoints["at_last_pickup"] = snapshot
        if e == 4 * n - 1:
            assert not live and not ready and front == n and payload == 0
            break
        if front == n:
            states["drain"] += 1
        elif front in ready:
            states["finish"] += 1
        elif next_job < n and q < window:
            states["plan"] += 1
        else:
            tag = "late" if next_job == n else "early"
            states[tag] += 1
            assert (0, front) in live.values()
            if front not in blocks:
                blocks[front] = (tag, e, e, 0, 0, 0, 0)
            old, begin, end, v, s, p, b = blocks[front]
            free = d - len(live)
            seen_free = len(seen) - len(live)
            assert tag == old and end == e and v <= free < d
            assert s <= seen_free <= free and p <= len(ready) and b <= payload
            blocks[front] = (tag, begin, e + 1, free, seen_free, len(ready), payload)
    assert sum(states.values()) == 4 * n - 1
    assert len(checkpoints) == 3
    assert states["drain"] == checkpoints["at_last_pickup"][1]
    assert {i: t[:3] for i, t in blocks.items()} == formula(jobs, window)
    for k in ("early", "late"):
        assert sum(end - begin for tag, begin, end, *_ in blocks.values() if tag == k) == states[k]
    return states, blocks, checkpoints, peak


def summarize(blocks, rows, d, tag):
    """Count fronts with a blocked worker and different witnesses separately."""
    totals = Counter()
    for i, (phase, begin, end, free, seen, pending, payload) in blocks.items():
        if tag != phase:
            continue
        totals["count"] += 1
        totals["vacant"] += int(free > 0)
        totals["seen"] += int(seen > 0)
        totals["sole"] += int(free == d - 1)
        totals["sole_seen"] += int(seen == d - 1)
        totals["vacant_program"] += int(free > 0 and rows[i]["route"] == "program")
        for key, x in zip(SUMMARY[-4:], (free, seen, pending, payload), strict=True):
            totals[key] = max(totals[key], x)
        assert 1 <= end - begin and free - seen >= 0
    assert totals["sole_seen"] <= totals["sole"] and totals["seen"] <= totals["vacant"]
    assert totals["peak_pending"] < 4 * d and totals["peak_free"] < d
    return totals


def cases(root):
    """Reuse only the full set of accepted, published order receipts."""
    dispatch.sources()
    files = set((Path(__file__).parent / "replay.txt").read_text().splitlines())
    for layout, arm in product(r.local.LAYOUTS, r.local.ARMS):
        for name, width in r.GRID:
            label = f"{layout} {arm} {name} {width}"
            digest = inputs.digest(r.trace_path(root, layout, arm, name, width))
            assert f"receipt {label} {digest}" in files
            rows, jobs = r.read(root, layout, arm, name, width)
            yield label, min(width, 10), rows, jobs


def main(root):
    """Apply the frozen gates without assigning duration to any observed state."""
    print("states layout arm file request peak", *PHASES)
    print("fronts layout arm file request phase", *SUMMARY)
    print("checkpoint layout arm file request point", *LAST)
    rows_out = []
    count = 0
    for label, d, rows, jobs in cases(root):
        count += 1
        mass = list(map(check.payload, rows))
        states, blocks, marks, peak = walk(jobs, d, 4 * d, mass)
        print("states", label, peak, *(states[k] for k in PHASES))
        values = []
        for tag in ("early", "late"):
            values.append(summarize(blocks, rows, d, tag))
            print("fronts", label, tag, *(values[-1][k] for k in SUMMARY))
        for k, a in marks.items():
            print("checkpoint", label, k, *a)
        early, late = values
        if d == 1:
            assert not early["count"] and not late["vacant"] and late["count"] == 1
        if label.split()[2] == "wikidata-x4" and d > 1:
            rows_out.append(
                dict(
                    early_seen=early["seen"] > 0,
                    early_sole=early["sole"] > 0,
                    sparse=20 * early["vacant"] < len(jobs),
                    held=not early["vacant"] or early["peak_bytes"] > 1000000,
                    late=late["vacant"] > 0,
                    finish=marks["at_last_pickup"][1] >= 2,
                )
            )
    assert count == 52 and len(rows_out) == 12
    for k, limit in dict(early_seen=6, early_sole=2, sparse=12, held=12, late=8, finish=6).items():
        hits = sum(row[k] for row in rows_out)
        print("condition", k, hits, limit, "met" if hits >= limit else "miss")


if __name__ == "__main__":
    assert __debug__
    main(Path(sys.argv[1]))
