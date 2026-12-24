"""Cross-check the paired controls and aggregate the six variants."""

import csv, sys
from pathlib import Path

d = Path(__file__).resolve().parent


def read(p):
    with open(p) as f:
        return [{k: (int(v) if k != "arm" else v) for k, v in r.items()} for r in csv.DictReader(f)]


rows = read(sys.argv[1])
ref = read(d / "joint/blocks.csv")
forest = read(d / "forest/forest.csv")
modes = ["00", "11", "12", "21", "33", "21i"]
assert len(ref) == 233 and len(rows) == 233 * len(modes) and len(forest) == 466
for j, orig in enumerate(ref):
    group = rows[j * 6 : j * 6 + 6]
    assert [r["arm"] for r in group] == modes
    for r in group:
        assert all(r[k] == orig[k] for k in ["block", "crc", "m"])
        assert r["total"] == sum(
            r[k] for k in ["input", "clear", "bands", "meet", "store", "reader"]
        )
        assert r["reader"] == r["edge"] + r["word"] + r["slabs"]
        assert r["packets"] == (16 + r["minima"] + r["spills"] if r["arm"] != "00" else r["m"])
    for k in ("packets", "minima", "spills", "table_bytes", "peak_live", "word", "slabs"):
        assert group[3][k] == group[5][k]
    assert all(r["crc"] == orig["crc"] and r["m"] < r["r"] - 2 for r in forest[2 * j : 2 * j + 2])
w = csv.writer(sys.stdout, lineterminator="\n")
keys = ["m"] + list(rows[0])[4:]
w.writerow(["arm", *keys, "saved", "wins"])
for j, arm in enumerate(modes):
    part = rows[j::6]
    delta = [r["total"] - p["total"] for r, p in zip(rows[::6], part)]
    w.writerow(
        [
            arm,
            *[(max if k == "peak_live" else sum)(p[k] for p in part) for k in keys],
            sum(delta),
            sum(t > 0 for t in delta),
        ]
    )
