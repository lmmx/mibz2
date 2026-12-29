#!/usr/bin/env python3
"""Executable price inequalities for a differently factored BWT inverse.

The unit of a price is one logical event in one block. Convert CPU ns to
whole-call ms only after placing the original and replacement events on
the same decode_parallel route. Split readbacks transport ratios to x1,
never a newly fitted price. See README.md for the budget inversion.
"""

from __future__ import annotations

from collections import Counter
import math
import sys

from replay import HERE, crosscheck, read
import plan

MODE = "10t_direct"
P = plan.CostPlanner(release="0.5.35")
BASE = P.predict(plan.IdeaSpec(name="unchanged"), MODE)
C1 = P.c1
PRICE = P._base_stage_table(MODE)
BASE_MS = {k: v["base_ms"] for k, v in BASE["stages"].items()}
WALL = BASE["baseline"]["wall_ms"]
TARGET = C1["out_bytes_all"] * 4 / 1e7
KAPPA = BASE["predicted"]["kappa_worker"]
ALPHA = plan.COMPOSITION_OVERLAP_ALPHA
GOAL = 0.03
EXACT_LONG = 1708051
ZERO = BASE_MS["pass1"] * P._pass1_zero_weight(
    MODE, BASE_MS["pass1"], P.pass1_out_zero_bytes_x4(MODE)
)
LOOP = BASE_MS["pass1"] - ZERO
PASS_OTHER = ZERO + LOOP * (0.41 / 0.77) * (1 - C1["mtf_runs"] / C1["mtf_runs_all"])
SPELL = {k: w * BASE_MS["spelling"] for k, w in PRICE["spelling"]["weights"].items()}
WIRE = {k: w * BASE_MS["wiring"] for k, w in PRICE["wiring"]["weights"].items()}
CHANGE = ("m", "strips", "steps", "bands", "long_spells")


def wall(net_saved, alpha=ALPHA):
    """Apply the composition haircut exactly once to positive CPU savings."""
    return WALL - KAPPA * (net_saved - alpha * max(net_saved, 0))


def need(target, alpha=ALPHA):
    """Required x4 CPU-ms saving for the target wall."""
    return (WALL - target) / (KAPPA * (1 - alpha))


def ns(budget, count):
    """Maximum affordable nanoseconds per event for an x4 CPU-ms budget."""
    assert count > 0
    return budget * 1e6 / (4 * count)


def whole():
    """Show disjoint charges and explicitly overlapping deletion experiments."""
    # Disjoint ledger. These are counterfactual deletions of CHARGES,
    # neither executable proposals nor machine-independent lower bounds.
    classes = {
        "input syntax + magic": BASE_MS["huffman_scan"] + BASE_MS["magic_scan"],
        "inverse MTF and runs": BASE_MS["mtf_rle2"],
        "run handoff + Pass1": BASE_MS["pass1"],
        "induction + seal": sum(BASE_MS[x] for x in ("elim_construct", "elimination", "elim_seal")),
        "wire": BASE_MS["wiring"],
        "chase": BASE_MS["chase_or_walk"],
        "row spelling": SPELL["m"],
        "LONG": SPELL["long_spells"],
        "fresh touch": SPELL["out_bytes_all"],
        "RLE1 + CRC": BASE_MS["rle1"] + BASE_MS["crc"],
        "fallback + remainder": BASE_MS["other_overhead"] + BASE_MS["fallback_bwt"],
    }
    assert math.isclose(sum(classes.values()), BASE["baseline"]["total_cpu_ms"])
    print(
        "direct x4 model %.6f ms, target %.7f ms, composed deletion needs %.3f core-ms"
        % (WALL, TARGET, need(TARGET))
    )
    print("class\tcore_ms\tfree_raw_ms\tfree_composed_ms\tbudget_at_10")

    def show(name, cost):
        print(
            f"{name}\t{cost:.3f}\t{wall(cost, 0):.3f}\t{wall(cost):.3f}\t{cost - need(TARGET):.3f}"
        )

    for name, cost in classes.items():
        show(name, cost)
    # Each range is an independent hypothetical. Overlapping rows cannot be added.
    for label, idx in [
        ("both rank crossings (Pass1 + wire)", [2, 4]),
        ("wire + walk + variable spell", [4, 5, 6, 7]),
        ("build (Pass1 through wire)", [2, 3, 4]),
        ("all retained m terms", [5, 6]),
        ("entire inverse (including LONG)", list(range(2, 8))),
        ("from MTF through LONG", list(range(1, 8))),
    ]:
        extra = WIRE["m"] + LOOP * (0.07 / 0.77) if label.startswith("all retained") else 0
        show(label, sum(list(classes.values())[i] for i in idx) + extra)
    print("held-fixed sensitivity removes 117 core-ms from any ceiling deleting all row spelling")
    print(
        "marginal wire ns",
        ns(WIRE["m"], C1["m"]),
        "band",
        ns(WIRE["bands"], C1["bands"]),
        "LONG ns at 10T",
        ns(SPELL["long_spells"], C1["long_spells"]),
    )


