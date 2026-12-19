#!/usr/bin/env python3
"""Unit tests for research/composition-probes/par-fused-breadth/score_breadth.py."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import score_breadth as sb  # noqa: E402


def _make_run(
    td: Path,
    ratios_by_cell: dict[tuple[str, str], tuple[float, float]],
    malformed_ok: bool = True,
    builds: tuple[str, ...] = ("default", "jcc32"),
    rounds: int = 8,
) -> Path:
    """Create a synthetic breadth run directory with deterministic paired timings."""
    rows = []
    for b in builds:
        for (corpus, pl), (wall_mult, rss_mult) in ratios_by_cell.items():
            threads = int(pl.split("_")[1].rstrip("t"))
            for rd in range(rounds):
                jitter = 1.0 + 0.002 * ((rd % 3) - 1)
                base_w = 0.100 * jitter
                base_rss = 100_000
                for mode, wm, rm in [
                    ("stream_default", 1.0, 1.0),
                    ("inmem_default", 1.0, 1.0),
                    ("par_fused_into", wall_mult, rss_mult),
                    ("par_fused_inmem", wall_mult, rss_mult),
                ]:
                    rows.append(
                        {
                            "build": b,
                            "corpus": corpus,
                            "placement": pl,
                            "round": rd,
                            "order_pos": 0,
                            "mode": mode,
                            "threads": threads,
                            "in_bytes": 1000,
                            "out_bytes": 10_000_000,
                            "wall_s": base_w * wm,
                            "user_s": base_w * wm * threads,
                            "sys_s": 0.005,
                            "cpu_s": base_w * wm * threads + 0.005,
                            "minflt": 500,
                            "rss_kb": int(base_rss * rm),
                            "sha256": None,
                        }
                    )
    (td / "ab.jsonl").write_text("\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8")
    mal = [
        {
            "build": b,
            "malformed_suite": True,
            "cases": 20,
            "threads": [1, 2, 4],
            "total_checks": 120,
            "mismatches": 0 if malformed_ok else 1,
            "passed": malformed_ok,
        }
        for b in builds
    ]
    (td / "malformed_parity.jsonl").write_text(
        "\n".join(json.dumps(r) for r in mal) + "\n", encoding="utf-8"
    )
    return td


class TestScoreBreadth(unittest.TestCase):
    """Tests for PERFORMANCE-POLICY.md breadth scoring verdicts."""

    def test_promote_all_with_delegated_text_envelope(self) -> None:
        """Accept full promotion when text loss lies inside the delegated envelope."""
        with tempfile.TemporaryDirectory() as tmp:
            td = _make_run(
                Path(tmp),
                {
                    ("wikidata", "1c_1t"): (0.98, 0.95),
                    ("text", "1c_1t"): (
                        1.02,
                        1.00,
                    ),  # +2% inside delegated envelope (<5%, 3x beaten by 10T wikidata)
                    ("runs", "1c_1t"): (1.03, 1.00),  # +3% secondary <= 5%
                    ("pattern", "1c_1t"): (1.04, 1.00),  # +4% secondary <= 5%
                    ("wikidata", "10c_10t".replace("10c_", "all_")): (0.75, 0.88),
                    ("wikidata_x4", "all_10t"): (0.73, 0.87),
                    ("text", "all_10t"): (0.98, 0.95),
                    ("runs", "all_10t"): (0.97, 0.95),
                    ("pattern", "all_10t"): (0.99, 0.95),
                },
            )
            res = sb.score_run(td)
            self.assertEqual(res["verdict"], "PROMOTE_ALL")
            self.assertTrue(res["hard_ok"])

    def test_promote_scoped_when_1t_wikidata_regresses(self) -> None:
        """Scope promotion to passing high-thread placements when 1T Wikidata regresses."""
        with tempfile.TemporaryDirectory() as tmp:
            td = _make_run(
                Path(tmp),
                {
                    ("wikidata", "1c_1t"): (
                        1.06,
                        1.00,
                    ),  # 1T Wikidata regresses -> fallback below 4c_4t
                    ("text", "1c_1t"): (1.00, 1.00),
                    ("wikidata", "4c_4t"): (0.85, 0.90),
                    ("text", "4c_4t"): (0.98, 0.98),
                    ("wikidata_x4", "all_10t"): (0.73, 0.87),
                    ("text", "all_10t"): (0.99, 0.95),
                },
            )
            res = sb.score_run(td)
            self.assertEqual(res["verdict"], "PROMOTE_SCOPED(4c_4t,all_10t)")

    def test_malformed_failure_holds(self) -> None:
        """Hold unconditionally when malformed-input parity reports any mismatch."""
        with tempfile.TemporaryDirectory() as tmp:
            td = _make_run(
                Path(tmp),
                {
                    ("wikidata_x4", "all_10t"): (0.73, 0.87),
                },
                malformed_ok=False,
            )
            res = sb.score_run(td)
            self.assertEqual(res["verdict"], "HOLD")
            self.assertFalse(res["hard_ok"])

    def test_secondary_gt10_blocks_cell(self) -> None:
        """Block a placement whose secondary wall ratio exceeds 1.10."""
        with tempfile.TemporaryDirectory() as tmp:
            td = _make_run(
                Path(tmp),
                {
                    ("wikidata", "4c_4t"): (0.80, 0.95),
                    ("pattern", "4c_4t"): (1.15, 1.00),  # >10% secondary blocks 4c_4t
                    ("wikidata_x4", "all_10t"): (0.73, 0.87),
                    ("pattern", "all_10t"): (1.01, 1.00),
                },
            )
            res = sb.score_run(td)
            self.assertEqual(res["verdict"], "PROMOTE_SCOPED(all_10t)")


if __name__ == "__main__":
    unittest.main()
