#!/usr/bin/env python3
"""Release profiles of plan.py: history reproduces exactly, shipped prices do not double-count."""
import json
import subprocess

import pytest

from plan import (
    HERE,
    HISTORICAL_RELEASE,
    SHIPPED_RELEASE,
    CostPlanner,
    IdeaSpec,
    boundary_table,
    provenance_report,
)

MODES = ("1t", "1t_fused", "10t_stream", "10t_direct", "10t_par_fused")
# Baselines of the historical profile, x4 ms, as they stood before release profiles existed
HISTORICAL_BASELINES = {
    "1t": 1118.85,
    "10t_stream": 149.07,
    "10t_direct": 193.56,
    "10t_par_fused": 110.04,
}


def wall(planner, mode, idea=None):
    return planner.predict(idea or IdeaSpec(), mode=mode)


def test_historical_is_the_default_and_unchanged():
    implicit, explicit = CostPlanner(), CostPlanner(release=HISTORICAL_RELEASE)
    for mode, want in HISTORICAL_BASELINES.items():
        assert wall(implicit, mode)["baseline"]["wall_ms"] == pytest.approx(want, abs=0.01)
        assert wall(explicit, mode)["baseline"]["wall_ms"] == pytest.approx(want, abs=0.01)


def test_count_weights_sum_to_one_and_are_identity_at_baseline():
    planner = CostPlanner(release=SHIPPED_RELEASE)
    for mode in MODES:
        table = planner._base_stage_table(mode)
        weighted = [v["weights"] for v in table.values() if "weights" in v]
        assert weighted, mode
        for weights in weighted:
            assert sum(weights.values()) == pytest.approx(1.0)
            assert all(w >= 0.0 for w in weights.values())
        res = wall(planner, mode)
        assert res["predicted"]["wall_ms"] == pytest.approx(res["baseline"]["wall_ms"])


def test_first_touch_does_not_follow_rows_on_fresh_output():
    planner = CostPlanner(release=SHIPPED_RELEASE)
    weights = planner._base_stage_table("10t_direct")["spelling"]["weights"]
    assert weights["out_bytes_all"] == pytest.approx(0.371, abs=0.005)
    assert weights["long_spells"] == pytest.approx(0.145, abs=0.005)


def test_first_touch_matched_record_is_descriptive_and_leaves_the_model_alone():
    planner = CostPlanner(release=SHIPPED_RELEASE)
    ft = planner.rp["first_touch"]
    assert ft["kernel_cycles_per_page"] == pytest.approx(3049.0)
    assert ft["user_cycles_per_page"] == 892
    m = planner.rp["first_touch_matched"]
    assert m["pin"].startswith("4ec4a8a9d54f")
    assert m["co_running_increment_ms"]["range"] == [2.4, 3.2]
    assert m["single_worker"]["kernel_cycles_per_page"] < m["ten_workers"]["kernel_cycles_per_page"]
    assert m["ten_workers"]["copy_cycles_per_page_populated"] > m["single_worker"]["copy_cycles_per_page_populated"]
    assert "fitted" in m["status"] or "not a fitted" in m["status"]


def test_direct_boundary_excludes_the_output_release():
    planner = CostPlanner(release=SHIPPED_RELEASE)
    boundary = planner.rp["release_boundary"]["10t_direct"]
    assert boundary["release_ms_x4"] == pytest.approx(44.13, abs=0.1)
    # call-only, with the branchless wiring estimate applied on top
    assert 140.0 < wall(planner, "10t_direct")["baseline"]["wall_ms"] < boundary["wall_call_only_ms_x4"]


def test_shipped_profile_refuses_ratios_against_unshipped_kernels():
    idea = IdeaSpec(impls={"spelling": "P6"})
    with pytest.raises(ValueError, match="relative to a pre-0.5.35 kernel"):
        wall(CostPlanner(release=SHIPPED_RELEASE), "10t_par_fused", idea)
    assert wall(CostPlanner(release=HISTORICAL_RELEASE), "10t_par_fused", idea)
    with pytest.raises(ValueError, match="default build only"):
        CostPlanner(build="jcc32", release=SHIPPED_RELEASE)