def totals(rows):
    """Aggregate each alternative on original Open blocks only."""
    by_arm = {}
    for r in rows:
        if r["route"].startswith("open_"):
            by_arm.setdefault(r["arm"], Counter()).update(
                {k: int(x) for k, x in r.items() if x.isdigit()}
            )
    return by_arm


def price(base, arm, events=None):
    """Map a change on Open blocks to x1. Input, fallbacks and output fixed.

    The planner's 'mtf_runs_all' counts capped records. Change Pass1 alone.
    The small hook gap in the historical LONG baseline is held fixed. Move
    the price by the exact change in width-weighted visits.
    """
    scale = {k: arm[k] / base[k] for k in (*CHANGE, "records", "n")}
    assert scale["n"] == 1 and base["input_records"] == arm["input_records"]
    counts = {k: scale[k] * C1[k] for k in CHANGE}
    counts["long_spells"] = C1["long_spells"] + (scale["long_spells"] - 1) * EXACT_LONG
    changed = C1["mtf_runs"] * scale["records"]
    ratio = 1 + (changed - C1["mtf_runs"]) / C1["mtf_runs_all"]
    # The planner shares one count between MTF and Pass1. Compensate
    # only that alias on MTF, leaving its original count times price
    # exactly intact. Pass1 mixes record, m, strip and zero terms.
    counts["mtf_runs_all"] = C1["mtf_runs_all"] * ratio
    idea = plan.IdeaSpec(
        name="transport",
        counts_override_x1=counts,
        price_abs_ns={"mtf_rle2": PRICE["mtf_rle2"]["ns"] / ratio},
    )
    pred = P.predict(idea, MODE)
    stages = pred["stages"]
    for st in (
        "magic_scan",
        "huffman_scan",
        "mtf_rle2",
        "crc",
        "fallback_bwt",
        "rle1",
        "other_overhead",
    ):
        assert abs(stages[st]["delta_ms"]) < 1e-8
    gross = sum(-s["delta_ms"] for s in stages.values())
    assert math.isclose(wall(gross), pred["predicted"]["wall_ms"], abs_tol=1e-7)
    # Unexplained time could be invariant to fewer rows. Never credit touch.
    fixed = gross - 117 * (1 - scale["m"])
    wire_gain = -stages["wiring"]["delta_ms"]

    def wire(m_ns, b_ns):
        return 4e-6 * ((C1["m"] - counts["m"]) * m_ns + (C1["bands"] - counts["bands"]) * b_ns)

    corners = [wire(m, b) for m in (0.294, 0.453) for b in (3.5, 8.1)]
    low = fixed - wire_gain + min(corners)
    high = gross - wire_gain + max(corners)
    # The full-replacement ceiling includes remaining Pass1 for Open records.
    # Keep the intercept (non-Open counts) paid at the planner's price.
    residual = stages["pass1"]["cand_ms"] - PASS_OTHER
    assert math.isclose(
        residual,
        LOOP
        * (0.41 * changed / C1["mtf_runs_all"] + 0.07 * scale["m"] + 0.29 * scale["strips"])
        / 0.77,
    )
    units = C1["mtf_runs"] / base["input_records"]
    maximal = units * base["input_runs"]
    joins = units * (arm["joins_d"] + arm["joins_k"] + arm["joins"])
    if events is not None:
        for k, v in events.items():
            print(k, "%.4f" % ns(gross - need(0.97 * WALL), v * units))
    need3 = need((1 - GOAL) * WALL)

    def per(cost):
        return ns(cost - need3, maximal)

    return dict(
        m_pct=100 * (1 - scale["m"]),
        runs_pct=100 * (1 - arm["runs"] / base["runs"]),
        bands_pct=100 * (scale["bands"] - 1),
        long_pct=100 * (scale["long_spells"] - 1),
        free_wall=wall(gross),
        gross=gross,
        spare=gross - need3,
        inc_run=per(gross),
        fixed_run=per(fixed),
        low_run=per(low),
        high_run=per(high),
        inc_record=ns(gross - need3, C1["mtf_runs"]),
        per_join=ns(gross - need3, joins),
        fused_run=per(gross + residual),
        fused_fixed=per(fixed + residual),
        fused_high=per(high + residual),
        even_run=ns(gross, maximal),
        even_fused_high=ns(high + residual, maximal),
        **{f"save_{k}": -v["delta_ms"] for k, v in stages.items() if abs(v["delta_ms"]) > 1e-7},
    )


