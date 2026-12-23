"""Report per-cell RSS in MiB on the separate low-footprint pass."""

import sys
from pathlib import Path
from statistics import median

for path in sorted(Path(sys.argv[1]).glob("reader-*.tsv")):
    rows = {}
    for i, line in enumerate(path.read_text().splitlines()):
        r, a, _, _, peak, *_ = line.split()
        k = (int(r), a)
        assert int(r) == i // 2 and k not in rows
        rows[k] = int(peak) / 1024
    assert len(rows) == 24
    base, test = ([rows[r, arm] for r in range(1, 12)] for arm in ("stock", "test"))
    print(
        path.stem,
        "median base/test, max base/test, relative median change",
        *(
            round(x, 3)
            for x in [
                median(base),
                median(test),
                max(base),
                max(test),
                median(test) / median(base) - 1,
            ]
        ),
    )
