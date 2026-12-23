"""Reproduce the joined original-block and timing summaries from the committed grids."""
import csv
import json
from pathlib import Path
from statistics import median
import sys

import integrated
import oracle
import screen


def growth():
    trials = {key: json.loads((integrated.TRAIN / f"growth-{key}.json").read_text())
              for key in ("1", "2", "paid", "bounded")}
    answer = {}
    for layout in screen.BUILDS:
        rows = {}
        for part, record in trials.items():
            if part == "1":
                continue
            values = record["samples"][layout]
            if part == "2":
                runs = trials["1"]["samples"][layout]["runs"]
                rows["supplied_runs"] = {a: median(runs[a] + v) / 1e6 for a, v in values["runs"].items()}
            for subset in ("all", "short"):
                keys = [b[0] for b in record["blocks"] if b[0] != "runs"
                        and (subset == "all" or int(b[4]) < 65536)]
                assert len(keys) == (24 if subset == "all" else 20)
                cols = {a: sum(median(values[name][a]) for name in keys) / 1e6 for a in values[keys[0]]}
                rows[part + "_" + subset] = cols
        answer[layout] = rows
    return answer


def main():
    if sys.argv[1:] == ["--growth"]:
        print(json.dumps(growth(), indent=2))
        return
    root = Path(__file__).resolve().parent
    reports = {split: oracle.report(root / "screen", split) for split in ("train", "held", "all")}
    paid = root / "paired"
    stored = json.loads((paid / "report.json").read_text())
    result = integrated.score(paid, stored["pin"])
    assert result == stored
    table = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    table.writerow(("layout", "file", "split", "blocks", "base_ms", "star_ms", "tax_us",
                    "optimistic_net_pct", "cross_net_pct", "two_controls_cross_net_pct",
                    "paid_base_ms", "paid_star_ms", "paid_route_ms", "route_base", "route_star",
                    "leave_file_out_star"))
    for layout, files in result["result"].items():
        for name, groups in files.items():
            for split in reports:
                if split not in groups:
                    continue
                item = reports[split][layout][name]
                ceiling, actual = item["all"], groups[split]
                assert actual["blocks"] == ceiling["blocks"]
                values = [ceiling[x] for x in ("base_ms", "star_ms", "overhead_us",
                          "optimistic_net_pct", "split_net_pct")]
                values.append(item["controls"]["split_net_pct"])
                values.extend(actual["ms"][a] for a in ("base", "RBS", "RBSD"))
                values.extend([actual["route_over_base"], actual["route_over_star"]])
                if split == "all":
                    values.append(groups["loco"]["route_over_star"])
                table.writerow([layout, name, split, actual["blocks"],
                                *[f"{v:.6f}" for v in values], *([] if split == "all" else ["NA"])])


if __name__ == "__main__":
    main()
