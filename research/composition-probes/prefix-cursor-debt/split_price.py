"""Frame and extra-launch charges for the compact, parallel-address cursor."""

import csv
import statistics
import sys
from pathlib import Path

from price import GOAL_NS, load, measured, screen


def report(path, folder):
    """Price each native block, preserve every x4 round and avoid rounded gates."""
    native, rows = (load(folder / name) for name in ("native.tsv", "split.tsv"))
    spans = measured(path)
    assert len(native) == 1724 and len(rows) == 4 * 431
    roots = [sum(t[k] for k in ("special", "single", "pair", "triple", "retry")) for t in native]
    dest = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    dest.writerow(("digits", "w", "round", "equal_price_ns", "block_price_ns"))
    for digits in (1, 0):
        for w in (15, 16):
            blocks = [r for r in rows if r["digits"] == digits and r["w"] == w]
            assert [r["i"] for r in blocks] == list(range(431))
            blocks *= 4
            for a, b in zip(native, blocks, strict=True):
                assert b["symbols"] == a["symbols"]
                assert 0 < b["max_bits"] <= 30 and 0 < b["max_codes"] <= 16
                assert b["packets"] >= b["cold"] >= b["first"] >= 1
            work = [r["packets"] + r["cold"] for r in blocks]
            sums = {
                k: sum(t[k] for t in blocks)
                for k in (
                    "packets",
                    "cold",
                    "first",
                    "short_high",
                    "truncate",
                    "under_w",
                    "selector_records",
                )
            }
            emitted = 4 * (sums["packets"] + sums["selector_records"])
            estimates = []
            for r, s in sorted(spans.items()):
                eq = sum(s) * sum(work) / sum(roots)
                local = sum(a * b / c for a, b, c in zip(s, work, roots, strict=True))
                dest.writerow((digits, w, r, round(eq, 2), round(local, 2)))
                estimates.append((eq, local))
            a, b = zip(*estimates, strict=True)
            room = 100 * (GOAL_NS / statistics.median(a) - 1)
            print(
                digits,
                w,
                sums,
                "charge",
                sum(work),
                "emitted",
                emitted,
                "price room %",
                round(room, 3),
                screen(a),
                screen(b),
                file=sys.stderr,
            )


if __name__ == "__main__":
    report(Path(sys.argv[1]), Path(sys.argv[2]))
