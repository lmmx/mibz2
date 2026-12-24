"""The swarm health observatory's pure core (frontier/tools/health.py).

Healthy, regulating, obstructed, unknown, partial and stale observations, the history ledger,
and the December admission-cap pathology as a regression: a condition that persists while
incidents, flags and deltas accumulate around it must read as persistent, and only its
absence from a complete observation counts as relief.
"""

from __future__ import annotations

import contextlib
import copy
import io
import importlib.util
import json
import pathlib
import sys
import tempfile
import unittest

REPO_ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC = REPO_ROOT / "frontier" / "tools" / "health.py"
NOW = "2026-12-13T16:00:00Z"


def load():
    spec = importlib.util.spec_from_file_location("health", SRC)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["health"] = mod
    spec.loader.exec_module(mod)
    return mod


H = load()


def clear_obs():
    """Complete observations with nothing to report."""
    return {
        "code-red": {
            "ok": True,
            "alarms": {},
            "eligible": {},
            "blocked": (),
            "issues": [],
            "prs": {},
            "actions": {},
            "open_prs": 3,
            "programmes": [],
        },
        "incidents": {"ok": True, "reports": [], "problems": [], "remote_ok": True},
        "flags": {"ok": True, "flags": [], "owner_flags": []},
        "workstation": {
            "ok": True,
            "queue_state": "replenished",
            "queue_reason": "1 runnable",
            "runnable": ["bench-x"],
            "pressure_note": "inactive (queue replenished)",
            "review_ready": [],
            "actionable": [],
            "capability_blocked": [],
            "in_progress": [],
            "duration": [],
            "receipt_error": None,
        },
        "convergence": {"ok": True, "out": {"chains": [], "owner_decisions": []}},
        "flow": {
            "ok": True,
            "admission": {"open": 10, "max": 15, "ideas": 4, "admission_blocked": []},
            "regulation": {"demand": [], "eligible": {}, "blocked": []},
            "runs": [],
            "tempo": "",
            "integration": {"pending": 2, "completed_recent": 5},
            "issues": [],
        },
    }


def snapshot(obs, now=NOW, activity=None, generator="g1", sensors="s1"):
    mechs = [
        H.assess_code_red(obs["code-red"]),
        H.assess_incidents(obs["incidents"], now),
        H.assess_flags(obs["flags"], now),
        H.assess_workstation(obs["workstation"], now),
        H.assess_convergence(obs["convergence"]),
        H.assess_flow(obs["flow"], now),
    ]
    meta = {
        "source": {
            "master": "a" * 40,
            "generator_revision": generator,
            "revisions": {
                H.GENERATOR_FILE: generator,
                "frontier/tools/pressure_relief.py": sensors,
            },
        },
        "activity": activity
        or {
            "incidents": 0,
            "flags": 0,
            "deltas": 0,
            "claims": 0,
            "incident_records_off_master": 0,
        },
    }
    return H.assemble(mechs, meta, now)


def states(snap):
    return snap["overall"]["states"]


