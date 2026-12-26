#!/usr/bin/env python3
"""Check broadcast identities in existing traces. Replay and enumerate the same queue."""

import argparse
from collections import Counter
from functools import lru_cache
import heapq
from itertools import product
from pathlib import Path

import reader
from reader import inputs, run
import dispatch

WAKE_LIMIT = 2**31 - 1
WORKERS = 10
COUNT = {run.X4: 1724, run.PREFIX: 256}


def limits(n, workers):
    """Each front that admits new plans can account for at most one full window."""
    assert n >= 1 and workers >= 1
    return n + (n + 4 * workers - 1) // (4 * workers), n + n


def small(n, w):
    """Explore every attainable broadcast count under arbitrary successful completions."""

    @lru_cache(None)
    def search(front, issued, pending, writing):
        # [0, front) assigned for finish, [front, issued) planned or planning.
        assert 0 <= front <= issued <= n and issued - front <= 4 * w
        assert 0 <= writing <= front
        span = (1 << issued) - (1 << front)
        assert pending & span == pending
        planning = span ^ pending
        busy = writing + planning.bit_count()
        assert 0 <= busy <= w
        if front == n and busy == 0:
            return frozenset([0])

        moves = []
        if busy < w:
            head = 1 << front
            if pending & head:
                moves.append((1, front + 1, issued, pending ^ head, writing + 1))
            elif issued < n and issued - front < 4 * w:
                moves.append((0, front, issued + 1, pending, writing))
        if writing:
            moves.append((0, front, issued, pending, writing - 1))
        for i in range(front, issued):
            if planning & 1 << i:
                moves.append((int(i == front), front, issued, pending | 1 << i, writing))
        assert moves
        return frozenset(v + inc for inc, *state in moves for v in search(*state))

    counts = search(0, 0, 0, 0)
    low, high = limits(n, w)
    assert low <= min(counts) <= max(counts) == high
    if w == 1:
        assert counts == {2 * n}
    return search.cache_info().currsize, min(counts), max(counts), len(counts)


def timeline(jobs, w):
    """Verify the assignment times against dispatch.py's batched completion convention."""
    trial = dispatch.replay(jobs, w)
    free = [0] * w
    n = len(jobs)
    issued, ends, finished = [], [], []
    last = 0
    while len(finished) < n:
        start = max(last, free[0])
        f, k = len(finished), len(issued)
        if k < n and k - f < 4 * w and (f == k or start < ends[f]):
            stop = start + jobs[k][0]
            issued.append(start)
            ends.append(stop)
        else:
            start = max(start, ends[f])
            stop = start + jobs[f][1]
            finished.append(start)
        last = start
        heapq.heapreplace(free, stop)
    assert len(ends) == n
    dispatch.check(
        jobs,
        w,
        issued,
        finished,
        issued[-1],
        max(ends),
        max(free),
        [trial.early, trial.plans, trial.drains],
        sum(r[2] for r in jobs),
    )
    return issued, ends, finished


def simulate(jobs, w):
    """Count front publications in a verified timeline."""
    _, ends, finished = timeline(jobs, w)
    n = len(ends)
    # The previous finish already issued when this plan publishes.
    front = sum(t > prev for t, prev in zip(ends, [-1, *finished[:-1]], strict=True))
    low, high = limits(n, w)
    assert low <= n + front <= high and (w > 1 or front == n)
    return front


def offline(scratch):
    """Validate the count envelope independently of any syscall attribution."""
    cases = states = 0
    for w in range(1, 4):
        for n in range(1, 4 * w + 3):
            visited, least, most, distinct = small(n, w)
            cases += 1
            states += visited
            if n == 4 * w + 2:
                print("example", w, n, visited, least, most, distinct)
    print("enumerated", cases, states)
    rows, cm, tbl = dispatch.sources()
    dispatch.read_contract(scratch, rows)
    print("replay shape copies workers n front fraction total")
    for shape in dispatch.SHAPES:
        unit = dispatch.prices(rows, cm, tbl, shape)
        for times, w in product((1, 4), (1, 8, 10)):
            jobs = unit * times
            m = simulate(jobs, w)
            n = len(jobs)
            print("replay", shape, times, w, n, m, f"{m / n:.6f}", n + m)
            if shape == "priced" and times == 4 and w == 10:
                print("replay_forecast", "met" if 5 * n <= 100 * m <= 70 * n else "miss")


def broadcast(e):
    """Recognize the pinned Linux wake-all operation, including its full count."""
    return e.parts[1] == "FUTEX_WAKE_PRIVATE" and int(e.parts[2]) == WAKE_LIMIT


