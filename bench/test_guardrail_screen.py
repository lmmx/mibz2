"""Unit and archived-evaluation tests for bench/guardrail_screen.py."""

from __future__ import annotations

import json
import pathlib
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT / "frontier" / "tools"))

import forecast_receipt as fr  # noqa: E402
import guardrail_screen as gs  # noqa: E402


def _make_pairs(
    corpus: str,
    threads: int,
    base_wall: float,
    wall_ratios: list[float],
    *,
    cpu_ratios: list[float] | None = None,
    base_rss_kb: int = 20_000,
    rss_ratios: list[float] | None = None,
    cand_hash: str = "a" * 64,
    base_hash: str = "a" * 64,
) -> list[dict]:
    rows = []
    for rnd, wr in enumerate(wall_ratios):
        cr = cpu_ratios[rnd] if cpu_ratios else wr
        rr = rss_ratios[rnd] if rss_ratios else 1.0
        rows.append(
            {
                "arm": "base",
                "corpus": corpus,
                "threads": threads,
                "round": rnd,
                "termination": "success",
                "err": "",
                "err_kind": None,
                "wall": base_wall,
                "cpu": base_wall * threads,
                "rss_kb": base_rss_kb,
                "hash": base_hash,
                "out": 1000,
            }
        )
        rows.append(
            {
                "arm": "cand",
                "corpus": corpus,
                "threads": threads,
                "round": rnd,
                "termination": "success",
                "err": "",
                "err_kind": None,
                "wall": base_wall * wr,
                "cpu": base_wall * threads * cr,
                "rss_kb": int(round(base_rss_kb * rr)),
                "hash": cand_hash,
                "out": 1000,
            }
        )
    return rows


