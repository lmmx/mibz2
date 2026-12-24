#!/usr/bin/env python3
"""Aggregate exact group counters without fitting or choosing a capacity.

Sums of peak/capacity fields across block visits are not simultaneous memory.
The x1 supplied_sparse_resident_B sum does name a distinct-block oracle image.
No logical byte count is converted to DRAM bytes or elapsed time.
"""

import csv
import statistics
import sys
from pathlib import Path

path = Path(sys.argv[1])
rows = list(csv.DictReader(path.open(), delimiter="\t"))
assert len(rows) == 699
fields = [k for k in rows[0] if k not in {"block", "capacity", "crc32_bzip2"}]
print("capacity\tfield\tfirst117\tlast116\tdistinct_sum\tx4_sum\tmin\tmedian\tmax")
for capacity in (32, 16, 64):
    selected = sorted((r for r in rows if int(r["capacity"]) == capacity), key=lambda r: r["block"])
    assert len(selected) == 233
    assert len({r["block"] for r in selected}) == 233
    for field in fields:
        values = [int(row[field]) for row in selected]
        print(
            "\t".join(
                map(
                    str,
                    (
                        capacity,
                        field,
                        sum(values[:117]),
                        sum(values[117:]),
                        sum(values),
                        4 * sum(values),
                        min(values),
                        int(statistics.median(values)),
                        max(values),
                    ),
                )
            )
        )
