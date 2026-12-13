"""Bound the T116 walk instruction F0 ratio from matched instruction recordings."""

import argparse
import csv
import json
from pathlib import Path

PINNED = Path(__file__).resolve().parents[3] / (
    "docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/pinned.csv"
)


def read_capture(path):
    data = json.loads(path.read_text())
    if data["event"] != "instructions:u":
        raise ValueError(f"{path}: expected one user-mode instructions event")
    counts = data["samples"]
    period = data["period"]
    if not isinstance(period, int) or period <= 0:
        raise ValueError(f"{path}: invalid period")
    for key in ("walk", "outside", "unresolved", "all", "flat"):
        n = counts.get(key, 0)
        if type(n) is not int or n < 0 or n * period != data["period_sums"].get(key, 0):
            raise ValueError(f"{path}: invalid count or period sum for {key}")
    if counts.get("walk", 0) < 100_000:
        raise ValueError(
            f"{path}: fewer than 100,000 positively identified walk samples"
        )
    if (
        sum(counts.get(key, 0) for key in ("walk", "outside", "unresolved"))
        != counts["all"]
    ):
        raise ValueError(f"{path}: samples do not partition")
    return period * counts["walk"], period * (
        counts["walk"] + counts.get("unresolved", 0)
    )


def bounds(lo4, hi4, lo8, hi8, target):
    lo, hi = lo8 / hi4, hi8 / lo4
    lower, upper = 0.995 * target, 1.005 * target
    if lo >= lower and hi <= upper:
        result = "inside"
    elif hi < lower or lo > upper:
        result = "outside"
    else:
        result = "unresolved"
    return {
        "ratio_interval": [lo, hi],
        "target": target,
        "relative_tolerance": 0.005,
        "scope_only": result,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "manifest", type=Path, help="pair,k4,k8 CSV for 12 or more matched rounds"
    )
    args = parser.parse_args()
    with PINNED.open() as f:
        ir = {
            int(r["k"]): int(r["Ir"]) for r in csv.DictReader(f) if r["scope"] == "walk"
        }
    totals = [0] * 4
    seen_pairs = set()
    used = set()
    with args.manifest.open() as f:
        for row in csv.DictReader(f):
            paths = [(args.manifest.parent / row[k]).resolve() for k in ("k4", "k8")]
            if (
                not row["pair"]
                or row["pair"] in seen_pairs
                or len(set(paths)) != 2
                or used.intersection(paths)
            ):
                raise ValueError(
                    "expected distinct recordings and one nonempty ID per pair"
                )
            seen_pairs.add(row["pair"])
            used.update(paths)
            totals = [
                a + b
                for a, b in zip(
                    totals, (*read_capture(paths[0]), *read_capture(paths[1]))
                )
            ]
    if len(seen_pairs) < 12:
        raise ValueError("need at least 12 matched 4/8 pairs")
    result = bounds(*totals, ir[8] / ir[4])
    print(json.dumps({"pairs": len(seen_pairs), **result}, indent=2))


if __name__ == "__main__":
    main()
