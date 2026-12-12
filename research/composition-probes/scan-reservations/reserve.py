"""When should a scanner settle its reservation? See PLAN.md."""

import csv
import gzip
import hashlib
import heapq
import sys
from collections import defaultdict, deque
from pathlib import Path
from statistics import median
from typing import NamedTuple

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "release-envelope"))
import cuts  # noqa: E402

PIN = "5e3463ed3c05f139a480bd7fcece23754974214d"
CENSUS = "683ced45ff891f178463cfc46077303416e90c311cb93786c8fed341307fc608"
EXTENTS = "0e366731a0000a78d3a999017d7e45d94b165cb6bc2d09c0072eabb6ed949f34"
TRACES = "f9cf3468b8c46ce0a9b0e9e8f2cc361ea83fac07c4de25e63fd31135edb31ec5"
OUTCOME = "0f69b957a64979fd352268dd07ca877d8079c5f94465fae853a8156df1e321b3"
POLICIES = ("count", "twice", "advance", "scanned", "completed", "unsplit", "grouped")


class Cost(NamedTuple):
    """Separate limits in descriptors, symbol pages and output pages."""

    tags: int
    syms: int
    out: int


class Loan(NamedTuple):
    """Reserve the whole entry until take, with a possible earlier output rebate."""

    take: float
    cost: Cost
    finish: float
    rebate: int


def _check(ok):
    if not ok:
        raise ValueError("invalid input or infeasible schedule")


def _digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _pages(n):
    return (n + 4095) // 4096


def inputs(extents):
    """Reconcile the separately decoded census, grouping and price classification."""
    census = HERE.parent / "pool-output-writeback-bounds" / "blocks_x4.tsv"
    _check(_digest(census) == CENSUS and _digest(extents) == EXTENTS)
    with census.open() as f:
        data = list(csv.DictReader(f, delimiter="\t"))
    with extents.open() as f:
        rows = [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f)]
    _check(len(rows) == 431 and len(data) == 1724)
    x, y, starts = [], [], []
    for i, (r, c) in enumerate(zip(rows * 4, data, strict=True)):
        _check(r["id"] == i % 431 and int(c["block"]) == i)
        _check(int(c["decoded"]) == r["bytes"] and int(c["syms_bytes"]) == 2 * r["syms"])
        x.append(_pages(2 * r["syms"]))
        y.append(_pages(r["bytes"]))
        _check(y[-1] == (1 if x[-1] == 1 else 220) == (220 if r["large"] else 1))
        if r["large"] or i % 431 == 0 or r["stream"] != rows[i % 431 - 1]["stream"]:
            starts.append(i)
    ends = starts[1:] + [len(data)]
    groups = dict(zip(starts, ends, strict=True))
    _check(len(groups) == 244 * 4 and sum(j - i == 2 for i, j in groups.items()) == 187 * 4)
    for i, j in groups.items():
        size = sum(int(c["decoded"]) for c in data[i:j])
        _check(1 <= j - i <= 2 and (size == 900000 if y[i] == 220 else j - i == 1))
    return x, y, groups


def prices(path, width):
    """Use the previous schedule's exact service definition and actual takes."""
    timeline = defaultdict(list)
    with gzip.open(path, "rt") as f:
        for line in f:
            thread, kind, idx, ns, *_ = line.split()
            timeline[thread].append((int(ns), kind, int(idx)))
    child = {"timeline": [{"marks": v} for v in timeline.values()]}
    s, d, r, requests = cuts.prices(child, width)
    return s, d, r, [a - b for a, b in zip(requests, r, strict=True)]


def budget(x, y, w):
    """Size each payload stock at its own peak, even if reached at different times."""

    def peak(v):
        return max(sum(v[i : i + w]) for i in range(len(v) - w + 1))

    return Cost(2 * w, peak(x), peak(y))


def admit(start, active, request, cap):
    """First instant when earlier takes and rebates leave room for the request."""
    while True:
        while active and active[0].take <= start:
            active.popleft()
        tags, syms, out = request
        end = active[0].take if active else None
        for loan in active:
            tags += loan.cost.tags
            syms += loan.cost.syms
            out += loan.cost.out
            if loan.finish <= start:
                out -= loan.rebate
            elif loan.rebate:
                end = min(end, loan.finish)
        if tags <= cap.tags and syms <= cap.syms and out <= cap.out:
            return start, tags
        if end is None:
            raise ValueError("request exceeds total allowance")
        start = end


