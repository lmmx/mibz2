#!/usr/bin/env python3
"""Self-tests for the i9-10900K cost-map performance planner (`plan.py`)."""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from plan import CostPlanner, IdeaSpec, load_counts_tsv, load_lean_json, run_retrospective_validation  # noqa: E402


def test_baseline_modes_reconcile() -> None:
    p = CostPlanner(build="default")
    r1 = p.predict(IdeaSpec(name="base"), mode="1t")
    r1f = p.predict(IdeaSpec(name="base"), mode="1t_fused")
    r10s = p.predict(IdeaSpec(name="base"), mode="10t_stream")
    r10pf = p.predict(IdeaSpec(name="base"), mode="10t_par_fused")

    assert 1100.0 < r1["baseline"]["wall_ms"] < 1140.0
    assert 930.0 < r1f["baseline"]["wall_ms"] < 970.0
    assert 147.0 < r10s["baseline"]["wall_ms"] < 152.0
    assert r10s["baseline"]["binding_station"] == "scanner (1 core)"
    assert r10pf["baseline"]["wall_ms"] < 115.0
    assert abs(r1["delta"]["wall_ms"]) < 1e-9


def test_scanner_bound_kappa_zero() -> None:
    p = CostPlanner(build="default")
    # Cutting a worker stage on scanner-bound 10t_stream must not move wall time
    r = p.predict(IdeaSpec(name="v6b", impls={"elimination": "V6_in_ctx", "elim_construct": "V6b"}), mode="10t_stream")
    assert r["predicted"]["kappa_worker"] == 0.0
    assert abs(r["delta"]["wall_ms"]) < 1e-9
    assert r["delta"]["cpu_ms"] < -10.0


def test_breakeven_tradeoff_and_pure_reduction() -> None:
    p = CostPlanner(build="default")
    # Tradeoff: cut m by 20%, increase steps by 50%
    r = p.predict(IdeaSpec(name="tradeoff", count_deltas={"m": "-20%", "steps": "+50%"}), mode="1t_fused")
    be = r["breakeven"]
    assert be["has_count_change"] is True
    assert be["kind"] == "tradeoff"
    assert be["breakeven_added_price_ratio"] > 0.0

    # Pure reduction: Zorich batches replacing steps
    rz = p.predict(IdeaSpec(name="zorich", count_deltas={"steps": f"={p.c1['zorich_batches']}"}), mode="1t")
    bez = rz["breakeven"]
    assert bez["kind"] == "pure_count_reduction"
    assert abs(bez["breakeven_new_unit_price_ratio"] - (p.c1["steps"] / p.c1["zorich_batches"])) < 1e-3


def test_counts_tsv_and_lean_json_inputs() -> None:
    p = CostPlanner(build="default")
    # Baseline block-costs.tsv must reproduce baseline to 0.0 ms
    c_tsv = load_counts_tsv(HERE / "results/block-costs.tsv")
    r_tsv = p.predict(IdeaSpec(name="from_tsv", counts_override_x1=c_tsv), mode="1t_fused")
    assert abs(r_tsv["delta"]["wall_ms"]) < 1e-6

    # Lean JSON ratio input
    with tempfile.TemporaryDirectory() as td:
        lp = Path(td) / "lean.json"
        lp.write_text(json.dumps({"ratios": {"readoutTourLength": 0.80, "steps": 1.20}}))
        c_lean = load_lean_json(lp, p.c1)
        r_lean = p.predict(IdeaSpec(name="from_lean", counts_override_x1=c_lean), mode="1t_fused")
        assert r_lean["delta"]["wall_ms"] < 0.0


def test_retrospective_validation_matches_key_cases() -> None:
    p = CostPlanner(build="default")
    cases = {c["id"]: c for c in run_retrospective_validation(p)}
    # V6 in context 1T must be within 1 pp of actual i9 cycles (0.9974)
    assert abs(cases["v6_in_context_1t"]["pred_wall_ratio"] - cases["v6_in_context_1t"]["actual_cycles_ratio"]) < 0.01
    # Fused settle 1T must be within 1 pp of m3-anchored actual
    assert abs(cases["fused_settle_1t"]["pred_wall_ratio"] - cases["fused_settle_1t"]["actual_wall_ratio"]) < 0.01
    # Idea 4 and residual elimination must both predict regressions (> 1.0)
    assert cases["idea4_fanout1"]["pred_wall_ratio"] > 1.05
    assert cases["residual_elim_row140"]["pred_wall_ratio"] > 1.50


def test_cli_smoke() -> None:
    out = subprocess.check_output(
        [sys.executable, str(HERE / "plan.py"), "predict", "--mode", "1t_fused", "--delta", "m=-10%", "--json"],
        text=True,
    )
    d = json.loads(out)
    assert d["delta"]["wall_ms"] < 0.0
    assert d["predicted"]["gb_s"] > d["baseline"]["gb_s"]


if __name__ == "__main__":
    test_baseline_modes_reconcile()
    test_scanner_bound_kappa_zero()
    test_breakeven_tradeoff_and_pure_reduction()
    test_counts_tsv_and_lean_json_inputs()
    test_retrospective_validation_matches_key_cases()
    test_cli_smoke()
    print("All plan.py tests passed.")