class States(unittest.TestCase):
    def test_healthy_requires_complete_clear_observations(self):
        s = snapshot(clear_obs())
        self.assertEqual(s["overall"]["state"], "healthy")
        self.assertTrue(all(v == "healthy" for v in states(s).values()))
        self.assertEqual(s["schema"], "mibz2.swarm-health/1")
        json.dumps(s)  # serialisable

    def test_unavailable_sensor_is_unknown_never_healthy(self):
        obs = clear_obs()
        obs["convergence"] = {"ok": False, "error": "sensor crashed"}
        s = snapshot(obs)
        self.assertEqual(states(s)["convergence"], "unknown")
        self.assertEqual(s["overall"]["state"], "unknown")
        m = s["mechanisms"][4]
        self.assertEqual(m["completeness"], "unavailable")
        self.assertIn("not a clear reading", m["summary"])

    def test_partial_observation_without_warnings_is_unknown(self):
        obs = clear_obs()
        obs["code-red"]["issues"] = ["PR scan bounded to 12 of 59 linked PRs"]
        s = snapshot(obs)
        self.assertEqual(states(s)["code-red"], "unknown")
        self.assertIn("not health", s["mechanisms"][0]["summary"])

    def test_obstruction_wins_even_when_partial(self):
        obs = clear_obs()
        head = "b" * 40
        obs["code-red"].update(
            alarms={
                f"integration:7:{head}": [
                    ("integration-check:7:" + head, "terminal check failure: rust")
                ]
            },
            issues=["PR scan bounded"],
            prs={7: {"title": "t", "created_at": "2026-12-12T00:00:00Z", "claim": "x"}},
        )
        s = snapshot(obs)
        self.assertEqual(states(s)["code-red"], "obstructed")
        self.assertEqual(s["overall"]["state"], "obstructed")
        c = s["mechanisms"][0]["conditions"][0]
        self.assertEqual(c["cause"], "check-failure")
        self.assertFalse(c["remedy"]["takeable"])
        self.assertEqual(c["since"], "2026-12-12T00:00:00Z")

    def test_unobserved_alarm_is_unknown_and_investigation_lineage_is_annotated(self):
        obs = clear_obs()
        h1, h2 = "c" * 40, "d" * 40
        obs["code-red"].update(
            alarms={
                f"integration:8:{h1}": [
                    (
                        "admission-deadlock:8:" + h1,
                        "claim y is not admitted and PR #8's exact diff was not observed; admission route unknown",
                    )
                ],
                f"integration:9:{h2}": [
                    (
                        "admission-deadlock:9:" + h2,
                        "claim 'prog--slug' not on master; reconcile registration and PR lineage",
                    )
                ],
            },
            prs={8: {"claim": "y"}, 9: {"claim": "prog--slug"}},
            programmes=["prog"],
        )
        m = snapshot(obs)["mechanisms"][0]
        by = {c["key"]: c for c in m["conditions"]}
        self.assertEqual(by["code-red:pr:8"]["state"], "unknown")
        self.assertEqual(by["code-red:pr:8"]["cause"], "admission-unobserved")
        lineage = by["code-red:pr:9"]
        self.assertEqual(lineage["cause"], "investigation-lineage")
        self.assertEqual(lineage["state"], "obstructed")
        self.assertIn("investigation-pr-recovery", lineage["summary"])
        self.assertIn("2 CODE RED alarm", m["summary"])

    def test_unobserved_alarm_alone_is_never_healthy(self):
        # Review finding: an alarm the sensor could not observe, with no sensor issues, read
        # healthy on a "complete" observation.
        obs = clear_obs()
        obs["code-red"]["alarms"] = {
            "admission-deadlock:12:" + "a" * 40: [("r", "producer-base ancestry unknown")]
        }
        s = snapshot(obs)
        m = s["mechanisms"][0]
        self.assertEqual(m["state"], "unknown")
        self.assertEqual(m["completeness"], "partial")
        self.assertNotEqual(s["overall"]["state"], "healthy")

    def test_regulation_is_not_obstruction(self):
        obs = clear_obs()
        obs["flags"]["flags"] = [
            {
                "name": "2026-12-12-x.md",
                "targets": ["c1"],
                "invariant": "C2",
                "opened": "2026-12-12T00:00:00Z",
                "target_status": {"c1": "open"},
            }
        ]
        obs["workstation"]["queue_state"] = "cooperative"
        obs["flow"]["runs"] = [
            {
                "tag": "t1",
                "mode": "flux",
                "state": "active",
                "reason": "deferred: paused: integration congestion",
                "flow": {"paused": True},
            }
        ]
        s = snapshot(obs)
        self.assertEqual(states(s)["flags"], "regulating")
        self.assertEqual(states(s)["workstation"], "regulating")
        self.assertEqual(states(s)["flow"], "regulating")
        self.assertEqual(s["overall"]["state"], "regulating")

    def test_overdue_flag_on_live_work_is_obstruction_terminal_is_not(self):
        obs = clear_obs()
        obs["flags"]["flags"] = [
            {
                "name": "2026-11-26-old.md",
                "targets": ["live"],
                "opened": "2026-11-26T00:00:00Z",
                "target_status": {"live": "open"},
            },
            {
                "name": "2026-11-26-done.md",
                "targets": ["gone"],
                "opened": "2026-11-26T00:00:00Z",
                "target_status": {"gone": "done"},
            },
        ]
        obs["flags"]["owner_flags"] = ["2026-11-26-old"]
        m = snapshot(obs)["mechanisms"][2]
        by = {c["key"]: c for c in m["conditions"]}
        self.assertEqual(by["flags:2026-11-26-old.md"]["state"], "obstructed")
        self.assertFalse(by["flags:2026-11-26-old.md"]["remedy"]["takeable"])  # owner-only
        self.assertEqual(by["flags:2026-11-26-done.md"]["state"], "regulating")

    def test_incident_review_loop(self):
        obs = clear_obs()
        obs["incidents"]["reports"] = [
            {"name": "2026-12-13T150000Z-aa.md", "kind": "tool-failure", "reviewed": None}
        ]
        self.assertEqual(states(snapshot(obs))["incidents"], "regulating")
        obs["incidents"]["reports"] = [
            {"name": "2026-12-11T150000Z-aa.md", "kind": "tool-failure", "reviewed": None}
        ]
        self.assertEqual(states(snapshot(obs))["incidents"], "obstructed")
        obs["incidents"]["remote_ok"] = False
        obs["incidents"]["reports"] = []
        self.assertEqual(states(snapshot(obs))["incidents"], "unknown")

    def test_recurring_reviewed_incidents_stay_visible(self):
        obs = clear_obs()
        obs["incidents"]["reports"] = [
            {
                "name": f"2026-12-1{d}T10000{d}Z-a{d}.md",
                "kind": "push-refused",
                "reviewed": "tracked",
            }
            for d in range(7, 10)
        ] + [
            {
                "name": f"2026-12-12T1{d}0000Z-b{d}.md",
                "kind": "push-refused",
                "reviewed": "transient",
            }
            for d in range(2)
        ]
        m = snapshot(obs)["mechanisms"][1]
        self.assertEqual(m["state"], "regulating")
        self.assertIn("recurring", m["conditions"][0]["summary"])

    def test_workstation_unknown_and_starvation(self):
        obs = clear_obs()
        obs["workstation"]["queue_state"] = "unknown"
        self.assertEqual(states(snapshot(obs))["workstation"], "unknown")
        obs["workstation"].update(queue_state="starved", actionable=["bench-y"])
        s = snapshot(obs)
        self.assertEqual(states(s)["workstation"], "obstructed")
        self.assertTrue(s["mechanisms"][3]["conditions"][0]["remedy"]["takeable"])
        obs["workstation"].update(actionable=[], in_progress=[("bench-y", "leased by a")])
        self.assertEqual(states(snapshot(obs))["workstation"], "regulating")
        obs["workstation"].update(in_progress=[])
        self.assertEqual(states(snapshot(obs))["workstation"], "healthy")  # nothing useful waiting

    def test_regulatory_demand_without_action_is_obstruction(self):
        obs = clear_obs()
        obs["flow"]["regulation"] = {
            "demand": ["r1", "r2"],
            "eligible": {},
            "blocked": [("regulation:r1", "admit:r1: blocked; cap")],
        }
        m = snapshot(obs)["mechanisms"][5]
        self.assertEqual(m["state"], "obstructed")
        self.assertIn("not a healthy regulatory system", m["conditions"][0]["summary"])


    def test_stopped_run_dispositions_are_reported_and_invalid_ones_stay_unknown(self):
        obs = clear_obs()
        obs["flow"]["stopped_dispositions"] = {"disposed_runs": 4, "handles": 50,
                                               "preserved": 50, "retired": 16,
                                               "outstanding_custody": 34, "complete": 19}
        m = H.assess_flow(obs["flow"], NOW)
        self.assertEqual(m["state"], "healthy")
        self.assertEqual(m["metrics"]["stopped_preserved_handles"], 50)
        self.assertEqual(m["metrics"]["stopped_outstanding_custody"], 34)
        obs["flow"]["issues"] = ["stopped-run disposition invalid, snapshot governs: T: x"]
        self.assertEqual(H.assess_flow(obs["flow"], NOW)["state"], "unknown")

