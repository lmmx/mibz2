"""Exploratory pulse accounting at scanner issue boundaries."""

import csv
import sys
from pathlib import Path
from statistics import median

from phase import reproduce, check


def channels(rows, last):
    # s_slot_wait includes the wait *before* ScanStart, so skip the first.
    issue = rows[last][9] - rows[600][14]

    def total(col, first=600):
        return sum(r[col] for r in rows[first : last + 1])

    slot = total(27, 601)
    a3 = total(26)
    # Exact wall split around ScanStart. Include only gaps before the next scan.
    gaps = sum(rows[i][14] - rows[i - 1][9] for i in range(601, last + 1))
    service = sum(r[9] - r[14] for r in rows[600 : last + 1])
    check(
        issue == service + gaps
        and all(rows[i][14] >= rows[i - 1][9] for i in range(601, last + 1)),
        "coverage",
    )
    return (issue, service, gaps, a3, slot, total(35), total(40))


if __name__ == "__main__":
    runs, _ = reproduce(Path(sys.argv[1]))
    w = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    w.writerow(
        ("arm", "round", "place", "issue", "inside", "between", "A3", "slot", "A7", "read_wait")
    )
    for a in ("A3", "A7"):
        for q in (799, 1230, 1723):
            series = []
            for b in range(6):
                diff = [
                    (t - u) / 1e6
                    for t, u in zip(
                        channels(runs[b, a], q), channels(runs[b, "base"], q), strict=True
                    )
                ]
                w.writerow([a, b, q, *diff])
                series.append(diff)
            print(a, q, [round(median(v), 3) for v in zip(*series)], file=sys.stderr)
