"""Check the two terminal projection logs and price only the changed constructor."""

from __future__ import annotations

import csv
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
MAP = HERE.parents[1] / "cost-map"
sys.path.insert(0, str(MAP))
from plan import CostPlanner, IdeaSpec

MODE = "10t_direct"
STAGES = ["elim_construct", "elimination"]
COLUMNS = "n m strips init_nodes steps puts g0 g1 q0 q1 final_nodes put_bytes".split()


def load(path):
    rows = {"main": [], "held": []}
    ns = {}
    for line in path.read_text().splitlines():
        line = line.removeprefix("test coordinates::real ... ")
        if line.startswith("rows "):
            _, panel, i, *raw = line.split()
            assert int(i) == len(rows[panel])
            row = dict(zip(COLUMNS, map(int, raw), strict=True))
            assert row["init_nodes"] == row["strips"] + row["g0"] + row["g1"]
            for side in "01":
                assert row["g" + side] + row["q" + side] == row["final_nodes"]
            rows[panel].append(row)
        if line.startswith("time "):
            _, panel, r, arm, time = line.split()
            key = (panel, int(r), int(arm))
            assert key not in ns and int(time) > 0
            ns[key] = int(time)
    assert len(ns) == 60 and len(rows["held"]) == 80 and len(rows["main"]) == 233
    return rows, ns


def main():
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    planner = CostPlanner(release="0.5.35")
    with (MAP / "results/block-costs.tsv").open() as f:
        base = [r for r in csv.DictReader(f, delimiter="\t") if r["is_open"] == "1"]
    costs = planner.predict(IdeaSpec(), MODE)
    target = costs["baseline"]["total_cpu_ms"] * 0.03
    charge = sum(costs["stages"][stage]["base_ms"] for stage in STAGES)
    print(f"Required CPU saving {target:.3f} ms of {charge:.3f} ms = {target / charge:.4%}")
    results = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "results"
    records = None
    for build in ["default", "jcc32"]:
        rows, ns = load(results / f"coordinates-{build}.txt")
        if records is None:
            records = rows
            for ours, stock in zip(rows["main"], base, strict=True):
                for key in ours.keys() & stock.keys():
                    assert ours[key] == int(stock[key]), (stock["block"], key, ours[key], stock[key])
            for name, panel in rows.items():
                print(name, {k: sum(item[k] for item in panel) for k in COLUMNS})
        assert rows == records
        for arm, name in enumerate(["B", "AB"], 1):
            ratios = {
                p: median(ns[p, r, arm] / ns[p, r, 0] for r in range(1, 10))
                for p in rows
            }
            prices = {stage: f"{ratios['main']}x" for stage in STAGES}
            idea = IdeaSpec(name=name, price_deltas=prices)
            result = planner.predict(idea, MODE)["delta"]
            with_seal = IdeaSpec(price_deltas={**prices, "elim_seal": f"{ratios['main']}x"})
            sensitivity = planner.predict(with_seal, MODE)["delta"]["wall_pct"]
            ok = ratios["held"] <= 1 and result["wall_pct"] <= -3
            print(f"{build} {name}: held {ratios['held']:.4f}, main {ratios['main']:.4f}, "
                  f"wall {result['wall_pct']:+.3f}%, incl. seal {sensitivity:+.3f}%, "
                  f"{'pass' if ok else 'STOP'}")
            for corpus in ("text", "runs", "pattern", "records", "random"):
                guard = planner.predict_corpus(idea, corpus, MODE)
                assert guard["blocks_open"] == 0 and abs(guard["wall_pct"]) < 1e-8


if __name__ == "__main__":
    main()
