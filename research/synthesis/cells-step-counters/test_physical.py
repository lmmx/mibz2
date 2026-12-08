"""Scorer tests for the Cells step counter recipe (synthetic perf records; no decoding).

    python3 research/synthesis/cells-step-counters/test_physical.py
"""

import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

CELLS, REPS = 27_439_756, 40
# a step's true figures (per Cells step), and what the rest of a process costs
STEP = {"cycles": 40.0, "instructions": 70.0, "uops_retired_slots": 64.0, "branch-misses": 0.05,
        "uops_issued_any": 66.0, "idq_uops_not_delivered": 8.0, "recovery_cycles": 0.2,
        "stalls_total": 18.0, "stalls_mem_any": 16.0, "stalls_l1d_miss": 12.0,
        "l1d_pend_miss_pending": 60.0, "load_l1_miss": 3.0, "stalls_l2_miss": 2.0,
        "l1d_pend_miss_cycles": 20.0, "load_l2_miss": 1.0, "load_l3_miss": 0.01,
        "offcore_ddr": 1.0, "offcore_ddr_occupancy": 30.0, "offcore_ddr_cycles": 10.0}
REST = 5e9  # every event's count outside the induction (load, check, slots), per copy


def meta(repeats=ph.REPEATS):
    return {"smoke": False, "repeats": repeats, "copies": list(ph.COPIES),
            "groups": [[ph.ctr.label(e) for e in g] for g in ph.GROUPS]}


def grid(step=STEP, ghz=4.9, mutate=None, repeats=ph.REPEATS):
    """A complete valid grid whose differentials are exactly `step`"""
    m = meta(repeats)
    out = []
    for cell in ph.schedule(repeats, len(ph.GROUPS)):
        events = m["groups"][cell["group"]]
        copies = []
        for i in range(cell["copies"]):
            on = cell["mode"] == "step"
            counts = {}
            for e in events:
                if e == "task-clock":
                    cyc = REST + (step["cycles"] * CELLS * REPS if on else 0)
                    counts[e] = [cyc / (ghz * 1e6), 100.0, "x"]
                else:
                    counts[e] = [REST + (step[e] * CELLS * REPS if on else 0), 100.0, "x"]
            child = {"mode": cell["mode"], "blocks": 233, "rows": 209697662, "records": 16320934,
                     "cells": CELLS, "reps": REPS, "fold": 7 if on else 0,
                     "induce_ns": int(step["cycles"] * CELLS * REPS / ghz) if on else 0}
            copies.append({"cpu": i, "rc": 0, "child": child, "counts": counts, "counts_by": "name"})
        rec = {**cell, "events": events, "copies_detail": copies}
        if mutate:
            mutate(rec)
        out.append(rec)
    return m, out


def write(tmp, m, runs):
    (tmp / "meta.json").write_text(json.dumps(m))
    (tmp / "runs.jsonl").write_text("".join(json.dumps(r) + "\n" for r in runs))


