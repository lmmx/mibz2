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


def _live(lease):
    return bool(lease.get("live"))


class LiveAdapterTests(unittest.TestCase):
    """The brief adapter: actions come only from existing acquisition paths."""

    claims = {
        "open-free": {"id": "open-free", "status": "open", "needs": ["shell"]},
        "review-parked": {"id": "review-parked", "status": "review", "needs": []},
        "integrating": {"id": "integrating", "status": "review", "needs": []},
        "producing": {"id": "producing", "status": "open", "needs": []},
        "owner": {"id": "owner", "status": "open", "needs": [], "needs_louis": "x"},
        "i9": {"id": "i9", "status": "open", "needs": ["i9"]},
    }
    holds = {
        "review-parked": ("s1", {"live": True, "phase": "parked", "holder": "a", "pr": 1}),
        "integrating": ("s2", {"live": True, "phase": "integration", "holder": "b"}),
        "producing": ("s3", {"live": True, "holder": "c"}),
    }
    H = "a" * 40

    def pr(self, n, claim):
        return {"number": n, "head": {"sha": self.H}, "body": f"Claim: {claim}\n\nbody"}

    def test_integration_eligibility_follows_existing_exclusion(self):
        cases = {"open-free": "blocked", "review-parked": "eligible", "integrating": "held",
                 "producing": "held", "owner": "external", "absent": "blocked"}
        for claim, want in cases.items():
            a = p.integration_action(1, self.H, claim, claims=self.claims,
                                     all_holds=self.holds, live=_live)
            self.assertEqual(a.state, want, claim)
        a = p.integration_action(1, self.H, "review-parked", claims=self.claims,
                                 all_holds=self.holds, live=_live)
        self.assertIn(f"take-review review-parked --pr 1 --head {self.H}", a.reason)

    def test_red_check_and_lineage_on_one_head_is_one_remedy(self):
        prs = [self.pr(7, "open-free")]
        sig = p.check_signals(7, self.H, [{"name": "ci", "status": "completed",
                                          "conclusion": "failure"}], fresh=True)
        sig += p.lineage_signals(7, self.H, "open-free",
                                 [{"id": "other", "status": "review", "pr": 7}], fresh=True)
        out = p.sensed_frontier(sig, claims=self.claims,
                                all_holds={**self.holds, "open-free": ("s4", {"holder": "a", "live": False})},
                                live=_live, prs=prs)
        self.assertEqual(list(out["eligible"]), [f"integration:7:{self.H}"])
        self.assertEqual(len(out["eligible"][f"integration:7:{self.H}"]), 2)

    def test_supply_starvation_reaches_takeable_paths_not_held_or_capability(self):
        pressure = {"active": True,
                    "review_ready": [(self.claims["integrating"], [9])],
                    "actionable": [(2, self.claims["open-free"])],
                    "capability_blocked": [(2, self.claims["i9"], ["i9"])],
                    "in_progress": [(self.claims["producing"], "held")]}
        out = p.sensed_frontier([], claims=self.claims, all_holds=self.holds, live=_live,
                                prs=[self.pr(9, "integrating")], pressure=pressure,
                                can={"shell"})
        self.assertEqual(out["eligible"], {"claim:open-free": ("workstation-supply",)})
        reasons = " ".join(r for _, r in out["blocked"])
        self.assertIn("held by b", reasons)
        self.assertIn("needs i9", reasons)
        self.assertIn("held by c", reasons)
        relieved = p.sensed_frontier([], claims=self.claims, all_holds=self.holds,
                                     live=_live, pressure={"active": False})
        self.assertEqual(relieved["eligible"], {})
        self.assertIn("ordinary research is eligible", p.frontier_lines(relieved)[0])

    def test_outstanding_pins_are_waits_and_unknown_queue_is_unknown(self):
        led = p.workstation_ledger({"state": "runnable", "runnable": [("r", self.H)]})
        out = p.sensed_frontier(p.queue_signals(led, {}), claims=self.claims,
                                all_holds={}, live=_live)
        self.assertEqual(out["eligible"], {})
        self.assertIn("owes this exact-pin bundle", out["blocked"][0][1])
        self.assertEqual(p.workstation_ledger({"state": "unknown"})["state"], "unknown")
        self.assertEqual(p.workstation_ledger({"state": "starved", "runnable": []})["state"],
                         "settled")

    def test_release_claim_and_stale_snapshot(self):
        out = p.sensed_frontier([], claims=self.claims, all_holds={}, live=_live,
                                release_ids=["open-free"])
        self.assertEqual(out["eligible"], {"claim:open-free": ("release:open-free",)})
        stale = p.sensed_frontier([], claims=self.claims, all_holds={}, live=_live,
                                  release_ids=["open-free"], fresh=False)
        self.assertEqual(stale["eligible"], {})

    def test_unadmitted_pending_pr_is_code_red_and_routes_to_real_repair(self):
        claims = {
            "prototype": {"id": "prototype", "status": "idea"},
            "pressure-relief-enablement": {
                "id": "pressure-relief-enablement", "status": "open", "needs": ["shell"]
            },
        }
        prs = [self.pr(42, "prototype")]
        out = p.sensed_frontier([], claims=claims, all_holds={}, live=_live,
                                prs=prs, can={"shell"})
        self.assertEqual(list(out["eligible"]), ["claim:pressure-relief-enablement"])
        self.assertIn("CODE RED", p.frontier_lines(out)[0])
        self.assertTrue(any("#42" in line for line in p.frontier_lines(out)))
        self.assertEqual(p.recovery_supply(out, ordinary=0, pending=0, remaining=20), 1)

    def test_orphan_pending_pr_has_no_fictitious_take_review_or_claim(self):
        claims = {"orphan": {"id": "orphan", "status": "open"}}
        prs = [self.pr(43, "orphan")]
        out = p.sensed_frontier([], claims=claims, all_holds={}, live=_live, prs=prs)
        self.assertFalse(out["eligible"])
        lines = p.frontier_lines(out)
        self.assertIn("CODE RED", lines[0])
        self.assertIn("no existing reservation", "\n".join(lines))
        self.assertNotIn("ordinary research is eligible", "\n".join(lines))
        self.assertNotIn("`frontier.py take-review orphan", "\n".join(lines))

    def test_multiple_orphans_share_repair_and_held_repair_is_not_extra_supply(self):
        claims = {
            "one": {"id": "one", "status": "open"},
            "two": {"id": "two", "status": "idea"},
            "pressure-relief-enablement": {"id": "pressure-relief-enablement", "status": "open"},
        }
        prs = [self.pr(44, "one"), self.pr(45, "two")]
        out = p.sensed_frontier([], claims=claims, all_holds={}, live=_live, prs=prs)
        self.assertEqual(len(out["eligible"]), 1)
        self.assertEqual(len(out["eligible"]["claim:pressure-relief-enablement"]), 2)
        held = p.sensed_frontier([], claims=claims, live=_live, prs=prs, all_holds={
            "pressure-relief-enablement": ("s", {"holder": "worker", "live": True})
        })
        self.assertFalse(held["eligible"])
        self.assertIn("CODE RED", p.frontier_lines(held)[0])
        relieved = p.sensed_frontier([], claims=claims, all_holds={}, live=_live, prs=[])
        self.assertFalse(relieved.get("alarms"))

    def test_active_producer_and_draft_are_not_orphaned(self):
        claims = {"a": {"id": "a", "status": "open"}, "b": {"id": "b", "status": "idea"}}
        draft = {**self.pr(47, "b"), "draft": True}
        out = p.sensed_frontier([], claims=claims, live=_live,
                                prs=[self.pr(46, "a"), draft], all_holds={
                                    "a": ("s", {"holder": "producer", "live": True})
                                })
        self.assertFalse(out.get("alarms"))
        self.assertFalse(out["eligible"])

    def test_conflicting_merge_is_prominent_but_does_not_bypass_hold(self):
        claims = {"a": {"id": "a", "status": "review"}}
        prs = [{**self.pr(48, "a"), "mergeable": False}]
        out = p.sensed_frontier([], claims=claims, live=_live, prs=prs, all_holds={
            "a": ("s", {"holder": "integrator", "phase": "integration", "pr": 48, "live": True})
        })
        self.assertFalse(out["eligible"])
        self.assertIn("CODE RED", p.frontier_lines(out)[0])
        self.assertIn("merge conflict", "\n".join(p.frontier_lines(out)))

    def test_sensor_failure_is_unknown_never_empty(self):
        class Broken:
            def _fetch_master(self, strict=False):
                raise OSError("down")
        lines = p.brief_lines(Broken(), claims=[], all_holds={}, prs=[])
        self.assertEqual(len(lines), 1)
        self.assertIn("not an empty frontier", lines[0])

    def test_unfetchable_master_is_not_fresh(self):
        class NoMaster:
            def _fetch_master(self, strict=False):
                return False, "x"
        lines = p.brief_lines(NoMaster(), claims=[], all_holds={}, prs=[])
        self.assertTrue(all(line.startswith("- unknown") for line in lines))


if __name__ == "__main__":
    unittest.main()
