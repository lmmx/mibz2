"""Reconcile the two independent Open censuses before pricing any extraction."""
import csv
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
RESEARCH = HERE.parents[1]
RANK = HERE.parent / "rank-gap-streams/results/rust-1.99.1"
sys.path.insert(0, str(RESEARCH / "cost-map"))
import plan  # noqa: E402

MODE = "10t_par_fused"
PAR = "a736fc3105f045d0b902542cc90d775846b7c2d4"
SPLIT = "6efb039ecb2ed8d5ecc57b51a078aac3f16a36de"
RANKED = "b607368cb83d9449b9428da01ed86b6e6b2c4481"


def require(ok, what):
    if not ok:
        raise ValueError(what)


def census(p):
    with (RANK / "counts.tsv").open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    rr = {int(r["block"]): {k: int(v) for k, v in r.items()} for r in rows}
    require(len(rr) == len(rows) == len(p.block_rows) == 233, "Open cardinality")
    require(set(rr) == {r["block"] for r in p.block_rows}, "Open identity")
    for r in p.block_rows:
        a = rr[r["block"]]
        for x, y in (("cap127", "mtf_runs"), ("m", "tour_len"), ("m", "m"),
                     ("n", "spelled_len"), ("n", "n"), ("strips", "strips"),
                     ("nodes", "init_nodes")):
            require(a[x] == r[y], (a["block"], x, y))
        require(r["steps"] == sum(r[x] for x in ("bot_wins", "top_wins", "equal", "self_close")),
                ("branch identity", a["block"]))
    counts = {k: sum(r[k] for r in rr.values()) for k in
              ("n", "runs", "cap127", "raw_strips", "thin_runs", "strips", "m", "nodes")}
    for k in ("steps", "tour_len", "spelled_len", "long_spells", "bands", "out_bytes"):
        counts[k] = int(sum(r[k] for r in p.block_rows))
    for k in counts.keys() & p.c1.keys():
        require(counts[k] == p.c1[k], k)
    return counts


def calibrate(p):
    w = census(p)
    # Activation and cold allocation are separate from Open savings in #3811.
    fallback = {}
    for corpus in ("wikidata", "runs", "text", "pattern", "records", "random"):
        r = p.predict_corpus(plan.IdeaSpec(), corpus, MODE, split_flatq=True)
        fallback[corpus] = {k: r[k] for k in (
            "blocks_total", "blocks_open", "sf_wasted", "non_open_waste_wall_ms",
            "base_wall_ms", "pred_wall_ms", "wall_ratio")}
    fused = p.predict(plan.IdeaSpec(), MODE)["predicted"]["wall_ms"]
    direct = p.predict(plan.IdeaSpec(), "10t_direct")["predicted"]["wall_ms"]
    ranks = json.loads((RANK / "prediction.json").read_text())[p.build]
    ns = ranks["change_per_strip_i9_ns"]
    rank_delta = p.predict(plan.IdeaSpec(extra_ms_x1=w["strips"] * ns / 1e6), MODE)["delta"]["wall_ms"]
    require(math.isclose(rank_delta, ranks["planner_delta_wall_x4_ms"], abs_tol=1e-6),
            "rank forecast drift")
    # Cost even with the *entire* chase made free. No credit for an unchanged walk.
    conjugate = p.predict(plan.IdeaSpec(extra_ops_x1={"conjugate_row_4b_l3": w["m"]},
                                       price_abs_ns={"chase_or_walk": 0.0}), MODE)
    wd = fallback["wikidata"]
    require(direct > fused and wd["wall_ratio"] < 1 and rank_delta < 0, "win signs")
    require(fallback["runs"]["wall_ratio"] > 1, "non-Open loss")
    require(conjugate["delta"]["wall_ms"] > 0, "conjugation wall")
    require(4*w["thin_runs"] > 2*w["m"], "C3 queue expansion")
    return {
        "counts_open_x1": w,
        "par_fused": {"pin": PAR, "staged_bytes_removed_x1": w["spelled_len"],
                      "model_direct_ms": direct, "model_fused_ms": fused,
                      "measured_direct_ms": 182.53, "measured_fused_ms": 109.08},
        "splitMTF": {"pin": SPLIT, "continuations_removed_x1": w["cap127"] - w["runs"],
                     "measured_ms": [102.4245, 101.5305], "verdict": "STOP",
                     "calibrated_router": fallback},
        "retained": {"parent": SPLIT, "pin": RANKED, "strip_touches_removed_x1": 2*w["strips"],
                     "net_ns_per_strip": ns, "delta_ms": rank_delta,
                     "forecast_ms": 98.614 + rank_delta, "measured_ms": [98.614, 94.494]},
        "loss_controls": {"C3_extra_queue_bytes_x1": 4*w["thin_runs"] - 2*w["m"],
                          "conjugation_even_with_free_chase_delta_ms": conjugate["delta"]["wall_ms"]},
    }


if __name__ == "__main__":
    print(json.dumps(calibrate(plan.CostPlanner()), indent=2, sort_keys=True))
