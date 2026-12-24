"""frontier/tools/experiment_lifecycle.py: the shared lifecycle contract (bench/cooperative/LIFECYCLE.md).

Source-derived audit counterexamples exercised here: premature completion from a partial
batch, baseline-as-candidate evidence identity, a yielded attempt misread as superseded by a
later start, a failed attempt keeping an evidence waiter alive, partial bundles claiming final
completeness, and per-experiment budgets resetting an investigation's spend.

    python3 tests/test_experiment_lifecycle.py
"""

import datetime as dt
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "frontier" / "tools"))
import experiment_lifecycle as el  # noqa: E402

UTC = dt.timezone.utc
NOW = dt.datetime(2026, 12, 3, 18, 0, tzinfo=UTC)
PIN = "a" * 40
BASE = "b" * 40
REG = "c" * 64
ATTEMPT = "bench-x/20261203T170000Z-aaaaaaaaaaaa"


def iso(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


def started(**kw):
    rec = {
        "event": "started",
        "recipe": "bench-x",
        "pin": PIN,
        "started_at": iso(NOW - dt.timedelta(minutes=30)),
        "cooperative": True,
        "registration": REG,
        "investigation": "decoder-composition--pool",
        "purpose": "comparative-development",
        "batches": 3,
        "batch_seconds": 300,
        "roles": {"candidate": PIN, "baseline": BASE},
    }
    rec.update(kw)
    return rec


def batch(i, minutes_ago, effort=200.0, **kw):
    end = NOW - dt.timedelta(minutes=minutes_ago)
    rec = {
        "index": i,
        "registration": REG,
        "completeness": "partial",
        "effort_seconds": effort,
        "active_started_at": iso(end - dt.timedelta(seconds=effort)),
        "active_ended_at": iso(end),
    }
    rec.update(kw)
    return rec


def plan(**kw):
    p = {
        "schema": 2,
        "investigation": "decoder-composition--pool",
        "purpose": "comparative-development",
        "batches": 4,
        "rounds_per_batch": 2,
        "warmups": 1,
        "batch_seconds": 300,
        "budget_seconds": 1200,
        "roles": {"candidate": PIN, "baseline": BASE},
    }
    p.update(kw)
    return p


class Registration(unittest.TestCase):
    def test_valid_and_historical_demo(self):
        self.assertEqual(el.validate_registration(plan()), [])
        demo = {
            "purpose": "protocol-demo",
            "batches": 3,
            "rounds_per_batch": 2,
            "warmups": 1,
            "budget_seconds": 120,
        }
        self.assertEqual(el.validate_registration(demo), [])

    def test_release_and_adoption_stay_atomic(self):
        for purpose in ("release-validation", "adoption-qualification"):
            self.assertTrue(
                any("atomic" in e for e in el.validate_registration(plan(purpose=purpose)))
            )

    def test_batch_bound_investigation_and_roles_required(self):
        self.assertTrue(el.validate_registration(plan(batch_seconds=None)))
        self.assertTrue(el.validate_registration(plan(batch_seconds=el.MAX_BATCH_SECONDS + 1)))
        self.assertTrue(el.validate_registration(plan(investigation="Bad Id")))
        self.assertTrue(el.validate_registration(plan(roles={"baseline": BASE})))
        self.assertTrue(el.validate_registration(plan(roles={"candidate": PIN, "other": BASE})))
        self.assertTrue(el.validate_registration(plan(investigation_budget_seconds=10)))

    def test_identities(self):
        self.assertEqual(el.experiment_id("bench-x", PIN, REG), f"bench-x@{PIN}#{REG[:16]}")
        self.assertEqual(el.batch_id(ATTEMPT, 2), f"{ATTEMPT}/batch-0002")
        with self.assertRaises(el.LifecycleError):
            el.experiment_id("bench-x", "short", REG)


class Lifecycle(unittest.TestCase):
    def state(self, events, **kw):
        return el.interpret(events, NOW, ATTEMPT, **kw)["state"]

    def test_running_yielded_complete(self):
        self.assertEqual(
            self.state({"started": started(started_at=iso(NOW - dt.timedelta(minutes=5)))}),
            "running",
        )
        ev = {"started": started(), "batch-0000": batch(0, 20)}
        self.assertEqual(self.state(ev), "yielded")
        ev.update(
            {
                "batch-0001": batch(1, 10),
                "batch-0002": batch(2, 1, completeness="final"),
                "evidence": {"completeness": "final", "run": "cooperative/x"},
                "ended": {"exit": 0},
            }
        )
        self.assertEqual(self.state(ev), "complete")

    def test_premature_completion_refused(self):
        # a partial batch's archive is progress, never final evidence
        ev = {
            "started": started(),
            "batch-0000": batch(0, 20),
            "evidence": {"run": "cooperative/x"},
        }
        self.assertEqual(self.state(ev), "malformed")
        ev["evidence"]["completeness"] = "final"  # still only 1/3 batches
        self.assertEqual(self.state(ev), "malformed")
        self.assertEqual(el.continuation_observation("yielded")[0], "waiting")

    def test_partial_batch_cannot_claim_final(self):
        ev = {"started": started(), "batch-0000": batch(0, 20, completeness="final")}
        self.assertEqual(self.state(ev), "malformed")

    def test_missing_or_foreign_batch_is_malformed(self):
        ev = {"started": started(), "batch-0001": batch(1, 20)}
        self.assertEqual(self.state(ev), "malformed")
        ev = {"started": started(), "batch-0000": batch(0, 20, registration="d" * 64)}
        self.assertEqual(self.state(ev), "malformed")
        ev = {"started": started(cooperative=False), "batch-0000": batch(0, 20)}
        self.assertEqual(self.state(ev), "malformed")

    def test_yield_is_not_superseded_by_later_start(self):
        ev = {"started": started(), "batch-0000": batch(0, 20)}
        self.assertEqual(self.state(ev, later_start="bench-y/..."), "yielded")
        atomic = {
            "started": started(cooperative=False, overdue_at=iso(NOW + dt.timedelta(hours=1)))
        }
        self.assertEqual(self.state(atomic, later_start="bench-y/..."), "superseded")

    def test_failure_terminates_evidence_wait(self):
        ev = {"started": started(), "batch-0000": batch(0, 20), "ended": {"exit": 1}}
        self.assertEqual(self.state(ev), "recovery-required")
        self.assertEqual(el.continuation_observation("recovery-required")[0], "failed")
        atomic = {"started": started(cooperative=False), "ended": {"exit": 1}}
        self.assertEqual(self.state(atomic), "recovery-required")

    def test_all_batches_without_publication_is_recovery(self):
        ev = {
            "started": started(),
            **{
                f"batch-000{i}": batch(i, 30 - i, completeness="final" if i == 2 else "partial")
                for i in range(3)
            },
        }
        self.assertEqual(self.state(ev), "recovery-required")

    def test_suspension_and_supersession_explicit(self):
        ev = {"started": started(), "batch-0000": batch(0, 20), "suspended": {"reason": "held"}}
        self.assertEqual(self.state(ev), "suspended")
        ev["suspended"] = {"reason": "superseded", "note": "successor pin"}
        self.assertEqual(self.state(ev), "superseded")
        self.assertEqual(el.continuation_observation("superseded")[0], "superseded")

    def test_waiting_is_stall_not_overrun(self):
        ev = {
            "started": started(started_at=iso(NOW - dt.timedelta(hours=5))),
            "batch-0000": batch(0, 4 * 60),
        }
        self.assertEqual(self.state(ev), "stalled")
        self.assertEqual(el.continuation_observation("stalled")[0], "waiting")
        first = {"started": started(started_at=iso(NOW - dt.timedelta(hours=1)))}
        self.assertEqual(self.state(first), "overdue")

    def test_malformed_receipt(self):
        self.assertEqual(self.state({"started": {"malformed": "x"}}), "malformed")
        self.assertEqual(self.state({}), "malformed")


class Evidence(unittest.TestCase):
    def test_role_aware_matching(self):
        st = started()
        final = {"completeness": "final", "roles": {"candidate": PIN, "baseline": BASE}}
        self.assertTrue(el.evidence_matches(final, st, "bench-x", PIN))
        self.assertFalse(el.evidence_matches(final, st, "bench-x", BASE))
        self.assertTrue(el.evidence_matches(final, st, "bench-x", BASE, role="baseline"))
        self.assertFalse(el.evidence_matches(final, st, "bench-y", PIN))
        self.assertFalse(el.evidence_matches({"roles": final["roles"]}, st, "bench-x", PIN))

    def test_a_labelled_exploratory_attempt_is_never_evidence(self):
        st = started(cooperative=False)
        ev = {"run": "exploratory/x"}
        self.assertTrue(el.evidence_matches(ev, st, "bench-x", PIN))
        for s_, e_ in (({**st, "lane": "exploratory"}, ev), (st, {**ev, "lane": "exploratory"})):
            self.assertFalse(el.evidence_matches(e_, s_, "bench-x", PIN))

    def test_historical_receipt_only_candidate(self):
        st = {"recipe": "bench-x", "pin": PIN}
        self.assertTrue(el.evidence_matches({"run": "x"}, st, "bench-x", PIN))
        self.assertFalse(el.evidence_matches({"run": "x"}, st, "bench-x", PIN, role="baseline"))

    def test_bundle_roles_never_promote_unlabelled(self):
        roles = el.bundle_roles(f"head {PIN}\nbase {BASE}\n{'e' * 40}\n")
        self.assertEqual(roles["candidate"], PIN)
        self.assertEqual(roles["unlabelled"], BASE)  # 'base' is not a declared role label
        self.assertNotIn("baseline", roles)
        roles = el.bundle_roles(f"candidate {PIN}\nbaseline {BASE}\n")
        self.assertEqual(roles, {"candidate": PIN, "baseline": BASE})

    def test_completeness(self):
        self.assertIsNone(el.bundle_is_final(None))
        self.assertFalse(el.bundle_is_final(el.completeness_record(ATTEMPT, REG, 0, 3)))
        self.assertTrue(el.bundle_is_final(el.completeness_record(ATTEMPT, REG, 2, 3)))
        with self.assertRaises(el.LifecycleError):
            el.bundle_is_final({"completeness": "final", "batch": 0, "batches": 3})


class Clocks(unittest.TestCase):
    def test_four_clocks_and_investigation_budget(self):
        ready = NOW - dt.timedelta(minutes=40)
        ev = {
            "started": started(),
            "batch-0000": batch(0, 25, effort=100),
            "batch-0001": batch(1, 5, effort=100),
            "evidence": {"published_at": iso(NOW)},
        }
        c = el.clocks(ev, ready)
        self.assertEqual(c["queue_delay"], 600)
        self.assertEqual(c["active_execution"], 200)
        self.assertEqual(c["yielded_waiting"], 20 * 60 - 100)
        self.assertEqual(c["feedback_latency"], 2400)
        other = {"started": started(), "batch-0000": batch(0, 3, effort=50)}
        foreign = {"started": started(investigation="explore--other"), "batch-0000": batch(0, 3)}
        atomic = {"started": started(cooperative=False), "ended": {"ended_at": iso(NOW)}}
        spend = el.investigation_spend(
            {"a": ev, "b": other, "c": foreign, "d": atomic}, "decoder-composition--pool"
        )
        self.assertEqual(spend, 100 + 100 + 50 + 30 * 60)

    def test_strict_spend_never_under_counts(self):
        inv = "decoder-composition--pool"
        for bad in (
            {"batch-0000": {"malformed": "not json"}},
            {"batch-0000": dict(batch(0, 3), effort_seconds=-5000)},
            {"batch-0000": dict(batch(0, 3), effort_seconds=float("nan"))},
            {"batch-0000": dict(batch(0, 3), effort_seconds="lots")},
        ):
            attempts = {"a": {"started": started(), **bad}}
            with self.assertRaises(el.LifecycleError):
                el.investigation_spend(attempts, inv, strict=True)
            self.assertGreaterEqual(el.investigation_spend(attempts, inv), 0)  # observational

    def test_ceiling_is_the_first_attempts(self):
        inv = "decoder-composition--pool"
        a1 = "bench-x/20261203T100000Z-" + PIN[:12]
        a2 = "bench-y/20261203T110000Z-" + PIN[:12]
        attempts = {
            a2: {"started": started(investigation_budget_seconds=9000)},
            a1: {"started": started(investigation_budget_seconds=3000)},
        }
        self.assertEqual(el.investigation_ceiling(attempts, inv), 3000)
        self.assertIsNone(el.investigation_ceiling(attempts, "explore--none"))

    def test_non_finite_budgets_never_register(self):
        for kw in (
            {"investigation_budget_seconds": float("nan")},
            {"investigation_budget_seconds": float("inf")},
            {"investigation_budget_seconds": 1e308},
            {"budget_seconds": float("nan")},
            {"batch_seconds": float("inf")},
        ):
            self.assertTrue(el.validate_registration(plan(**kw)), kw)
        self.assertEqual(el.validate_registration(plan(investigation_budget_seconds=3600)), [])

    def test_disposition_from_registered_purpose(self):
        self.assertIn("next variant", el.disposition("comparative-development"))
        self.assertIn("production", el.disposition("transfer-confirmation"))


class EvidenceState(unittest.TestCase):
    """evidence:<recipe>@<pin> from receipts alone (the continuation probe and readiness)."""

    A2 = "bench-x/20261203T173000Z-aaaaaaaaaaaa"
    OTHER = "bench-y/20261203T175000Z-dddddddddddd"

    def final(self):
        return {
            "completeness": "final",
            "run": "x/r-batch-0002",
            "roles": {"candidate": PIN, "baseline": BASE},
        }

    def test_partial_progress_never_complete(self):
        ev = {"started": started(), "batch-0000": batch(0, 20), "batch-0001": batch(1, 10)}
        st, a, evd = el.evidence_state({ATTEMPT: ev}, "bench-x", PIN, NOW)
        self.assertEqual((st, a, evd), ("yielded", ATTEMPT, None))
        self.assertEqual(el.continuation_observation(st)[0], "waiting")

    def test_final_complete_ready_without_archives(self):
        ev = {
            "started": started(),
            **{f"batch-{i:04d}": batch(i, 30 - 10 * i) for i in range(3)},
            "evidence": self.final(),
        }
        st, a, evd = el.evidence_state({ATTEMPT: ev}, "bench-x", PIN, NOW)
        self.assertEqual((st, a), ("complete", ATTEMPT))
        self.assertEqual(evd["completeness"], "final")

    def test_an_exploratory_attempt_leaves_the_production_run_owed(self):
        for where in ("started", "evidence"):
            ev = {
                "started": started(),
                **{f"batch-{i:04d}": batch(i, 30 - 10 * i) for i in range(3)},
                "evidence": self.final(),
            }
            ev[where] = {**ev[where], "lane": "exploratory"}
            self.assertEqual(
                el.evidence_state({ATTEMPT: ev}, "bench-x", PIN, NOW), (None, None, None), where
            )
        plain = {
            "started": started(),
            **{f"batch-{i:04d}": batch(i, 30 - 10 * i) for i in range(3)},
            "evidence": self.final(),
        }
        labelled = {**plain, "started": {**plain["started"], "lane": "exploratory"}}
        got = el.evidence_state({ATTEMPT: labelled, self.A2: plain}, "bench-x", PIN, NOW)
        self.assertEqual(got[:2], ("complete", self.A2))  # the production attempt still counts

    def test_baseline_pin_never_candidate_evidence(self):
        ev = {
            "started": started(),
            **{f"batch-{i:04d}": batch(i, 30 - 10 * i) for i in range(3)},
            "evidence": self.final(),
        }
        self.assertEqual(el.evidence_state({ATTEMPT: ev}, "bench-x", BASE, NOW), (None, None, None))
        st, _, _ = el.evidence_state({ATTEMPT: ev}, "bench-x", BASE, NOW, role="baseline")
        self.assertEqual(st, "complete")

    def test_recovered_final_publication_after_failed_submit_is_complete(self):
        rows = {f"batch-{i:04d}": batch(i, 30 - 10 * i) for i in range(3)}
        rows["batch-0002"]["completeness"] = "final"
        ev = {
            "started": started(),
            **rows,
            "ended": {"exit": 1},
            "evidence": {**self.final(), "registration": REG},
        }
        res = el.interpret(ev, NOW, ATTEMPT)
        self.assertEqual(res["state"], "complete")
        self.assertIn("recovered after exit 1", res["detail"])
        foreign = {**ev, "evidence": {**ev["evidence"], "registration": "d" * 64}}
        self.assertEqual(el.interpret(foreign, NOW, ATTEMPT)["state"], "malformed")
        over = {**ev, "batch-0001": {**rows["batch-0001"], "overran": True}}
        self.assertEqual(el.interpret(over, NOW, ATTEMPT)["state"], "malformed")

    def test_dispatched_pin_speaks_as_candidate_unless_registered_otherwise(self):
        src = "e" * 40  # the ready pin the plan is frozen in cannot name itself
        ev = {
            "started": started(pin=src),
            **{f"batch-{i:04d}": batch(i, 30 - 10 * i) for i in range(3)},
            "evidence": self.final(),
        }
        for pin in (src, PIN):
            self.assertEqual(el.evidence_state({ATTEMPT: ev}, "bench-x", pin, NOW)[0], "complete")
        self.assertEqual(el.evidence_state({ATTEMPT: ev}, "bench-x", BASE, NOW)[0], None)
        odd = {**ev, "started": started(pin=BASE)}  # dispatched at the baseline: never candidate
        self.assertEqual(el.evidence_state({ATTEMPT: odd}, "bench-x", BASE, NOW)[0], None)

    def test_failed_attempt_is_recovery_until_a_newer_one(self):
        failed = {"started": started(cooperative=False, roles=None), "ended": {"exit": 1}}
        st, _, _ = el.evidence_state({ATTEMPT: failed}, "bench-x", PIN, NOW)
        self.assertEqual(el.continuation_observation(st)[0], "failed")
        rerun = {
            "started": started(
                cooperative=False, roles=None, started_at=iso(NOW - dt.timedelta(minutes=29))
            )
        }
        st, a, _ = el.evidence_state({ATTEMPT: failed, self.A2: rerun}, "bench-x", PIN, NOW)
        self.assertEqual((st, a), ("running", self.A2))

    def test_yield_not_superseded_by_other_recipe(self):
        ev = {"started": started(), "batch-0000": batch(0, 20)}
        other = {"started": {"recipe": "bench-y", "pin": "d" * 40, "started_at": iso(NOW)}}
        st, _, _ = el.evidence_state({ATTEMPT: ev, self.OTHER: other}, "bench-x", PIN, NOW)
        self.assertEqual(st, "yielded")
        atomic = {"started": started(cooperative=False, roles=None)}
        st, _, _ = el.evidence_state({ATTEMPT: atomic, self.OTHER: other}, "bench-x", PIN, NOW)
        self.assertEqual(st, "superseded")

    def test_unreadable_start_is_malformed_not_absent(self):
        st, _, _ = el.evidence_state(
            {ATTEMPT: {"started": {"malformed": "x"}}}, "bench-x", PIN, NOW
        )
        self.assertEqual(st, "malformed")

    def test_investigation_owner(self):
        self.assertEqual(
            el.investigation_owner("decoder-composition--pool"), ("decoder-composition", "pool")
        )
        self.assertEqual(el.investigation_owner("explore"), ("explore", None))
        for bad in ("a--b--c", "a---b", "A--b", ""):
            with self.assertRaises(el.LifecycleError):
                el.investigation_owner(bad)


if __name__ == "__main__":
    unittest.main()