class Stale(unittest.TestCase):
    def test_consumer_marks_old_snapshot_stale(self):
        s = snapshot(clear_obs())
        self.assertEqual(H.stale_check(s, "2026-12-13T16:30:00Z")[0], "healthy")
        st, age = H.stale_check(s, "2026-12-13T19:00:00Z")
        self.assertEqual(st, "stale")
        self.assertEqual(age, 3.0)

    def test_page_and_summary_document_the_rule(self):
        s = snapshot(clear_obs())
        self.assertIn("stale_after_minutes", s["freshness"]["rule"])
        self.assertIn("compare `observed_at`", H.summary_markdown(s))
        js = (REPO_ROOT / "docs/site/assets/javascripts/health.js").read_text()
        self.assertIn("stale_after_minutes", js)


def saturated_obs(waiting=("#3200 bench-compact-flat",), open_n=15, max_n=15):
    obs = clear_obs()
    obs["flow"]["admission"] = {
        "open": open_n,
        "max": max_n,
        "ideas": 30,
        "admission_blocked": list(waiting),
    }
    return obs


class AdmissionCapRegression(unittest.TestCase):
    """13 December: finished, reviewed work waited on a saturated open-claim cap while the
    swarm filed incidents, flags and consolidation deltas about it, and the owner raised the
    ceiling twice in five days."""

    def test_saturation_with_waiting_completion_is_obstruction(self):
        s = snapshot(saturated_obs())
        self.assertEqual(states(s)["flow"], "obstructed")
        c = s["mechanisms"][5]["conditions"][0]
        self.assertEqual(c["key"], "flow:admission-obstructs-completion")
        self.assertIn("suppressing completion", c["summary"])
        # saturation without waiting completion is legitimate regulation
        s = snapshot(saturated_obs(waiting=()))
        self.assertEqual(states(s)["flow"], "regulating")

    def test_persistence_despite_reports_and_contributions(self):
        episodes = {}
        records = 0
        reviewed_incident = [
            {
                "name": "2026-12-13T010000Z-ab.md",
                "kind": "protocol-ambiguity",
                "reviewed": "tracked",
            }
        ]
        for hour in range(0, 26, 2):
            now = (
                f"2026-12-13T{hour:02d}:00:00Z"
                if hour < 24
                else f"2026-12-14T{hour - 24:02d}:00:00Z"
            )
            obs = saturated_obs()
            obs["incidents"]["reports"] = reviewed_incident  # reported and reviewed: not relief
            records += 1  # one more incident, flag or delta about the same obstruction
            s = snapshot(
                obs,
                now,
                activity={
                    "incidents": records,
                    "flags": 0,
                    "deltas": records,
                    "claims": 0,
                    "incident_records_off_master": 0,
                },
            )
            episodes, _ = H.apply_history(s, episodes, now)
        cond = next(
            c
            for c in s["mechanisms"][5]["conditions"]
            if c["key"] == "flow:admission-obstructs-completion"
        )
        self.assertEqual(states(s)["incidents"], "healthy")  # every report reviewed ...
        self.assertEqual(states(s)["flow"], "obstructed")  # ... and the condition persists
        self.assertTrue(cond["episode"]["persistent_despite_activity"])
        self.assertGreaterEqual(cond["episode"]["observed_hours"], 24)
        self.assertGreaterEqual(cond["episode"]["records_added"], 12)
        self.assertIn("PERSISTS DESPITE", H.summary_markdown(s))

        # raising the ceiling (25) relieves it, verified on a complete observation
        now = "2026-12-14T03:00:00Z"
        s = snapshot(saturated_obs(open_n=15, max_n=25), now)
        episodes, _ = H.apply_history(s, episodes, now)
        ended = [
            e for e in episodes["episodes"] if e["key"] == "flow:admission-obstructs-completion"
        ]
        self.assertTrue(ended[0]["relief"].startswith("verified"))

        # five days later it recurs: the ledger counts the recurrence
        now = "2026-12-19T03:00:00Z"
        s = snapshot(saturated_obs(open_n=25, max_n=25), now)
        episodes, _ = H.apply_history(s, episodes, now)
        cond = next(
            c
            for c in s["mechanisms"][5]["conditions"]
            if c["key"] == "flow:admission-obstructs-completion"
        )
        self.assertEqual(cond["episode"]["recurrence"], 1)
        trends = H.history_trends(episodes, [{"t": now, "overall": "obstructed", "m": {}}], now)
        self.assertIn("flow:admission-obstructs-completion", trends["recurring"])

    def test_repeated_owner_ceiling_changes_are_visible(self):
        obs = saturated_obs(waiting=(), open_n=16, max_n=25)
        obs["flow"]["ceiling_changes"] = [
            {"date": "2026-11-26", "max_open_claims": 12},
            {"date": "2026-12-08", "max_open_claims": 15},
            {"date": "2026-12-13", "max_open_claims": 25},
        ]
        m = snapshot(obs)["mechanisms"][5]
        self.assertTrue(any(c["key"] == "flow:ceiling-interventions" for c in m["conditions"]))


