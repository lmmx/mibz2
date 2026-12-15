"""Summarize single-process, no-warmup diagnostic output."""

import sys
from collections import Counter
from pathlib import Path

for file in sys.argv[1:]:
    rows = Path(file).read_text().splitlines()
    a = [list(map(int, x.split()[1:])) for x in rows if x.startswith("arena ")]
    t = [list(map(int, x.split()[1:])) for x in rows if x.startswith("tour ")]
    print(file, "blocks", len(a), len(t), "bits", Counter(x[3] for x in a))
    print(
        "qualifying visits by length, capacity",
        *[sum(x[0] for x in a if x[j] >= 1 << x[3]) for j in [1, 2]],
    )
    print("visits, chase ns, spell ns", *[sum(x) for x in zip(*t)])
    print("max length, capacity", max(x[1] for x in a), max(x[2] for x in a))
