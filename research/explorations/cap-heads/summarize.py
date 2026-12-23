"""Read-only adapter to CostPlanner. No corpus-local prices or route decisions."""
import csv
import io
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MODEL = ROOT / "research/cost-map"
sys.path.insert(0, str(MODEL))
from plan import CostPlanner, IdeaSpec, route_block_deterministic  # noqa: E402

PIN = "ecaa416b42f140911c8e5e1849ad7215b77502ec"
PRIOR = "research/explorations/distinct-block-retention/results/blocks.tsv"


def read(f):
    return list(csv.DictReader(f, delimiter="\t"))


with (MODEL / "results/all-corpora-blocks.tsv").open() as f:
    refs = {(x["corpus"], int(x["block"])): x for x in read(f)}
prior = subprocess.check_output(["git", "show", f"{PIN}:{PRIOR}"], text=True, cwd=ROOT)
distinct = [r for r in read(io.StringIO(prior)) if r["sample"] == "prefix1214"]
assert len(distinct) == 3532
with (HERE / "records.tsv").open() as f:
    data = read(f)
assert len(data) == len(refs) + len(distinct)
groups = defaultdict(list)
seen = set()
for row in data:
    name, route = row["corpus"], row["route"]
    x = {k: int(v) for k, v in row.items() if k not in ("corpus", "route")}
    i = x["block"]
    assert (name, i) not in seen
    seen.add((name, i))
    opened = route.startswith("open_")
    if name == "distinct":
        ref = distinct[i]
        assert int(ref["block"]) == i
        assert ref["route"].startswith("open_") == opened
        if route != "column":
            assert (x["n"], x["m"], x["s"]) == tuple(int(ref[k]) for k in ("n", "m", "strips"))
        name += str(i // 883)
    else:
        ref = refs[name, i]
        assert route_block_deterministic(ref)["is_open"] == opened
        assert int(ref["n"]) == x["n"]
        assert x["scanned"] + x["lazy"] == int(ref["within_cap_records"])
        if opened:
            assert (x["m"], x["s"]) == (int(ref["m"]), int(ref["strips"]))
    x["out"] = int(ref["out_bytes"])
    if route != "column":
        assert x["r"] == int(ref["records"])
        runs = int(ref["mtf_runs"])
        x["extra"] = x["base_m"] + x["base_s"] - runs
        x["cont"] = x["r"] - runs
        x["mark"] = x["m"] - x["base_m"]
        assert x["trusted"] and x["extra"] >= 0 and x["cont"] >= 0
        assert x["mark"] in (0, 1) and 0 <= x["s"] - x["base_s"] <= x["mark"]
        assert x["raw_m"] >= x["base_m"]
    groups[name, route].append(x)
    groups[name, "OPEN" if opened else "OTHER"].append(x)
    if name.startswith("distinct"):
        groups["distinct", "OPEN" if opened else "OTHER"].append(x)

print("window route blocks n records ones extra cont thick mark m prescan lazy")
for (name, route), rows in sorted(groups.items()):
    print(name, route, len(rows), *(sum(x.get(k, 0) for x in rows)
          for k in "n r ones extra cont base_s mark m scanned lazy".split()))
print("\nOpen only, per decoded byte. m = records + extra - cont - thick + mark")
for (name, route), rows in sorted(groups.items()):
    if route != "OPEN":
        continue
    total = sum(x["out"] for x in rows)
    print(name, total, *(f"{sum(x[k] for x in rows)/total:.7f}"
                        for k in "r extra cont base_s mark m".split()))

model = CostPlanner()
prices = model._non_open_prices()
unit = prices["within_cap_ns_per_rec_1t"] * prices["clk_scale_10t_over_1t"]
print(f"\nDefault 10t_par_fused shared scan sensitivity {unit:.6f} ns/record.")
print("window scans paid records raw_m_excess A_replays B_replays A_ceiling_ns/r B_ceiling_ns/r free_cpu_ms")
for name in sorted({key[0] for key in groups}):
    scans = [x for route in ("OPEN", "OTHER") for x in groups[name, route] if x["scanned"]]
    paid = sum(x["scanned"] for x in scans)
    records = sum(x["r"] for x in scans)
    raw_gap = sum(x["raw_m"] - x["base_m"] for x in scans)
    fb = [sum(x["scanned"] * x[k] for x in scans) for k in ("fa", "fb")]
    print(name, len(scans), paid, records, raw_gap,
          *(sum(x[k] for x in scans) for k in ("fa", "fb")),
          *(f"{(paid - f)*unit / records:.6f}" if records else "-" for f in fb),
          f"{paid*unit/1e6:.6f}")
    if name == "wikidata":
        oracle = model.predict(IdeaSpec(extra_ms_x1=-paid * unit / 1e6), mode="10t_par_fused")
        base = oracle["baseline"]["wall_ms"]
        free = oracle["predicted"]["wall_ms"]
        print(f"x4 planner baseline {base:.6f} ms, zero-cost scan {free:.6f} ms, "
              f"gross room {100*(1-free/base):.5f}%")
