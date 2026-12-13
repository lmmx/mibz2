"""Reconcile witness IDs and sizes with the saved direct decoder logs.

This is an audit of logs. See record/229-replay.md for actual reproduction.
"""

from collections import Counter
from csv import DictReader
from pathlib import Path
from sys import argv


def read(path):
    with open(path, newline="") as f:
        for row in DictReader(f):
            yield {k: int(v) for k, v in row.items() if k != "ms"}


def check(base, name, tails):
    ref = list(read(base / f"weave_proof{name}.csv"))
    ranks = {q["block"]: q for q in ref}
    assert len(ref) == len(ranks) == 233
    count = Counter()
    with (base / f"weave{name}.masks").open() as f:
        for line in f:
            block, ordinal, mask = line.split()
            k = int(block)
            count[k] += 1
            assert int(ordinal) == count[k]
            assert len(mask) == (ranks[k]["controls"] + 3) // 4
            assert int(mask, 16) > 0
    assert count.keys() == ranks.keys()
    seen = set()
    n = cases = written = 0
    for suffix in tails:
        for r in read(base / f"weave_bzip{name}{suffix}.csv"):
            i = r["block"]
            assert i not in seen
            seen.add(i)
            q = ranks[i]
            assert q["missing"] == 0 and q["fixed"] == q["affine"]
            assert r["choices"] == q["controls"]
            assert r["length"] == q["cells"]
            assert (
                r["alternatives"] == count[i] == q["witnesses"] == q["normalized_bound"]
            )
            assert r["bytes"] == count[i] * q["cells"]
            n += q["cells"]
            cases += count[i]
            written += r["bytes"]
    assert seen == ranks.keys() and n == 209691304
    print(name, len(seen), n, cases, written)
    return cases, written


if __name__ == "__main__":
    base = Path(argv[1] if len(argv) > 1 else "results")
    print("projection blocks reference_bytes alternatives alternative_bytes")
    totals = [
        check(base, name, tails)
        for name, tails in (("96", ("-a", "-b")), ("wide", ("",)), ("0", ("-a", "-b")))
    ]
    print("three projections, counted separately", *map(sum, zip(*totals)))
    (r,) = read(base / "rect_bzip.csv")
    assert r["block"] == 270 and r["alternatives"] == 17408
    assert r["bytes"] == r["length"] * 17408 == 15666869248
    print("separate rectangle", r["block"], r["length"], r["alternatives"], r["bytes"])
