#!/usr/bin/env python3
"""Unit tests for the shared Open+non-Open per-block cost model, deterministic router,
#3800 FlatQ STOP reproduction, and asymmetric Wikidata-kill vs guardrail-flag screening."""
from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from plan import CostPlanner, IdeaSpec, reproduce_flatq_stop_3800  # noqa: E402


def test_deterministic_routing_counts() -> None:
    p = CostPlanner(build="default")
    res = p.predict_all_corpora(IdeaSpec(name="base"), mode="10t_par_fused", split_flatq=True)
    expected = {
        "wikidata": (431, 233, 198, 150),
        "text": (8, 0, 8, 1),
        "runs": (1, 0, 1, 1),
        "pattern": (6, 0, 6, 6),
        "records": (3, 0, 3, 0),
        "random": (3, 0, 3, 0),
    }
    for corpus, (tot, op, non_op, sf_w) in expected.items():
        r = res["corpora"][corpus]
        assert r["blocks_total"] == tot, f"{corpus}: {r['blocks_total']} != {tot}"
        assert r["blocks_open"] == op, f"{corpus}: {r['blocks_open']} != {op}"
        assert r["blocks_non_open"] == non_op, f"{corpus}: {r['blocks_non_open']} != {non_op}"
        assert r["sf_wasted"] == sf_w, f"{corpus}: {r['sf_wasted']} != {sf_w}"


def test_shared_model_validation_within_15pct() -> None:
    p = CostPlanner(build="default")
    rep = reproduce_flatq_stop_3800(p)
    assert rep["shared_prices_only"] is True
    for key, bv in rep["baseline_validation"].items():
        assert bv["within_15pct"], f"{key} exceeded 15%: {bv['base_err_pct']}%"


def test_flatq_stop_reproduced() -> None:
    p = CostPlanner(build="default")
    rep = reproduce_flatq_stop_3800(p)
    r1 = rep["flatq_stop_cells"]["runs_1t"]
    r10 = rep["flatq_stop_cells"]["runs_10t"]
    wd = rep["wikidata_hidden_loss"]["wikidata_10t_x4"]
    assert r1["pred_sf_ratio"] > 1.05
    assert r10["pred_sf_ratio"] > 1.03
    assert wd["non_open_sf_wasted_x1"] == 150
    assert 0.0 < wd["non_open_waste_wall_ms_x4"] < 0.5
    assert rep["counter_check_3800"]["mechanism_verdict"] == "UNEXPLAINED_RESIDENCY_ABSENT"


def test_routed_pre_mtf_gate_eliminates_runs_and_wikidata_waste() -> None:
    p = CostPlanner(build="default")

    # rle2_exact: 0 FP and 0 FN across all 6 corpora (but 316.6 ms x4 CPU, too slow to deploy)
    exact = p.predict_all_corpora(
        IdeaSpec(name="routed_flatq_exact"),
        mode="10t_par_fused",
        split_flatq=True,
        pre_mtf_gate="rle2_exact",
    )
    for corpus in ("wikidata", "text", "runs", "pattern", "records", "random"):
        assert exact["corpora"][corpus]["sf_wasted"] == 0, f"rle2_exact wasted on {corpus}"
    assert exact["corpora"]["wikidata"]["sf_accepted"] == 233

    # sym_open_hmin_16384: 0 waste on wikidata/runs/pattern/records/random, 1 FP on text#7, 233 accepted
    hmin = p.predict_all_corpora(
        IdeaSpec(name="routed_flatq_hmin16384"),
        mode="10t_par_fused",
        split_flatq=True,
        pre_mtf_gate="sym_open_hmin_16384",
    )
    for corpus in ("wikidata", "runs", "pattern", "records", "random"):
        assert hmin["corpora"][corpus]["sf_wasted"] == 0, f"hmin16384 wasted on {corpus}"
    assert hmin["corpora"]["text"]["sf_wasted"] == 1
    assert hmin["corpora"]["wikidata"]["sf_accepted"] == 233

    # takes_runs_and_rle2_w64_64: 0 FP across all 6 corpora, 12 FNs on wikidata (221 accepted)
    w64 = p.predict_all_corpora(
        IdeaSpec(name="routed_flatq_w64_64"),
        mode="10t_par_fused",
        split_flatq=True,
        pre_mtf_gate="takes_runs_and_rle2_w64_64",
    )
    for corpus in ("wikidata", "text", "runs", "pattern", "records", "random"):
        assert w64["corpora"][corpus]["sf_wasted"] == 0, f"w64_64 wasted on {corpus}"
    assert w64["corpora"]["wikidata"]["sf_accepted"] == 221

    # takes_runs_and_rle2_w32_64: 0 wikidata waste, 222 accepted (11 FNs), still 1 FP on runs#0
    w32 = p.predict_all_corpora(
        IdeaSpec(name="routed_flatq_w32_64"),
        mode="10t_par_fused",
        split_flatq=True,
        pre_mtf_gate="takes_runs_and_rle2_w32_64",
    )
    assert w32["corpora"]["wikidata"]["sf_wasted"] == 0
    assert w32["corpora"]["wikidata"]["sf_accepted"] == 222
    assert w32["corpora"]["runs"]["sf_wasted"] == 1


def test_asymmetric_screening_policy() -> None:
    p = CostPlanner(build="default")
    # Guardrail risk on runs MUST NOT trigger paper_kill when Wikidata improves
    res_good_wd = p.predict_all_corpora(IdeaSpec(name="wd_win_runs_risk"), mode="10t_par_fused", split_flatq=True)
    assert res_good_wd["assessment"]["paper_kill"] is False
    assert res_good_wd["assessment"]["objective_verdict"] == "ADVANCE_TO_I9_BREADTH"
    assert any(f["corpus"] == "runs" for f in res_good_wd["assessment"]["guardrail_risk_flags"])

    # Synthetic Wikidata regression MUST trigger paper_kill
    fake = {c: dict(v) for c, v in res_good_wd["corpora"].items()}
    fake["wikidata"] = dict(fake["wikidata"], wall_ratio=1.02)
    assess = p.assess_asymmetric(fake)
    assert assess["paper_kill"] is True
    assert assess["objective_verdict"] == "KILL_ON_WIKIDATA"


if __name__ == "__main__":
    test_deterministic_routing_counts()
    test_shared_model_validation_within_15pct()
    test_flatq_stop_reproduced()
    test_routed_pre_mtf_gate_eliminates_runs_and_wikidata_waste()
    test_asymmetric_screening_policy()
    print("ALL non-Open router & asymmetric screening tests PASS")
