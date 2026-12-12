"""Readiness at a completion vs the next ordered take. See WAKE.md."""

import csv
import hashlib
import heapq
import sys
from bisect import bisect_left, bisect_right
from collections import defaultdict
from itertools import accumulate, product
from pathlib import Path
from statistics import median

from matched import _replay
from reserve import OUTCOME, PIN, TRACES, Cost, _check, _digest, inputs, prices, schedule

LIMIT = 219 * 4096 + 1


def reader(s, d, r, sizes, wake):
    """Only the simulation needs event lists. Admission uses four existing scalars."""
    issue = read = extra = observed = 0
    finish, takes = [], []
    free = [0] * 8
    for j, scan in enumerate(s):
        while True:
            first = bisect_right(takes, issue)
            ahead = j - first
            live = range(first, j)
            ready = [i for i in live if finish[i] <= issue]
            total = sum(sizes[i] for i in ready)
            used = ahead - len(ready) + total // LIMIT
            explicit = sum(finish[i] > issue or sizes[i] >= LIMIT for i in live)
            _check(used == explicit <= 8 and ahead <= 16)
            observed += 1
            if used < 8 and ahead < 16:
                break
            # No tag can come back before an ordered take. Only an
            # unfinished small block can refund a permission before then.
            event = takes[first]
            if wake and ahead < 16:
                for i in live:
                    if sizes[i] < LIMIT and issue < finish[i] < event:
                        event = finish[i]
                extra += event < takes[first]
            _check(event > issue)
            issue = event
        issue += scan
        end = max(issue, free[0]) + d[j]
        heapq.heapreplace(free, end)
        finish.append(end)
        take = max(read, end)
        takes.append(take)
        read = take + r[j]
    return takes, extra, observed


def rounding(s, d, r, sizes, wake):
    """Independent event check. Round only after the last failed observation."""
    latest, takes = [], []
    workers = [0] * 8
    issued = read = extra = 0
    for j, size in enumerate(sizes):
        tag = takes[-16] if j >= 16 else 0
        space = min(latest) if j >= 8 else 0
        ready = max(tag, space)
        if issued < ready:
            ceiling = takes[bisect_left(takes, ready)]
            if wake and ceiling > ready:
                extra += 1
            issued = ready if wake else ceiling
        issued += s[j]
        workers.sort()
        workers[0] = max(issued, workers[0]) + d[j]
        take = max(read, workers[0])
        takes.append(take)
        read = take + r[j]
        latest = sorted([*latest, take if size >= LIMIT else workers[0]])[-8:]
    return takes, extra


def audit(s, d, r, sizes):
    large = [int(n >= LIMIT) for n in sizes]
    pref = list(accumulate(large, initial=0))
    a, _ = _replay(s, d, r, pref, [1 - x for x in large])
    w, extra, n = reader(s, d, r, sizes, True)
    t, _, m = reader(s, d, r, sizes, False)
    _check(rounding(s, d, r, sizes, True) == (w, extra))
    _check(rounding(s, d, r, sizes, False) == (t, 0))
    count = None
    for name, model in (("count", None), ("scanned", a), ("completed", w)):
        check, _ = schedule(
            s, d, r, [0] * len(s), large, {}, 8, name, fifo=True, cap=Cost(16, 0, 8)
        )
        if model is None:
            count = check
        else:
            _check(check == model)
    _check(all(u <= v <= y <= z for u, v, y, z in zip(a, w, t, count, strict=True)))
    return (count[-1], a[-1], w[-1], t[-1]), extra, n + m


def run(path, extents):
    _check((path / "commit.txt").read_text().strip() == PIN)
    _check(_digest(path / "outcome.txt") == OUTCOME)
    raw = b"".join(f.read_bytes() for f in sorted(path.glob("*.gz")))
    _check(hashlib.sha256(raw).hexdigest() == TRACES)
    _, pages, _ = inputs(extents)
    with extents.open() as f:
        census = list(csv.DictReader(f)) * 4
    sizes = [int(row["bytes"]) for row in census]
    _check(len(sizes) == 1724)
    for row, size, p in zip(census, sizes, pages, strict=True):
        _check((size >= LIMIT) == (int(row["syms"]) > 1024) == (p == 220))
        _check(1 <= size <= 1183 or 898817 <= size <= 900000)
    _check(16 * max(900000 - LIMIT, 1183) < LIMIT)
    for word in product((1, 900000), repeat=6):
        if 900000 in word:
            for delay in (1, 80):
                audit([1, 3, 1] * 16, [delay, 9, 5, 2] * 12, [2, 3] * 24, word * 8)
    prior = {}
    with Path(__file__).with_name("matched.tsv").open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            prior[row["cell"], int(row["round"])] = row["count8"], row["A"]
    panels = defaultdict(list)
    print("cell round Count Scan Wake Take Take-Wake Wake-Scan extra observations".replace(" ", "\t"))
    for cell in ("C8", "T8", "C32", "T32"):
        for rnd in range(13, 17):
            s, d, r, _ = prices(path / f"{rnd}-{cell}.gz", int(cell[1:]))
            times, extra, n = audit(s, d, r, sizes)
            _, a, w, t = times
            panels[cell].append((t - w, w - a, extra))
            fields = [f"{v / 1e6:.6f}" for v in (*times, t - w, w - a)]
            # MATCHED includes final service after the last take.
            full = tuple(f"{(v + r[-1]) / 1e6:.6f}" for v in times[:2])
            _check(full == prior[cell, rnd])
            print(cell, rnd, *fields, extra, n, sep="\t")
    for cell, rows in panels.items():
        delay, lag, signals = map(median, zip(*rows, strict=True))
        print(cell, delay / 1e6, lag / 1e6, signals, file=sys.stderr)
    qualifies = any(
        all(sum(sign * x[0] >= 5_000_000 for x in panels[c]) >= 3 for c in ("C8", "C32"))
        for sign in (1, -1)
    )
    print("prioritise" if qualifies else "stop", file=sys.stderr)


if __name__ == "__main__":
    run(*map(Path, sys.argv[1:]))
