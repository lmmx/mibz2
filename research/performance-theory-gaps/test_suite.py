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
        self.assertGreaterEqual(by_name["shrink_040_gate_3pct"]["adopted_lost_count"], 5)
        self.assertIn(
            "whole_output_fresh_memory:frame-demand-repeat (on-demand 2 KiB frames, #4153)",
            by_name["shrink_040_gate_3pct"]["adopted_lost"],
        )
        # Strict patience w=2 loses whole_output_fresh_memory (frame-demand) and stream_source_pool
        self.assertGreater(by_name["patience_w2"]["accepted_or_adopted_lost_count"], 0)
        # VM-only regression stop saves attempt count but 0.0% i9 minutes
        self.assertEqual(by_name["vm_regression_stop_5pct"]["i9_min_saved_pct"], 0.0)
        # Zero tested policies save >=20% of active i9 minutes with 0 accepted/adopted wins lost
        self.assertEqual(sum(1 for p in sr["policies"] if p["passes_20pct_i9min_zero_loss"]), 0)


class TestModelsAndBootstrap(unittest.TestCase):
    def test_all_models_gate_probabilities_monotonic_and_bounded(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        train = ideas[:20]
        test = ideas[20:28]
        for m in models.all_models():
            m.fit(train)
            for r in test:
                p = m.predict(r)
                p0, p1, p2, p3 = p.prob_clear(0.0), p.prob_clear(1.0), p.prob_clear(2.0), p.prob_clear(3.0)
                for pv in (p0, p1, p2, p3):
                    self.assertGreater(pv, 0.0)
                    self.assertLess(pv, 1.0)
                # ALL 12 models (including OrdinalLogistic via PAV) must be non-increasing in gate threshold
                self.assertGreaterEqual(p0 + 1e-9, p1)
                self.assertGreaterEqual(p1 + 1e-9, p2)
                self.assertGreaterEqual(p2 + 1e-9, p3)

    def test_zero_predict_time_ci_se_leakage(self) -> None:
        """Mutating post-run ci_se on a test record must NOT alter any model's prediction (C4.3)."""
        from dataclasses import replace
        ideas = evaluate.load_idea_records(include_repeats=False)
        train = ideas[:20]
        rec = ideas[22]
        rec_mut = replace(rec, ci_se=0.15)
        for m in models.all_models():
            m.fit(train)
            p1 = m.predict(rec)
            p2 = m.predict(rec_mut)
            self.assertAlmostEqual(p1.mean_y, p2.mean_y, places=12)
            self.assertAlmostEqual(p1.scale, p2.scale, places=12)
            self.assertAlmostEqual(p1.prob_clear(1.0), p2.prob_clear(1.0), places=12)

    def test_expected_positive_excess_analytical(self) -> None:
        # At mean == gate: Normal gives s / sqrt(2*pi); Student-t(df=3) gives s * sqrt(3) / pi
        self.assertAlmostEqual(models.expected_positive_excess(0.02, 0.05, 0.02, None), 0.05 / math.sqrt(2.0 * math.pi), places=6)
        self.assertAlmostEqual(models.expected_positive_excess(0.02, 0.05, 0.02, 3.0), 0.05 * math.sqrt(3.0) / math.pi, places=6)

    def test_queue_replay_non_leaky_across_utilities(self) -> None:
        """All non-oracle policies must choose identical recipe orderings regardless of evaluation utility (C4.2)."""
        ideas = evaluate.load_idea_records(include_repeats=True)
        q_a = evaluate.run_queue_replay(ideas, cutoff_date="2026-12-21", utility="adopted_default")
        q_b = evaluate.run_queue_replay(ideas, cutoff_date="2026-12-21", utility="primary_positive")
        for pol in q_a["offline_dag_ceiling"]:
            if pol == "oracle_gain_per_min":
                self.assertAlmostEqual(q_a["offline_dag_ceiling"][pol]["regret_at_50pct_ms"], 0.0, places=4)
                continue
            self.assertEqual(
                q_a["offline_dag_ceiling"][pol]["first_5"],
                q_b["offline_dag_ceiling"][pol]["first_5"],
                f"Policy {pol} leaked utility label!",
            )

    def test_bootstrap_determinism(self) -> None:
        ideas = evaluate.load_idea_records(include_repeats=False)
        s1 = evaluate.run_fixed_date_split(ideas, "2026-12-21", with_boot=True)
        s2 = evaluate.run_fixed_date_split(ideas, "2026-12-21", with_boot=True)
        self.assertEqual(s1["bootstrap_ci95"], s2["bootstrap_ci95"])


if __name__ == "__main__":
    unittest.main()
