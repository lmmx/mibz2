#!/usr/bin/env python3
"""Label existing notifications by predicate. No decoder, timers or new trace collection."""

import argparse
from bisect import bisect_left
from collections import Counter, deque
from itertools import product
from pathlib import Path

import reader
import wakes
from wakes import dispatch, inputs, run


def explore(n, w):
    """Quotient by worker identity. Released workers need not be the next to run."""
    start = (0, 0, 0, 0, 0)
    history = {start: ()}
    todo = deque([start])
    edges = Counter()
    witness = {}
    while todo:
        front, issued, ready, writing, asleep = state = todo.popleft()
        assert 0 <= front <= issued <= n and issued - front <= 4 * w
        span = (1 << issued) - (1 << front)
        assert ready & span == ready and 0 <= writing <= front
        planning = span ^ ready
        free = w - (planning.bit_count() + writing + asleep)
        assert 0 <= free <= w and 0 <= asleep < w
        head = 1 << front
        why = "last" if issued == n else ("full" if issued - front == 4 * w else None)
        assert not asleep or (front < n and not ready & head and why is not None)
        moves = []
        if asleep:
            moves.append(("spurious", front, issued, ready, writing, asleep - 1))
        if front < n and free:
            if ready & head:
                assert asleep == 0
                moves.append(("assign", front + 1, issued, ready ^ head, writing + 1, 0))
            elif why:
                moves.append(("park", front, issued, ready, writing, asleep + 1))
            else:
                moves.append(("take", front, issued + 1, ready, writing, asleep))
        if writing:
            moves.append(("written", front, issued, ready, writing - 1, asleep))
        for i in range(front, issued):
            bit = 1 << i
            if not planning & bit:
                continue
            if i == front:
                if asleep:
                    assert why
                    witness.setdefault(why, (*history[state], "publish-front"))
                else:
                    edges["empty_front"] += 1
                # The shipped notification releases every enrolled waiter.
                moves.append(("publish-front", front, issued, ready | bit, writing, 0))
            else:
                moves.append(("publish-later", front, issued, ready | bit, writing, asleep))
        assert moves or (front == n and not writing and not asleep)
        for action, *fields in moves:
            edges[action] += 1
            nxt = tuple(fields)
            if nxt not in history:
                history[nxt] = (*history[state], action)
                todo.append(nxt)
    assert (n, n, 0, 0, 0) in history
    return len(history), edges, witness


def small():
    """Require a real example at each branch of the original wait predicate."""
    seen, states, cases = Counter(), 0, 0
    examples = {}
    for w in (1, 2, 3):
        for n in range(w, 4 * w + 3):
            size, edges, witness = explore(n, w)
            states += size
            cases += 1
            seen += edges
            for kind, path in witness.items():
                examples.setdefault(kind, (w, n, path))
    assert set(examples) == {"last", "full"}
    print("systems", cases, "states", states)
    print("transitions", *(f"{k}={v}" for k, v in sorted(seen.items()) if k != "empty_front"))
    print("front_publications_without_enrolled", seen["empty_front"])
    for why, (w, n, path) in sorted(examples.items()):
        print("witness", why, w, n, *path)


def envelope(slots, mandatory, window):
    """Possible publication counts for consecutive groups of 1..window assignments."""
    assert slots > 0 and window >= 1 and all(0 <= p < slots for p in mandatory)
    marks = [*sorted(mandatory | {0}), slots]
    low = high = 0
    for i, j in zip(marks, marks[1:]):
        length = j - i
        # Each group has one publication and k subsequent assignments.
        a, b = (length + window) // (window + 1), length // 2
        if a > b:
            return None
        low += a
        high += b
    return low, high


def grammar_test():
    """Compare mandatory-generation arithmetic with all small legal broadcast strings."""
    cases = 0
    for window in (1, 2, 3, 4, 20):
        for slots in range(1, 13):
            valid = []

            def visit(begin, marks):
                if begin == slots:
                    valid.append(marks)
                for k in range(1, min(window, slots - begin - 1) + 1):
                    visit(begin + 1 + k, marks | {begin})

            visit(0, set())
            for mask in range(1 << slots):
                required = {i for i in range(slots) if mask & 1 << i}
                observed = {len(a) for a in valid if required <= a}
                bounds = envelope(slots, required, window)
                assert observed == (
                    set() if bounds is None else set(range(bounds[0], bounds[1] + 1))
                )
                cases += 1
    print("tested_grammars", cases)