class History(unittest.TestCase):
    def test_partial_observation_does_not_verify_relief(self):
        head = "e" * 40
        obs = clear_obs()
        obs["code-red"].update(alarms={f"integration:5:{head}": [("r", "verified merge conflict")]})
        eps, _ = H.apply_history(snapshot(obs), {}, NOW)
        obs = clear_obs()
        obs["code-red"]["issues"] = ["PR snapshot moved"]
        later = "2026-12-13T17:00:00Z"
        eps, _ = H.apply_history(snapshot(obs, later), eps, later)
        e = eps["episodes"][0]
        self.assertNotIn("ended_at", e)
        self.assertEqual(e["unobserved_since"], later)

    def test_classifier_change_is_not_relief(self):
        obs = saturated_obs()
        eps, _ = H.apply_history(snapshot(obs, generator="g1"), {}, NOW)
        later = "2026-12-13T17:00:00Z"
        eps, _ = H.apply_history(snapshot(clear_obs(), later, generator="g2"), eps, later)
        e = eps["episodes"][0]
        self.assertTrue(e["relief"].startswith("unverified"))
        trends = H.history_trends(eps, [{"t": later, "overall": "healthy", "m": {}}], later)
        self.assertEqual(trends["verified_reliefs"], 0)
        self.assertEqual(trends["unverified_endings"], 1)

    def test_no_samples_no_trends(self):
        self.assertIsNone(H.history_trends({}, [], NOW)["since"])

    def test_cause_change_or_unobserved_reading_is_not_relief(self):
        # Review finding: a PR whose cause changed, or which the sensor could not fully
        # observe, was recorded as verified relief while still obstructed.
        head = "e" * 40
        obs = clear_obs()
        obs["code-red"]["alarms"] = {f"integration:12:{head}": [("r", "verified merge conflict")]}
        eps, _ = H.apply_history(snapshot(obs), {}, NOW)
        t1 = "2026-12-13T17:00:00Z"
        obs["code-red"]["alarms"] = {
            f"integration:12:{head}": [("r", "terminal check failure at exact head")]
        }
        eps, _ = H.apply_history(snapshot(obs, t1), eps, t1)
        t2 = "2026-12-13T18:00:00Z"
        obs["code-red"]["alarms"] = {
            f"admission-deadlock:12:{head}": [
                ("r", "exact diff was not observed; admission route unknown")
            ]
        }
        eps, _ = H.apply_history(snapshot(obs, t2), eps, t2)
        self.assertEqual(len(eps["episodes"]), 1)
        e = eps["episodes"][0]
        self.assertNotIn("ended_at", e)
        self.assertEqual(e["causes"], ["merge-conflict", "check-failure"])
        self.assertEqual(e["observations"], 2)
        t3 = "2026-12-13T19:00:00Z"
        eps, _ = H.apply_history(snapshot(clear_obs(), t3), eps, t3)
        self.assertTrue(eps["episodes"][0]["relief"].startswith("verified"))

    def test_partial_episodes_close_unverified_and_ghosts_are_not_aged(self):
        # Review finding: on a chronically partial mechanism a vanished PR stayed open
        # forever and was reported as an ever-longer open obstruction.
        head = "e" * 40
        obs = clear_obs()
        obs["code-red"].update(
            alarms={f"integration:5:{head}": [("r", "verified merge conflict")]},
            issues=["PR scan bounded to 12 of 40"],
        )
        eps, _ = H.apply_history(snapshot(obs), {}, NOW)
        partial = clear_obs()
        partial["code-red"]["issues"] = ["PR scan bounded to 12 of 40"]
        t1 = "2026-12-13T20:00:00Z"
        eps, _ = H.apply_history(snapshot(partial, t1), eps, t1)
        trends = H.history_trends(eps, [{"t": t1, "overall": "unknown", "m": {}}], t1)
        ghost = trends["longest_open_obstructions"][0]
        self.assertEqual(ghost["observed_hours"], 0)
        self.assertEqual(ghost["unobserved_since"], t1)
        t2 = "2026-12-14T21:00:00Z"
        eps, _ = H.apply_history(snapshot(partial, t2), eps, t2)
        e = eps["episodes"][0]
        self.assertTrue(e["relief"].startswith("unverified: unseen"))
        trends = H.history_trends(eps, [{"t": t2, "overall": "unknown", "m": {}}], t2)
        self.assertEqual(trends["verified_reliefs"], 0)

    def test_sensor_change_is_not_relief_and_survives_a_failed_run(self):
        obs = clear_obs()
        obs["code-red"]["alarms"] = {
            "integration:7:" + "e" * 40: [("r", "verified merge conflict")]
        }
        eps, _ = H.apply_history(snapshot(obs), {}, NOW)
        t1 = "2026-12-13T17:00:00Z"
        failed = H.failed_snapshot("boom", t1)
        eps, _ = H.apply_history(failed, eps, t1)
        self.assertEqual(eps["revisions"][H.GENERATOR_FILE], "g1")
        t2 = "2026-12-13T18:00:00Z"
        eps, _ = H.apply_history(snapshot(clear_obs(), t2, sensors="s2"), eps, t2)
        e = eps["episodes"][0]
        self.assertTrue(e["relief"].startswith("unverified"), e["relief"])

    def test_failed_count_read_does_not_inflate_activity(self):
        # Review finding: an episode opened while a record count failed saw the whole
        # off-master count as new records on the next good read.
        obs = saturated_obs()
        bad = {"incidents": 3, "flags": 0, "deltas": 3, "claims": 0}
        good = dict(bad, incident_records_off_master=400)
        eps, _ = H.apply_history(snapshot(obs, activity=bad), {}, NOW)
        for i, t in enumerate(("2026-12-13T20:00:00Z", "2026-12-14T09:00:00Z")):
            s = snapshot(saturated_obs(), t, activity=good)
            eps, _ = H.apply_history(s, eps, t)
        cond = next(c for c in s["mechanisms"][5]["conditions"] if c["state"] == "obstructed")
        self.assertEqual(cond["episode"]["records_added"], 0)
        self.assertFalse(cond["episode"]["persistent_despite_activity"])


