"""Scorer and schedule tests for bench-cells-birth-interning (synthetic perf records).

Run with: python3 research/synthesis/cells-birth-interning/test_physical.py
"""

import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

BLOCKS, ROWS, RECORDS = 196, 176_398_965, 12_101_142
REST_CYC = 2e9

# Synthetic true per-pass cycles (induce, write) for each arm
DEFAULT_PROFILE = {
    "base": (1.00e9, 0.25e9),
    "intern_bw_local": (0.95e9, 0.23e9),  # combined 1.18/1.25 = 0.944 -> GO
    "intern_full": (2.50e9, 0.24e9),  # combined 2.74/1.25 = 2.192 -> STOP
    "bigram_greedy": (0.95e9, 0.60e9),  # combined 1.55/1.25 = 1.240 -> STOP
}


def make_meta():
    """Return minimal valid meta.json payload for synthetic scorer tests."""
    return {
        "recipe": ph.RECIPE,
        "smoke": False,
        "sample": ph.SAMPLE,
        "arms": list(ph.ARMS),
        "copies": list(ph.COPIES),
        "repeats_by_copies": {str(k): v for k, v in ph.REPEATS_BY_COPIES.items()},
        "loop_reps_by_copies": {str(k): v for k, v in ph.LOOP_REPS_BY_COPIES.items()},
        "events": [ph.ctr.label(e) for e in ph.EVENTS],
    }


def make_grid(profile=DEFAULT_PROFILE, ghz=4.9, mutate=None):
    """Build a complete synthetic runs.jsonl grid with optional per-record mutation."""
    m = make_meta()
    events = m["events"]
    runs = []
    for cell in ph.schedule(ph.REPEATS_BY_COPIES):
        copies = cell["copies"]
        arm = cell["arm"]
        stage = cell["stage"]
        reps = ph.LOOP_REPS_BY_COPIES[copies]
        ind_c, wr_c = profile[arm]
        if stage == "slots":
            extra = 0.0
            ind_ns = scan_ns = copy_ns = 0
            fold = 11
        elif stage == "induce":
            extra = ind_c * reps
            ind_ns = int(ind_c * reps / ghz)
            scan_ns = copy_ns = 0
            fold = 100 + ph.ARMS.index(arm)
        else:
            extra = (ind_c + wr_c) * reps
            ind_ns = int(ind_c * reps / ghz)
            scan_ns = int(wr_c * 0.7 * reps / ghz)
            copy_ns = int(wr_c * 0.3 * reps / ghz)
            fold = 999999  # identical output bytes across all arms

        copies_detail = []
        for i in range(copies):
            cyc = REST_CYC + extra
            counts = {
                "cycles": [cyc, 100.0, ""],
                "instructions": [cyc * 1.6, 100.0, ""],
                "branch-misses": [cyc * 0.005, 100.0, ""],
                "stalls_mem_any": [cyc * 0.35, 100.0, ""],
                "task-clock": [cyc / (ghz * 1e6), 100.0, "msec"],
            }
            child = {
                "cmd": "run-arm",
                "arm": arm,
                "sample": ph.SAMPLE,
                "stage": stage,
                "reps": reps,
                "blocks": BLOCKS,
                "rows": ROWS,
                "records": RECORDS,
                "induce_ns": ind_ns,
                "scan_ns": scan_ns,
                "copy_ns": copy_ns,
                "write_ns": scan_ns + copy_ns,
                "fold": fold,
            }
            copies_detail.append(
                {
                    "cpu": i,
                    "rc": 0,
                    "child": child,
                    "counts": counts,
                    "counts_by": "name",
                }
            )
        rec = {**cell, "events": events, "copies_detail": copies_detail}
        if mutate:
            mutate(rec)
        runs.append(rec)
    return m, runs


