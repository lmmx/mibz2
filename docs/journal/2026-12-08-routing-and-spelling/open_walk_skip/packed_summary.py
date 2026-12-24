#!/usr/bin/env python3
"""Reconcile packed choices with the existing replays. Check window holdouts."""

import csv
from collections import Counter
from pathlib import Path

if not __debug__:
    raise SystemExit("Assertions required")

root = Path(__file__).resolve().parent


def rows(filename):
    with (root / filename).open(newline="") as f:
        yield from csv.DictReader(f)


def pick(filename, test):
    out = {}
    for r in rows(filename):
        if test(r):
            k = int(r.pop("block")), r.pop("arm")
            assert k not in out
            out[k] = {j: int(v) for j, v in r.items()}
    return out


arms = ("both", "both_aged")
packed = pick("packed_offer.csv", lambda r: True)
ref = pick("lane_blocks.csv", lambda r: r["arm"] in arms)
stream = pick("fold_stream_inband.csv", lambda r: r["indexed"] == "4")
assert packed.keys() == ref.keys() == stream.keys() and len(packed) == 466
for arm in arms:
    sums = Counter()
    for b in range(1, 234):
        x, y, z = (t[b, arm] for t in (packed, ref, stream))
        for key in ("crc", "m", "pub"):
            assert x[key] == y[key] == z[key]
        assert x["codes"] == y["codes"] + 256
        assert x["codes"] << x["bits"] <= (1 << 29) - (1 << 21)
        assert x["dispatch"] == z["dispatch"] == y["m"] - y["gross"] + y["jumps"]
        assert x["jobs"] == z["jobs"] == y["jumps"]
        assert x["tagged"] == y["ready"] == x["jobs"] + x["declined"]
        assert x["declined"] == y["age_reject"]
        assert x["read_records"] == x["tagged"] + x["double"]
        assert x["pub"] == x["armed"] - x["short_runs"]
        sums.update({k: v for k, v in x.items() if k not in ("crc", "codes", "bits")})
        sums["gross"] += y["gross"]
        sums["fills"] += z["total"]
    print(arm, dict(sums))
    d = sums["dispatch"]
    print(
        "per dispatch",
        {k: round(sums[k] / d, 6) for k in ("gross", "pub", "cuts", "read_records", "jobs")},
    )
    print("avoided edge demands per dispatch", round((sums["m"] - d) / d, 6))

# Counts of complete large blocks in the pinned input windows w00..w11.
sizes = [22, 15, 21, 24, 14, 22, 24, 12, 23, 23, 13, 20]
r = list(rows("anchor_order.csv"))
assert len(r) == sum(sizes) == 233
names = [k for k in r[0] if k.startswith("h") or k == "spread"]
assert len(names) == 129
offset = excess = 0
for w, n in enumerate(sizes):
    train = r[:offset] + r[offset + n :]
    test = r[offset : offset + n]
    best = min(names, key=lambda k: sum(int(t[k]) for t in train))
    delta = sum(int(t[best]) - int(t["h0s1"]) for t in test)
    print(f"hold out w{w:02d}  {best:7}  {delta:+d}")
    excess += delta
    offset += n
print("extra fills on held-out windows", excess)
