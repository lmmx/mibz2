#!/usr/bin/env python3
"""Unit tests for score_lowt.py (bench-par-fused-lowt-i9 frozen scorer)."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score_lowt


def make_run(
    tmp: Path,
    overrides: dict[tuple[str, str, str, str], dict[str, float | int]] | None = None,
    malformed_ok: bool = True,
    exact_mismatch: bool = False,
) -> Path:
    """Generate a synthetic bench-par-fused-lowt-i9 run directory for unit tests."""
    overrides = overrides or {}
    run_dir = tmp / "run"
    run_dir.mkdir(parents=True, exist_ok=True)
    mrecs = [
        {"build": b, "passed": malformed_ok, "mismatches": 0 if malformed_ok else 1}
        for b in ("default", "jcc32")
    ]
    (run_dir / "malformed_parity.jsonl").write_text(
        "\n".join(json.dumps(r) for r in mrecs) + "\n", encoding="utf-8"
    )
    rows = []
    corpora_base = {
        "text": (10_000_000, 0.050),
        "runs": (10_000_000, 0.040),
        "pattern": (10_000_000, 0.045),
        "wikidata": (209_700_196, 0.200),
        "wikidata_x4": (838_800_784, 0.800),
    }
    placements = [
        ("1c_1t", 1),
        ("all_1t", 1),
        ("2c_2t", 2),
        ("all_2t", 2),
        ("3c_3t", 3),
        ("all_3t", 3),
        ("4c_4t", 4),
        ("all_4t", 4),
        ("all_6t", 6),
    ]
    for b in ("default", "jcc32"):
        for pl, th in placements:
            arms = ["stream_default", "inmem_default", "par_fused_into", "par_fused_inmem"]
            if pl in score_lowt.SPARE_PLACEMENTS:
                arms += ["par_fused_spare_into", "par_fused_spare_inmem"]
            for c, (out_b, base_w) in corpora_base.items():
                if c == "wikidata_x4" and pl not in ("4c_4t", "all_4t", "all_6t"):
                    continue
                for rd in range(6):
                    jitter = 1.0 + (rd - 2.5) * 0.002
                    for arm in arms:
                        is_cand = arm.startswith("par_fused")
                        w = (
                            base_w
                            * (
                                0.85
                                if (is_cand and c.startswith("wikidata"))
                                else 0.99
                                if is_cand
                                else 1.0
                            )
                            * jitter
                        )
                        cpu = w * (
                            th + (0.6 if not is_cand and pl.startswith("all_") and th > 1 else 0.0)
                        )
                        rss_kb = 40_000
                        ob = out_b + (
                            1 if (exact_mismatch and arm == "par_fused_into" and c == "text") else 0
                        )
                        ov = overrides.get((b, c, pl, arm), {})
                        rows.append(
                            {
                                "build": b,
                                "corpus": c,
                                "placement": pl,
                                "round": rd,
                                "order_pos": 0,
                                "mode": arm,
                                "threads": th,
                                "in_bytes": out_b // 4,
                                "out_bytes": int(ov.get("out_bytes", ob)),
                                "wall_s": float(ov.get("wall_s", w)),
                                "user_s": float(ov.get("cpu_s", cpu)),
                                "sys_s": 0.0,
                                "cpu_s": float(ov.get("cpu_s", cpu)),
                                "minflt": 1000,
                                "rss_kb": int(ov.get("rss_kb", rss_kb)),
                                "peak_os_threads": th
                                + (1 if arm.startswith("par_fused_spare") else 0),
                            }
                        )
    (run_dir / "ab.jsonl").write_text(
        "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
    )
    return run_dir


def main() -> int:
    """Execute all unit tests for score_lowt.py."""
    # 1. All strict pass -> PROMOTE_LOWT_STRICT_ALL
    with tempfile.TemporaryDirectory() as td:
        res = score_lowt.score_run(make_run(Path(td)))
        assert res["verdict"] == "PROMOTE_LOWT_STRICT_ALL", res["verdict"]

    # 2. Strict fails all_4t & all_6t, spare passes them -> PROMOTE_LOWT_SPARE_ALL
    with tempfile.TemporaryDirectory() as td:
        ov = {}
        for b in ("default", "jcc32"):
            for pl in ("all_4t", "all_6t"):
                for arm in ("par_fused_into", "par_fused_inmem"):
                    ov[(b, "wikidata_x4", pl, arm)] = {"wall_s": 0.92}
        res = score_lowt.score_run(make_run(Path(td), overrides=ov))
        assert res["verdict"] == "PROMOTE_LOWT_SPARE_ALL", res["verdict"]
        assert "all_4t" not in res["strict_pass"]
        assert "all_4t" in res["spare_pass"]

    # 3. Scoped pass when all_6t fails both strict and spare -> PROMOTE_LOWT_SCOPED
    with tempfile.TemporaryDirectory() as td:
        ov = {}
        for arm in (
            "par_fused_into",
            "par_fused_inmem",
            "par_fused_spare_into",
            "par_fused_spare_inmem",
        ):
            ov[("jcc32", "wikidata_x4", "all_6t", arm)] = {"wall_s": 0.92}
        res = score_lowt.score_run(make_run(Path(td), overrides=ov))
        assert res["verdict"].startswith("PROMOTE_LOWT_SCOPED("), res["verdict"]
        assert "all_6t" not in res["strict_pass"] and "all_6t" not in res["spare_pass"]
        assert "1c_1t" in res["strict_pass"] and "all_4t" in res["spare_pass"]

    # 4. Hard gate: malformed mismatch -> HOLD
    with tempfile.TemporaryDirectory() as td:
        res = score_lowt.score_run(make_run(Path(td), malformed_ok=False))
        assert res["verdict"] == "HOLD", res["verdict"]
        assert not res["hard_ok"]

    # 5. Hard gate: exact byte count mismatch -> HOLD
    with tempfile.TemporaryDirectory() as td:
        res = score_lowt.score_run(make_run(Path(td), exact_mismatch=True))
        assert res["verdict"] == "HOLD", res["verdict"]
        assert not res["hard_ok"]

    # 6. Rule 4: RSS > 64 MiB fails that placement even with >5% Wikidata gain
    with tempfile.TemporaryDirectory() as td:
        ov = {("default", "wikidata", "1c_1t", "par_fused_into"): {"rss_kb": 120_000}}
        res = score_lowt.score_run(make_run(Path(td), overrides=ov))
        assert "1c_1t" not in res["strict_pass"], res["per_placement"]["1c_1t"]

    # 7. Per-build independence: jcc32 loss blocks placement even when default wins
    with tempfile.TemporaryDirectory() as td:
        ov = {("jcc32", "wikidata", "2c_2t", "par_fused_inmem"): {"wall_s": 0.230}}
        res = score_lowt.score_run(make_run(Path(td), overrides=ov))
        assert "2c_2t" not in res["strict_pass"], res["per_placement"]["2c_2t"]

    print("ALL 7 score_lowt.py unit tests PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
