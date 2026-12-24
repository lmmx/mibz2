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
spec = importlib.util.spec_from_file_location(
    "research_flow", ROOT / "frontier/tools/research_flow.py"
)
rf = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rf)

NOV = json.loads((ROOT / "frontier/flow/november.json").read_text())
DEC = json.loads((ROOT / "frontier/flow/december.json").read_text())


def snap(runs=(), admissions=(), availability=(), cutoff="2026-12-01T12:00:00Z"):
    return {
        "schema": rf.SCHEMA,
        "cutoff": cutoff,
        "runs": list(runs),
        "admissions": list(admissions),
        "availability": list(availability),
    }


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
        cmd = [
            sys.executable,
            str(ROOT / "frontier/tools/research_flow.py"),
            "replay",
            str(ROOT / "frontier/flow/november.json"),
            "--since",
            "2026-11-28T00:00:00Z",
        ]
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
        s = rf.normalise(
            snap(HISTORY + [run("r", "2026-12-01T09:50:00Z", "2026-12-01T11:00:00Z", "p4")])
        )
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
        a = {
            "recipe": "r",
            "pin": "p9",
            "at": "2026-12-01T09:00:00Z",
            "until": "2026-12-01T09:30:00Z",
        }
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
            s = rf.normalise(
                snap(HISTORY, availability=[{"from": "2026-12-01T09:00:00Z", "state": state}])
            )
            f = rf.forecast(s, rf.ts(T), 60)
            self.assertEqual((f["state"], f["gap"]), (state, None))
        s = rf.normalise(snap(HISTORY))
        self.assertEqual(rf.forecast(s, rf.ts(T), 60)["availability"], "assumed")

    def test_superseded_unended_run(self):
        runs = HISTORY + [
            run("r", "2026-12-01T09:00:00Z", None, "p4"),
            run("r", "2026-12-01T09:20:00Z", "2026-12-01T09:45:00Z", "p5"),
        ]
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
            snap(
                [
                    run("r", "2026-12-01T09:00:00Z", "2026-12-01T09:10:00Z"),
                    run("r", "2026-12-01T09:00:00Z", "2026-12-01T09:20:00Z"),
                ]
            ),
            snap(availability=[{"from": "2026-12-01T09:00:00Z", "state": "idle"}]),
        ]
        for b in bad:
            with self.assertRaises(rf.SnapshotError, msg=json.dumps(b)[:120]):
                rf.normalise(b)

    def test_cli_refuses_with_exit_2(self):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            json.dump({"schema": "nope"}, f)
        p = subprocess.run(
            [sys.executable, str(ROOT / "frontier/tools/research_flow.py"), "replay", f.name],
            capture_output=True,
            text=True,
        )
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
        for forbidden in (
            "git push",
            '"push"',
            "git tag",
            '"tag"',
            "update-ref",
            "claim(",
            'workstation-queue.txt", "w',
            "write_text",
        ):
            self.assertNotIn(forbidden, src)


class LiveParity(unittest.TestCase):
    """The shadow credits exactly the frontier's runnable projection, and nothing when unknown."""

    def base(self):
        return snap(
            HISTORY,
            [
                {"recipe": "r", "pin": None, "at": "2026-12-01T09:00:00Z"},
                {"recipe": "stale", "pin": None, "at": "2026-12-01T09:00:00Z"},
            ],
            cutoff=T,
        )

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
        self.assertEqual(
            {w["H"]: w["readback"] for w in back["windows"]}, {60: "observed", 90: "pending"}
        )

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
        rf.readback(
            rec,
            self.raw(
                [run("r", "2026-12-01T10:05:00Z", "2026-12-01T10:35:00Z", "p7")],
                "2026-12-01T14:00:00Z",
            ),
        )
        self.assertEqual(rf.canonical(rec), frozen)

    def test_score_keeps_disjoint_windows_and_counts_all(self):
        later = "2026-12-02T12:00:00Z"
        backs = []
        for minute in (0, 30, 95, 200):  # 10:30 is within 90 min of 10:00 and is skipped
            at = rf.iso(rf.ts(T) + minute * 60)
            backs.append(
                rf.readback(rf.prospective(self.raw([], at), self.STATE), self.raw([], later))
            )
        res = {s["H"]: s for s in rf.score(backs)["summary"]}
        self.assertEqual((res[90]["records"], res[90]["spaced"], res[90]["scored"]), (4, 3, 3))
        self.assertEqual(res[90]["verdict"], "INSUFFICIENT")  # fewer than 10 scored

    def test_refuses_foreign_record(self):
        with self.assertRaises(rf.SnapshotError):
            rf.readback({"schema": rf.SCHEMA}, self.raw([], T))


