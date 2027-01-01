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
        [sys.executable, str(HERE / "plan.py"), "predict", "--release", "0.5.35", "--mode", "1t_fused", "--delta", "m=-10%", "--json"],
        text=True,
    )
    d = json.loads(out)
    assert d["delta"]["wall_ms"] < 0.0
    assert d["predicted"]["gb_s"] > d["baseline"]["gb_s"]


def test_atlas_primitives_and_rank3_gate() -> None:
    p = CostPlanner(build="default")
    assert "rand_hop_l2_128k" in p.atlas_primitives
    assert "conjugate_row_4b_l3" in p.atlas_primitives
    ms1, brk = p.price_ops_ms_x1({"rand_hop_l2_128k": 1_000_000.0}, mode="1t")
    assert abs(ms1 - 2.27) < 0.05 and "rand_hop_l2_128k" in brk

    # A hypothetical Rank-3 winner (-30% m, small extra_ops) vs baseline vs bad conjugation
    good = IdeaSpec(name="good_m30", count_deltas={"m": "-30%"}, extra_ops_x1={"seq_read_l1l2_byte": 209_697_662.0})
    base = IdeaSpec(name="baseline")
    bad = IdeaSpec(name="bad_conj", extra_ops_x1={"conjugate_row_4b_l3": p.c1["m"]})
    ranked = p.rank_atlas([bad, base, good], mode="10t_par_fused")
    assert [r["idea"] for r in ranked] == ["good_m30", "baseline", "bad_conj"]
    assert ranked[0]["rank3"]["clears_035_gate"] is True
    assert ranked[2]["predicted"]["wall_ms"] > ranked[1]["predicted"]["wall_ms"] + 50.0


def test_pass1_out_zero_byte_path_specific() -> None:
    p = CostPlanner(build="default")
    entry = p.atlas_primitives["pass1_out_zero_byte"]
    fracs = entry["bytes_per_out_byte_by_mode"]
    assert 0.80 < fracs["1t"] < 0.83
    assert 0.030 < fracs["10t_par_fused"] < 0.045
    assert 0.001 < fracs["10t_par_fused_steady"] < 0.003

    # 10t_par_fused (cold+warm): must NOT charge a full-buffer zero-fill (~28-38 ms x4 / ~3% wall)
    r10 = p.predict(IdeaSpec(name="no_zero_10t", count_deltas={"pass1_out_zero_bytes": "=0"}), mode="10t_par_fused")
    d10_ms = r10["stages"]["pass1"]["delta_ms"]
    assert -2.0 < d10_ms < -1.0, f"expected ~-1.41 ms x4 on 10t_par_fused, got {d10_ms}"
    assert abs(r10["delta"]["wall_pct"]) < 0.25, f"unexpected wall_pct on 10t_par_fused: {r10['delta']['wall_pct']}"
    assert r10["pass1_out_zero"]["stage_weight"] < 0.02

    # 10t_par_fused (steady-state warm): marginal fill is ~0.06 ms x4
    r10s = p.predict(
        IdeaSpec(name="no_zero_10t_ss", count_deltas={"pass1_out_zero_bytes": "=0"}, pass1_zero_steady_state=True),
        mode="10t_par_fused",
    )
    d10s_ms = r10s["stages"]["pass1"]["delta_ms"]
    assert -0.10 < d10s_ms < -0.02, f"expected ~-0.06 ms x4 steady-state, got {d10s_ms}"
    assert abs(r10s["delta"]["wall_pct"]) < 0.02

    # 10t_stream and 10t_direct also must NOT charge a full-buffer fill
    for m in ("10t_stream", "10t_direct"):
        rm = p.predict(IdeaSpec(name=f"no_zero_{m}", count_deltas={"pass1_out_zero_bytes": "=0"}), mode=m)
        dm = rm["stages"]["pass1"]["delta_ms"]
        assert abs(dm) < 2.5, f"mode {m} charged unexpected full-buffer zero-fill: {dm}"

    # Scaling out_bytes / n to 0 on 10t_par_fused must only drop pass1 by ~-1.41 ms x4 (not old 0.23 * pass1)
    rn = p.predict(IdeaSpec(name="zero_out_bytes", count_deltas={"out_bytes": "=0", "n": "=0"}), mode="10t_par_fused")
    assert -2.0 < rn["stages"]["pass1"]["delta_ms"] < -1.0, (
        f"scaling n/out_bytes to 0 charged old 0.23*pass1 weight: {rn['stages']['pass1']['delta_ms']}"
    )

    # 1t decode-1t DOES pay the runt-shrink refill (0.815 B/B -> ~-30.77 ms x4)
    r1 = p.predict(IdeaSpec(name="no_zero_1t", count_deltas={"pass1_out_zero_bytes": "=0"}), mode="1t")
    d1_ms = r1["stages"]["pass1"]["delta_ms"]
    assert 0.80 < r1["pass1_out_zero"]["base_bytes_per_open_byte"] < 0.83
    assert -33.0 < d1_ms < -28.0, f"expected ~-30.77 ms x4 on 1t, got {d1_ms}"
    assert abs(d1_ms) > 15.0 * abs(d10_ms)


