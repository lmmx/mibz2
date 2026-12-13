#!/usr/bin/env python3
"""Frozen properties of frontier/tools/research_flow.py (claim anticipatory-research-flow, stop
test (1) and (4)): determinism, no future leakage, exact-pin dedup, no credit for blocked work,
unknown is not zero, refusal of malformed input, and reproduction of the 29 November journal."""

import copy
import importlib.util
import json
import pathlib
import random
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("research_flow", ROOT / "frontier/tools/research_flow.py")
rf = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rf)

NOV = json.loads((ROOT / "frontier/flow/november.json").read_text())
DEC = json.loads((ROOT / "frontier/flow/december.json").read_text())


def snap(runs=(), admissions=(), availability=(), cutoff="2026-12-01T12:00:00Z"):
    return {"schema": rf.SCHEMA, "cutoff": cutoff, "runs": list(runs),
            "admissions": list(admissions), "availability": list(availability)}


def run(recipe, start, end=None, pin="aaaa"):
    return {"recipe": recipe, "pin": pin, "start": start, "end": end}


HISTORY = [  # three returned 30-minute runs establish a service estimate for "r"
    run("r", "2026-12-01T06:00:00Z", "2026-12-01T06:30:00Z", "p1"),
    run("r", "2026-12-01T07:00:00Z", "2026-12-01T07:30:00Z", "p2"),
    run("r", "2026-12-01T08:00:00Z", "2026-12-01T08:30:00Z", "p3"),
]
T = "2026-12-01T10:00:00Z"


class Determinism(unittest.TestCase):
    def test_identical_input_gives_identical_bytes(self):
        a = rf.canonical(rf.replay(copy.deepcopy(NOV), since="2026-11-28T00:00:00Z"))
        b = rf.canonical(rf.replay(copy.deepcopy(NOV), since="2026-11-28T00:00:00Z"))
        self.assertEqual(a, b)

    def test_record_order_is_irrelevant(self):
        base = rf.canonical(rf.replay(DEC))
        for seed in range(5):
            shuffled = copy.deepcopy(DEC)
            random.Random(seed).shuffle(shuffled["runs"])
            random.Random(seed + 100).shuffle(shuffled["admissions"])
            self.assertEqual(rf.canonical(rf.replay(shuffled)), base)

    def test_cli_replay_is_reproducible(self):
        cmd = [sys.executable, str(ROOT / "frontier/tools/research_flow.py"), "replay",
               str(ROOT / "frontier/flow/november.json"), "--since", "2026-11-28T00:00:00Z"]
        outs = {subprocess.run(cmd, capture_output=True, check=True).stdout for _ in range(2)}
        self.assertEqual(len(outs), 1)


class NoFutureLeakage(unittest.TestCase):
    def mutate_future(self, data, t):
        """Change everything strictly after t: later starts, later ends, later admissions."""
        t_s = rf.ts(t)
        out = copy.deepcopy(data)
        for r in out["runs"]:
            if r.get("end") and rf.ts(r["end"]) > t_s:
                r["end"] = data["cutoff"]
                r["outcome"] = "MUTATED"
        out["runs"] = [r for r in out["runs"] if rf.ts(r["start"]) <= t_s]
        out["runs"].append(run("future-only", data["cutoff"], data["cutoff"], "ffff"))
        out["admissions"] = [a for a in out["admissions"] if rf.ts(a["at"]) <= t_s]
        out["admissions"].append({"recipe": "future-q", "pin": "eeee", "at": data["cutoff"]})
        for a in out["admissions"]:
            if a.get("until") and rf.ts(a["until"]) > t_s:
                a["until"] = None
        return out

    def test_prefix_decisions_unchanged_by_future_mutation(self):
        for data in (NOV, DEC):
            snapn = rf.normalise(data)
            starts = [r["start_s"] for r in snapn["runs"]][5::7]
            for t_s in starts:
                t = rf.iso(t_s)
                mutated = rf.normalise(self.mutate_future(data, t))
                for h in rf.HORIZONS:
                    self.assertEqual(rf.forecast(snapn, t_s, h), rf.forecast(mutated, t_s, h), t)

    def test_running_job_outcome_is_invisible(self):
        s = rf.normalise(snap(HISTORY + [run("r", "2026-12-01T09:50:00Z", "2026-12-01T11:00:00Z", "p4")]))
        pre = rf.prefix(s, rf.ts(T))
        live = [r for r in pre["runs"] if r["pin"] == "p4"][0]
        self.assertIsNone(live["end_s"])
        self.assertNotIn("bound_s", live)


