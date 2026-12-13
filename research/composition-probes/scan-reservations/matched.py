"""Count-matched eligibility at fixed services. See MATCHED.md."""

import csv
import hashlib
import heapq
import sys
from bisect import bisect_right
from collections import defaultdict
from itertools import accumulate, product
from pathlib import Path
from statistics import median

from reserve import OUTCOME, PIN, TRACES, Cost, _check, _digest, inputs, prices, schedule


def _replay(s, d, r, large_prefix, refund):
    """FIFO witness, indexed by the two predecessors that can delay admission."""
    issue = read = peak = 0
    taken = []
    charged = []
    free = [0] * 8
    for j, credit in enumerate(refund):
        # Every earlier scan has finished. Only unrefunded jobs consume the
        # second resource. Takes are ordered, so one rank per resource suffices.
        if j >= 16:
            issue = max(issue, taken[j - 16])
        if len(charged) >= 8:
            issue = max(issue, taken[charged[-8]])
        issue += s[j]
        if not credit:
            charged.append(j)
        finish = max(issue, free[0]) + d[j]
        heapq.heapreplace(free, finish)
        live = large_prefix[j + 1] - large_prefix[bisect_right(taken, issue)]
        peak = max(live, peak)
        take = max(read, finish)
        taken.append(take)
        read = take + r[j]
    return taken, peak


def _crosscheck(s, d, r, credit, taken):
    """Compare all takes with the original resource accounting, not just the last."""
    zeros = [0] * len(s)
    expected, _ = schedule(
        s, d, r, zeros, [1 - c for c in credit], {}, 8, "scanned", fifo=True, cap=Cost(16, 0, 8)
    )
    _check(taken == expected)


def _audit():
    for word in product((0, 1), repeat=6):
        credit = list(word) * 6
        for i in (1, 33):
            s, d, r = [1, 3, 1] * 12, [i, 5, 28, 9] * 9, [2, 2, 1, 1] * 9
            pref = list(accumulate((1 - c for c in credit), initial=0))
            taken, peak = _replay(s, d, r, pref, credit)
            _check(peak <= 8)
            _crosscheck(s, d, r, credit, taken)


def _prior():
    prior = {}
    with Path(__file__).with_name("comparison.tsv").open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            if row["model"] == "typed8" and row["policy"] == "scanned":
                prior[row["cell"], int(row["round"])] = row["fifo_ms"]
    return prior


def _run(path, extents):
    _audit()
    _check((path / "commit.txt").read_text().strip() == PIN)
    _check(_digest(path / "outcome.txt") == OUTCOME)
    _check(
        hashlib.sha256(b"".join(f.read_bytes() for f in sorted(path.glob("*.gz")))).hexdigest()
        == TRACES
    )
    _, pages, _ = inputs(extents)
    with extents.open() as f:
        a = [int(int(v["syms"]) <= 1024) for v in csv.DictReader(f)]
    b = [198 * (j + 1) // 431 - 198 * j // 431 for j in range(431)]
    _check(len(a) == 431 and a[-1] == 1 and sum(a) == sum(b) == 198)
    _check(a * 4 == [int(n == 1) for n in pages])
    pref = list(accumulate([1 - k for k in a] * 4, initial=0))
    prior = _prior()
    digest = hashlib.sha256()
    diffs = defaultdict(list)
    print(
        "cell round count8 count16 A B D B-A D-A peakA peakB peakD fastest median slowest faster_than_A".replace(
            " ", "\t"
        )
    )
    for cell in ("C8", "T8", "C32", "T32"):
        for rnd in range(13, 17):
            s, d, r, _ = prices(path / f"{rnd}-{cell}.gz", int(cell[1:]))
            _check(len(s) == len(d) == len(r) == len(pages) == 1724)

            def replay(credit, verify):
                taken, peak = _replay(s, d, r, pref, credit)
                if verify:
                    _crosscheck(s, d, r, credit, taken)
                return taken[-1] + r[-1], peak

            short, _ = replay([0] * len(pages), True)
            wide, _ = replay([1] * len(pages), True)
            blind, pb = replay(b * 4, True)
            times = []
            peaks = []
            for lag in range(431):
                labels = a[-lag:] + a[:-lag]
                _check(sum(labels) == 198)
                ns, peak = replay(labels * 4, lag in (0, 1, 215, 430))
                _check(wide <= ns <= short)
                digest.update(f"{cell}\t{rnd}\t{lag}\t{ns}\t{peak}\n".encode())
                times.append(ns)
                peaks.append(peak)
            aligned, delayed = times[:2]
            _check(peaks[0] <= 8 and wide <= blind <= short)
            if cell.endswith("8"):
                _check(f"{aligned / 1e6:.6f}" == prior[cell, rnd])
            diffs[cell].append(blind - aligned)

            def ms(*values):
                return [f"{v / 1e6:.6f}" for v in values]

            print(
                cell,
                rnd,
                *ms(short, wide, aligned, blind, delayed, blind - aligned, delayed - aligned),
                peaks[0],
                pb,
                peaks[1],
                *ms(min(times), median(times), max(times)),
                sum(v < aligned for v in times),
                sep="\t",
            )
    for cell, diff in diffs.items():
        print(cell, f"median B-A {median(diff) / 1e6:+.4f} ms", file=sys.stderr)
    for sign in (1, -1):
        if all(sum(sign * v >= 5_000_000 for v in diffs[k]) >= 3 for k in ("C8", "C32")):
            print("Model separated:", "aligned" if sign > 0 else "blind", file=sys.stderr)
            break
    else:
        print("No physical escalation", file=sys.stderr)
    print("6,896 rotations digest", digest.hexdigest(), file=sys.stderr)


if __name__ == "__main__":
    _run(*map(Path, sys.argv[1:]))
