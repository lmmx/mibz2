"""Frozen recovery projection cases; no network, leases, dispatch or recruitment."""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"))
import pressure_relief as p


class RecoveryTests(unittest.TestCase):
    def test_shared_dependency_deduplicates_and_preserves_origins(self):
        actions = {
            "a": p.Action("a", "blocked", ("repair",)),
            "b": p.Action("b", "blocked", ("repair",)),
            "repair": p.Action("repair", "eligible"),
        }
        roots = [p.Signal("a", "a", "adoption blocked"), p.Signal("b", "b", "release blocked")]
        sensed = p.project(roots, actions, fresh=True)
        self.assertEqual(sensed["eligible"], {"repair": ("a", "b")})
        self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=0, remaining=4), 1)

    def test_held_unknown_external_and_cycles_do_not_create_supply(self):
        actions = {
            "held": p.Action("held", "held", ("repair",)),
            "external": p.Action("external", "external"),
            "a": p.Action("a", "blocked", ("b",)),
            "b": p.Action("b", "blocked", ("a", "missing")),
            "repair": p.Action("repair", "eligible"),
        }
        roots = [p.Signal(k, k, "obstruction") for k in ("held", "external", "a")]
        sensed = p.project(roots, actions, fresh=True)
        self.assertEqual(sensed["eligible"], {})
        self.assertTrue(any("cycle" in reason for _, reason in sensed["blocked"]))
        self.assertTrue(any("unknown" in reason for _, reason in sensed["blocked"]))

    def test_decay_on_verified_relief_not_reports(self):
        roots = [p.Signal("chain", "repair", "verified gate failure")]
        pending = p.project(roots, {"repair": p.Action("repair", "eligible")}, fresh=True)
        self.assertEqual(p.recovery_supply(pending, ordinary=0, pending=1, remaining=9), 0)
        self.assertEqual(p.project(roots, {"repair": p.Action("repair", "held")}, fresh=True)["eligible"], {})
        self.assertEqual(p.project([], {}, fresh=True)["eligible"], {})
        self.assertEqual(p.project(roots, {}, fresh=False)["eligible"], {})

    def test_barrier_awaits_real_execution_and_does_not_invent_repair(self):
        ledger = {"state": "outstanding", "outstanding": [("recipe", "a" * 40)]}
        roots = p.queue_signals(ledger, {})
        self.assertEqual(len(roots), 1)
        self.assertEqual(p.project(roots, {}, fresh=True)["eligible"], {})
        # Only an explicitly observed, independently eligible reconciliation path can attract.
        key = ("recipe", "a" * 40)
        roots = p.queue_signals(ledger, {key: "reconcile"})
        sensed = p.project(roots, {"reconcile": p.Action("reconcile", "eligible")}, fresh=True)
        self.assertEqual(len(sensed["eligible"]), 1)
        self.assertEqual(p.queue_signals({"state": "clear", "outstanding": []}, {}), [])

    def test_lineage_signal_is_exact_head_and_generic(self):
        sha = "a" * 40
        cards = [{"id": "a", "status": "review", "pr": 7},
                 {"id": "b", "status": "review", "pr": 7}]
        s = p.lineage_signals(7, sha, "a", cards, fresh=True)
        self.assertEqual(len(s), 1)
        self.assertIn(sha, s[0].key)
        self.assertIn("b", s[0].reason)
        self.assertEqual(p.lineage_signals(7, sha, "a", cards[:1], fresh=True), [])
        self.assertEqual(p.lineage_signals(7, sha, "a", cards, fresh=False), [])

    def test_integration_checks_do_not_confuse_pending_with_failure(self):
        sha = "b" * 40
        checks = [
            {"name": "test", "status": "completed", "conclusion": "failure"},
            {"name": "ci", "status": "in_progress", "conclusion": None},
            {"name": "lint", "status": "completed", "conclusion": "success"},
        ]
        s = p.check_signals(8, sha, checks, fresh=True)
        self.assertEqual(len(s), 1)
        self.assertIn("test", s[0].reason)
        self.assertEqual(p.check_signals(8, sha, checks, fresh=False), [])

    def test_hard_gates_and_pending_arrivals(self):
        sensed = p.project([p.Signal("x", "r", "failure")],
                           {"r": p.Action("r", "eligible")}, fresh=True)
        for remaining in (0, None):
            self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=0, remaining=remaining), 0)
        self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=0, remaining=9, allowed=False), 0)
        self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=None, remaining=9), 0)
        self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=0, remaining=9), 1)

    def test_order_independent_and_duplicate_signal_is_not_multiple_supply(self):
        roots = [p.Signal("x", "a", "one"), p.Signal("y", "a", "two")]
        actions = {"a": p.Action("a", "eligible")}
        self.assertEqual(p.project(roots, actions, fresh=True), p.project(roots[::-1], actions, fresh=True))
        self.assertEqual(p.recovery_supply(p.project(roots, actions, fresh=True), ordinary=0, pending=0, remaining=9), 1)


if __name__ == "__main__":
    unittest.main()
