"""Pool exact integer counters; no fit, inference, or timing verdict."""
import csv
import json
import sys
from pathlib import Path

rows = list(csv.DictReader(Path(sys.argv[1]).open()))
out = {}
for mode in ("0", "1", "2"):
    group = [r for r in rows if r["mode"] == mode]
    totals = {k: sum(int(r[k]) for r in group) for k in group[0] if k not in ("file", "block", "mode", "alignment")}
    assert all(int(r["visits"]) + int(r["skipped"]) == int(r["m"]) for r in group)
    totals["blocks"] = len(group)
    totals["emitting_edge_misses"] = totals["actual_cold"] + totals["actual_far4096"]
    totals["edge_misses"] = totals["emitting_edge_misses"] + totals.get("control_misses", 0)
    totals["total_set_misses"] = totals.get("set_misses", 0) + totals.get("control_set_misses", 0)
    totals["dispatches"] = totals["visits"] + totals["jumps"]
    totals["selected_baseline_misses"] = sum(totals[f"selected_{t}_{b}"] for t in ("same", "cross") for b in ("cold", "far4096"))
    totals["issue_cold_far"] = sum(totals[f"issue_{t}_{b}"] for t in ("same", "cross") for b in ("cold", "far4096"))
    out[mode] = totals
assert len({v["m"] for v in out.values()}) == 1
for mode in ("1", "2"):
    out[mode]["edge_misses_avoided"] = out["0"]["edge_misses"] - out[mode]["edge_misses"]
    out[mode]["nonselected_miss_change"] = out[mode]["edge_misses"] - (out["0"]["edge_misses"] - out[mode]["selected_baseline_misses"])
print(json.dumps(out, indent=2, sort_keys=True))