class Score(unittest.TestCase):
    def score(self, m, runs):
        with tempfile.TemporaryDirectory() as td:
            t = Path(td)
            write(t, m, runs)
            rc = ph.score(t)
            return rc, json.loads((t / "score.json").read_text())

    def test_recovers_the_step(self):
        rc, res = self.score(*grid())
        self.assertEqual(rc, 0)
        med = res["cells"]["1"]["median"]
        self.assertAlmostEqual(med["cycles"], 40.0, places=6)
        self.assertAlmostEqual(med["instructions"], 70.0, places=6)
        self.assertAlmostEqual(med["retiring"], 0.40, places=6)
        self.assertAlmostEqual(med["frontend"], 0.05, places=6)
        self.assertAlmostEqual(med["bad_spec"], (66 - 64 + 0.8) / 160, places=6)
        self.assertAlmostEqual(med["mlp_l1d"], 3.0, places=6)
        self.assertAlmostEqual(med["stalls_mem_any"], 0.40, places=6)
        self.assertAlmostEqual(med["clock_disagreement"], 0.0, places=6)
        self.assertEqual(res["cells"]["1"]["class"], "LATENCY-BOUND-MEMORY")
        self.assertTrue(res["outcome"].startswith("VALID LATENCY-BOUND-MEMORY"))

    def test_classes_in_order(self):
        base = {"bad_spec": 0.0, "frontend": 0.1, "retiring": 0.5, "stalls_mem_any": 0.1}
        cases = [({"bad_spec": 0.25, "retiring": 0.7}, "BRANCH-BOUND"),
                 ({"frontend": 0.35, "retiring": 0.7}, "FRONTEND-BOUND"),
                 ({"retiring": 0.60}, "INSTRUCTION-BOUND"),
                 ({"retiring": 0.40, "stalls_mem_any": 0.30}, "LATENCY-BOUND-MEMORY"),
                 ({"retiring": 0.30, "stalls_mem_any": 0.29}, "LATENCY-BOUND-CORE"),
                 ({"retiring": 0.50}, "MIXED")]
        for over, want in cases:
            self.assertEqual(ph.classify({**base, **over}), want, over)

    def test_instruction_bound(self):
        s = dict(STEP, cycles=20.0, uops_retired_slots=60.0, uops_issued_any=61.0)
        rc, res = self.score(*grid(step=s))
        self.assertEqual(res["cells"]["1"]["class"], "INSTRUCTION-BOUND")

    def test_missing_cell_is_void(self):
        m, runs = grid()
        rc, res = self.score(m, runs[:-1])
        self.assertEqual(rc, 1)
        self.assertTrue(res["outcome"].startswith("VOID: missing cell"))

    def test_multiplexed_is_void(self):
        def mux(rec):
            if rec["group"] == 3 and rec["rep"] == 2:
                rec["copies_detail"][0]["counts"]["l1d_pend_miss_pending"][1] = 50.0
        rc, res = self.score(*grid(mutate=mux))
        self.assertTrue(res["outcome"].startswith("VOID") and "multiplexed" in res["outcome"])

    def test_failed_copy_is_void(self):
        def fail(rec):
            if rec["copies"] == 10 and rec["group"] == 5:
                rec["copies_detail"][7]["rc"] = 101
                rec["copies_detail"][7]["err"] = "the cells' bytes differ from the walk's"
        rc, res = self.score(*grid(mutate=fail))
        self.assertTrue(res["outcome"].startswith("VOID"))

    def test_different_results_void(self):
        def fold(rec):
            if rec["mode"] == "step" and rec["rep"] == 1 and rec["group"] == 0:
                rec["copies_detail"][0]["child"]["fold"] = 8
        rc, res = self.score(*grid(mutate=fold))
        self.assertTrue(res["outcome"].startswith("VOID") and "fold" in res["outcome"])

    def test_clock_disagreement_unresolved(self):
        def slow_clock(rec):
            if rec["mode"] == "step" and rec["group"] == 0:
                for c in rec["copies_detail"]:
                    c["child"]["induce_ns"] = int(c["child"]["induce_ns"] * 1.3)
        rc, res = self.score(*grid(mutate=slow_clock))
        self.assertEqual(res["cells"]["1"]["class"], "UNRESOLVED")
        self.assertEqual(rc, 0)  # a VALID grid; the verdict is UNRESOLVED
        self.assertTrue(res["outcome"].startswith("VALID UNRESOLVED"))

    def test_noisy_repeats_unresolved(self):
        def noisy(rec):
            if rec["mode"] == "step" and rec["rep"] == 3 and rec["copies"] == 1:
                for c in rec["copies_detail"]:
                    v = c["counts"]["cycles"]
                    v[0] = REST + (v[0] - REST) * 1.2
        rc, res = self.score(*grid(mutate=noisy))
        self.assertEqual(res["cells"]["1"]["class"], "UNRESOLVED")

    def test_schedule_alternates(self):
        plan = ph.schedule(2, 2)
        self.assertEqual(len(plan), 2 * 2 * 2 * 2)
        self.assertEqual([c["mode"] for c in plan[:2]], ["slots", "step"])
        self.assertEqual(plan[0]["copies"], 1)
        r1 = [c for c in plan if c["rep"] == 1]
        self.assertEqual(r1[0]["copies"], 10)
        self.assertEqual([c["mode"] for c in r1[:2]], ["step", "slots"])

    def test_groups_fit_the_counters(self):
        restricted = {"l1d_pend_miss_pending", "l1d_pend_miss_cycles", "stalls_l1d_miss"}
        for g in ph.GROUPS:
            self.assertEqual(g[0], "cycles")
            prog = [e for e in g if e not in ("cycles", "instructions", "task-clock")]
            self.assertLessEqual(len(prog), 3, g)
            self.assertLessEqual(len(restricted & {ph.ctr.label(e) for e in g}), 1, g)


if __name__ == "__main__":
    unittest.main()
