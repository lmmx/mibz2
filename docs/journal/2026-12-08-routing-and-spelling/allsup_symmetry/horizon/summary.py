"""Check all controls, the boundary identity and the packet work ledger."""

import csv, sys
from pathlib import Path

base = Path(__file__).resolve().parent


def read(path, arm=None):
    with open(path) as f:
        return [
            {k: int(v) for k, v in r.items() if k != "arm"}
            for r in csv.DictReader(f)
            if arm is None or r["arm"] == arm
        ]


rows = read(sys.argv[1])
orig = read(base / "forest/audit.csv")[::2]
pack = read(base.parent / "leap/sweep.csv", "21i")
assert len(rows) == 1165 and len(orig) == len(pack) == 233


def ratio(x, r):
    return f"{x / r:.6f}"


w = csv.writer(sys.stdout, lineterminator="\n")
keys = list(rows[0])[2:]
w.writerow(
    keys
    + ["events", "events_per_run", "snapshots_per_run", "coverage", "read_bytes", "write_bytes"]
)
for i, limit in enumerate((0, 8, 16, 24, 32)):
    group = rows[i::5]
    for d, f, p in zip(group, orig, pack):
        assert d["limit"] == limit and d["block"] == f["block"] == p["block"] - 1
        assert d["crc"] == f["crc"] == p["crc"] and d["n"] == f["n"] and d["runs"] == f["runs"]
        assert d["U"] >= d["strips"] + 1 and d["strips"] + d["m"] >= d["runs"]
        assert d["steps"] == d["U"] + d["new"]
        assert d["steps"] + d["m"] >= d["runs"] + 1
        assert d["steps"] <= 8 * d["snapshots"] and d["reads"] >= d["steps"] + d["snapshots"]
        assert d["writes"] == 2 * (d["steps"] + d["carry"])
        if limit in (0, 8, 16):
            assert d["steps"] == f["steps" + str(limit)]
        if limit in (8, 16):
            assert d["m"] == f["visits" + str(limit)]
        if limit == 16:
            assert d["m"] == p["m"] and p["packets"] == 16 + p["minima"] + p["spills"]
    d = {k: (max if k in ("limit", "bytes") else sum)(x[k] for x in group) for k in keys}
    e = d["steps"] + (d["m"] if limit else 0)
    r = d["runs"]
    w.writerow(
        [
            *d.values(),
            e,
            ratio(e, r),
            ratio(d["snapshots"], r),
            ratio(d["steps"], d["snapshots"]),
            d["reads"] * 8,
            d["writes"] * 8,
        ]
    )
assert sum(p["joins"] for p in rows[2::5]) == 1647746
r = sum(t["runs"] for t in orig)
print("21i, components (each divided by the same raw runs)", file=sys.stderr)
visits = sum(p["packets"] for p in pack)
steps = sum(t["steps16"] for t in orig)
for s, n in [
    ("packets", visits),
    ("steps+packets", steps + visits),
    ("including minimum-sourced writes", steps + visits + sum(p["minima"] for p in pack)),
    ("including one word lookup per packet instead", steps + 2 * visits),
    ("original word emissions", sum(p["m"] for p in pack)),
]:
    print(s, n, ratio(n, r), file=sys.stderr)
