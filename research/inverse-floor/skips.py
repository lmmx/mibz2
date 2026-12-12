"""Summarise AX. Nanoseconds are serial diagnostics, including setup separately."""
import csv
import gzip
from pathlib import Path
from collections import defaultdict, Counter


def sums(file, key, keep):
    a = defaultdict(Counter)
    seen = defaultdict(set)
    name = Path(file + ".tsv")
    with (name.open() if name.exists() else gzip.open(str(name) + ".gz", "rt")) as f:
        for row in csv.DictReader(f, delimiter="\t"):
            r = {k: int(x) for k, x in row.items()}
            sub = tuple(r[k] for k in key.split())
            assert r["block"] not in seen[sub]
            seen[sub].add(r["block"])
            d = a[sub]
            for k in keep.split():
                d[k] = max(d[k], r[k]) if k == "peak" else d[k] + r[k]
    assert all(t == set(range(431)) for t in seen.values())
    return a


if __name__ == "__main__":
    for file, keys, keep in (
        ("heredity", "min ext", "emitted units lost conflict"),
        ("skips", "min gate G", "bytes pool ops pages counts all jump peak c_ns find_ns"),
    ):
        print(keys, keep)
        for p, d in sorted(sums(file, keys, keep).items()):
            ok = ""
            if file == "skips":
                if d["bytes"] < 75291579 and d["ops"] <= 9013276 and d["jump"] <= 250000:
                    ok = "*"
            print(*p, *(d[k] for k in keep.split()), ok)
