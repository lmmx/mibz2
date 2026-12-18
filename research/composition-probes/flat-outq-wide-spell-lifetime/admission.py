"""Audit necessary Tier 2 conditions on the frozen December 15 records only."""
import csv
from math import isfinite
from pathlib import Path
from statistics import geometric_mean, median

HERE = Path(__file__).resolve().parent
GUARDS = ("pattern", "random", "records", "runs", "text")
REQUIRED = {
    "pool_mem_2w_x4": 6,
    "pool_read_2w_x4": 6,
    "whole_2t_x4": 6,
    **{f"guard_{name}_{route}2": 5 for name in GUARDS for route in ("pool", "whole")},
}
# No frozen minimum for the single-copy cell.
REQUIRED["seq_1t_x1"] = 1


def pairs(path, arm):
    by_arm = {"stock": {}, arm: {}}
    if path.exists():
        with path.open() as f:
            for row in csv.DictReader(f, delimiter="\t"):
                if row["arm"] not in by_arm:
                    continue
                bucket = by_arm[row["arm"]]
                r = int(row["round"])
                if r < 0 or r in bucket:
                    raise ValueError(f"invalid round {r} in {path}")
                for key in ("cpu_ms", "rss_kib"):
                    x = float(row[key])
                    if not isfinite(x) or x <= 0:
                        raise ValueError(f"bad {key} in {path}")
                bucket[r] = row
    s, a = by_arm["stock"], by_arm[arm]
    if not a:
        return []
    if sorted(s) != list(range(len(s))) or s.keys() != a.keys():
        raise ValueError(f"unpaired rows in {path}")
    for r in s:
        for key in ("bytes", "hash"):
            if a[r][key] != s[r][key]:
                raise ValueError(f"wrong {key} in {path}")
    return [(s[r], a[r]) for r in sorted(s)]


def audit(arm, root=HERE / "results"):
    for name, required in REQUIRED.items():
        rows = pairs(root / f"tier2_{name}.tsv", arm)
        if len(rows) < required:
            yield name, "pairs", f"{len(rows)} < {required}"
        if rows and (name.startswith("guard_") or name == "whole_2t_x4"):
            cpu = geometric_mean(float(a["cpu_ms"]) / float(s["cpu_ms"]) for s, a in rows)
            rss = median(int(a["rss_kib"]) for _, a in rows) / median(
                int(s["rss_kib"]) for s, _ in rows)
            for metric, val in (("cpu", cpu), ("rss", rss)):
                if val > 1.02:
                    yield name, metric, f"{val:.6f} > 1.02"


if __name__ == "__main__":
    for candidate in ("e_wide", "ber_wide", "full_wide"):
        misses = list(audit(candidate))
        if not misses:
            raise SystemExit("unexpected historical record change, re-audit manually")
        print(candidate, "HOLD", len(misses), "necessary conditions missing or failed")
        for cell, metric, problem in misses:
            print(" ", cell, metric, problem)