def test_primitive_catalogue_loader_and_cli() -> None:
    from plan import load_primitive_catalogue

    # Missing file returns None cleanly and CLI exits 0
    with tempfile.TemporaryDirectory() as td:
        missing = Path(td) / "missing-catalogue.json"
        assert load_primitive_catalogue(missing) is None
        res_missing = subprocess.run(
            [sys.executable, str(HERE / "plan.py"), "catalogue", "--path", str(missing)],
            capture_output=True,
            text=True,
            check=True,
        )
        assert "bench-primitive-catalogue-i9" in res_missing.stdout
        assert "parse_i9_bundle.py" in res_missing.stdout

        # Synthetic fixture loads, filters by --stage, and prints prices + provenance
        fixture = {
            "schema_version": 1,
            "recipe": "bench-primitive-catalogue-i9",
            "evidence_sha256": "deadbeef" * 8,
            "host": "Intel Core i9-10900K (physical)",
            "corpus": "corpora/wikidata.bz2 (233 Open blocks)",
            "entries": [
                {
                    "arm": "mtf_ssse3",
                    "primitive_id": "avx2_mtf_front_shift_32",
                    "isa": "ssse3_3shuffle_near32",
                    "unit": "sym",
                    "stages": ["mtf-and-runs"],
                    "provenance": {"project": "mibz2/row140", "licence": "MIT"},
                    "ms_233_default": 80.5,
                    "ns_per_unit_default": 3.22,
                    "ms_233_jcc32": 81.2,
                    "ns_per_unit_jcc32": 3.25,
                    "paired_default": {"min": 0.57, "median": 0.585, "max": 0.60},
                },
                {
                    "arm": "crc_pclmul",
                    "primitive_id": "avx2_pclmul_crc32_barrett",
                    "isa": "pclmulqdq_sse4.1",
                    "unit": "byte",
                    "stages": ["settle"],
                    "provenance": {"project": "Gopal et al. 2009", "licence": "public"},
                    "ms_233_default": 30.1,
                    "ns_per_unit_default": 0.14,
                    "ms_233_jcc32": 30.3,
                    "ns_per_unit_jcc32": 0.14,
                    "paired_default": 0.05,
                },
            ],
        }
        cat_path = Path(td) / "primitive-catalogue.json"
        cat_path.write_text(json.dumps(fixture))
        loaded = load_primitive_catalogue(cat_path)
        assert loaded is not None and len(loaded["entries"]) == 2

        res_all = subprocess.run(
            [sys.executable, str(HERE / "plan.py"), "catalogue", "--path", str(cat_path)],
            capture_output=True,
            text=True,
            check=True,
        )
        assert "mtf_ssse3" in res_all.stdout
        assert "0.585" in res_all.stdout
        assert "crc_pclmul" in res_all.stdout
        assert "deadbeef" in res_all.stdout
        assert "Gopal et al. 2009" in res_all.stdout

        res_mtf = subprocess.run(
            [sys.executable, str(HERE / "plan.py"), "catalogue", "--path", str(cat_path), "--stage", "mtf-and-runs"],
            capture_output=True,
            text=True,
            check=True,
        )
        assert "mtf_ssse3" in res_mtf.stdout
        assert "crc_pclmul" not in res_mtf.stdout
        assert "mibz2/row140" in res_mtf.stdout


if __name__ == "__main__":
    test_baseline_modes_reconcile()
    test_scanner_bound_kappa_zero()
    test_breakeven_tradeoff_and_pure_reduction()
    test_counts_tsv_and_lean_json_inputs()
    test_retrospective_validation_matches_key_cases()
    test_cli_smoke()
    test_atlas_primitives_and_rank3_gate()
    test_pass1_out_zero_byte_path_specific()
    test_primitive_catalogue_loader_and_cli()
    print("All plan.py tests passed.")