class GuardrailScreenTests(unittest.TestCase):
    def test_all_pinned_corpora_resolve_with_exact_sha256(self):
        resolved = gs.resolve_corpora(ROOT, include_text_x8=True)
        self.assertEqual(
            set(resolved.keys()),
            {"text", "records", "random", "runs", "pattern", "onebyte", "text-x8"},
        )

    def test_exactness_hard_failures_cannot_be_bypassed(self):
        # 1. Hash mismatch
        rows = _make_pairs("text", 1, 0.020, [1.0] * 6, cand_hash="b" * 64, base_hash="a" * 64)
        rec = gs.assess_records(rows, cand_arm="cand", base_arm="base")
        self.assertFalse(rec["exactness_ok"])
        self.assertEqual(rec["status"], "EXACTNESS_FAIL")

        # 2. Empty hash / missing out on later rounds (C3)
        rows_empty = _make_pairs("text", 1, 0.020, [1.0] * 6)
        for r in rows_empty[2:]:
            if r["arm"] == "cand":
                r["hash"] = ""
                r["out"] = None
        rec2 = gs.assess_records(rows_empty, cand_arm="cand", base_arm="base")
        self.assertFalse(rec2["exactness_ok"])
        self.assertEqual(rec2["status"], "EXACTNESS_FAIL")

        # 3. Unpaired failure on another corpus fails closed (C3)
        rows_unpaired = _make_pairs("text", 1, 0.020, [1.0] * 4)
        rows_unpaired.append(
            {
                "arm": "cand",
                "corpus": "pattern",
                "threads": 1,
                "round": 0,
                "termination": "exit 1",
                "err": "decode failed",
                "err_kind": "corrupt",
                "wall": 0.01,
                "cpu": 0.01,
                "rss_kb": 10_000,
                "hash": "",
                "out": 0,
            }
        )
        rec3 = gs.assess_records(rows_unpaired, cand_arm="cand", base_arm="base")
        self.assertFalse(rec3["exactness_ok"])
        self.assertEqual(rec3["status"], "EXACTNESS_FAIL")
        self.assertIn("pattern", rec3["guardrail_risk_summary"]["corpora"])

        # 4. Identical cand_arm == base_arm and duplicate rounds rejected (C3)
        with self.assertRaises(ValueError):
            gs.assess_records(rows, cand_arm="mibz2", base_arm="mibz2")
        dup_rows = _make_pairs("text", 1, 0.020, [1.0] * 2)
        dup_rows.append(dict(dup_rows[0]))
        with self.assertRaises(ValueError):
            gs.assess_records(dup_rows, cand_arm="cand", base_arm="base")

    def test_paired_ratio_ci_edge_cases(self):
        # C4: n == 1 returns None (never zero-width CI), negative/NaN/inf rejected
        self.assertIsNone(gs.paired_ratio_ci([1.20], [1.00]))
        self.assertIsNone(gs.paired_ratio_ci([0.0] * 11 + [2.0], [0.0] * 11 + [1.0], allow_zero=True))
        with self.assertRaises(ValueError):
            gs.paired_ratio_ci([-1.0, 1.0], [1.0, 1.0])
        with self.assertRaises(ValueError):
            gs.paired_ratio_ci([float("nan"), 1.0], [1.0, 1.0])
        with self.assertRaises(ValueError):
            gs.paired_ratio_ci([float("inf"), 1.0], [1.0, 1.0])

    def test_high_risk_text_and_secondary_advisory_classification(self):
        rows = _make_pairs("text", 4, 0.020, [1.33, 1.35, 1.34, 1.36, 1.32, 1.35, 1.34, 1.35])
        rows += _make_pairs("pattern", 1, 0.010, [1.27, 1.29, 1.28, 1.30, 1.27, 1.29, 1.28, 1.29])
        rec = gs.assess_records(rows, cand_arm="cand", base_arm="base", host_info={"cpus": 4})
        self.assertTrue(rec["exactness_ok"])
        self.assertTrue(rec["advisory_only"])
        self.assertEqual(rec["status"], "HIGH_RISK")
        self.assertEqual(rec["guardrail_risk_summary"]["level"], "high")
        self.assertEqual(set(rec["guardrail_risk_summary"]["corpora"]), {"text", "pattern"})
        self.assertTrue(any("threads > 4" in u for u in rec["unmeasured_regimes"]))

    def test_watch_on_delegated_envelope_and_short_file_fixed_overhead(self):
        rows = _make_pairs("text", 4, 0.020, [1.021, 1.023, 1.020, 1.024, 1.022, 1.021, 1.023, 1.022])
        rows += _make_pairs("random", 2, 0.015, [1.060, 1.068, 1.064, 1.066, 1.062, 1.069, 1.065, 1.066])
        rec = gs.assess_records(rows, cand_arm="cand", base_arm="base")
        self.assertEqual(rec["status"], "WATCH")
        self.assertEqual(rec["guardrail_risk_summary"]["level"], "medium")

        # Short file (40ms <= 50ms) with +0.40ms fixed overhead (1.010x) -> WATCH
        rows_short = _make_pairs("records", 4, 0.040, [1.010, 1.011, 1.009, 1.010, 1.011, 1.010, 1.009, 1.011])
        rec_short = gs.assess_records(rows_short, cand_arm="cand", base_arm="base")
        self.assertEqual(rec_short["status"], "WATCH")
        self.assertTrue(any("short-file fixed wall overhead" in r for r in rec_short["cells"][0]["reasons"]))

        # Long file (171ms > 50ms) with +1.2% (+2.1ms) inside 1.5% envelope -> CLEAR (M3!)
        rows_long = _make_pairs("text", 1, 0.171, [1.012, 1.013, 1.011, 1.012, 1.013, 1.012, 1.011, 1.013])
        rec_long = gs.assess_records(rows_long, cand_arm="cand", base_arm="base")
        self.assertEqual(rec_long["status"], "CLEAR")

    def test_wall_only_and_zero_cpu_spikes_downgrade_to_watch(self):
        # 1. Wall-only VM jitter spike with flat CPU -> WATCH
        rows = _make_pairs(
            "random",
            4,
            0.045,
            [1.11, 1.13, 1.12, 1.14, 1.10, 1.13, 1.12, 1.11],
            cpu_ratios=[0.97, 1.04, 0.99, 1.03, 0.98, 1.02, 1.01, 0.99],
        )
        rec = gs.assess_records(rows, cand_arm="cand", base_arm="base")
        self.assertEqual(rec["status"], "WATCH")
        self.assertTrue(any("without CPU corroboration" in r for r in rec["cells"][0]["reasons"]))

        # 2. Tiny file with 0 CPU ticks (cpu=None) and 1.15x wall spike -> WATCH, not HIGH_RISK (M3!)
        rows_tiny = _make_pairs("onebyte", 1, 0.002, [1.14, 1.16, 1.15, 1.17, 1.14, 1.16])
        for r in rows_tiny:
            r["cpu"] = 0.0
        rec_tiny = gs.assess_records(rows_tiny, cand_arm="cand", base_arm="base")
        self.assertEqual(rec_tiny["status"], "WATCH")
        self.assertIsNone(rec_tiny["cells"][0]["cpu"])

    def test_digest_tamper_evident_and_integrates_with_forecast_receipt(self):
        rows = _make_pairs("text", 1, 0.020, [1.00, 1.01, 0.99, 1.00, 1.00, 1.01])
        rec = gs.assess_records(rows, cand_arm="cand", base_arm="base")
        rec["elapsed_seconds"] = 4.2
        rec["screened_at_utc"] = "2026-12-29T12:00:00Z"
        orig_digest = rec["guardrail_risk_summary"]["screen_digest"]
        self.assertEqual(gs.screen_digest(rec), orig_digest)

        # Tampering guardrail_risk_summary['level'] breaks screen_digest (m3!)
        tampered = json.loads(json.dumps(rec))
        tampered["guardrail_risk_summary"]["level"] = "high"
        self.assertNotEqual(gs.screen_digest(tampered), orig_digest)

        # Embed guardrail_risk_summary directly into a real extracted forecast_receipt
        plan_path = ROOT / "bench" / "cooperative" / "bench-retained-rank-i9.json"
        plan = json.loads(plan_path.read_text())
        frec = fr.extract_cooperative_plan(plan_path, frozen_at_utc="2026-12-20T02:00:00Z")
        frec["primary_cells"][0]["guardrail_risk"] = rec["guardrail_risk_summary"]
        self.assertEqual(fr.validate_receipt(frec, plan=plan), [])

    def test_offline_score_does_not_stamp_local_host_and_exits_advisory(self):
        with tempfile.TemporaryDirectory() as td:
            high_p = pathlib.Path(td) / "high.jsonl"
            out_p = pathlib.Path(td) / "out.json"
            high_rows = _make_pairs("text", 4, 0.020, [1.20, 1.22, 1.21, 1.19, 1.20, 1.21])
            high_p.write_text("\n".join(json.dumps(r) for r in high_rows) + "\n")
            self.assertEqual(gs._cli(["score", str(high_p), "--cand", "cand", "--base", "base", "--out", str(out_p)]), 0)
            scored = json.loads(out_p.read_text())
            self.assertIsNone(scored["host"])  # m3: offline score does not stamp scoring host CPUs

            bad_p = pathlib.Path(td) / "bad.jsonl"
            bad_rows = _make_pairs("text", 4, 0.020, [1.0] * 6, cand_hash="f" * 64)
            bad_p.write_text("\n".join(json.dumps(r) for r in bad_rows) + "\n")
            self.assertEqual(gs._cli(["score", str(bad_p), "--cand", "cand", "--base", "base"]), 2)


