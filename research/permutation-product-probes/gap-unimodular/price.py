"""Conditional CPU screens. Reads of coefficients or gap IDs only."""
import csv
import json
from pathlib import Path

root = Path(__file__).resolve().parents[2] / "cost-map/results"
prices = json.loads((root / "i9-prices.json").read_text())
machine = json.loads((root / "i9-floors.json").read_text())["machine"]
with Path(__file__).with_name("blocks.tsv").open() as f:
    all_rows = [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f, delimiter="\t")]
rows = [r for r in all_rows if r["open"]]
assert len(all_rows) == 431 and len(rows) == 233
assert sum(r["n"] for r in rows) == prices["counts_x1"]["n"]
assert all(r["n"] == r["period"] and r["rank"] == 129 for r in rows)
assert all(0 <= r["lower"] <= r["upper"] <= r["k"] ** 2 for r in rows)
stages = prices["stage_counters_i9"]["default"]["10t_direct"]["stages"]
credit = sum(stages[k]["ms_x4"]["median"] for k in
             ("pass1", "induction", "wiring", "chase_or_walk", "spelling"))
fast = 1 / (64 * machine["ghz_10t"])
atlas = prices["atlas_primitives"]["seq_read_l1l2_byte"]["ns_10t"]
print(f"credit x4 {credit:.6f} CPU-ms, ns/B load ports {fast:.8f}, atlas {atlas:.5f}")
for label, group in [("first", rows[:117]), ("last", rows[117:]), ("all", rows)]:
    print(label, len(group), {k: sum(r[k] for r in group) for k in ("n", "k", "lower", "upper")})
    for name, number in [
        ("explicit", sum(r["lower"] for r in group)),
        ("implicit", sum((r["n"] - 1) * (r["rank"] - 1) for r in group)),
    ]:
        read = 4 * 4 * number
        print(f"  {name} x4 >= {read} B, ports {read * fast / 1e6:.3f} CPU-ms,"
              f" atlas {read * atlas / 1e6:.3f} CPU-ms")
        if label == "all":
            print("  STOP" if read * fast / 1e6 > credit else "  investigate further")
print("4B * lower nonzeros per block, min-max",
      min(4*r["lower"] for r in rows), max(4*r["lower"] for r in rows))
print("Implicit bytes/ID at port break-even",
      credit * 1e6 / (fast * 4 * 128 * sum(r["n"] - 1 for r in rows)))
