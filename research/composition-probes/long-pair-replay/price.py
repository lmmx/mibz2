"""Frozen conditional screen only. All prices in ns, no elapsed-time claims."""

import csv
import pathlib
from collections import Counter


def price(label, blocks):
    counts = Counter()
    for block in blocks:
        counts.update(block)
    print(label, len(blocks), dict(sorted(counts.items())))

    def gross(prefix):
        return sum(
            (18 + 0.60 * gap) * counts[f"{prefix}{gap}"] for gap in range(3)
        ) + 0.061 * counts[f"{prefix}_bytes"]

    def pct(ns):
        return ns * (233 / len(blocks)) * 4 / (10 * 143_600_000) * 100

    hits = sum(counts[f"hit{n}"] for n in range(3))
    assert hits + counts["builds"] == counts["probes"]
    assert counts["long"] == counts["tested"] + hits
    assert counts["raw_long"] == sum(counts[f] for f in ["fresh", "in1", "in2", "in3", "count"])
    overhead = {
        "recognition": 0.5 * counts["tested"],
        "lookup": counts["probes"],
        "metadata": 0.01 * 24 * (1024 * len(blocks) + counts["probes"] + counts["builds"]),
        "build": 2 * counts["builds"] + 0.061 * counts["build_bytes"],
        "copy": hits + 0.01 * counts["hit_bytes"],
        "append": 3 * hits,
        "extra_finalisation": 3 * max(0, counts["spans"] - counts["tiles"]),
    }
    print("gross ceiling %", pct(gross("free")), "gross simulated hits %", pct(gross("hit")))
    print("charged ns", overhead)
    net = pct(gross("hit") - sum(overhead.values()))
    print("net %", net)
    return pct(gross("free")) >= 1 and net >= 1


with pathlib.Path(__file__).with_name("pairs.tsv").open() as handle:
    rows = [
        {k: int(v) for k, v in row.items() if k not in ("block", "crc")}
        for row in csv.DictReader(handle, delimiter="\t")
    ]
assert len(rows) == 233
train = price("calibration", rows[:117])
test = price("prediction", rows[117:])
price("overall", rows)
print("advance" if train and test else "STOP")
