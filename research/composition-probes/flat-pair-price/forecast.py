"""Frozen prior, using only targets, census counts and earlier evidence."""
import csv
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
R = ROOT / "research"
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(R / "cost-map"))
import plan  # noqa: E402

SHIP = "90c711f875f14a39f96aa0f709f6cbe6b8cb3410"
HILL = "31a59413c85186f56264b61d3a1120a9319de2d2"
A1 = "b607368cb83d9449b9428da01ed86b6e6b2c4481"
MODE = "10t_par_fused"
ARMS = ("ship", "flat", "D1_bm8", "N1_hybrid32_dag", "N2_hybrid16_dag",
        "P17", "P33", "P65", "H17", "H33", "H65")
TERMS = ("elim_construct", "elimination", "elim_seal")
CUTS = (17, 33, 65)
OLD = HERE.parent / "ordered-lane-settlement"
ROUNDS = 22
START = 37
CPU = 2


def census(k):
    with (OLD / "pairs.tsv").open() as f:
        return {r["metric"]: int(r[str(k)]) for r in csv.DictReader(f, delimiter="\t")}


def prior_ms(k, steps):
    # Hypotheses, not fitted prices. One logical read + write per copy.
    s = census(k)
    extra = sum(s[key] for key in ("descriptor_reads", "descriptor_writes", "node_reads", "node_writes"))
    return 4e-6 * (.006 * (extra - 2*s["saved"]) + .12*steps + .15*s["node_reads"]/4
                   + 5*s["deferred"] + 4*s["pair_reads"] + 7*s["seal_copies"])


def estimate(build):
    p = plan.CostPlanner(build)
    reference = json.loads((R / "retained-rank-stack/i9/prediction.json").read_text())
    parent = reference["timing_predictions"][build]["wikidata_x4_10t"]["pred_ms"]
    history = {"default": 94.494, "jcc32": 94.980}[build]
    rank = json.loads((HERE.parent / "rank-gap-streams/results/rust-1.99.1/prediction.json").read_text())[build]
    prices = rank["local_train_ns_per_strip"]
    ranks = (prices["rank"]["build_ns"] - prices["control"]["build_ns"])*rank["assumed_i9_scale"]
    base = p.predict(plan.IdeaSpec(), MODE)
    v = p.prices_doc["v6_in_context"]["v6_in_context_ratios"]
    stages = {s: base["stages"][s]["base_ms"] for s in TERMS}
    stages["elim_construct"] *= v["V6b_elim_construct_vs_master"]
    stages["elim_construct"] += 4e-6 * ranks * sum(int(b["strips"]) for b in p.block_rows)
    stages["elimination"] *= v["V6b_elimination_vs_master"]
    span = sum(stages.values())
    scale = base["baseline"]["wall_ms"] / base["baseline"]["total_cpu_ms"]
    # Context priors. D1/N1/N2 are comparators. P changes only the
    # representation on the worker stack. H also adopts BM8 and D5.
    ratios = {"ship": 1., "flat": 1.05, "D1_bm8": 1.015}
    ratios["N1_hybrid32_dag"] = ratios["D1_bm8"] * (1.110 if build == "default" else 1.087)
    ratios["N2_hybrid16_dag"] = ratios["D1_bm8"] * (1.236 if build == "default" else 1.166)
    costs = {}
    for code, label in [("P", "flat"), ("H", "D1_bm8")]:
        for k in CUTS:
            costs[str(k)] = prior_ms(k, sum(int(b["steps"]) for b in p.block_rows))
            ratios[code + str(k)] = ratios[label] + costs[str(k)] / span
    assert list(ratios) == list(ARMS)
    return {"parent_ms": parent, "flatq_history_ms": history, "gate_ms": .97*parent,
            "scale": scale, "stage_proxy_cpu_ms_x4": stages, "span_cpu_ms_x4": span,
            "max_gate_ratio": 1 - .03*parent / (scale*span),
            "prior_net_pair_cpu_ms_x4": costs,
            "arms": {arm: {"ratio": r, "wall_ms": parent + scale*span*(r-1),
                           "history_ms": history + scale*span*(r-1)}
                     for arm, r in ratios.items()}}


def forecast():
    return {"parent": SHIP, "features": "par-fused,worker-kernel-stack,retained-ranks",
            "hill": HILL, "history": A1, "primary": "P33", "rounds": ROUNDS, "cpu": CPU,
            "warmups": 2, "stride": START, "blocks": 233,
            "corpus_sha256": "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
            **{b: estimate(b) for b in ("default", "jcc32")}}


if __name__ == "__main__":
    print(json.dumps(forecast(), indent=2))