class SupplyAccounting(unittest.TestCase):
    def fc(self, admissions, runs=(), h=90, **kw):
        return rf.forecast(rf.normalise(snap(HISTORY + list(runs), admissions, **kw)), rf.ts(T), h)

    def test_empty_machine_has_full_gap(self):
        f = self.fc([])
        self.assertEqual((f["state"], f["gap"], f["reactive"]), ("ok", 90.0, True))

    def test_duplicate_admission_counts_once(self):
        a = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:00:00Z"}
        self.assertEqual(self.fc([a, dict(a)])["gap"], 60.0)

    def test_repin_supersedes_older_pin(self):
        old = {"recipe": "r", "pin": "p8", "at": "2026-12-01T09:00:00Z"}
        new = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:30:00Z"}
        self.assertEqual(self.fc([old, new])["gap"], 60.0)
        # Once the new pin has run, the stale old pin is not resurrected as supply.
        ran = run("r", "2026-12-01T09:40:00Z", "2026-12-01T09:55:00Z", "p9")
        self.assertEqual(self.fc([old, new], runs=[ran])["gap"], 90.0)

    def test_consumed_admission_is_not_supply(self):
        a = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:00:00Z"}
        ran = run("r", "2026-12-01T09:10:00Z", "2026-12-01T09:40:00Z", "p9abcdef")
        self.assertEqual(self.fc([a], runs=[ran])["gap"], 90.0)

    def test_blocked_admission_gets_no_credit(self):
        a = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:00:00Z", "blocked": "owner"}
        f = self.fc([a])
        self.assertEqual((f["gap"], f["reactive"]), (90.0, True))

    def test_withdrawn_admission_gets_no_credit(self):
        a = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:00:00Z", "until": "2026-12-01T09:30:00Z"}
        self.assertEqual(self.fc([a])["gap"], 90.0)

    def test_candidates_are_marginal_not_supply(self):
        s = rf.normalise(snap(HISTORY))
        f = rf.forecast(s, rf.ts(T), 90, candidates=[(60, 30), (100, 30), (0, 200)])
        self.assertEqual(f["gap"], 90.0)
        self.assertEqual([m["avoided"] for m in f["marginal"]], [30.0, 0.0, 90.0])
        self.assertEqual(f["supply"], [])

    def test_running_remaining_service(self):
        f = self.fc([], runs=[run("r", "2026-12-01T09:50:00Z", None, "p4")])
        self.assertEqual((f["gap"], f["coverage"]), (70.0, 20.0))


class UnknownIsNotZero(unittest.TestCase):
    def test_overrun_is_unknown(self):
        s = rf.normalise(snap(HISTORY + [run("r", "2026-12-01T09:00:00Z", None, "p4")]))
        f = rf.forecast(s, rf.ts(T), 90)
        self.assertEqual((f["state"], f["gap"]), ("unknown", None))

    def test_no_history_is_unknown(self):
        s = rf.normalise(snap([], [{"recipe": "new", "pin": "x", "at": "2026-12-01T09:00:00Z"}]))
        self.assertEqual(rf.forecast(s, rf.ts(T), 60)["state"], "unknown")

    def test_undated_record_is_unknown(self):
        s = rf.normalise(snap(HISTORY + [{"recipe": "r", "pin": "x", "start": None}]))
        self.assertEqual(rf.forecast(s, rf.ts(T), 60)["state"], "unknown")

    def test_availability_states(self):
        for state in ("offline", "unknown"):
            s = rf.normalise(snap(HISTORY, availability=[{"from": "2026-12-01T09:00:00Z", "state": state}]))
            f = rf.forecast(s, rf.ts(T), 60)
            self.assertEqual((f["state"], f["gap"]), (state, None))
        s = rf.normalise(snap(HISTORY))
        self.assertEqual(rf.forecast(s, rf.ts(T), 60)["availability"], "assumed")

    def test_superseded_unended_run(self):
        runs = HISTORY + [run("r", "2026-12-01T09:00:00Z", None, "p4"),
                          run("r", "2026-12-01T09:20:00Z", "2026-12-01T09:45:00Z", "p5")]
        s = rf.normalise(snap(runs, cutoff="2026-12-01T12:00:00Z"))
        f = rf.forecast(s, rf.ts(T), 60)
        self.assertEqual((f["state"], f["gap"]), ("ok", 60.0))
        # Before the later start, the unended run is still (possibly) running: censored window.
        self.assertEqual(rf._actual(s, rf.ts("2026-12-01T09:10:00Z"), 60), (None, True))
        self.assertEqual(rf._actual(s, rf.ts("2026-12-01T09:50:00Z"), 60), (60.0, False))