def schedule(s, d, r, x, y, groups, w, policy, *, fifo, workers=8, cap=None):
    """Produce either componentwise lower endpoints or a feasible FIFO witness."""
    _check(len(s) == len(d) == len(r) == len(x) == len(y) and policy in POLICIES)
    if cap is None:
        cap = budget(x, y, w)
    if policy == "count":
        cap = cap._replace(tags=w)
    if policy == "twice":
        cap = budget(x, y, min(2 * w, len(x)))
        cap = cap._replace(tags=2 * w)
    full = Cost(1, max(x), max(y))
    active = deque()
    free = [0] * workers
    issue = read = prefix = intercept = peak = 0
    taken = []
    for i in range(len(s)):
        begin = i in groups if policy == "grouped" else True
        if begin:
            j = groups[i] if policy == "grouped" else i + 1
            exact = Cost(j - i, sum(x[i:j]), sum(y[i:j]))
            req = full if policy in ("scanned", "completed", "unsplit") else exact
            issue, tags = admit(issue, active, req, cap)
            peak = max(peak, tags)
        issue += s[i]
        if fifo:
            finish = max(issue, free[0]) + d[i]
            heapq.heapreplace(free, finish)
            take = max(finish, read)
        else:
            finish = issue + d[i]
            intercept = max(intercept, issue - prefix)
            prefix += d[i] / workers
            take = max(finish, intercept + prefix, read)
        taken.append(take)
        read = take + r[i]
        if i + 1 == j:
            if policy in ("completed", "unsplit"):
                final = exact._replace(out=full.out)
                rebate = full.out - exact.out if policy == "completed" else 0
            else:
                final, rebate = exact, 0
            active.append(Loan(take, final, finish, rebate))
    return taken, peak


def run(path, extents):
    """Check every trace, compare bound pairs and emit the complete schedule table."""
    _check(
        (path / "commit.txt").read_text().strip() == PIN
        and _digest(path / "outcome.txt") == OUTCOME
    )
    _check(
        hashlib.sha256(b"".join(f.read_bytes() for f in sorted(path.glob("*.gz")))).hexdigest()
        == TRACES
    )
    x, y, groups = inputs(extents)
    contrasts = defaultdict(list)
    print(
        "cell",
        "round",
        "policy",
        "lower_ms",
        "fifo_ms",
        "max_tags_lower",
        "max_tags_fifo",
        sep="\t",
    )
    for cell in ("C8", "T8", "C32", "T32"):
        w = int(cell[1:])
        print(cell, budget(x, y, w), file=sys.stderr)
        for rnd in range(13, 17):
            s, d, r, actual = prices(path / f"{rnd}-{cell}.gz", w)
            print(
                cell, rnd, "scan_ms", sum(s) / 1e6, "workers_ms_div8", sum(d) / 8e6, file=sys.stderr
            )
            bounds = {}
            for policy in POLICIES:
                (lo, k), (hi, m) = [
                    schedule(s, d, r, x, y, groups, w, policy, fifo=b) for b in (False, True)
                ]
                _check(all(a <= b for a, b in zip(lo, hi, strict=True)))
                if policy == "count":
                    _check(all(a <= b for a, b in zip(lo, actual, strict=True)))
                if policy in ("count", "twice"):
                    u, v = cuts.schedule(s, d, r, w if policy == "count" else 2 * w)
                    _check(
                        u == [t + q for t, q in zip(lo, r, strict=True)]
                        and v == [t + q for t, q in zip(hi, r, strict=True)]
                    )
                bounds[policy] = lo[-1] + r[-1], hi[-1] + r[-1]
                print(
                    cell, rnd, policy, *(f"{t / 1e6:.6f}" for t in bounds[policy]), k, m, sep="\t"
                )
            for a, b in (
                ("count", "completed"),
                ("completed", "scanned"),
                ("scanned", "advance"),
                ("unsplit", "completed"),
                ("grouped", "advance"),
                ("count", "twice"),
            ):
                contrasts[cell, a, b].append(
                    ((bounds[a][0] - bounds[b][1]) / 1e6, (bounds[a][1] - bounds[b][0]) / 1e6)
                )
    return contrasts


def report(contrasts):
    """Apply the frozen tests to paired contrasts before rounding."""
    material = small = True
    for (cell, a, b), rows in contrasts.items():
        lo, hi = zip(*rows, strict=True)
        _check(len(lo) == 4)
        print(
            cell,
            a,
            b,
            *(f"{v:.4f}" for v in (min(lo), median(lo), median(hi), max(hi))),
            file=sys.stderr,
        )
        if cell in ("C8", "T8"):
            if (a, b) == ("count", "completed"):
                material &= min(lo) > 0 and median(lo) >= 10
            if (a, b) == ("completed", "scanned"):
                small &= max(hi) <= 5 and median(hi) <= 2
    print("material", material, "small", small, file=sys.stderr)


if __name__ == "__main__":
    report(run(Path(sys.argv[1]), Path(sys.argv[2])))
