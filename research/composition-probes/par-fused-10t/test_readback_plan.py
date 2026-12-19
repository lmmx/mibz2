#!/usr/bin/env python3
"""Unit tests for readback_plan.py (prediction check, >2pp residual diagnostic, and lever re-prediction)."""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent


def write_synthetic_run(run_dir: Path, pf_wall_s: float, chase_extra_ms: float = 0.0) -> None:
    """Write synthetic A/B and stage-counter JSONL files to test readback_plan.py."""
    pred = json.loads((HERE / "prediction.json").read_text())
    ab_rows = []
    for build in ("default", "jcc32"):
        for rd in range(4):
            ab_rows.append(
                {
                    "build": build,
                    "round": rd,
                    "mode": "10t_stream",
                    "threads": 10,
                    "in_bytes": 47419732,
                    "out_bytes": 838800784,
                    "wall_s": 0.1491,
                    "user_s": 1.01,
                    "sys_s": 0.03,
                    "cpu_s": 1.04,
                    "minflt": 8000,
                    "rss_kb": 95000,
                    "sha256": None,
                }
            )
            ab_rows.append(
                {
                    "build": build,
                    "round": rd,
                    "mode": "10t_direct",
                    "threads": 10,
                    "in_bytes": 47419732,
                    "out_bytes": 838800784,
                    "wall_s": 0.1935,
                    "user_s": 1.18,
                    "sys_s": 0.30,
                    "cpu_s": 1.48,
                    "minflt": 215000,
                    "rss_kb": 910000,
                    "sha256": None,
                }
            )
            ab_rows.append(
                {
                    "build": build,
                    "round": rd,
                    "mode": "10t_par_fused",
                    "threads": 10,
                    "in_bytes": 47419732,
                    "out_bytes": 838800784,
                    "wall_s": pf_wall_s,
                    "user_s": 1.03,
                    "sys_s": 0.03,
                    "cpu_s": 1.06,
                    "minflt": 9000,
                    "rss_kb": 110000,
                    "sha256": None,
                }
            )
    (run_dir / "ab.jsonl").write_text("\n".join(json.dumps(r) for r in ab_rows) + "\n")

    sc_dir = run_dir / "stage_counters"
    sc_dir.mkdir(parents=True, exist_ok=True)
    for build in ("default", "jcc32"):
        st_pred = pred["builds"][build]["10t_par_fused"]["stages_ms"]
        stages: dict[str, object] = {}
        for k in (
            "magic_scan",
            "huffman_scan",
            "mtf_rle2",
            "pass1",
            "induction",
            "wiring",
            "chase_or_walk",
            "fallback_bwt",
            "spell_settle",
            "rle1",
            "crc",
            "other_overhead",
        ):
            ms = float(st_pred[k]) + (chase_extra_ms if k == "chase_or_walk" else 0.0)
            stages[k] = {
                "ns": int(ms * 1e6),
                "entries": 100,
                "pmus": {
                    "cpu": {
                        "v": [int(ms * 4.881e6), int(ms * 9.0e6), 0, 0],
                        "en": int(ms * 1e6),
                        "rn": int(ms * 1e6),
                    }
                },
            }
        row = {
            "mode": "10t_par_fused",
            "rep": 0,
            "threads": 10,
            "in_bytes": 47419732,
            "out_bytes": 838800784,
            "wall_s": pf_wall_s,
            "sha256": None,
            "perf": {
                "pass": "core",
                "pmus": [
                    {
                        "name": "cpu",
                        "events": [
                            {"label": "cycles", "scale": 1.0},
                            {"label": "instructions", "scale": 1.0},
                            {"label": "branches", "scale": 1.0},
                            {"label": "branch-misses", "scale": 1.0},
                        ],
                    }
                ],
                "roles": {"main": {"threads": 1, "stages": stages}},
                "errors": [],
            },
        }
        (sc_dir / f"{build}__10t_par_fused__core.jsonl").write_text(
            "\n".join(json.dumps(row) for _ in range(3)) + "\n"
        )


def main() -> None:
    """Run unit tests for match, >2pp miss diagnosis, and worker-lever re-prediction."""
    with tempfile.TemporaryDirectory() as td:
        # Case 1: Match within 2pp (109.5 ms vs 105.8-110.0 ms prediction)
        d1 = Path(td) / "match"
        d1.mkdir()
        write_synthetic_run(d1, pf_wall_s=0.1095)
        subprocess.run([sys.executable, str(HERE / "readback_plan.py"), str(d1)], check=True)
        res1 = json.loads((d1 / "plan_comparison.json").read_text())
        cmp1 = res1["plan_comparison"]["default"]
        assert cmp1["comparison"]["verdict"] == "MATCH_WITHIN_2PP", cmp1["comparison"]
        names = [r["name"] for r in cmp1["repredictions"]]
        assert any("V6b" in n for n in names)
        assert any("P6" in n for n in names)
        assert any("T5" in n for n in names)
        assert any("pass1" in n for n in names)
        # Under 10t_par_fused, kappa > 0 so V6b, P6, and pass1 all cut wall time!
        for r in cmp1["repredictions"]:
            assert r["delta_wall_ms"] < 0.0, f"expected wall gain for {r}"
            assert r["kappa_worker"] > 0.08, f"expected kappa > 0.08 for {r}"

        # Case 2: Miss by > 2pp (125 ms with +120 ms chase_or_walk residual)
        d2 = Path(td) / "miss"
        d2.mkdir()
        write_synthetic_run(d2, pf_wall_s=0.1250, chase_extra_ms=120.0)
        subprocess.run([sys.executable, str(HERE / "readback_plan.py"), str(d2)], check=True)
        res2 = json.loads((d2 / "plan_comparison.json").read_text())
        cmp2 = res2["plan_comparison"]["default"]
        assert cmp2["comparison"]["verdict"] == "MISS_GT_2PP_DIAGNOSE", cmp2["comparison"]
        top_stage = cmp2["stage_residuals"][0]
        assert top_stage["stage"] == "chase_or_walk", top_stage
        assert abs(top_stage["delta_ms"] - 120.0) < 0.5, top_stage

    print("test_readback_plan.py: ALL PASS (match + >2pp diagnosis + lever re-prediction)")


if __name__ == "__main__":
    main()