class Publication(unittest.TestCase):
    def test_bundle_layout_badges_and_history(self):
        s = snapshot(saturated_obs())
        with tempfile.TemporaryDirectory() as d:
            H.write_bundle(copy.deepcopy(s), d)
            root = pathlib.Path(d)
            files = sorted(str(p.relative_to(root)) for p in root.rglob("*") if p.is_file())
            for want in (
                "current/health.json",
                "current/summary.md",
                "current/badges/overall.json",
                "current/badges/flow.json",
                "current/badges/observed.json",
                "history/episodes.json",
                "history/samples-2026-12.jsonl",
            ):
                self.assertIn(want, files)
            flow = json.loads((root / "current/badges/flow.json").read_text())
            self.assertEqual(
                flow,
                {
                    "schemaVersion": 1,
                    "label": "Sensate flow",
                    "message": "obstructed (1)",
                    "color": "red",
                    "cacheSeconds": 600,
                },
            )
            # a second publication appends one sample line and keeps the episode open
            s2 = snapshot(saturated_obs(), "2026-12-13T16:30:00Z")
            H.write_bundle(s2, d)
            lines = (root / "history/samples-2026-12.jsonl").read_text().splitlines()
            self.assertEqual(len(lines), 2)
            snap = json.loads((root / "current/health.json").read_text())
            self.assertEqual(snap["history"]["samples"], 2)

    def test_failed_snapshot_publishes(self):
        # Review finding: --from a failed snapshot crashed after writing, so the failure
        # would never be published once the workflow stopped masking errors.
        with tempfile.TemporaryDirectory() as d:
            src = pathlib.Path(d) / "snap.json"
            src.write_text(json.dumps(H.failed_snapshot("boom", NOW)))
            out = pathlib.Path(d) / "out"
            with contextlib.redirect_stdout(io.StringIO()):
                rc = H.main(["--from", str(src), "--out", str(out)])
            self.assertEqual(rc, 0)
            snap = json.loads((out / "current/health.json").read_text())
            self.assertEqual(snap["overall"]["state"], "unknown")

    def test_publish_step_fails_closed(self):
        # Review finding: errexit is ignored inside a function called in an AND-list, so a
        # failed step could commit onto the master checkout and push it to the data branch.
        wf = (REPO_ROOT / ".github/workflows/swarm-health.yml").read_text()
        self.assertIn("bash -euo pipefail", wf)
        self.assertNotIn("publish && exit 0", wf)
        self.assertIn("git branch -D observatory/health", wf)

    def test_observatory_is_not_a_regulatory_dependency(self):
        """No mechanism imports or reads the observatory or its branch."""
        for p in (REPO_ROOT / "frontier" / "tools").glob("*.py"):
            if p.name == "health.py":
                continue
            text = p.read_text(encoding="utf-8")
            self.assertNotRegex(text, r"\bimport health\b|health\.py|observatory/health", p.name)

    def test_read_only_live_adapter(self):
        """The live adapter never writes refs, pushes, claims or creates sessions."""
        text = SRC.read_text(encoding="utf-8")
        for verb in (
            '"push"',
            "write_ref",
            "write_lease",
            ".claim(",
            "create_session",
            "record_incident",
            '"commit"',
        ):
            self.assertNotIn(verb, text)


if __name__ == "__main__":
    unittest.main()
