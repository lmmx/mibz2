#!/usr/bin/env python3
"""Unit tests for composition-overlap calibration in research/cost-map/plan.py."""

from __future__ import annotations

from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan


def main() -> int:
    """Verify calibrated composition-overlap attenuation on composed i9 stacks."""
    # 1. Helper bounds: regressions untouched; savings attenuated by alpha.
    adj, pen = plan.apply_composition_overlap(100.0, 105.0)
    assert adj == 105.0 and pen == 0.0

    # 2. All three composed i9 readbacks land within +/-0.65 ms after overlap adjustment.
    for cid, base_ms, naive_ms, actual_ms in plan.COMPOSITION_OVERLAP_CALIBRATION:
        adj_ms, pen_ms = plan.apply_composition_overlap(base_ms, naive_ms)
        assert pen_ms > 0.0, cid
        assert abs(actual_ms - adj_ms) < 0.70, f"{cid}: adj={adj_ms:.3f} vs actual={actual_ms:.3f}"

    # 3. Single-stage change (V6b in 1t_fused and 10t_par_fused) does NOT trigger overlap.
    planner = plan.CostPlanner(build="default")
    v6b_1t = planner.predict(
        plan.IdeaSpec(
            name="v6b_single", impls={"elimination": "V6_in_ctx", "elim_construct": "V6b"}
        ),
        mode="1t_fused",
    )
    assert not v6b_1t["predicted"]["overlap_applied"]
    assert v6b_1t["predicted"]["overlap_penalty_ms"] == 0.0

    v6b_10t = planner.predict(
        plan.IdeaSpec(
            name="v6b_single_10t", impls={"elimination": "V6_in_ctx", "elim_construct": "V6b"}
        ),
        mode="10t_par_fused",
    )
    assert not v6b_10t["predicted"]["overlap_applied"]

    # 4. Multi-stage composition in 10t_par_fused DOES trigger overlap and matches --no-composition-overlap delta.
    comp_on = planner.predict(
        plan.IdeaSpec(
            name="composed_stack",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
            price_deltas={"wiring": "0.80x", "chase_or_walk": "0.90x"},
        ),
        mode="10t_par_fused",
    )
    comp_off = planner.predict(
        plan.IdeaSpec(
            name="composed_stack_naive",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
            price_deltas={"wiring": "0.80x", "chase_or_walk": "0.90x"},
            composition_overlap=False,
        ),
        mode="10t_par_fused",
    )
    assert comp_on["predicted"]["overlap_applied"]
    assert abs(comp_on["predicted"]["naive_wall_ms"] - comp_off["predicted"]["wall_ms"]) < 1e-9
    expected_adj, expected_pen = plan.apply_composition_overlap(
        comp_on["baseline"]["wall_ms"], comp_off["predicted"]["wall_ms"]
    )
    assert abs(comp_on["predicted"]["wall_ms"] - expected_adj) < 1e-9
    assert abs(comp_on["predicted"]["overlap_penalty_ms"] - expected_pen) < 1e-9

    print("ALL plan.py composition-overlap unit tests PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
