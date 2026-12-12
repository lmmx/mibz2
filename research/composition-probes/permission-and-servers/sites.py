"""Can a scanner's local finish change service order? See PLAN.md."""

from bisect import bisect_left, bisect_right
from collections import defaultdict
import csv
import hashlib
from heapq import heapreplace
from itertools import product
from pathlib import Path
from statistics import median
import sys

ROOT = Path(__file__).resolve().parents[2]
WAKE = ROOT / "composition-probes/scan-reservations"
sys.path.insert(0, str(WAKE))
from wake import LIMIT, PIN, OUTCOME, TRACES, _digest, inputs, prices  # noqa: E402

POLICIES = ("Wake", "Take", "Local", "Both")


def schedule(jobs, workers, permits, mode, rate=1):
    """Earliest common grant, then round to an observable event if asleep."""
    acts = mode in ("Local", "Both")
    signal = mode in ("Wake", "Both")
    staff = [0] * workers
    returns = [0] * permits
    now = read = 0
    takes, rows = [], []
    for scan, service, reader, size, short in jobs:
        grant = max(returns[0], takes[-16] if len(takes) >= 16 else 0)
        if now < grant:
            now = grant if signal else takes[bisect_left(takes, grant)]
        issue = now + scan

        # Before attaching this job, would another issue be blocked?
        full_tags = len(takes) >= 15 and takes[-15] > issue
        due = sum(t > issue for t in returns) == permits - 1
        local = acts and short and (full_tags or due)
        if local:
            start = issue
            end = now = start + service * rate
        else:
            start = max(issue, staff[0])
            end = start + service
            heapreplace(staff, end)
            now = issue
        take = max(read, end)
        read = take + reader
        takes.append(take)
        heapreplace(returns, take if size >= LIMIT else end)
        rows.append((issue, start, end, take, local))
    return rows


def verify(jobs, workers, permits, mode, rate, rows):
    """Replay from the actual live ring. No heap or grant dates."""
    free = [0] * workers
    t = read = 0
    takes = []
    for i, (scan, work, turn, size, short) in enumerate(jobs):
        def occupied(at):
            first = bisect_right(takes, at)
            live = range(first, i)
            ready = [j for j in live if rows[j][2] <= at]
            used = i - first - len(ready) + sum(jobs[j][3] for j in ready) // LIMIT
            assert used == sum(jobs[j][3] >= LIMIT or rows[j][2] > at for j in live)
            assert used <= permits and i - first <= 16
            return first, used

        while True:
            first, used = occupied(t)
            if used < permits and i - first < 16:
                break
            after = takes[first]
            if mode in ("Wake", "Both"):
                for j in range(first, i):
                    if t < rows[j][2] < after:
                        after = rows[j][2]
            assert after > t
            t = after
        t += scan
        first, used = occupied(t)
        local = mode in ("Local", "Both") and short and (used + 1 == permits or i - first == 15)
        if local:
            starts, ends = t, t + rate * work
        else:
            w = free.index(min(free))
            starts = max(t, free[w])
            free[w] = ends = starts + work
        take = max(read, ends)
        read = take + turn
        takes.append(take)
        assert rows[i] == (t, starts, ends, take, local), (i, mode, permits, workers)
        if local:
            t = ends


def trace(jobs, workers, permits, mode, rate=1):
    rows = schedule(jobs, workers, permits, mode, rate)
    verify(jobs, workers, permits, mode, rate, rows)
    if permits <= workers:
        assert all(start == issue for issue, start, *_ in rows)
    return rows


def contrasts(jobs, workers, permits):
    tables = {mode: trace(jobs, workers, permits, mode) for mode in POLICIES}
    w, t, l, b = (tables[m][-1][3] for m in POLICIES)
    if workers >= permits:
        assert l >= w and b >= w
    return tables, (l - w, t - l, b - w, l - b)


def census(root, ext):
    assert (root / "commit.txt").read_text().strip() == PIN
    assert _digest(root / "outcome.txt") == OUTCOME
    raw = b"".join(p.read_bytes() for p in sorted(root.glob("*.gz")))
    assert hashlib.sha256(raw).hexdigest() == TRACES
    _, pages, _ = inputs(ext)
    with ext.open() as f:
        data = list(csv.DictReader(f)) * 4
    sizes = [int(x["bytes"]) for x in data]
    short = [int(x["syms"]) <= 1024 for x in data]
    assert len(data) == 1724 and sum(short) == 792
    assert all((n < LIMIT) == small == (p == 1) for n, small, p in zip(sizes, short, pages))
    assert max(n % LIMIT for n in sizes) * 16 < LIMIT
    return sizes, short


def prior():
    estimates = {}
    with (WAKE / "wake.tsv").open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            key = row["cell"], int(row["round"])
            estimates[key] = [round(float(row[m]) * 1e6) for m in ("Wake", "Take")]
    rows = (ROOT / "foundations/occasion/site_check.txt").read_text().splitlines()
    header = rows[0].split()
    for line in rows[1:]:
        row = dict(zip(header, line.split(), strict=True))
        if row["round"] != "median":
            estimates[row["cell"], int(row["round"])].append(int(row["local"]))
    assert len(estimates) == 16 and all(len(e) == 3 for e in estimates.values())
    return estimates


def table(root, ext):
    baseline = prior()
    sizes, short = census(root, ext)
    out = defaultdict(list)
    print("cell round workers permissions mode local_rate last_take_ns local_count"
          " local_ns worker_waits wait_ns max_wait_ns", sep="", end="\n")
    for cell, rnd in baseline:
        s, d, r, _ = prices(root / f"{rnd}-{cell}.gz", int(cell[1:]))
        jobs = list(zip(s, d, r, sizes, short, strict=True))
        for k, p in product(range(6, 9), range(6, 11)):
            tables, costs = contrasts(jobs, k, p)
            markers = []
            for mode in POLICIES:
                for rate in ((1, 2, 4) if k == 7 and mode in ("Local", "Both") else (1,)):
                    runs = tables[mode] if rate == 1 else trace(jobs, k, p, mode, rate)
                    waits = [a - t for t, a, *_ in runs if a > t]
                    local = [b - a for _, a, b, _, own in runs if own]
                    print(cell, rnd, k, p, mode, rate, runs[-1][3], len(local), sum(local),
                          len(waits), sum(waits), max(waits, default=0))
                    if mode == "Wake" and rate == 1:
                        markers.extend([len(waits), sum(waits)])
                    if mode == "Local" and rate == 1:
                        markers.extend([len(local), sum(local)])
            if (k, p) == (8, 8):
                assert [tables[m][-1][3] for m in ("Wake", "Take")] + [costs[0]] == baseline[cell, rnd]
            out[cell, k, p].append([*costs, *markers])
    print("cell k p Local-Wake Take-Local Both-Wake Local-Both W_waits W_total"
          " L_count L_work pass/4   (ns, medians)", file=sys.stderr)
    for (cell, k, p), values in out.items():
        assert len(values) == 4
        print(cell, k, p, *map(median, zip(*values, strict=True)), passed(values), file=sys.stderr)
    ok = all(passed(out[c, 7, 8]) >= 3 for c in ("C8", "C32"))
    print("qualify for physical comparison" if ok else "stop", file=sys.stderr)


def passed(values):
    return sum(local_wake < 5_000_000 <= take_local for local_wake, take_local, *_ in values)


if __name__ == "__main__":
    table(*map(Path, sys.argv[1:]))