class Refusals(unittest.TestCase):
    def test_malformed(self):
        bad = [
            {"schema": "other"},
            snap([run("r", "2026-12-01T10:00:00Z", "2026-12-01T09:00:00Z")]),
            snap([run("r", "2026-12-01 10:00", None)]),
            snap([run("r", "2026-12-02T10:00:00Z", None)]),
            snap([run("r", "2026-12-01T09:00:00Z", "2026-12-01T09:10:00Z"),
                  run("r", "2026-12-01T09:00:00Z", "2026-12-01T09:20:00Z")]),
            snap(availability=[{"from": "2026-12-01T09:00:00Z", "state": "idle"}]),
        ]
        for b in bad:
            with self.assertRaises(rf.SnapshotError, msg=json.dumps(b)[:120]):
                rf.normalise(b)

    def test_cli_refuses_with_exit_2(self):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            json.dump({"schema": "nope"}, f)
        p = subprocess.run([sys.executable, str(ROOT / "frontier/tools/research_flow.py"),
                            "replay", f.name], capture_output=True, text=True)
        self.assertEqual(p.returncode, 2)
        self.assertIn("refused", p.stderr)


class Reproduction(unittest.TestCase):
    """The 29 November journal (docs/journal/2026-11-29-research-flow-model) as a fixture."""

    def test_journal_numbers(self):
        out = rf.replay(NOV, since="2026-11-28T00:00:00Z")
        got = {s["H"]: s for s in out["summary"]}
        # historical-results.json: actual mean, one-run MAE, known-queue MAE per horizon.
        for h, actual, one, known in ((60, 33.176, 13.443, 11.283), (90, 55.766, 19.915, 15.354)):
            self.assertEqual(got[h]["scored"], 26)
            self.assertAlmostEqual(got[h]["actual_mean"], actual, places=2)
            self.assertAlmostEqual(got[h]["one_run_gap"]["mae"], one, places=2)
            self.assertAlmostEqual(got[h]["coverage_gap"]["mae"], known, places=2)

    def test_no_side_effects(self):
        src = (ROOT / "frontier/tools/research_flow.py").read_text()
        for forbidden in ("git push", '"push"', "git tag", '"tag"', "update-ref", "claim(",
                          "workstation-queue.txt\", \"w", "write_text"):
            self.assertNotIn(forbidden, src)


class LiveParity(unittest.TestCase):
    """The shadow credits exactly the frontier's runnable projection, and nothing when unknown."""

    def base(self):
        return snap(HISTORY, [
            {"recipe": "r", "pin": None, "at": "2026-12-01T09:00:00Z"},
            {"recipe": "stale", "pin": None, "at": "2026-12-01T09:00:00Z"},
        ], cutoff=T)

    def test_runnable_only(self):
        live = rf.with_live_supply(self.base(), {"state": "ready", "runnable": [("r", "p9" * 20)]})
        f = rf.forecast(rf.normalise(live), rf.ts(T), 90)
        self.assertEqual([i["recipe"] for i in f["supply"]], ["r"])
        self.assertEqual(f["supply"][0]["pin"], "p9" * 20)

    def test_starved_projection_credits_nothing(self):
        live = rf.with_live_supply(self.base(), {"state": "starved", "runnable": []})
        f = rf.forecast(rf.normalise(live), rf.ts(T), 90)
        self.assertEqual((f["gap"], f["supply"]), (90.0, []))

    def test_unknown_queue_state_refuses(self):
        for q in (None, {"state": "unknown", "reason": "x"}, {}):
            with self.assertRaises(rf.SnapshotError):
                rf.with_live_supply(self.base(), q)

    def test_shadow_lines_never_raise(self):
        lines = rf.shadow_lines("/nonexistent", queue_state={"state": "starved", "runnable": []})
        self.assertTrue(lines[0].startswith("- unknown:"))