def post_edit(rows, path=HERE / "edits.tsv"):
    """Replace sealed counts by the post-edit observable."""
    edits = {(r["block"], r["arm"]): r for r in read(path)}

    def edit(r):
        if not r["route"].startswith("open_"):
            return r
        e = edits[r["block"], r["arm"]]
        assert (e["m"], e["sealed_long"], e["skip"]) == (r["m"], r["long_spells"], r["skip"])
        return {**r, "long_spells": e["post_long"]}

    return [edit(r) for r in rows]


def table(rows, label):
    """Print the split screen and choose its largest per-run allowance."""
    sums = totals(rows)
    base = sums["id"]
    if label == "all":
        for k in CHANGE:
            assert base[k] == (EXACT_LONG if k == "long_spells" else C1[k]), (k, base[k])
        assert base["input_records"] == C1["mtf_runs"]
    scores = {a: price(base, counts) for a, counts in sums.items() if a != "id"}
    print(f"{label} Open, deltas transported to x1 before x4 composition")
    fields = list(next(iter(scores.values())))
    print("arm\t" + "\t".join(fields))
    for a, score in scores.items():
        print(a + "\t" + "\t".join(f"{score[k]:.4f}" for k in fields))
    return max(scores, key=lambda a: scores[a]["inc_run"])


def singleton(rows):
    """Check the universal singleton envelope and score its locked byte."""
    candidates = read(HERE / "C/blocks.tsv")
    pos = max(
        read(HERE / "C/potential.tsv"),
        key=lambda row: (int(row["exterior_thin"]), -int(row["byte"])),
    )
    assert pos["byte"] == "52"
    controls = {(r["corpus"], r["block"]): r for r in post_edit(rows) if r["arm"] == "id"}
    assert len(candidates) == len(controls) == 452
    seen = set()
    for r in candidates:
        key = r["corpus"], r["block"]
        assert key not in seen
        seen.add(key)
        ctl = controls[key]
        for k in ("split", "route", "n", "out_bytes", "input_runs", "input_records", "p"):
            assert r[k] == ctl[k]
        assert int(ctl["m"]) <= int(r["m"]) + int(r["exterior_thin"]) + 1
    both = list(controls.values()) + candidates
    for split in ("train", "hold", "all"):
        subset = [r for r in both if split == "all" or r["split"] == split]
        if split == "train":
            assert totals(subset)["C"]["exterior_thin"] == int(pos["exterior_thin"])
        table(subset, split)


if __name__ == "__main__":
    whole()
    train = read(HERE / "train.tsv")
    crosscheck(train)
    winner = table(train, "train")
    print("winner", winner)
    if "--train" not in sys.argv:
        lock = (HERE / "LOCK").read_text().strip().split(",")
        assert lock == ["id", winner]
        hold = read(HERE / "hold.tsv")
        guard = read(HERE / "guard.tsv")
        seen = crosscheck(train + hold + guard)
        assert len(seen) == 452
        assert not totals(guard)
        table(post_edit(hold), "hold")
        table(post_edit([r for r in train if r["arm"] in lock] + hold), "all")
        singleton([r for r in train + hold + guard if r["arm"] == "id"])