def census(es, n, workers):
    """Admit one address. Match returning waits to the increment that woke them."""
    futex = [e for e in es if e.name == "futex"]
    wake_count = Counter(e.parts[0] for e in futex if broadcast(e))
    low, high = limits(n, workers)
    address = reader.only(a for a, k in wake_count.items() if k >= low)
    assert low <= wake_count[address] <= high
    same = [e for e in futex if e.parts[0] == address]
    wakes = [e for e in same if broadcast(e)]
    waits = [e for e in same if e.parts[1] == "FUTEX_WAIT_BITSET_PRIVATE"]
    assert len(same) == len(wakes) + len(waits)
    assert all(e.ok and 0 <= e.value < workers for e in wakes)
    assert all(a.last < b.first for a, b in zip(wakes, wakes[1:]))
    counted = Counter()
    races = 0
    for e in waits:
        k = int(e.parts[2])
        assert 0 <= k < len(wakes)
        if e.ok:
            assert e.value == 0
            counted[k] += 1
        else:
            assert e.result.startswith("-1 EAGAIN ")
            races += 1
    assert [counted[i] for i in range(len(wakes))] == [e.value for e in wakes]
    positive = sum(e.value > 0 for e in wakes)
    zero = len(wakes) - positive
    assert sum(counted.values()) + races == len(waits)
    return dict(
        broadcasts=len(wakes),
        front=len(wakes) - n,
        zero=zero,
        positive=positive,
        successful=sum(counted.values()),
        races=races,
        maximum=max(e.value for e in wakes),
    )


def recorded(scratch):
    """Re-open only the pre-existing direct cell hashes, without invoking a decoder."""
    rows = [
        x.split()
        for x in (run.HERE / "all.txt").read_text().splitlines()
        if x.startswith("row ") and int(x.split()[3]) >= 10
    ]
    keys = {
        (name, layout, str(w), arm)
        for (name, w), layout, arm in product(run.CASES, run.local.LAYOUTS, run.ARMS)
        if w >= 10
    }
    assert len(rows) == len(keys) == 12
    assert {tuple(line[1:5]) for line in rows} == keys
    capacities = {}
    for name in COUNT:
        src, raw, hashes = run.files(scratch, name)
        assert [inputs.digest(src), inputs.digest(raw)] == hashes
        capacities[name] = reader.budget(scratch, name, src)
    tests = 0
    print(
        "file layout request arm broadcasts front zero positive successful races maximum zero_fraction"
    )
    for line in rows:
        name, layout, req, arm = line[1:5]
        cap = capacities[name]
        verified, digest = reader.decode(scratch, name, layout, arm, int(req), cap)
        assert [*map(str, verified.values()), digest] == line[5:]
        path = scratch / "out/retire" / f"{name}-{layout}-{arm}-{req}" / "events"
        assert inputs.digest(path) == digest
        with path.open() as f:
            events, _ = reader.parse(f)
        who = events[0].tid
        a = reader.only(
            e
            for e in events
            if e.name == "mmap"
            and e.tid == who
            and e.ok
            and int(e.parts[1]) == verified["mapped"]
            and "MAP_ANONYMOUS" in e.args
        )
        b = reader.only(
            e
            for e in events
            if e.name == "mremap"
            and e.tid == who
            and e.ok
            and e.value == a.value
            and int(e.parts[2]) == verified["shrunk"]
        )
        stats = census([e for e in events if a.last < e.first < b.first], COUNT[name], WORKERS)
        zero = stats["zero"] / stats["broadcasts"]
        tests += int(zero >= 0.9)
        print(name, layout, req, arm, *stats.values(), f"{zero:.6f}")
    print("at_least_90_percent", tests, len(rows))


def scale():
    """Show inverse sensitivity in microseconds per broadcast without choosing a price."""
    for name, n in COUNT.items():
        print("bounds", name, n, "queue_locks", 4 * n + WORKERS, *limits(n, WORKERS))
    for ms in [0.3, 125.7675 - 83.8800784]:
        for num in limits(COUNT[run.X4], WORKERS):
            print(
                "us_per_call",
                f"gap_ms={ms:.7f}",
                num,
                f"serial={1000 * ms / num:.6f}",
                f"shared={WORKERS * 1000 * ms / num:.6f}",
            )


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("scratch", type=Path)
    cli.add_argument("phase", choices=["all", "model", "traces"], default="all", nargs="?")
    args = cli.parse_args()
    if args.phase in ("all", "model"):
        scale()
        offline(args.scratch)
    if args.phase in ("all", "traces"):
        recorded(args.scratch)
