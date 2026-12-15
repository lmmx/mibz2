"""Extract the event service inputs of WAKE from D's unchanged marks, using integers."""

from pathlib import Path
from collections import defaultdict
import sys
import csv
import gzip
import hashlib
from decimal import Decimal

CENSUS = "0e366731a0000a78d3a999017d7e45d94b165cb6bc2d09c0072eabb6ed949f34"
RECEIPT = "ad184b5bc363ae627a384d3855dbcf61efd41f1500c3c3819a0065d2f79dc560"
OUTCOME = "0f69b957a64979fd352268dd07ca877d8079c5f94465fae853a8156df1e321b3"
TRACE = "f9cf3468b8c46ce0a9b0e9e8f2cc361ea83fac07c4de25e63fd31135edb31ec5"


def price(path, sizes, width):
    # Match release-envelope/cuts.py. Scanner includes work within the slot,
    # outside the interval actually waiting on Input.
    slot = []
    request = []
    wait = None
    marks = defaultdict(dict)
    with gzip.open(path, "rt") as f:
        for line in f:
            _, kind, index, stamp, *_ = line.split()
            i, t = int(index), int(stamp)
            if kind == "SlotGot":
                slot.append(t)
            elif kind == "ReadWait":
                request.append(t)
            elif kind == "InputWait":
                assert wait is None
                wait = t
            elif kind in ("InputGot", "InputEnd"):
                slot[-1] += t - wait
                wait = None
            elif kind in ("Issued", "DecodeStart", "DecodeEnd", "Taken"):
                assert i not in marks[kind]
                marks[kind][i] = t
    assert len(slot) == len(request) == len(sizes) + 1 and wait is None
    for i, b in enumerate(sizes):
        a, x, y, v = (
            marks[k][i] for k in ("Issued", "DecodeStart", "DecodeEnd", "Taken")
        )
        assert slot[i] <= a <= x <= y <= v and request[i] <= v <= request[i + 1]
        if i:
            assert marks["Issued"][i - 1] <= slot[i]
        if i >= width:
            assert marks["Taken"][i - width] <= slot[i]
        assert 1 <= b <= 1183 or 898817 <= b <= 900000
        yield a - slot[i], y - x, request[i + 1] - v, int(b >= 897025)


def read(run, extent, wake):
    assert hashlib.sha256(extent.read_bytes()).hexdigest() == CENSUS
    assert hashlib.sha256((run / "outcome.txt").read_bytes()).hexdigest() == OUTCOME
    assert (
        hashlib.sha256(
            b"".join(p.read_bytes() for p in sorted(run.glob("*.gz")))
        ).hexdigest()
        == TRACE
    )
    with extent.open() as f:
        rows = list(csv.DictReader(f))
        assert all((int(r["syms"]) <= 1024) == (int(r["bytes"]) < 897025) for r in rows)
        sizes = [int(r["bytes"]) for r in rows] * 4
    assert len(sizes) == 1724
    seen = set()
    with wake.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            cell = r["cell"]
            rn = int(r["round"])
            assert (cell, rn) not in seen
            seen.add((cell, rn))

            def ns(name):
                return int(Decimal(r[name]) * 10**6)

            yield (
                (cell, rn, len(sizes), ns("Wake"), ns("Take"), int(r["extra"])),
                list(price(run / f"{rn}-{cell}.gz", sizes, int(cell[1:]))),
            )
    assert seen == {(x, r) for x in ("C8", "T8", "C32", "T32") for r in range(13, 17)}


if __name__ == "__main__":
    for attr, rows in read(*map(Path, sys.argv[1:])):
        print(*attr)
        for row in rows:
            print(*row)
