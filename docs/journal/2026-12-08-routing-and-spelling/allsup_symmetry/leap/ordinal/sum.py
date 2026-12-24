"""Summarise per-block ordinal first returns."""

import csv, sys
from pathlib import Path


def read(path):
    with Path(path).open() as f:
        return list(csv.DictReader(f))


obs = read(sys.argv[1])
stock = read(sys.argv[2])
assert len(obs) == 699 and len(stock) == 233
fields = list(obs[0])[3:]
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["arm", *fields])
for arm in ["punct", "even", "digits"]:
    group = [v for v in obs if v["arm"] == arm]
    assert len(group) == len(stock)
    for a, b in zip(group, stock):
        assert all(a[k] == b[k] for k in ("block", "crc", "m"))
        row = {k: int(a[k]) for k in fields}
        assert row["kept"] + row["suppressed"] == row["m"]
        assert row["heads"] + row["interior"] == row["suppressed"]
        assert row["inline16"] <= row["heads"] <= row["kept"]
        assert row["multi"] <= row["interior"]
        assert row["unique_bytes"] <= row["raw_bytes"]
    writer.writerow(
        [arm, *[(max if k == "max_parts" else sum)(int(v[k]) for v in group) for k in fields]]
    )