def test_stale_stages_are_reported_only_when_touched():
    planner = CostPlanner(release=SHIPPED_RELEASE)
    idea = IdeaSpec(price_deltas={"mtf_rle2": "0.9x"})
    assert wall(planner, "10t_direct", idea)["stale_stages_touched"] == {}
    idea = IdeaSpec(price_deltas={"chase_or_walk": "0.9x"})
    assert list(wall(planner, "10t_direct", idea)["stale_stages_touched"]) == ["chase_or_walk"]


def test_shipped_forecasts_against_measured_walls():
    """Forecast errors recorded in the journal; no price is fitted to these walls."""
    errors = {r["boundary"]: r["err_0535_pct"] for r in boundary_table()}
    assert errors["decode_parallel_x4_10t"] == pytest.approx(6.5, abs=0.2)
    assert errors["par_fused_engine_x4_10t"] == pytest.approx(8.1, abs=0.2)
    assert errors["stream_lent_x4_10t"] == pytest.approx(1.2, abs=0.2)
    assert errors["bzreader_x1_1t"] == pytest.approx(0.1, abs=0.2)


def test_every_priced_stage_has_a_provenance_entry():
    doc = json.loads((HERE / "price-provenance.json").read_text())
    covered = {st for e in doc["entries"] for st in e["stages"]}
    planner = CostPlanner(release=SHIPPED_RELEASE)
    for mode in MODES:
        assert set(planner._base_stage_table(mode)) <= covered, mode


def test_predict_flags_every_stage_the_registry_calls_stale():
    doc = json.loads((HERE / "price-provenance.json").read_text())
    stale = {st for e in doc["entries"] if e["status"] == "stale" for st in e["stages"]}
    planner = CostPlanner(release=SHIPPED_RELEASE)
    for mode in MODES:
        assert stale & set(planner._base_stage_table(mode)) <= set(planner.stale_stages(mode)), mode


def test_provenance_rule_invalidates_on_a_changed_file_or_build():
    """Against the stage-counter pin, whose src/ and default features differ from the release."""
    old_pin = "3271d52f660922c0d5d08856b407fa67e069f665"
    rows = {r["price"]: r for r in provenance_report(old_pin)}
    if any(r["state"] == "UNKNOWN" for r in rows.values()):
        pytest.skip("shallow clone: a pin is missing")
    assert rows["mtf_rle2"]["state"] == "INVALIDATED"
    assert "src/mtf.rs" in rows["mtf_rle2"]["changed"]
    # no source file of this entry differs, but the default build does
    assert rows["huffman_scan"]["changed"] == ["Cargo.lock", "Cargo.toml default features"]


@pytest.mark.parametrize("mode", ["1t_fused", "10t_stream", "10t_par_fused"])
def test_fused_modes_flag_spell_settle(mode):
    idea = IdeaSpec(price_deltas={"spell_settle": "0.8x"})
    assert "spell_settle" in wall(CostPlanner(release=SHIPPED_RELEASE), mode, idea)["stale_stages_touched"]


def test_streaming_saving_carries_its_caveat():
    idea = IdeaSpec(price_deltas={"huffman_scan": "0.8x"})
    res = wall(CostPlanner(release=SHIPPED_RELEASE), "10t_stream", idea)
    assert any("provisional" in c for c in res["caveats"])


def test_release_prices_match_the_evidence():
    have = subprocess.run(["git", "cat-file", "-e", "origin/evidence"], cwd=HERE, capture_output=True)
    if have.returncode != 0:
        pytest.skip("origin/evidence not fetched")
    done = subprocess.run(["python3", "calibrate_release.py", "--check"], cwd=HERE, capture_output=True, text=True)
    assert done.returncode == 0, done.stderr
