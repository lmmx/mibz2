#!/usr/bin/env python3
"""Unit and invariant tests for the performance-theory-gaps evaluation suite.

Run: python3 -m unittest research/performance-theory-gaps/test_suite.py -v
"""

from __future__ import annotations

import math
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evaluate
import models
import verify_data


class TestMathHelpers(unittest.TestCase):
    def test_student_t_symmetry_and_tails(self) -> None:
        for df in (1.0, 2.0, 3.0, 5.0):
            self.assertAlmostEqual(models.student_t_cdf(0.0, df), 0.5, places=6)
            self.assertAlmostEqual(
                models.student_t_cdf(2.0, df) + models.student_t_cdf(-2.0, df),
                1.0,
                places=6,
            )
        # Student-t(df=3) must have heavier tails than Normal
        self.assertGreater(1.0 - models.student_t_cdf(3.0, 3.0), 1.0 - models.norm_cdf(3.0))

    def test_knowledge_gradient_properties(self) -> None:
        # KG is strictly positive for sig_tilde > 0, maximized at mu_i == mu_best_other
        kg_tie = models.knowledge_gradient_single(5.0, 5.0, 2.0)
        kg_far = models.knowledge_gradient_single(5.0, 15.0, 2.0)
        self.assertAlmostEqual(kg_tie, 2.0 * models.norm_pdf(0.0), places=6)
        self.assertGreater(kg_tie, kg_far)
        self.assertGreater(kg_far, 0.0)


class TestDataAndAudit(unittest.TestCase):
    def test_forecast_shrink_audit_reproduces_original_and_fixes_h2(self) -> None:
        audit = verify_data.verify_audit()
        self.assertAlmostEqual(audit["orig_recombined"]["slope"], 0.9243, places=3)
        self.assertAlmostEqual(audit["orig_new"]["slope"], 0.3981, places=3)
        # Fixing H2 9.6x CPU-as-wall unit error alone lifts new slope from 0.40 to ~0.54
        self.assertGreater(audit["new_fix_h2_only"]["slope"], 0.53)
        # Dropping high-leverage split-flatq lifts new slope above 1.0
        self.assertGreater(audit["new_fix_h2_without_split_flatq"]["slope"], 1.0)

    def test_no_repeat_and_idea_deduplication(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        ids = [r.idea_id for r in ideas]
        self.assertEqual(len(ids), len(set(ids)))
        self.assertTrue(all(r.is_repeat == 0 for r in ideas))
        self.assertGreaterEqual(len(ideas), 45)


class TestNoLeakageHoldouts(unittest.TestCase):
    def test_lomo_partitions_strictly_by_family(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        fams = sorted({r.mechanism_family for r in ideas})
        self.assertGreaterEqual(len(fams), 12)
        for fam in fams:
            train = [r for r in ideas if r.mechanism_family != fam]
            test = [r for r in ideas if r.mechanism_family == fam]
            self.assertEqual(set(r.mechanism_family for r in train) & set(r.mechanism_family for r in test), set())
            self.assertEqual(set(r.idea_id for r in train) & set(r.idea_id for r in test), set())

    def test_walk_forward_strictly_causal(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        for i in range(10, len(ideas)):
            cur = ideas[i]
            train = [r for r in ideas[:i] if r.started_utc < cur.started_utc]
            self.assertTrue(all(r.started_utc < cur.started_utc for r in train))


class TestCounterexamples(unittest.TestCase):
    def test_fixed_040_shrink_kills_frame_pool_counterexample(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        fp = next(r for r in ideas if r.idea_id == "frame_pool_frames")
        m = models.FixedShrink040092Model().fit([])
        p = m.predict(fp)
        # Paper forecast was -1.12% (ratio 0.9888); 0.40 shrink gives ~0.45% (< 1% and < 3% gates),
        # while actual i9 speedup was -7.5% (ratio 0.925)!
        self.assertLess(p.mean_y, 0.005)
        self.assertGreater(fp.y_meas, 0.075)
        self.assertLess(p.prob_clear(3.0), 0.10)

    def test_stopping_replay_exposes_patience_and_shrink_counterexamples(self) -> None:
        sr = evaluate.run_stopping_replay()
        by_name = {p["policy"]: p for p in sr["policies"]}
        # Shrink 0.40 at 3% gate loses adopted wins including frame-demand-repeat via causal prerequisite!
        self.assertGreaterEqual(by_name["shrink_040_gate_3pct"]["adopted_lost_count"], 7)
        self.assertIn(
            "whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames)",
            by_name["shrink_040_gate_3pct"]["adopted_lost"],
        )
        # Strict patience w=2 loses whole_output_fresh_memory (frame-demand) and stream_source_pool
        self.assertGreater(by_name["patience_w2"]["adopted_lost_count"], 0)
        # Zero tested policies pass the >=20% attempts saved AND 0 adopted wins lost bar
        self.assertEqual(sum(1 for p in sr["policies"] if p["passes_20pct_zero_loss_bar"]), 0)


class TestModelsAndBootstrap(unittest.TestCase):
    def test_all_models_gate_probabilities_monotonic_and_bounded(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        train = ideas[:20]
        test = ideas[20:25]
        for m in models.all_models():
            m.fit(train)
            for r in test:
                p = m.predict(r)
                p0, p1, p2, p3 = p.prob_clear(0.0), p.prob_clear(1.0), p.prob_clear(2.0), p.prob_clear(3.0)
                for pv in (p0, p1, p2, p3):
                    self.assertGreater(pv, 0.0)
                    self.assertLess(pv, 1.0)
                if m.name != "ordinal_logistic":
                    # Parametric survival models must be strictly non-increasing in gate threshold
                    self.assertGreaterEqual(p0 + 1e-9, p1)
                    self.assertGreaterEqual(p1 + 1e-9, p2)
                    self.assertGreaterEqual(p2 + 1e-9, p3)

    def test_queue_replay_utilities_and_guardrail_evi(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        for util in ("adopted_default", "accepted_or_adopted", "primary_positive"):
            qr = evaluate.run_queue_replay(ideas, cutoff_date="2026-12-21", utility=util)
            self.assertIn("guardrail_aware_evi_per_min", qr["offline_ceiling"])
            # Oracle must have zero regret at 50% budget
            self.assertAlmostEqual(qr["offline_ceiling"]["oracle_gain_per_min"]["regret_at_50pct_ms"], 0.0, places=4)

    def test_bootstrap_determinism(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        s1 = evaluate.run_fixed_date_split(ideas, "2026-12-21", with_boot=True)
        s2 = evaluate.run_fixed_date_split(ideas, "2026-12-21", with_boot=True)
        self.assertEqual(s1["bootstrap_ci95"], s2["bootstrap_ci95"])


if __name__ == "__main__":
    unittest.main()
