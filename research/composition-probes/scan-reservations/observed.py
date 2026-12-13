"""Unchanged recorded slot intervals. No replay and no assumed speedup."""

import gzip
import hashlib
import sys
from collections import defaultdict
from pathlib import Path

from reserve import OUTCOME, PIN, TRACES, _check, _digest, inputs


def watch(path, pages, w):
    times = defaultdict(dict)
    waits = []
    with gzip.open(path, "rt") as f:
        for line in f:
            _, event, i, t, *_ = line.split()
            if event == "SlotWait":
                waits.append(int(t))
            if event in ("Issued", "DecodeEnd", "Ready", "Taken"):
                _check(int(i) not in times[event])
                times[event][int(i)] = int(t)
    n = len(pages)
    _check(len(waits) == n + 1 and waits == sorted(waits))
    issued, decoded, ready, taken = (times[k] for k in ("Issued", "DecodeEnd", "Ready", "Taken"))
    for clock in (issued, decoded, ready, taken):
        _check(set(clock) == set(range(n)))
    full = known = during = gap = late = 0
    for j in range(n):
        _check(waits[j] <= issued[j] <= decoded[j] <= ready[j])
        _check(waits[j] <= issued[j] <= taken[j])
        if j:
            _check(issued[j - 1] <= waits[j] and taken[j - 1] <= taken[j])
        late += ready[j] > taken[j]
        if j < w or waits[j] >= taken[j - w]:
            continue
        if j > w:
            _check(taken[j - w - 1] <= waits[j])
        full += 1
        end = taken[j - w]
        first = min((ready[i] for i in range(j - w, j) if pages[i] == 1), default=end)
        if first <= waits[j]:
            known += 1
        elif first < end:
            during += 1
            gap += end - first
    return full, known, during, f"{gap / 1e6:.6f}", late


def main(path, extents):
    _check((path / "commit.txt").read_text().strip() == PIN)
    _check(_digest(path / "outcome.txt") == OUTCOME)
    raw = b"".join(f.read_bytes() for f in sorted(path.glob("*.gz")))
    _check(hashlib.sha256(raw).hexdigest() == TRACES)
    _, pages, _ = inputs(extents)
    print("cell round full known during gap_ms late".replace(" ", "\t"))
    for cell in ("C8", "T8", "C32", "T32"):
        for rnd in range(13, 17):
            print(cell, rnd, *watch(path / f"{rnd}-{cell}.gz", pages, int(cell[1:])), sep="\t")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