class ScoreTests(unittest.TestCase):
    """Unit tests for physical.py scoring, VOID/UNRESOLVED gates, and schedule invariants."""

    def score(self, m, runs):
        """Write synthetic meta/runs to a temp dir and invoke physical.score()."""
        with tempfile.TemporaryDirectory() as td:
            t = Path(td)
            (t / "meta.json").write_text(json.dumps(m))
            (t / "runs.jsonl").write_text("".join(json.dumps(r) + "\n" for r in runs))
            rc = ph.score(t)
            return rc, json.loads((t / "score.json").read_text())

    def test_valid_go_and_stop(self):
        """Verify GO and STOP classification on a clean synthetic grid."""
        rc, res = self.score(*make_grid())
        self.assertEqual(rc, 0)
        self.assertTrue(res["outcome"].startswith("VALID:"))
        p1 = res["cells"]["1"]["paired"]
        self.assertEqual(p1["intern_bw_local"]["class"], "GO")
        self.assertAlmostEqual(p1["intern_bw_local"]["combined_ratio_median"], 0.944, places=3)
        self.assertEqual(p1["intern_full"]["class"], "STOP")
        self.assertAlmostEqual(p1["intern_full"]["combined_ratio_median"], 2.192, places=3)
        self.assertEqual(p1["bigram_greedy"]["class"], "STOP")

    def test_marginal_band(self):
        """Verify sub-2% improvement is classified MARGINAL."""
        prof = dict(DEFAULT_PROFILE, intern_bw_local=(0.99e9, 0.25e9))
        rc, res = self.score(*make_grid(profile=prof))
        self.assertEqual(rc, 0)
        self.assertEqual(res["cells"]["1"]["paired"]["intern_bw_local"]["class"], "MARGINAL")

    def test_missing_cell_is_void(self):
        """Verify a missing planned cell triggers VOID."""
        m, runs = make_grid()
        rc, res = self.score(m, runs[:-1])
        self.assertEqual(rc, 1)
        self.assertTrue(res["outcome"].startswith("VOID: missing cell"))

    def test_fold_mismatch_across_arms_is_void(self):
        """Verify mismatched output fold across arms triggers VOID."""

        def bad_fold(rec):
            if rec["copies"] == 1 and rec["arm"] == "intern_full" and rec["stage"] == "all":
                rec["copies_detail"][0]["child"]["fold"] = 12345

        rc, res = self.score(*make_grid(mutate=bad_fold))
        self.assertEqual(rc, 1)
        self.assertTrue(
            res["outcome"].startswith("VOID:") and "output folds differ" in res["outcome"]
        )

    def test_multiplexed_event_is_void(self):
        """Verify a multiplexed perf event (<99.9% enabled) triggers VOID."""

        def mux(rec):
            if (
                rec["copies"] == 1
                and rec["rep"] == 2
                and rec["arm"] == "base"
                and rec["stage"] == "all"
            ):
                rec["copies_detail"][0]["counts"]["stalls_mem_any"][1] = 80.0

        rc, res = self.score(*make_grid(mutate=mux))
        self.assertEqual(rc, 1)
        self.assertTrue(res["outcome"].startswith("VOID:") and "multiplexed" in res["outcome"])

    def test_clock_disagreement_unresolved(self):
        """Verify >15% counter vs internal clock disagreement triggers UNRESOLVED."""

        def bad_clk(rec):
            if rec["copies"] == 1 and rec["arm"] == "base" and rec["stage"] == "all":
                rec["copies_detail"][0]["child"]["induce_ns"] *= 2

        rc, res = self.score(*make_grid(mutate=bad_clk))
        self.assertEqual(rc, 0)
        self.assertTrue(res["outcome"].startswith("VALID UNRESOLVED"))

    def test_noisy_base_spread_unresolved(self):
        """Verify >1.10x spread in base combined cycles triggers UNRESOLVED."""

        def noisy(rec):
            if (
                rec["copies"] == 1
                and rec["rep"] == 3
                and rec["arm"] == "base"
                and rec["stage"] == "all"
            ):
                v = rec["copies_detail"][0]["counts"]["cycles"]
                v[0] = REST_CYC + (v[0] - REST_CYC) * 1.25

        rc, res = self.score(*make_grid(mutate=noisy))
        self.assertEqual(rc, 0)
        self.assertTrue(res["outcome"].startswith("VALID UNRESOLVED"))

    def test_schedule_rotates_and_reverses(self):
        """Verify schedule rotates/reverses arm order and alternates stage order."""
        plan = ph.schedule({1: 2, 10: 1})
        r0 = [c for c in plan if c["copies"] == 1 and c["rep"] == 0]
        r1 = [c for c in plan if c["copies"] == 1 and c["rep"] == 1]
        self.assertEqual(r0[0]["stage"], "slots")
        self.assertEqual(r1[0]["stage"], "slots")
        # Even rep runs induce before all; odd rep runs all before induce
        self.assertEqual([c["stage"] for c in r0[1:3]], ["induce", "all"])
        self.assertEqual([c["stage"] for c in r1[1:3]], ["all", "induce"])
        # Arm ordering differs between rep 0 and rep 1
        arms0 = [c["arm"] for c in r0[1::2]]
        arms1 = [c["arm"] for c in r1[1::2]]
        self.assertNotEqual(arms0, arms1)
        self.assertEqual(set(arms0), set(ph.ARMS))
        self.assertEqual(set(arms1), set(ph.ARMS))

    def test_event_group_fits_skylake_counters(self):
        """Verify programmable perf events fit in Skylake's 4 programmable counters."""
        prog = [e for e in ph.EVENTS if e not in ("cycles", "instructions", "task-clock")]
        self.assertLessEqual(len(prog), 4)


if __name__ == "__main__":
    unittest.main()
