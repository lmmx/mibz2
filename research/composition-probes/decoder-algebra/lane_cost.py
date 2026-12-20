"""Load raw, order-balanced consumer replays separately from i9 measurements."""
import csv
import json
from statistics import median

from calibrate import HERE, RANKED, require

PROBE = HERE.parent / "ordered-lane-settlement"
STAGES = ("chase_or_walk", "spell_settle")
CUTS = 96


def paired(path):
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    require(len(rows) == 11, "round count")
    times = []
    for i, row in enumerate(rows):
        require(int(row["round"]) == i and row["first"] == ("lanes" if i % 2 else "parent"),
                "missing or misordered pair")
        a, b = int(row["parent_ns"]), int(row["lanes_ns"])
        require(a > 0 and b > 0, "invalid time")
        times.append((a, b))
    return times


def evidence(counts, blocks):
    spec = json.loads((PROBE / "measurement.json").read_text())
    require(spec["parent_pin"] == RANKED, "lane parent")
    require(spec["blocks"] == blocks == 233, "lane population")
    require(len(spec["kernel_pin"]) == 40, "kernel pin")
    samples = {}
    for kind in ("wide", "eight"):
        check = dict(item.split("=") for item in (PROBE / (kind + ".check")).read_text().split())
        require(int(check["checked"]) == blocks, "unchecked blocks")
        require(int(check["wide"]) == (spec["wide_blocks"] if kind == "wide" else 0),
                "wrong dispatch")
        for key, column in (("visits", "tour_len"), ("spelled", "spelled_len"), ("placed", "out_bytes")):
            require(int(check[key]) == counts[column], "lane census " + key)
        pairs = paired(PROBE / (kind + ".tsv"))
        ratios = [b / a for a, b in pairs]
        samples[kind] = {
            "median_pair_ratio": median(ratios),
            "min_pair_ratio": min(ratios),
            "max_pair_ratio": max(ratios),
            "parent_first_ratio": median(ratios[::2]),
            "lanes_first_ratio": median(ratios[1::2]),
            "wins": sum(r < 1 for r in ratios),
            "local_ns_per_visit": {
                arm: median(row[i] for row in pairs) / counts["tour_len"]
                for i, arm in enumerate(("parent", "lanes"))
            },
            "local_paired_delta_ns_per_visit": median(b - a for a, b in pairs) / counts["tour_len"],
            "counts": {k: int(v) for k, v in check.items()},
        }
    return {"spec": spec, "samples": samples}