class AdversarialStressTests(unittest.TestCase):
    """Independent adversarial stress tests covering all 15 failure categories in
    anticipatory-research-flow stop_test (2)."""

    def _init_repo(self, td, receipts):
        def g(*args):
            subprocess.run(["git", *args], cwd=td, check=True, capture_output=True)

        p = pathlib.Path(td)
        g("init", "-b", "master")
        g("config", "user.name", "Test")
        g("config", "user.email", "test@example.com")
        (p / "bench").mkdir()
        (p / "bench/workstation-queue.txt").write_text("r branch\n")
        g("add", ".")
        g("commit", "-m", "queue")
        g("update-ref", "refs/remotes/origin/master", "HEAD")

        g("checkout", "--orphan", "evidence")
        g("rm", "-rf", ".")
        for rel, body in receipts.items():
            fp = p / rel
            fp.parent.mkdir(parents=True, exist_ok=True)
            fp.write_text(body if isinstance(body, str) else json.dumps(body))
        g("add", ".")
        g("commit", "-m", "evidence")
        g("update-ref", "refs/remotes/origin/evidence", "HEAD")

    def test_01_stale_and_repinned_jobs(self):
        # (a) Withdrawn re-pin must not resurrect stale older pin.
        old = {"recipe": "r", "pin": "p8", "at": "2026-12-01T09:00:00Z"}
        withdrawn_new = {
            "recipe": "r",
            "pin": "p9",
            "at": "2026-12-01T09:30:00Z",
            "until": "2026-12-01T09:45:00Z",
        }
        f = rf.forecast(rf.normalise(snap(HISTORY, [old, withdrawn_new])), rf.ts(T), 90)
        self.assertEqual((f["state"], f["gap"], f["supply"]), ("ok", 90.0, []))

        # (b) Live running pin still present in frontier runnable projection is counted once.
        running_now = run("r", "2026-12-01T09:50:00Z", None, "p9" * 20)
        base = snap(
            HISTORY + [running_now],
            [{"recipe": "r", "pin": None, "at": "2026-12-01T09:45:00Z"}],
            cutoff=T,
        )
        live = rf.with_live_supply(base, {"state": "replenished", "runnable": [("r", "p9" * 20)]})
        f_live = rf.forecast(rf.normalise(live), rf.ts(T), 90)
        self.assertEqual((f_live["state"], f_live["gap"], f_live["reactive"]), ("ok", 70.0, True))
        self.assertEqual([(i["kind"], i["service"]) for i in f_live["supply"]], [("running", 20.0)])

        # (c) Re-pinned ready tag while older pin runs counts both once (running + pending).
        live_repin = rf.with_live_supply(
            base, {"state": "replenished", "runnable": [("r", "ab" * 20)]}
        )
        f_repin = rf.forecast(rf.normalise(live_repin), rf.ts(T), 90)
        self.assertEqual(
            (f_repin["state"], f_repin["gap"], f_repin["reactive"]), ("ok", 40.0, False)
        )
        self.assertEqual(
            [(i["kind"], i["service"]) for i in f_repin["supply"]],
            [("running", 20.0), ("pending", 30.0)],
        )

    def test_02_missing_and_corrupt_timestamps(self):
        base_receipts = {}
        for i, h in enumerate(("06", "07", "08")):
            d = f"receipts/r/20261201T{h}0000Z-aaaa0000000{i}"
            base_receipts[f"{d}/started.json"] = {
                "recipe": "r",
                "pin": f"aaaa0000000{i}",
                "started_at": f"2026-12-01T{h}:00:00Z",
            }
            base_receipts[f"{d}/ended.json"] = {"ended_at": f"2026-12-01T{h}:30:00Z", "exit": 0}

        cases = [
            (
                "corrupt_started",
                {"receipts/r/20261201T093000Z-bbbb00000001/started.json": "{bad json"},
            ),
            (
                "inverted_end",
                {
                    "receipts/r/20261201T094000Z-cccc00000001/started.json": {
                        "recipe": "r",
                        "pin": "cccc00000001",
                        "started_at": "2026-12-01T09:40:00Z",
                    },
                    "receipts/r/20261201T094000Z-cccc00000001/ended.json": {
                        "ended_at": "2026-12-01T09:35:00Z",
                        "exit": 0,
                    },
                },
            ),
            (
                "corrupt_ended",
                {
                    "receipts/r/20261201T095000Z-dddd00000001/started.json": {
                        "recipe": "r",
                        "pin": "dddd00000001",
                        "started_at": "2026-12-01T09:50:00Z",
                    },
                    "receipts/r/20261201T095000Z-dddd00000001/ended.json": "{bad end",
                },
            ),
        ]
        for label, extra in cases:
            with self.subTest(case=label), tempfile.TemporaryDirectory() as td:
                self._init_repo(td, {**base_receipts, **extra})
                raw = rf.from_repository(td, "2026-12-01T00:00:00Z", T)
                norm = rf.normalise(rf.with_live_supply(raw, {"state": "starved", "runnable": []}))
                self.assertEqual(norm["undated"], 1)
                f = rf.forecast(norm, rf.ts(T), 60)
                self.assertEqual((f["state"], f["gap"]), ("unknown", None))
                self.assertEqual(rf._actual(norm, rf.ts("2026-12-01T08:30:00Z"), 60), (None, True))

        # Out-of-window corrupt receipt does not poison a later window.
        with tempfile.TemporaryDirectory() as td:
            old_bad = {"receipts/r/20261101T090000Z-eeee00000001/started.json": "{bad json"}
            self._init_repo(td, {**base_receipts, **old_bad})
            raw = rf.from_repository(td, "2026-12-01T00:00:00Z", T)
            norm = rf.normalise(rf.with_live_supply(raw, {"state": "starved", "runnable": []}))
            self.assertEqual(norm["undated"], 0)
            self.assertEqual(rf.forecast(norm, rf.ts(T), 60)["state"], "ok")

    def test_03_service_overrun_and_false_duration_estimates(self):
        # Inflated expect_s does not override historical median service time.
        inflated = dict(run("r", "2026-12-01T09:50:00Z", None, "p4"), expect_s=7200)
        f = rf.forecast(rf.normalise(snap(HISTORY + [inflated])), rf.ts(T), 90)
        self.assertEqual((f["state"], f["gap"], f["coverage"]), ("ok", 70.0, 20.0))

        # Exact overrun boundary: elapsed == est is ok (0m left); elapsed == est + 1s is unknown.
        exact = run("r", "2026-12-01T09:30:00Z", None, "p5")
        over = run("r", "2026-12-01T09:29:59Z", None, "p6")
        self.assertEqual(
            rf.forecast(rf.normalise(snap(HISTORY + [exact])), rf.ts(T), 60)["state"], "ok"
        )
        self.assertEqual(
            rf.forecast(rf.normalise(snap(HISTORY + [over])), rf.ts(T), 60)["state"], "unknown"
        )

        # Scoped sensitivity: 0s failed runs yield est=0s, so a real run immediately overruns at +1s.
        crashes = [
            {
                "recipe": "ff",
                "pin": f"c{i}",
                "start": f"2026-12-01T0{6 + i}:00:00Z",
                "end": f"2026-12-01T0{6 + i}:00:00Z",
                "outcome": "failed",
            }
            for i in range(3)
        ]
        live = run("ff", "2026-12-01T09:59:59Z", None, "c4")
        self.assertEqual(
            rf.forecast(rf.normalise(snap(crashes + [live])), rf.ts(T), 60)["state"], "unknown"
        )

    def test_04_sparse_demand(self):
        t0 = rf.ts("2026-12-01T00:00:00Z")
        rng = random.Random(404)
        runs = []
        for i in range(15):
            st = t0 + i * 4 * 3600 + rng.randint(0, 600)
            runs.append(run("sparse", rf.iso(st), rf.iso(st + 1200), f"s{i:02d}"))
        rep = rf.replay(snap(runs, cutoff=rf.iso(t0 + 64 * 3600)), since=rf.iso(t0 + 4 * 3600))
        by_h = {s["H"]: s for s in rep["summary"]}
        self.assertGreaterEqual(by_h[60]["actual_mean"], 40.0)
        self.assertEqual(by_h[60]["constant"]["f1"], 1.0)
        self.assertEqual(by_h[60]["verdict"], "STOP")  # no queue supply: coverage == one_run MAE

    def test_05_bursts(self):
        # Burst of 10 queued recipes caps uncovered at 0.0 and sums coverage.
        adms = [
            {"recipe": f"q{i}", "pin": f"p{i}", "at": "2026-12-01T09:00:00Z"} for i in range(10)
        ]
        f = rf.forecast(rf.normalise(snap(HISTORY, adms)), rf.ts(T), 90)
        self.assertEqual((f["state"], f["gap"], f["coverage"]), ("ok", 0.0, 300.0))

        # Simultaneous start_s burst stays deterministic and non-negative.
        sim = HISTORY + [
            run("a", "2026-12-01T09:00:00Z", "2026-12-01T09:30:00Z", "p4"),
            run("b", "2026-12-01T09:00:00Z", "2026-12-01T09:30:00Z", "p5"),
        ]
        rep = rf.replay(
            snap(sim, cutoff="2026-12-01T12:00:00Z"), since="2026-12-01T09:00:00Z", horizons=(60,)
        )
        self.assertEqual(len(rep["points"]), 2)
        self.assertTrue(all(p["actual"] == 30.0 for p in rep["points"]))

    def test_06_saturated_hardware(self):
        t0 = rf.ts("2026-12-01T00:00:00Z")
        runs = [
            run("r", rf.iso(t0 + i * 1800), rf.iso(t0 + (i + 1) * 1800), f"p{i:02d}")
            for i in range(20)
        ]
        adms = [{"recipe": f"q{i}", "pin": f"qp{i}", "at": rf.iso(t0)} for i in range(4)]
        rep = rf.replay(
            snap(runs, adms, cutoff=rf.iso(t0 + 20 * 1800)),
            since=rf.iso(t0 + 3 * 1800),
            horizons=(60,),
        )
        s = rep["summary"][0]
        self.assertEqual(
            (s["actual_mean"], s["coverage_gap"]["mae"], s["one_run_gap"]["mae"]), (0.0, 0.0, 30.0)
        )
        self.assertIsNone(s["coverage_gap"]["f1"])  # scoped: 0 positive gap events => F1 undefined

    def test_07_availability_outage(self):
        # Overlapping offline + available fails closed to offline with reactive=None.
        av = [
            {"from": "2026-12-01T08:00:00Z", "to": "2026-12-01T12:00:00Z", "state": "offline"},
            {"from": "2026-12-01T09:00:00Z", "to": "2026-12-01T11:00:00Z", "state": "available"},
        ]
        f = rf.forecast(rf.normalise(snap(HISTORY, availability=av)), rf.ts(T), 60)
        self.assertEqual(
            (f["state"], f["availability"], f["gap"], f["reactive"]),
            ("offline", "offline", None, None),
        )
        # Overlapping unknown + available fails closed to unknown.
        av2 = [
            {"from": "2026-12-01T08:00:00Z", "to": "2026-12-01T12:00:00Z", "state": "unknown"},
            {"from": "2026-12-01T09:00:00Z", "to": "2026-12-01T11:00:00Z", "state": "available"},
        ]
        f2 = rf.forecast(rf.normalise(snap(HISTORY, availability=av2)), rf.ts(T), 60)
        self.assertEqual(
            (f2["state"], f2["availability"], f2["reactive"]), ("unknown", "unknown", None)
        )

    def test_08_ci_review_queueing_and_candidates(self):
        s = rf.normalise(snap(HISTORY))
        f = rf.forecast(s, rf.ts(T), 90, candidates=[(15, 30), (45, 30), (75, 30), (95, 30)])
        self.assertEqual(f["supply"], [])
        self.assertEqual([m["avoided"] for m in f["marginal"]], [30.0, 30.0, 15.0, 0.0])
        for bad_cand in ((-1, 10), (10, -1), (float("nan"), 10), (float("inf"), 10), (True, 10)):
            with self.assertRaises(rf.SnapshotError):
                rf.forecast(s, rf.ts(T), 90, candidates=[bad_cand])

    def test_09_held_and_owner_blocked_work(self):
        # Duplicate (recipe, pin, at) with conflicting blocked status is order-independent and fails closed.
        a_unblk = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:00:00Z", "ref": "z"}
        a_blk = {
            "recipe": "r",
            "pin": "p9",
            "at": "2026-12-01T09:00:00Z",
            "blocked": "owner",
            "ref": "a",
        }
        s1 = rf.normalise(snap(HISTORY, [a_unblk, a_blk]))
        s2 = rf.normalise(snap(HISTORY, [a_blk, a_unblk]))
        self.assertEqual(
            rf.canonical(rf.snapshot_canonical(s1)), rf.canonical(rf.snapshot_canonical(s2))
        )
        self.assertEqual(rf.forecast(s1, rf.ts(T), 90)["gap"], 90.0)

        # Same-timestamp different-pin tie-break: blocked beats unblocked regardless of pin hex order.
        b_low = {"recipe": "r", "pin": "0000", "at": "2026-12-01T09:00:00Z", "blocked": "held"}
        u_high = {"recipe": "r", "pin": "ffff", "at": "2026-12-01T09:00:00Z"}
        self.assertEqual(
            rf.forecast(rf.normalise(snap(HISTORY, [b_low, u_high])), rf.ts(T), 90)["gap"], 90.0
        )

    def test_10_duplicate_roots(self):
        # Identical duplicate runnable entry deduplicates cleanly.
        live_same = rf.with_live_supply(
            snap(HISTORY, cutoff=T),
            {"state": "replenished", "runnable": [("r", "aaaa"), ("r", "aaaa")]},
        )
        f = rf.forecast(rf.normalise(live_same), rf.ts(T), 90)
        self.assertEqual((f["gap"], len(f["supply"])), (60.0, 1))
        # Conflicting pins for the same recipe fail closed.
        with self.assertRaises(rf.SnapshotError):
            rf.with_live_supply(
                snap(HISTORY, cutoff=T),
                {"state": "replenished", "runnable": [("r", "aaaa"), ("r", "bbbb")]},
            )

    def test_11_conflicting_paths(self):
        a = {
            "recipe": "r",
            "pin": "p9",
            "at": "2026-12-01T09:00:00Z",
            "blocked": "path overlap: src/lib.rs",
        }
        f = rf.forecast(
            rf.normalise(snap(HISTORY, [a])), rf.ts(T), 90, candidates=[(0, 30), (0, 30)]
        )
        self.assertEqual((f["gap"], f["supply"]), (90.0, []))
        self.assertEqual([m["avoided"] for m in f["marginal"]], [30.0, 30.0])

    def test_12_late_evidence(self):
        rec = rf.prospective(snap(HISTORY, cutoff=T), {"state": "starved", "runnable": []})
        # Readback snapshot whose source.since is after record["at"] is refused.
        raw_bad_since = snap([], cutoff="2026-12-01T14:00:00Z")
        raw_bad_since["source"] = {"since": "2026-12-01T11:00:00Z"}
        with self.assertRaises(rf.SnapshotError):
            rf.readback(rec, raw_bad_since)

        # Late evidence pushed after READBACK_GRACE changes actual only at the newer evidence pin.
        early_pin = snap(HISTORY, cutoff="2026-12-01T12:10:00Z")
        early_pin["source"] = {"evidence": "ev1", "since": "2026-12-01T00:00:00Z"}
        late_pin = snap(
            HISTORY + [run("r", "2026-12-01T10:15:00Z", "2026-12-01T10:45:00Z", "p9")],
            cutoff="2026-12-01T13:00:00Z",
        )
        late_pin["source"] = {"evidence": "ev2", "since": "2026-12-01T00:00:00Z"}
        b1 = {w["H"]: w["actual"] for w in rf.readback(rec, early_pin)["windows"]}
        b2 = {w["H"]: w["actual"] for w in rf.readback(rec, late_pin)["windows"]}
        self.assertEqual((b1[60], b2[60]), (60.0, 30.0))

    def test_13_invalid_and_stop(self):
        # Malformed types raise SnapshotError rather than AttributeError/TypeError.
        for bad in (
            snap(availability=["offline"]),
            {"schema": rf.SCHEMA, "cutoff": T, "runs": "not-a-list"},
            {"schema": rf.SCHEMA, "cutoff": T, "admissions": {"recipe": "r"}},
        ):
            with self.assertRaises(rf.SnapshotError):
                rf.normalise(bad)
        # Bool expect_s is not treated as an integer duration.
        s_bool = rf.normalise(snap([{"recipe": "r", "pin": "p", "start": T, "expect_s": True}]))
        self.assertNotIn("expect_s", s_bool["runs"][0])
        # Malformed observed readback row raises SnapshotError in score() and readback().
        with self.assertRaises(rf.SnapshotError):
            rf.score(
                [
                    {
                        "at": T,
                        "windows": [
                            {
                                "H": 60,
                                "state": "ok",
                                "readback": "observed",
                                "actual": 30.0,
                                "coverage_gap": 30.0,
                                "one_run_gap": None,
                                "reactive": True,
                            }
                        ],
                    }
                ]
            )
        bad_rec = {
            "schema": rf.PROSPECTIVE,
            "at": T,
            "forecasts": [
                {
                    "H": 60,
                    "state": "ok",
                    "coverage_gap": 30.0,
                    "one_run_gap": None,
                    "reactive": True,
                }
            ],
        }
        with self.assertRaises(rf.SnapshotError):
            rf.readback(bad_rec, snap(HISTORY, cutoff="2026-12-01T14:00:00Z"))
        # A completed STOP run still consumes its admission.
        a = {"recipe": "r", "pin": "p9", "at": "2026-12-01T09:00:00Z"}
        stop_run = {
            "recipe": "r",
            "pin": "p9",
            "start": "2026-12-01T09:10:00Z",
            "end": "2026-12-01T09:35:00Z",
            "outcome": "STOP",
        }
        self.assertEqual(
            rf.forecast(rf.normalise(snap(HISTORY + [stop_run], [a])), rf.ts(T), 90)["gap"], 90.0
        )

    def test_14_pulse_barrier(self):
        # Current generation running (30m remaining); next generation blocked behind pulse drain barrier
        # and needs L=45m prep for B=30m service -> exposes unavoidable 15m gap [30, 45).
        running = run("r", "2026-12-01T10:00:00Z", None, "g1")
        blocked_next = {
            "recipe": "next_gen",
            "pin": "g2",
            "at": "2026-12-01T09:50:00Z",
            "blocked": "pulse drain barrier",
        }
        f = rf.forecast(
            rf.normalise(snap(HISTORY + [running], [blocked_next])),
            rf.ts(T),
            90,
            candidates=[(45, 30)],
        )
        self.assertEqual((f["gap"], f["coverage"]), (60.0, 30.0))
        self.assertEqual(f["marginal"][0]["avoided"], 30.0)

    def test_15_competing_acquisition_and_frozen_december_parity(self):
        # Two independent peers observing identical snapshot see identical read-only forecasts.
        s = rf.normalise(snap(HISTORY))
        p1 = rf.forecast(s, rf.ts(T), 90, candidates=[(20, 30)])
        p2 = rf.forecast(s, rf.ts(T), 90, candidates=[(20, 30)])
        self.assertEqual(rf.canonical(p1), rf.canonical(p2))
        self.assertEqual(p1["supply"], [])
        # Hardening must preserve the frozen Stage 1 held-out replay byte-for-byte.
        frozen = json.loads((ROOT / "frontier/flow/december-replay.json").read_text())
        self.assertEqual(rf.canonical(rf.replay(DEC)), rf.canonical(frozen))


if __name__ == "__main__":
    unittest.main(verbosity=1)