class ArchivedDetectionAndFalseExclusionTests(unittest.TestCase):
    """Retrospective verification across 8 established winners and measurable guardrail regressions
    using measured figures from frontier/deltas/*readback.md and research/performance-theory-gaps-eval@04288cfa."""

    def test_zero_established_winners_trigger_high_risk_or_exclusion(self):
        # (name, corpus, corpus_class, wall, cpu, base_ms, delta_ms, expected_status)
        winners = [
            # frame-demand (0.5.40): records 1.0127 [1.002, 1.023] (+0.18ms), runs 1.016 [0.991, 1.042]
            ("frame-demand/records", "records", "secondary", {"point": 1.0127, "lo": 1.002, "hi": 1.023, "n": 24}, None, 14.0, 0.18, "CLEAR"),
            ("frame-demand/runs", "runs", "secondary", {"point": 1.016, "lo": 0.991, "hi": 1.042, "n": 24}, None, 3.0, 0.07, "CLEAR"),
            # H81 (0.5.39): worst guard records 1.0049 [0.9992, 1.0107]
            ("H81/records", "records", "secondary", {"point": 1.0049, "lo": 0.9992, "hi": 1.0107, "n": 128}, None, 14.0, 0.07, "CLEAR"),
            # scanner-input-window (0.5.38): VM text 2T 1.008 [1.002, 1.013] (+0.13ms)
            ("scanner-input-window/text-vm", "text", "primary_guardrail", {"point": 1.008, "lo": 1.002, "hi": 1.013, "n": 2500}, None, 16.5, 0.13, "CLEAR"),
            # retained-rank-stack (#3812, measured 2026-12-20 readback): text 1T 1.01269 [1.002, 1.024], 171.15ms base (+2.17ms)
            ("retained-rank-stack/text-1t", "text", "primary_guardrail", {"point": 1.01269, "lo": 1.002, "hi": 1.024, "n": 16}, None, 171.15, 2.17, "CLEAR"),
            # S* confirm (0.5.35, measured 2026-12-21 readback): worst cell default:runs_10t 1.01555 [0.98656, 1.04539]
            ("S-star/runs-10t", "runs", "secondary", {"point": 1.01555, "lo": 0.98656, "hi": 1.04539, "n": 16}, None, 3.0, 0.05, "CLEAR"),
            # settled-front-ranks (0.5.38): neutral guards
            ("settled-front-ranks/text", "text", "primary_guardrail", {"point": 1.002, "lo": 0.994, "hi": 1.010, "n": 12}, None, 20.0, 0.04, "CLEAR"),
            # front-ranks-adopt (0.5.37): records jcc32 1.026 [1.005, 1.049], CI EPYC 9V45 random 2T 1.065 [1.042, 1.089]
            ("front-ranks/records-jcc32", "records", "secondary", {"point": 1.026, "lo": 1.005, "hi": 1.049, "n": 12}, None, 14.0, 0.35, "WATCH"),
            ("front-ranks/random-ci", "random", "secondary", {"point": 1.065, "lo": 1.042, "hi": 1.089, "n": 12}, None, 15.0, 0.95, "WATCH"),
            # stream-shared (#3923 ACCEPT + VALID PASS): short text 1.035 [1.019, 1.052] (+0.52ms) -> advisory WATCH only
            ("stream-shared/text-12t", "text", "primary_guardrail", {"point": 1.035, "lo": 1.019, "hi": 1.052, "n": 48}, None, 15.0, 0.52, "WATCH"),
        ]
        for name, corpus, cclass, wall, cpu, bms, dms, want in winners:
            status, _ = gs.classify_cell(
                corpus, cclass, exact=True, wall=wall, cpu=cpu, base_median_wall_ms=bms, paired_delta_wall_ms=dms
            )
            self.assertEqual(status, want, msg=name)
            self.assertNotIn(status, ("HIGH_RISK", "EXACTNESS_FAIL"), msg=f"winner falsely escalated: {name}")

    def test_detectable_archived_guardrail_regressions_flagged_accurately(self):
        cases = [
            # stream-source-pool v1 (with CPU corroboration): text-x8 1.343 [1.297, 1.391], pattern 1.310 [1.280, 1.341]
            ("stream-source-pool/text-x8", "text-x8", "primary_guardrail", {"point": 1.343, "lo": 1.297, "hi": 1.391, "n": 12}, {"point": 1.30, "lo": 1.25, "hi": 1.35, "n": 12}, 65.0, 22.0, "HIGH_RISK"),
            ("stream-source-pool/pattern", "pattern", "secondary", {"point": 1.310, "lo": 1.280, "hi": 1.341, "n": 12}, {"point": 1.28, "lo": 1.24, "hi": 1.32, "n": 12}, 48.0, 15.0, "HIGH_RISK"),
            # forward-fallback-adopt: 1T pattern 1.284 (higher instruction/CPU count, zero cache saving at 1T)
            ("forward-fallback/pattern-1t", "pattern", "secondary", {"point": 1.284, "lo": 1.250, "hi": 1.318, "n": 12}, {"point": 1.280, "lo": 1.245, "hi": 1.315, "n": 12}, 10.6, 3.0, "HIGH_RISK"),
            # stream-placement (i9 8T 48-round measured): short text 1.046 [1.024, 1.068] (+0.91ms)
            ("stream-placement/text-8t-i9", "text", "primary_guardrail", {"point": 1.046, "lo": 1.024, "hi": 1.068, "n": 48}, None, 20.0, 0.91, "WATCH"),
            # decode-parallel-low-thread: pinned 1T runs 1.076 [1.061, 1.091] (+0.16ms on 2.1ms file)
            ("decode-parallel-lowt/runs-1t", "runs", "secondary", {"point": 1.076, "lo": 1.061, "hi": 1.091, "n": 12}, {"point": 1.07, "lo": 1.05, "hi": 1.09, "n": 12}, 2.1, 0.16, "WATCH"),
            # fallback-crossover: 3T pattern 1.050 [1.036, 1.065]
            ("fallback-crossover/pattern-3t", "pattern", "secondary", {"point": 1.050, "lo": 1.036, "hi": 1.065, "n": 16}, {"point": 1.05, "lo": 1.03, "hi": 1.07, "n": 16}, 10.0, 0.50, "WATCH"),
        ]
        for name, corpus, cclass, wall, cpu, bms, dms, want in cases:
            status, reasons = gs.classify_cell(
                corpus, cclass, exact=True, wall=wall, cpu=cpu, base_median_wall_ms=bms, paired_delta_wall_ms=dms
            )
            self.assertEqual(status, want, msg=f"{name}: {reasons}")


if __name__ == "__main__":
    unittest.main()