class Prospective(unittest.TestCase):
    """Stop test (5): a shadow forecast recorded at t is read back only from receipts after
    t + H + grace, with censoring, and scored by the frozen verdict over disjoint windows."""

    STATE = {"state": "starved", "runnable": []}

    def raw(self, runs, cutoff):
        return snap(HISTORY + list(runs), cutoff=cutoff)

    def test_record_matches_shadow_forecast_and_is_deterministic(self):
        raw = self.raw([], T)
        a, b = rf.prospective(raw, self.STATE), rf.prospective(copy.deepcopy(raw), self.STATE)
        self.assertEqual(rf.canonical(a), rf.canonical(b))
        live = rf.normalise(rf.with_live_supply(raw, self.STATE))
        for row in a["forecasts"]:
            self.assertEqual(row["coverage_gap"], rf.forecast(live, rf.ts(T), row["H"])["gap"])
        self.assertEqual(a["at"], T)

    def test_unknown_queue_state_is_recorded_unknown_not_dropped(self):
        rec = rf.prospective(self.raw([], T), {"state": "unknown", "reason": "fetch failed"})
        self.assertEqual({f["state"] for f in rec["forecasts"]}, {"unknown"})
        self.assertIsNone(rec["input_sha256"])

    def test_window_is_pending_until_grace_has_passed(self):
        rec = rf.prospective(self.raw([], T), self.STATE)
        early = rf.iso(rf.ts(T) + (90 + rf.READBACK_GRACE) * 60 - 60)
        back = rf.readback(rec, self.raw([], early))
        self.assertEqual({w["H"]: w["readback"] for w in back["windows"]}, {60: "observed", 90: "pending"})

    def test_actual_gap_and_censoring(self):
        rec = rf.prospective(self.raw([], T), self.STATE)
        later = "2026-12-01T14:00:00Z"
        ran = run("r", "2026-12-01T10:20:00Z", "2026-12-01T10:50:00Z", "p5")
        back = rf.readback(rec, self.raw([ran], later))
        self.assertEqual({w["H"]: w["actual"] for w in back["windows"]}, {60: 30.0, 90: 60.0})
        open_run = run("r", "2026-12-01T10:20:00Z", None, "p6")
        back = rf.readback(rec, self.raw([open_run], later))
        self.assertEqual({w["readback"] for w in back["windows"]}, {"censored"})

    def test_readback_cannot_change_the_record(self):
        rec = rf.prospective(self.raw([], T), self.STATE)
        frozen = rf.canonical(rec)
        rf.readback(rec, self.raw([run("r", "2026-12-01T10:05:00Z", "2026-12-01T10:35:00Z", "p7")],
                                  "2026-12-01T14:00:00Z"))
        self.assertEqual(rf.canonical(rec), frozen)

    def test_score_keeps_disjoint_windows_and_counts_all(self):
        later = "2026-12-02T12:00:00Z"
        backs = []
        for minute in (0, 30, 95, 200):  # 10:30 is within 90 min of 10:00 and is skipped
            at = rf.iso(rf.ts(T) + minute * 60)
            backs.append(rf.readback(rf.prospective(self.raw([], at), self.STATE), self.raw([], later)))
        res = {s["H"]: s for s in rf.score(backs)["summary"]}
        self.assertEqual((res[90]["records"], res[90]["spaced"], res[90]["scored"]), (4, 3, 3))
        self.assertEqual(res[90]["verdict"], "INSUFFICIENT")  # fewer than 10 scored

    def test_refuses_foreign_record(self):
        with self.assertRaises(rf.SnapshotError):
            rf.readback({"schema": rf.SCHEMA}, self.raw([], T))

if __name__ == "__main__":
    unittest.main(verbosity=1)