def generations(scratch):
    """Include all raced waits. No identification from successful wakes alone."""
    data = [
        x.split()
        for x in (run.HERE / "all.txt").read_text().splitlines()
        if x.startswith("row ") and int(x.split()[3]) >= 10
    ]
    assert len(data) == 12
    print(
        "file layout width arm broadcasts publications waited_generations positive only_races min_gap last_distance min_P max_P"
    )
    for line in data:
        name, layout, req, arm = line[1:5]
        d = scratch / "out/retire" / f"{name}-{layout}-{arm}-{req}"
        assert inputs.digest(d / "events") == line[-1]
        with (d / "events").open() as f:
            events, _ = reader.parse(f)
        leader = events[0].tid
        a = reader.only(
            e
            for e in events
            if e.tid == leader
            and e.ok
            and e.name == "mmap"
            and int(e.parts[1]) == int(line[14])
            and "MAP_ANONYMOUS" in e.args
        )
        b = reader.only(
            e
            for e in events
            if e.tid == leader
            and e.ok
            and e.name == "mremap"
            and e.value == a.value
            and int(e.parts[2]) == int(line[15])
        )
        ops = [e for e in events if a.last < e.first < b.first and e.name == "futex"]
        n = wakes.COUNT[name]
        stats = wakes.census(ops, n, 10)
        addr = reader.only(
            addr
            for addr, count in Counter(e.parts[0] for e in ops if wakes.broadcast(e)).items()
            if count == stats["broadcasts"]
        )
        wait = [e for e in ops if e.parts[0] == addr and e.parts[1] == "FUTEX_WAIT_BITSET_PRIVATE"]
        marks = {int(e.parts[2]) for e in wait}
        returned = {int(e.parts[2]) for e in wait if e.ok}
        assert len(returned) == stats["positive"] and returned <= marks
        slots = stats["broadcasts"]
        order = sorted(marks | {0}) + [slots]
        shortest = min(j - i for i, j in zip(order, order[1:]))
        assert shortest >= 2 and slots - 1 not in marks
        loose = envelope(slots, marks, slots)
        strong = envelope(slots, marks, 40)
        assert loose and strong and loose[0] <= strong[0] <= slots - n <= strong[1] <= loose[1]
        print(
            name,
            layout,
            req,
            arm,
            slots,
            slots - n,
            len(marks),
            len(returned),
            len(marks - returned),
            shortest,
            slots - order[-2],
            *strong,
        )


def replay(jobs, w):
    """Classify a front publication by the prefix that existed before its completion."""
    issued, ends, finished = wakes.timeline(jobs, w)
    n = len(jobs)
    starts = sorted(issued + finished)
    stops = sorted(ends + [t + job[1] for t, job in zip(finished, jobs, strict=True)])
    counts = Counter()
    indices = []
    for i, done in enumerate(ends):
        if i and done <= finished[i - 1]:
            continue
        indices.append(i)
        # All completions at t precede all new assignments at t.
        k = bisect_left(issued, done)
        assert i < k <= min(n, i + 4 * w)
        busy = bisect_left(starts, done) - bisect_left(stops, done)
        assert 1 <= busy <= w
        if k == n:
            counts["last"] += 1
        elif k - i == 4 * w:
            counts["full"] += 1
        else:
            counts["space"] += 1
            assert busy == w
        counts["idle_present"] += busy < w
    assert indices[0] == 0
    assert all(0 < b - a <= 4 * w for a, b in zip(indices, indices[1:] + [n], strict=True))
    assert len(indices) == counts["last"] + counts["full"] + counts["space"]
    return len(indices), counts["last"], counts["full"], counts["idle_present"]


def scale(n, published, kept):
    """Reuse price N's gross and discount. No additive interpretation across cases."""
    b = n + published
    finish = 0.070 * n / b
    extra = 0.070 * (published - kept) / b
    guard = published * 10 / 1e6
    adjusted1 = 0.8359 * finish
    adjusted2 = 0.8359 * (finish + extra - guard)
    print(
        "price_ms",
        f"ceiling={0.410:.3f}",
        f"gross_finish={finish:.7f}",
        f"adj_finish={adjusted1:.7f}",
        f"gross_both={finish + extra:.7f}",
        f"guard={guard:.7f}",
        f"adj_both={adjusted2:.7f}",
        f"guard_break_even_ns={extra * 1e6 / published:.3f}",
    )
    print("forecast_under_0.06_ms", adjusted1 < 0.06, adjusted2 < 0.06)


def prices(scratch):
    """Count predicate exposure for the same 30 timelines as the original census."""
    rows, cm, tbl = dispatch.sources()
    dispatch.read_contract(scratch, rows)
    records = [
        line.split()
        for line in (run.HERE / "wakes.txt").read_text().splitlines()
        if line.startswith("replay ") and line.split()[1] in dispatch.SHAPES
    ]
    assert len(records) == 30
    print("shape copies workers n front last full possible idle_present")
    for shape in dispatch.SHAPES:
        unit = dispatch.prices(rows, cm, tbl, shape)
        for copies, w in product((1, 4), (1, 8, 10)):
            jobs = unit * copies
            n = len(jobs)
            p, last, full, idle = replay(jobs, w)
            row = reader.only(r for r in records if r[1:4] == [shape, str(copies), str(w)])
            assert [int(row[4]), int(row[5]), int(row[-1])] == [n, p, n + p]
            assert 0 <= idle <= last + full <= p and (w > 1 or idle == 0)
            print(shape, copies, w, n, p, last, full, last + full, idle)
            if shape == "priced" and copies == 4 and w == 10:
                print("forecast_under_25", last + full < 25)
                scale(n, p, last + full)


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    args = cli.parse_args()
    small()
    grammar_test()
    generations(args.scratch)
    prices(args.scratch)
