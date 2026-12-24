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
        self.assertEqual(
            p.project(roots, {"repair": p.Action("repair", "held")}, fresh=True)["eligible"], {}
        )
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
        cards = [{"id": "a", "status": "review", "pr": 7}, {"id": "b", "status": "review", "pr": 7}]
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
        sensed = p.project(
            [p.Signal("x", "r", "failure")], {"r": p.Action("r", "eligible")}, fresh=True
        )
        for remaining in (0, None):
            self.assertEqual(
                p.recovery_supply(sensed, ordinary=0, pending=0, remaining=remaining), 0
            )
        self.assertEqual(
            p.recovery_supply(sensed, ordinary=0, pending=0, remaining=9, allowed=False), 0
        )
        self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=None, remaining=9), 0)
        self.assertEqual(p.recovery_supply(sensed, ordinary=0, pending=0, remaining=9), 1)

    def test_order_independent_and_duplicate_signal_is_not_multiple_supply(self):
        roots = [p.Signal("x", "a", "one"), p.Signal("y", "a", "two")]
        actions = {"a": p.Action("a", "eligible")}
        self.assertEqual(
            p.project(roots, actions, fresh=True), p.project(roots[::-1], actions, fresh=True)
        )
        self.assertEqual(
            p.recovery_supply(
                p.project(roots, actions, fresh=True), ordinary=0, pending=0, remaining=9
            ),
            1,
        )


def _live(lease):
    return bool(lease.get("live"))


class SharedAdmissionSlotTests(unittest.TestCase):
    """regulatory-admit-retention (absorbed admit-slot-shared-capacity): brief's projection."""

    def frontier(self, n, open_count, max_open=15):
        claims = {f"c{i}": {"id": f"c{i}", "status": "idea", "needs_louis": ""} for i in range(n)}
        signals = [p.Signal(f"regulation:c{i}", f"admit:c{i}", "not admitted") for i in range(n)]
        return p.sensed_frontier(
            signals,
            claims=claims,
            all_holds={},
            live=lambda _l: True,
            open_count=open_count,
            max_open=max_open,
        )

    def test_brief_names_admits_sharing_fewer_free_slots(self):
        out = self.frontier(4, open_count=14)
        self.assertEqual(len(out["eligible"]), 4)
        lines = "\n".join(p.frontier_lines(out))
        self.assertIn("4 admit remedies share 1 free open-claim slot(s) (14/15)", lines)
        for i in range(4):
            self.assertIn(f"claim c{i} --consolidate", lines)

    def test_brief_unchanged_with_enough_slots_or_at_the_cap(self):
        self.assertNotIn("share", "\n".join(p.frontier_lines(self.frontier(2, open_count=10))))
        capped = self.frontier(2, open_count=15)
        self.assertEqual(capped["eligible"], {})
        self.assertNotIn("share", "\n".join(p.frontier_lines(capped)))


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
        "review-parked": (
            "s1",
            {"live": True, "phase": "parked", "holder": "a", "pr": 1, "base": "a" * 40},
        ),
        "integrating": ("s2", {"live": True, "phase": "integration", "holder": "b"}),
        "producing": ("s3", {"live": True, "holder": "c"}),
    }
    H = "a" * 40

    def pr(self, n, claim):
        return {"number": n, "head": {"sha": self.H}, "body": f"Claim: {claim}\n\nbody"}

    def test_integration_eligibility_follows_existing_exclusion(self):
        cases = {
            "open-free": "eligible",
            "review-parked": "eligible",
            "integrating": "held",
            "producing": "held",
            "owner": "external",
            "absent": "blocked",
        }
        for claim, want in cases.items():
            a = p.integration_action(
                1,
                self.H,
                claim,
                claims=self.claims,
                all_holds=self.holds,
                live=_live,
                ancestry={(self.H, self.H): True},
            )
            self.assertEqual(a.state, want, claim)
        a = p.integration_action(
            1,
            self.H,
            "review-parked",
            claims=self.claims,
            all_holds=self.holds,
            live=_live,
            ancestry={(self.H, self.H): True},
        )
        self.assertIn(f"take-review review-parked --pr 1 --head {self.H}", a.reason)

    def test_red_check_and_lineage_on_one_head_is_one_remedy(self):
        prs = [self.pr(7, "open-free")]
        sig = p.check_signals(
            7, self.H, [{"name": "ci", "status": "completed", "conclusion": "failure"}], fresh=True
        )
        sig += p.lineage_signals(
            7, self.H, "open-free", [{"id": "other", "status": "review", "pr": 7}], fresh=True
        )
        out = p.sensed_frontier(
            sig,
            claims=self.claims,
            all_holds={
                **self.holds,
                "open-free": ("s4", {"holder": "a", "live": False, "base": self.H}),
            },
            live=_live,
            prs=prs,
            ancestry={(self.H, self.H): True},
        )
        self.assertEqual(list(out["eligible"]), [f"integration:7:{self.H}"])
        self.assertEqual(len(out["eligible"][f"integration:7:{self.H}"]), 2)

    def test_supply_starvation_reaches_takeable_paths_not_held_or_capability(self):
        pressure = {
            "active": True,
            "review_ready": [(self.claims["integrating"], [9])],
            "actionable": [(2, self.claims["open-free"])],
            "capability_blocked": [(2, self.claims["i9"], ["i9"])],
            "in_progress": [(self.claims["producing"], "held")],
        }
        out = p.sensed_frontier(
            [],
            claims=self.claims,
            all_holds=self.holds,
            live=_live,
            prs=[self.pr(9, "integrating")],
            pressure=pressure,
            can={"shell"},
        )
        self.assertEqual(out["eligible"], {"claim:open-free": ("workstation-supply",)})
        reasons = " ".join(r for _, r in out["blocked"])
        self.assertIn("held by b", reasons)
        self.assertIn("needs i9", reasons)
        self.assertIn("held by c", reasons)
        relieved = p.sensed_frontier(
            [], claims=self.claims, all_holds=self.holds, live=_live, pressure={"active": False}
        )
        self.assertEqual(relieved["eligible"], {})
        self.assertIn("ordinary research is eligible", p.frontier_lines(relieved)[0])

    def test_outstanding_pins_are_waits_and_unknown_queue_is_unknown(self):
        led = p.workstation_ledger({"state": "runnable", "runnable": [("r", self.H)]})
        out = p.sensed_frontier(
            p.queue_signals(led, {}), claims=self.claims, all_holds={}, live=_live
        )
        self.assertEqual(out["eligible"], {})
        self.assertIn("owes this exact-pin bundle", out["blocked"][0][1])
        self.assertEqual(p.workstation_ledger({"state": "unknown"})["state"], "unknown")
        self.assertEqual(
            p.workstation_ledger({"state": "starved", "runnable": []})["state"], "settled"
        )

    def test_duration_roots_use_exact_receipts_and_never_recruit_for_external_inspection(self):
        row = {
            "recipe": "bench-x",
            "pin": self.H,
            "attempt": "bench-x/20261202T191440Z-" + self.H[:12],
        }
        for state in (
            "overdue",
            "unended",
            "failed",
            "ended without evidence",
            "recovery-required",
            "superseded",
        ):
            signals = p.duration_signals([{**row, "state": state}])
            out = p.sensed_frontier(signals, claims=self.claims, all_holds={}, live=_live)
            self.assertEqual(out["eligible"], {})
            self.assertEqual(len(out["blocked"]), 1)
            self.assertIn("owner-only", out["blocked"][0][1])
        self.assertEqual(
            p.duration_signals([{**row, "state": "overdue"}], {("bench-x", self.H)}), []
        )
        self.assertEqual(
            len(p.duration_signals([{**row, "state": "overdue"}], {("bench-x", "b" * 40)})), 1
        )
        for state in ("evidenced", "running", "yielded", "suspended"):
            self.assertEqual(p.duration_signals([{**row, "state": state}]), [])
        self.assertEqual(p.duration_signals([{**row, "state": "overdue", "pin": "short"}]), [])

    def test_recorded_fifty_minute_threshold_and_exact_evidence_relief(self):
        import datetime as dt
        import workstation_receipts as receipts

        attempt = "bench-x/20261201T191440Z-" + self.H[:12]
        events = {
            attempt: {
                "started": {
                    "pin": self.H,
                    "eta": "2026-12-01T19:39:40Z",
                    "overdue_at": "2026-12-01T20:04:40Z",
                }
            }
        }
        before = dt.datetime.fromisoformat("2026-12-01T20:04:39+00:00")
        threshold = before + dt.timedelta(seconds=1)
        self.assertEqual(p.duration_signals(receipts.classify(events, before)), [])
        crossed = p.duration_signals(receipts.classify(events, threshold))
        self.assertEqual(len(crossed), 1)
        self.assertEqual(crossed, p.duration_signals(receipts.classify(events, threshold)))
        events[attempt]["ended"] = {"exit": 1, "pin": self.H}
        self.assertEqual(len(p.duration_signals(receipts.classify(events, threshold))), 1)
        events[attempt]["evidence"] = {"run": "x/run-20261201T191440Z", "outcome": "STOP"}
        self.assertEqual(p.duration_signals(receipts.classify(events, threshold)), [])

    def test_release_claim_and_stale_snapshot(self):
        out = p.sensed_frontier(
            [], claims=self.claims, all_holds={}, live=_live, release_ids=["open-free"]
        )
        self.assertEqual(out["eligible"], {"claim:open-free": ("release:open-free",)})
        stale = p.sensed_frontier(
            [], claims=self.claims, all_holds={}, live=_live, release_ids=["open-free"], fresh=False
        )
        self.assertEqual(stale["eligible"], {})

    def test_unadmitted_implementation_pr_attracts_its_admission_not_a_repair_claim(self):
        claims = {"prototype": {"id": "prototype", "status": "idea", "needs": ["shell"]}}
        prs = [self.pr(42, "prototype")]
        out = p.sensed_frontier(
            [], claims=claims, all_holds={}, live=_live, prs=prs, can={"shell"}, shapes={42: False}
        )
        self.assertEqual(list(out["eligible"]), ["consolidate:prototype"])
        lines = "\n".join(p.frontier_lines(out))
        self.assertIn("CODE RED", lines)
        self.assertIn("#42", lines)
        self.assertIn("claim prototype --consolidate", lines)
        self.assertEqual(p.recovery_supply(out, ordinary=0, pending=0, remaining=20), 1)
        # A live consolidation hold is not extra supply; the root stays visible.
        held = p.sensed_frontier(
            [],
            claims=claims,
            live=_live,
            prs=prs,
            shapes={42: False},
            all_holds={"prototype": ("s", {"holder": "w", "live": True})},
        )
        self.assertFalse(held["eligible"])
        self.assertIn("CODE RED", p.frontier_lines(held)[0])

    def test_unheld_admission_pr_is_integrable_and_unknown_shape_invents_nothing(self):
        claims = {"two": {"id": "two", "status": "idea"}}
        prs = [self.pr(45, "two")]
        out = p.sensed_frontier(
            [],
            claims=claims,
            all_holds={
                "two": (
                    "s",
                    {"holder": "a", "purpose": "consolidation", "base": self.H, "live": False},
                )
            },
            live=_live,
            prs=prs,
            shapes={45: True},
            ancestry={(self.H, self.H): True},
        )
        self.assertEqual(list(out["eligible"]), [f"integration:45:{self.H}"])
        self.assertIn("integrates this admission PR", "\n".join(p.frontier_lines(out)))
        unknown = p.sensed_frontier([], claims=claims, all_holds={}, live=_live, prs=prs, shapes={})
        self.assertFalse(unknown["eligible"])
        self.assertIn("admission route unknown", "\n".join(p.frontier_lines(unknown)))

    def test_admitted_unreserved_pr_recovers_with_unattested_provenance(self):
        claims = {"orphan": {"id": "orphan", "status": "open"}}
        prs = [self.pr(43, "orphan")]
        out = p.sensed_frontier([], claims=claims, all_holds={}, live=_live, prs=prs)
        self.assertEqual(list(out["eligible"]), [f"integration:43:{self.H}"])
        lines = "\n".join(p.frontier_lines(out))
        self.assertIn("CODE RED", lines)
        self.assertIn("provenance unattested", lines)
        self.assertIn(f"take-review orphan --pr 43 --head {self.H}", lines)

    def test_shared_admission_deduplicates_and_decays_on_relief(self):
        claims = {"one": {"id": "one", "status": "idea"}}
        other = {**self.pr(44, "one"), "head": {"sha": "b" * 40}}
        prs = [self.pr(46, "one"), other]
        out = p.sensed_frontier(
            [], claims=claims, all_holds={}, live=_live, prs=prs, shapes={46: False, 44: False}
        )
        self.assertEqual(list(out["eligible"]), ["consolidate:one"])
        self.assertEqual(len(out["eligible"]["consolidate:one"]), 2)
        # Admission merged (idea -> open) and the integration taken: the root decays.
        relieved = p.sensed_frontier(
            [],
            claims={"one": {"id": "one", "status": "open"}},
            live=_live,
            prs=prs[:1],
            all_holds={
                "one": ("s", {"holder": "i", "phase": "integration", "pr": 46, "live": True})
            },
        )
        self.assertFalse(relieved.get("alarms"))
        self.assertFalse(relieved["eligible"])

    def test_undeclared_capabilities_filter_nothing_as_for_claims(self):
        claims = {"r": {"id": "r", "status": "open", "needs": ["rust"]}}
        for can, want in ((None, "eligible"), ([], "eligible"), (["shell"], "external")):
            a = p.integration_action(
                1, self.H, "r", claims=claims, all_holds={}, live=_live, can=can
            )
            self.assertEqual(a.state, want, can)
            self.assertEqual(
                p.claim_action("r", claims=claims, all_holds={}, live=_live, can=can).state,
                want,
                can,
            )

    def test_observed_shapes_are_exact_head_memo(self):
        claims = {"m": {"id": "m", "status": "idea"}}
        p.OBSERVED_SHAPES[(51, self.H)] = False
        p.OBSERVED_SHAPES[(52, "c" * 40)] = True  # another head: never applied to this one
        try:
            out = p.sensed_frontier(
                [],
                claims=claims,
                all_holds={},
                live=_live,
                prs=[self.pr(51, "m"), self.pr(52, "m")],
            )
            self.assertEqual(list(out["eligible"]), ["consolidate:m"])
            self.assertIn("admission route unknown", "\n".join(p.frontier_lines(out)))
        finally:
            p.OBSERVED_SHAPES.clear()

    def test_active_producer_and_draft_are_not_orphaned(self):
        claims = {"a": {"id": "a", "status": "open"}, "b": {"id": "b", "status": "idea"}}
        draft = {**self.pr(47, "b"), "draft": True}
        out = p.sensed_frontier(
            [],
            claims=claims,
            live=_live,
            prs=[self.pr(46, "a"), draft],
            all_holds={"a": ("s", {"holder": "producer", "live": True})},
        )
        self.assertFalse(out.get("alarms"))
        self.assertFalse(out["eligible"])

    def test_conflicting_merge_is_prominent_but_does_not_bypass_hold(self):
        claims = {"a": {"id": "a", "status": "review"}}
        prs = [{**self.pr(48, "a"), "mergeable": False}]
        out = p.sensed_frontier(
            [],
            claims=claims,
            live=_live,
            prs=prs,
            all_holds={
                "a": ("s", {"holder": "integrator", "phase": "integration", "pr": 48, "live": True})
            },
        )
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

        p.OBSERVED_ANCESTRY[(self.H, self.H)] = True
        lines = p.brief_lines(NoMaster(), claims=[], all_holds={}, prs=[])
        self.assertTrue(all(line.startswith("- unknown") for line in lines))
        self.assertEqual(p.OBSERVED_ANCESTRY, {})


class HeadCardProjectionTests(unittest.TestCase):
    """sensed-integration-head-card: the projection judges the exact-head card as take-review does."""

    H = "b" * 40
    claims = {
        "c": {
            "id": "c",
            "status": "open",
            "needs": [],
            "owned_paths": ["src/x.rs"],
            "mechanisms": ["m"],
        },
        "r": {"id": "r", "status": "review", "needs": []},
    }

    def act(self, claim, card, holds=None):
        return p.integration_action(
            7,
            self.H,
            claim,
            claims=self.claims,
            all_holds=holds or {},
            live=_live,
            card=card,
            ancestry={("a" * 40, self.H): True},
        )

    def test_closing_head_card_stays_take_review(self):  # #1681: acquirable, so not false
        for card in (
            {"id": "c", "status": "dropped", "pr": 0},
            {"id": "c", "status": "done"},
            {"id": "c", "status": "done", "pr": 7},
        ):
            a = self.act("c", card)
            self.assertEqual(a.state, "eligible", card)
            self.assertIn("take-review c --pr 7", a.reason)

    def test_undeclared_head_card_routes_to_recover_unless_live_or_wrong_pr(self):
        # Explicit wrong-PR cards remain blocked (lineage mismatch, never --recover).
        for card, words in (
            ({"id": "c", "status": "review", "pr": 8}, "review with pr = 8"),
            ({"id": "c", "status": "dropped", "pr": 8}, "dropped with pr = 8"),
        ):
            a = self.act("c", card)
            self.assertEqual(a.state, "blocked", card)
            self.assertIn(words, a.reason)
            self.assertNotIn("take-review c", a.reason)
        # Undeclared head cards without a live hold project take-review --recover.
        released = {
            "c": ("s", {"live": False, "holder": "prod", "released": True, "base": "a" * 40})
        }
        expired = {
            "c": ("s", {"live": False, "holder": "prod", "released": False, "base": "a" * 40})
        }
        finished_cons = {
            "c": (
                "s",
                {
                    "live": False,
                    "holder": "cons",
                    "purpose": "consolidation",
                    "released": True,
                    "pr": 99,
                    "terminal": "a" * 40,
                },
            )
        }
        for holds in ({}, released, expired, finished_cons):
            for card, words in (
                ({"id": "c", "status": "open"}, "open with pr = None"),
                ({"id": "c", "status": "idea"}, "idea with pr = None"),
                ({}, "absent or unreadable"),
            ):
                a = self.act("c", card, holds)
                self.assertEqual(a.state, "eligible", (holds, card))
                self.assertIn(
                    f"take-review c --pr 7 --head {self.H} --recover --by AGENT", a.reason
                )
                self.assertIn("provenance unattested", a.reason)
                self.assertIn(words, a.reason)
        # Live producer hold stays held even when head card is undeclared (including review w/o pr).
        live_prod = {"c": ("s", {"live": True, "holder": "prod"})}
        for card in ({"id": "c", "status": "open"}, {"id": "c", "status": "review"}, {}):
            a = self.act("c", card, live_prod)
            self.assertEqual(a.state, "held", card)
            self.assertIn("held by prod", a.reason)

    def test_declared_review_head_keeps_todays_take_review(self):
        unobserved = self.act("c", None)
        declared = self.act("c", {"id": "c", "status": "review", "pr": 7})
        self.assertEqual((declared.state, declared.reason), (unobserved.state, unobserved.reason))
        self.assertEqual(declared.state, "eligible")

    def test_live_producer_is_judged_by_the_head_card(self):
        holds = {"r": ("s", {"live": True, "holder": "prod", "base": "a" * 40})}
        self.assertEqual(self.act("r", None, holds).state, "eligible")  # master says review
        self.assertEqual(self.act("r", {"id": "r", "status": "open", "pr": 7}, holds).state, "held")
        self.assertEqual(
            self.act("r", {"id": "r", "status": "review", "pr": 7}, holds).state, "eligible"
        )

    def test_structural_and_sensed_paths_carry_head_cards(self):
        pr = {
            "number": 7,
            "head": {"sha": self.H},
            "body": "Claim: c",
            "state": "open",
            "base": {"ref": "master"},
        }
        released = {
            "c": ("s", {"live": False, "holder": "prod", "released": True, "base": "a" * 40})
        }
        for holds in ({}, released):
            sensed = p.sensed_frontier(
                [],
                claims=self.claims,
                all_holds=holds,
                live=_live,
                prs=[pr],
                head_cards={7: {"id": "c", "status": "open"}},
                ancestry={("a" * 40, self.H): True},
            )
            key = f"integration:7:{self.H}"
            self.assertEqual(sensed["actions"][key].state, "eligible")
            self.assertIn(key, sensed["eligible"])
            lines = "\n".join(p.frontier_lines(sensed))
            self.assertIn("CODE RED", lines)
            self.assertIn(f"take-review c --pr 7 --head {self.H} --recover --by AGENT", lines)
        # Live producer hold produces no alarm and no takeable recovery remedy.
        live_sensed = p.sensed_frontier(
            [],
            claims=self.claims,
            all_holds={"c": ("s", {"live": True, "holder": "prod"})},
            live=_live,
            prs=[pr],
            head_cards={7: {"id": "c", "status": "open"}},
        )
        self.assertFalse(live_sensed["eligible"])
        self.assertFalse(live_sensed.get("alarms"))
        # Wrong-PR head card stays blocked (no eligible remedy).
        wrong = p.sensed_frontier(
            [],
            claims=self.claims,
            all_holds={},
            live=_live,
            prs=[pr],
            head_cards={7: {"id": "c", "status": "review", "pr": 8}},
        )
        self.assertEqual(wrong["actions"][f"integration:7:{self.H}"].state, "blocked")
        self.assertFalse(wrong["eligible"])

    def test_ancestry_memo_binds_both_pins_and_ignores_finished_consolidation(self):
        base = "a" * 40
        holds = {"c": ("s", {"live": False, "holder": "prod", "released": True, "base": base})}
        card = {"id": "c", "status": "open"}
        try:
            p.OBSERVED_ANCESTRY[(base, self.H)] = True

            def action(leases=holds):
                return p.integration_action(
                    7, self.H, "c", claims=self.claims, all_holds=leases, live=_live, card=card
                )

            self.assertEqual(action().state, "eligible")
            p.OBSERVED_ANCESTRY.clear()
            p.OBSERVED_ANCESTRY[(base, "c" * 40)] = True
            p.OBSERVED_ANCESTRY[("d" * 40, self.H)] = True
            self.assertEqual(action().state, "unknown")
            missing_base = {"c": ("s", {"live": False, "holder": "prod", "released": True})}
            self.assertEqual(action(missing_base).state, "unknown")
            self.assertEqual(action({}).state, "eligible")
            for released in (False, True):
                finished = {
                    "c": (
                        "s",
                        {
                            "live": False,
                            "released": released,
                            "purpose": "consolidation",
                            "base": base,
                            "pr": 99,
                            "terminal": base,
                        },
                    )
                }
                p.OBSERVED_ANCESTRY[(base, self.H)] = False
                self.assertEqual(action(finished).state, "eligible")
        finally:
            p.OBSERVED_ANCESTRY.clear()

    def test_head_card_reads_claims_then_blog_by_id(self):
        class F:
            files = {
                f"{self.H}:frontier/claims/c.toml": 'id = "other"\n',
                f"{self.H}:frontier/blog/c.toml": 'id = "c"\nstatus = "review"\npr = 7\n',
                f"{self.H}:frontier/claims/bad.toml": "id = \n",
            }

            def git(self, *args):
                body = self.files.get(args[1])
                return (0, body) if body is not None else (128, "")

        self.assertEqual(p.head_card(F(), self.H, "c")["status"], "review")
        self.assertEqual(p.head_card(F(), self.H, "bad"), {})
        self.assertEqual(p.head_card(F(), self.H, "missing"), {})
        self.assertEqual(p.head_card(F(), self.H, "../x"), {})

    def test_claim_conflicting_with_a_live_hold_is_held(self):
        import test_frontier as tf

        f = tf._load_frontier_module(pathlib.Path(tf.__file__).resolve().parent.parent)
        live = {"live": True, "holder": "other", "owned_paths": ["src/"], "mechanisms": []}
        holds = {"elsewhere": ("s", live)}
        from unittest import mock

        with mock.patch.object(f, "live", _live):
            a = p.claim_action(
                "c", claims=self.claims, all_holds=holds, live=_live, conflicts=f.conflicts
            )
        self.assertEqual(a.state, "held")
        self.assertIn("elsewhere", a.reason)
        free = p.claim_action(
            "c", claims=self.claims, all_holds={}, live=_live, conflicts=f.conflicts
        )
        self.assertEqual(free.state, "eligible")
        unchecked = p.claim_action("c", claims=self.claims, all_holds=holds, live=_live)
        self.assertEqual(unchecked.state, "eligible")  # no conflicts callable: as before


class ProjectionOverlapTests(unittest.TestCase):
    """sensed-remedy-single-acquisition (b): the projection runs take-review's overlap test."""

    H = "b" * 40
    claims = {
        "c": {
            "id": "c",
            "status": "open",
            "needs": [],
            "owned_paths": ["src/x.rs"],
            "mechanisms": ["m"],
        },
        "i": {"id": "i", "status": "idea", "needs": []},
    }
    other = {"live": True, "holder": "other", "owned_paths": ["src/"], "mechanisms": []}

    @staticmethod
    def conflicts(cid, paths, mechs, all_holds):
        found = []
        for k, (_, v) in all_holds.items():
            if k == cid or not _live(v):
                continue
            shared = sorted(set(mechs) & set(v.get("mechanisms", []))) + [
                a for a in paths for b in v.get("owned_paths", []) if a.startswith(b)
            ]
            if shared:
                found.append((k, v.get("holder"), shared))
        return found

    def act(self, claim, card, holds, **kw):
        return p.integration_action(
            7,
            self.H,
            claim,
            claims=self.claims,
            all_holds=holds,
            live=_live,
            card=card,
            ancestry={("a" * 40, self.H): True},
            **kw,
        )

    def test_declared_handoff_overlapping_a_live_hold_is_held(self):
        card = {"id": "c", "status": "review", "pr": 7}
        holds = {"o": ("x", self.other)}
        self.assertEqual(self.act("c", card, holds).state, "eligible")  # no test given: unchanged
        a = self.act("c", card, holds, conflicts=self.conflicts)
        self.assertEqual(a.state, "held")
        self.assertIn("o (held by other) on src/x.rs", a.reason)
        free = {"o": ("x", {**self.other, "owned_paths": ["docs/"]})}
        self.assertEqual(self.act("c", card, free, conflicts=self.conflicts).state, "eligible")
        # A head card that widens the scope is judged on the head card, as take-review is.
        wide = {"id": "c", "status": "review", "pr": 7, "owned_paths": ["docs/y.md"]}
        self.assertEqual(self.act("c", wide, free, conflicts=self.conflicts).state, "held")
        # The claim's own hold never conflicts with itself.
        own = {
            "c": (
                "x",
                {
                    "live": True,
                    "holder": "p",
                    "phase": "parked",
                    "pr": 7,
                    "base": "a" * 40,
                    "owned_paths": ["src/"],
                },
            )
        }
        self.assertEqual(self.act("c", card, own, conflicts=self.conflicts).state, "eligible")

    def test_orphan_recovery_tests_the_exact_diff_and_fails_closed_unobserved(self):
        card = {"id": "c", "status": "open"}  # undeclared: --recover
        free = {"o": ("x", {**self.other, "owned_paths": ["bench/"]})}
        self.assertEqual(
            self.act("c", card, free, conflicts=self.conflicts, diff_paths={}).state, "unknown"
        )
        a = self.act(
            "c", card, free, conflicts=self.conflicts, diff_paths={(7, self.H): ["bench/q.txt"]}
        )
        self.assertEqual(a.state, "held")
        ok = self.act(
            "c", card, free, conflicts=self.conflicts, diff_paths={(7, self.H): ["docs/z.md"]}
        )
        self.assertEqual(ok.state, "eligible")
        self.assertIn("--recover", ok.reason)
        other_head = self.act(
            "c", card, free, conflicts=self.conflicts, diff_paths={(7, "c" * 40): ["docs/z.md"]}
        )
        self.assertEqual(other_head.state, "unknown")  # never another head's diff

    def test_admission_pr_tests_only_the_lease_scope(self):
        holds = {"o": ("x", self.other)}
        a = self.act(
            "i", {"id": "i", "status": "open"}, holds, shape=True, conflicts=self.conflicts
        )
        self.assertEqual(a.state, "eligible")  # admission reserves no card paths
        lease = {"live": False, "released": True, "base": "a" * 40, "owned_paths": ["src/z"]}
        a = self.act(
            "i",
            {"id": "i", "status": "open"},
            {**holds, "i": ("y", lease)},
            shape=True,
            conflicts=self.conflicts,
        )
        self.assertEqual(a.state, "held")


class RecoveryAcquisitionTests(unittest.TestCase):
    """The repaired acquisition seam, end to end on a hermetic bare remote (no GitHub)."""

    def setUp(self):
        import tempfile
        import test_frontier as tf

        self.tf = tf
        self._td = tempfile.TemporaryDirectory(prefix="recovery-acq-")
        self.sb = tf.FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self):
        self._td.cleanup()

    def _pr(self, cid, number, edit, *, draft=False):
        """Push a PR head for `cid` that applies `edit(repo)`; return (head, pr json)."""
        tf = self.tf
        author = self.sb.clone(f"author-{number}")
        tf._git(author, "switch", "-c", f"pr-{number}")
        edit(author)
        tf._git(author, "add", "-A")
        tf._git(author, "commit", "-m", f"PR {number}")
        tf._git(author, "push", "origin", f"HEAD:refs/pull/{number}/head")
        head = tf._git(author, "rev-parse", "HEAD")
        return head, {
            "number": number,
            "body": f"Claim: {cid}",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": draft,
            "merged": False,
        }

    @staticmethod
    def _implement(repo):
        (repo / "docs" / "impl.md").write_text("implementation\n")

    @staticmethod
    def _admit(cid):
        def edit(repo):
            card = repo / "frontier" / "claims" / f"{cid}.toml"
            card.write_text(card.read_text().replace('status = "idea"', 'status = "open"'))
            (repo / "frontier" / "deltas" / f"2026-11-29-admit-{cid}.md").write_text("admit\n")

        return edit

    def _mod(self, name, prs):
        from unittest import mock

        mod = self.tf._load_frontier_module(self.sb.clone(name))
        patches = [
            mock.patch.object(mod, "github_repository", return_value="o/r"),
            mock.patch.object(mod, "read_open_prs", return_value=(prs, None)),
        ]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        return mod

    def test_unadmitted_implementation_routes_to_admission(self):
        from unittest import mock

        head, pr = self._pr("idea-one", 60, self._implement)
        mod = self._mod("taker", [pr])
        with self.assertRaises(SystemExit) as cm:
            mod.claim("idea-one", "taker", 1)
        self.assertIn("--consolidate", str(cm.exception))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("idea-one", 60, head, "taker", 1)
        self.assertIn("admit it first", str(cm.exception))
        self.assertNotIn("idea-one", mod.holds())  # a refusal writes nothing
        mod.claim("idea-one", "taker", 1, consolidate=True)
        lease = mod.holds()["idea-one"][1]
        self.assertEqual((lease["purpose"], lease["owned_paths"]), ("consolidation", []))
        rival = self._mod("rival", [pr])  # duplicate contender: one acquisition
        with self.assertRaises(SystemExit):
            rival.claim("idea-one", "rival", 1, consolidate=True)

    def test_pending_admission_pr_is_integrated_not_duplicated(self):
        from unittest import mock

        first = self._mod("consolidator", [])
        first.claim("idea-one", "consolidator", 1, consolidate=True)
        session = first.holds()["idea-one"][1]["session"]
        head, pr = self._pr("idea-one", 61, self._admit("idea-one"))
        taker = self._mod("taker", [pr])
        with self.assertRaises(SystemExit) as cm:
            taker.claim("idea-one", "taker", 1, consolidate=True)
        self.assertIn("pending consolidation PR #61", str(cm.exception))
        with mock.patch.object(taker, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:  # its holder is still live
                taker.take_review("idea-one", 61, head, "taker", 1)
            self.assertIn("still held", str(cm.exception))
            self.assertEqual(
                first.main(["frontier", "release", "idea-one", "--session", session]), 0
            )
            with self.assertRaises(SystemExit):  # stale head
                taker.take_review("idea-one", 61, "0" * 40, "taker", 1)
            taker.take_review("idea-one", 61, head, "taker", 1)
        lease = taker.holds()["idea-one"][1]
        self.assertEqual(lease["phase"], "integration")
        self.assertEqual(lease["purpose"], "consolidation")
        self.assertEqual(lease["producer"], "consolidator")
        self.assertEqual((lease["owned_paths"], lease["mechanisms"]), ([], []))

    def test_admitted_unreserved_work_recovers_with_unattested_provenance(self):
        from unittest import mock

        head, pr = self._pr("c2", 62, self._implement)
        taker = self._mod("taker", [pr])
        with self.assertRaises(SystemExit) as cm:
            taker.claim("c2", "taker", 1)
        self.assertIn("take-review", str(cm.exception))
        with mock.patch.object(taker, "read_pr", return_value={**pr, "draft": True}):
            with self.assertRaises(SystemExit):  # draft is not handed off
                taker.take_review("c2", 62, head, "taker", 1)
        # The exact head must declare the handoff (review card pointing at this PR).
        tf = self.tf
        author = self.sb.clone("author-62b")
        tf._git(author, "fetch", "origin", "refs/pull/62/head")
        tf._git(author, "switch", "-c", "pr-62b", "FETCH_HEAD")
        card = author / "frontier" / "claims" / "c2.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "review"\npr = 62'))
        tf._git(author, "commit", "-am", "declare handoff")
        tf._git(author, "push", "-f", "origin", "HEAD:refs/pull/62/head")
        head = tf._git(author, "rev-parse", "HEAD")
        pr = {**pr, "head": {"sha": head}}
        with mock.patch.object(taker, "read_pr", return_value=pr):
            taker.take_review("c2", 62, head, "taker", 1)
            rival = self._mod("rival", [pr])
            with mock.patch.object(rival, "read_pr", return_value=pr):
                with self.assertRaises(SystemExit):  # one integration holder
                    rival.take_review("c2", 62, head, "rival", 1)
        lease = taker.holds()["c2"][1]
        self.assertEqual((lease["producer"], lease["provenance"]), ("unattested", "unattested"))
        self.assertNotIn("producer_instance", lease)
        self.assertEqual(lease["phase"], "integration")

    def test_recovery_respects_capacity(self):
        from unittest import mock

        head, pr = self._pr("idea-one", 63, self._admit("idea-one"))
        filler = self._mod("filler", [])
        for cid in ("c1", "c3", "c4"):
            filler.claim(cid, "filler", 1)
        taker = self._mod("taker", [pr])
        with mock.patch.object(taker, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                taker.take_review("idea-one", 63, head, "taker", 1)
        self.assertIn("capacity", str(cm.exception))

    def test_projection_agrees_with_take_review_on_the_exact_head(self):
        """Differential: the projected state and flag match when take-review acquires."""
        from unittest import mock

        tf = self.tf
        head, pr = self._pr("c2", 64, self._implement)
        taker = self._mod("taker", [pr])
        claims = {"c2": taker._trunk_item("c2")}

        def projected(h):  # as observe: fetch the exact head, then read its card
            taker.git("fetch", "-q", "--no-tags", "origin", "refs/pull/64/head")
            card = p.head_card(taker, h, "c2")
            return p.integration_action(
                64, h, "c2", claims=claims, all_holds=taker.holds(), live=taker.live, card=card
            )

        # Undeclared head card with no hold: projected eligible WITH --recover; ordinary refuses.
        act = projected(head)
        self.assertEqual(act.state, "eligible")
        self.assertIn("--recover", act.reason)
        with mock.patch.object(taker, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                taker.take_review("c2", 64, head, "taker", 1)
            self.assertIn("not declared", str(cm.exception))
        # Closing head card: projected eligible WITHOUT --recover; ordinary acquires.
        author = self.sb.clone("author-64b")
        tf._git(author, "fetch", "origin", "refs/pull/64/head")
        tf._git(author, "switch", "-c", "pr-64b", "FETCH_HEAD")
        card = author / "frontier" / "claims" / "c2.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "dropped"\npr = 0'))
        tf._git(author, "commit", "-am", "drop with pr 0")
        tf._git(author, "push", "-f", "origin", "HEAD:refs/pull/64/head")
        head = tf._git(author, "rev-parse", "HEAD")
        pr = {**pr, "head": {"sha": head}}
        act = projected(head)
        self.assertEqual(act.state, "eligible")
        self.assertNotIn("--recover", act.reason)
        with mock.patch.object(taker, "read_pr", return_value=pr):
            taker.take_review("c2", 64, head, "taker", 1)
        self.assertEqual(taker.holds()["c2"][1]["phase"], "integration")

    def test_projection_runs_take_reviews_overlap_test(self):
        """sensed-remedy-single-acquisition (b), incident 13fe90: never advertise a refused take-review."""
        from unittest import mock

        other = self._mod("other", [])
        other.claim("run-parent", "other", 1)  # a live hold reserving bench/

        def declare(repo):
            card = repo / "frontier" / "claims" / "run-a.toml"
            card.write_text(
                card.read_text().replace('status = "open"', 'status = "review"\npr = 66')
            )
            (repo / "docs" / "impl.md").write_text("implementation\n")

        head, pr = self._pr("run-a", 66, declare)
        taker = self._mod("taker", [pr])
        claims = {"run-a": taker._trunk_item("run-a")}
        taker.git("fetch", "-q", "--no-tags", "origin", "refs/pull/66/head")
        card = p.head_card(taker, head, "run-a")

        def projected(**kw):
            return p.integration_action(
                66,
                head,
                "run-a",
                claims=claims,
                all_holds=taker.holds(),
                live=taker.live,
                card=card,
                **kw,
            )

        self.assertEqual(projected().state, "eligible")  # the pre-repair projection
        act = projected(conflicts=taker.conflicts)
        self.assertEqual(act.state, "held")
        self.assertIn("run-parent", act.reason)
        with mock.patch.object(taker, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                taker.take_review("run-a", 66, head, "taker", 1)
        self.assertIn("overlaps another live reservation", str(cm.exception))
        sensed = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={66: card},
            conflicts=taker.conflicts,
        )
        self.assertNotIn(f"integration:66:{head}", sensed["eligible"])

        session = other.holds()["run-parent"][1]["session"]
        self.assertEqual(other.main(["frontier", "release", "run-parent", "--session", session]), 0)
        self.assertEqual(projected(conflicts=taker.conflicts).state, "eligible")
        with mock.patch.object(taker, "read_pr", return_value=pr):
            taker.take_review("run-a", 66, head, "taker", 1)
        self.assertEqual(taker.holds()["run-a"][1]["phase"], "integration")

    def test_orphaned_undeclared_pr_end_to_end_stop_test(self):
        """Hermetic stop_test (a)-(d) for orphaned-pr-handoff on a bare remote."""
        from unittest import mock

        producer = self._mod("producer", [])
        producer.claim("c2", "producer", 1)
        session = producer.holds()["c2"][1]["session"]
        head, pr = self._pr("c2", 65, self._implement)
        taker = self._mod("taker", [pr])
        claims = {"c2": taker._trunk_item("c2")}
        taker.git("fetch", "-q", "--no-tags", "origin", "refs/pull/65/head")
        card = p.head_card(taker, head, "c2")

        # (b) Live producer hold: brief projects no takeable remedy and --recover refuses.
        sensed_live = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={65: card},
        )
        self.assertFalse(sensed_live["eligible"])
        with mock.patch.object(taker, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                taker.take_review("c2", 65, head, "taker", 1, recover=True)
            self.assertIn("still held live", str(cm.exception))

        # Producer departs and releases hold without declaring the PR head card.
        self.assertEqual(producer.main(["frontier", "release", "c2", "--session", session]), 0)

        # (d) brief lists the recovery as a takeable remedy.
        sensed = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={65: card},
            ancestry={(taker.holds()["c2"][1]["base"], head): True},
        )
        key = f"integration:65:{head}"
        self.assertIn(key, sensed["eligible"])
        brief_text = "\n".join(p.frontier_lines(sensed))
        self.assertIn("CODE RED", brief_text)
        self.assertIn(f"take-review c2 --pr 65 --head {head} --recover --by AGENT", brief_text)

        # (a)+(c) Different instance acquires in one command and lease records unattested provenance.
        with mock.patch.object(taker, "read_pr", return_value=pr):
            rc = taker.main(
                [
                    "frontier",
                    "take-review",
                    "c2",
                    "--pr",
                    "65",
                    "--head",
                    head,
                    "--by",
                    "taker",
                    "--hours",
                    "1",
                    "--recover",
                ]
            )
        self.assertEqual(rc, 0)
        lease = taker.holds()["c2"][1]
        self.assertEqual((lease["phase"], lease["pr"], lease["pr_head"]), ("integration", 65, head))
        self.assertEqual(lease["provenance"], "unattested")

        # Once acquired, the recovery pressure decays cleanly.
        after = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={65: card},
        )
        self.assertFalse(after["eligible"])
        self.assertFalse(after.get("alarms"))

    def test_released_producer_divergence_matches_acquisition_refusal(self):
        """Frozen stop test: two descendants, one released lease, exact-head supply."""
        from unittest import mock

        tf = self.tf
        head, pr = self._pr("c2", 66, self._implement)
        (self.sb.seed / "docs" / "advance.md").write_text("advance master\n")
        tf._git(self.sb.seed, "add", "docs/advance.md")
        tf._git(self.sb.seed, "commit", "-m", "advance producer base")
        tf._git(self.sb.seed, "push", "origin", "master")
        producer = self._mod("producer-base", [])
        producer.claim("c2", "producer", 1)
        lease = producer.holds()["c2"][1]
        base = lease["base"]
        producer.main(["frontier", "release", "c2", "--session", lease["session"]])
        taker = self._mod("taker-base", [pr])
        taker.git("fetch", "-q", "origin", "refs/pull/66/head")
        claims = {"c2": taker._trunk_item("c2")}

        def sensed(pin, row, ancestry):
            return p.sensed_frontier(
                [],
                claims=claims,
                all_holds=taker.holds(),
                live=taker.live,
                prs=[row],
                head_cards={row["number"]: p.head_card(taker, pin, "c2")},
                ancestry={(base, pin): ancestry},
            )

        self.assertIs(p.producer_ancestry(taker, base, head), False)
        blocked = sensed(head, pr, False)
        self.assertFalse(blocked["eligible"])
        self.assertEqual(p.recovery_supply(blocked, ordinary=0, pending=0, remaining=8), 0)
        text = "\n".join(p.frontier_lines(blocked))
        self.assertIn(head, text)
        self.assertIn(base, text)
        self.assertIn("does not descend", text)
        with mock.patch.object(taker, "read_pr", return_value=pr):
            with self.assertRaisesRegex(SystemExit, "does not descend"):
                taker.take_review("c2", 66, head, "taker", 1, recover=True)

        unknown = sensed(head, pr, None)
        self.assertFalse(unknown["eligible"])
        self.assertIn("ancestry unknown", "\n".join(p.frontier_lines(unknown)))

        # The same released lease permits a head descending from its recorded base.
        good_head, good_pr = self._pr("c2", 67, self._implement)
        taker.git("fetch", "-q", "origin", "refs/pull/67/head")
        self.assertIs(p.producer_ancestry(taker, base, good_head), True)
        good = sensed(good_head, good_pr, True)
        self.assertEqual(p.recovery_supply(good, ordinary=0, pending=0, remaining=8), 1)
        with mock.patch.object(taker, "read_pr", return_value=good_pr):
            taker.take_review("c2", 67, good_head, "taker", 1, recover=True)
        self.assertEqual(taker.holds()["c2"][1]["pr_head"], good_head)

    def test_producer_ancestry_requires_known_complete_negative_evidence(self):
        from unittest import mock

        f = mock.Mock()
        base, head = "a" * 40, "b" * 40
        f.git.return_value = (128, "unavailable object")
        self.assertIsNone(p.producer_ancestry(f, base, head))
        f.git.side_effect = [(1, ""), (0, "true")]
        self.assertIsNone(p.producer_ancestry(f, base, head))
        f.git.side_effect = [(1, ""), (128, "unknown history")]
        self.assertIsNone(p.producer_ancestry(f, base, head))
        f.git.side_effect = [(1, ""), (0, "false")]
        self.assertIs(p.producer_ancestry(f, base, head), False)
        f.git.side_effect = [(0, "")]
        self.assertIs(p.producer_ancestry(f, base, head), True)
        f.git.side_effect = AssertionError("invalid pin must not reach git")
        self.assertIsNone(p.producer_ancestry(f, None, head))
        self.assertIsNone(p.producer_ancestry(f, base, "missing"))

    def test_pr_merged_reader_and_inherited_open_pr_projection(self):
        """Stop test (1)-(5): pressure_relief agrees with take-review on inherited merged PRs."""
        from unittest import mock

        # pr_merged helper classifies merged, open, unmerged and unreadable PRs strictly.
        f = mock.Mock()
        f.read_pr.return_value = {"number": 1743, "state": "closed", "merged": True}
        self.assertIs(p.pr_merged(f, 1743), True)
        f.read_pr.return_value = {"number": 1743, "state": "open", "merged": False}
        self.assertIs(p.pr_merged(f, 1743), False)
        f.read_pr.return_value = {"number": 1743, "state": "closed", "merged": False}
        self.assertIs(p.pr_merged(f, 1743), False)
        f.read_pr.return_value = {"number": 9999, "state": "closed", "merged": True}
        self.assertIsNone(p.pr_merged(f, 1743))
        f.read_pr.side_effect = SystemExit("api down")
        self.assertIsNone(p.pr_merged(f, 1743))

        H = "a" * 40
        BASE = "b" * 40
        live = lambda lease: bool(lease.get("live"))
        released = {"c": ("s", {"live": False, "holder": "prod", "released": True, "base": BASE})}
        trunk_open = {"c": {"id": "c", "status": "open", "pr": 1743}}
        card_open = {"id": "c", "status": "open", "pr": 1743}
        anc = {(BASE, H): True}

        # (1) Inherited verified-merged PR -> eligible via --recover.
        act_ok = p.integration_action(
            1903,
            H,
            "c",
            claims=trunk_open,
            all_holds=released,
            live=live,
            card=card_open,
            ancestry=anc,
            merged_prs={1743: True},
        )
        self.assertEqual(act_ok.state, "eligible")
        self.assertIn(f"take-review c --pr 1903 --head {H} --recover --by AGENT", act_ok.reason)
        self.assertIn("inherited pr = 1743 verified merged", act_ok.reason)

        # (2) Inherited non-merged PR (False) -> blocked.
        act_unmerged = p.integration_action(
            1903,
            H,
            "c",
            claims=trunk_open,
            all_holds=released,
            live=live,
            card=card_open,
            ancestry=anc,
            merged_prs={1743: False},
        )
        self.assertEqual(act_unmerged.state, "blocked")
        self.assertIn("names a different PR (#1743)", act_unmerged.reason)

        # (3) Inherited PR with unknown merge state -> unknown, zero eligible supply.
        for merged_map in ({}, {1743: None}):
            act_unk = p.integration_action(
                1903,
                H,
                "c",
                claims=trunk_open,
                all_holds=released,
                live=live,
                card=card_open,
                ancestry=anc,
                merged_prs=merged_map,
            )
            self.assertEqual(act_unk.state, "unknown")
            self.assertIn("merge state is unknown", act_unk.reason)

        # (4) Changed pr, non-open head card, or non-open trunk card -> blocked even when merged.
        cases = [
            ({"c": {"id": "c", "status": "open", "pr": 0}}, card_open),
            (
                {"c": {"id": "c", "status": "open", "pr": 1743}},
                {"id": "c", "status": "open", "pr": 99},
            ),
            (trunk_open, {"id": "c", "status": "review", "pr": 1743}),
            (trunk_open, {"id": "c", "status": "dropped", "pr": 1743}),
            ({"c": {"id": "c", "status": "review", "pr": 1743}}, card_open),
        ]
        for claims_case, card_case in cases:
            act_bad = p.integration_action(
                1903,
                H,
                "c",
                claims=claims_case,
                all_holds=released,
                live=live,
                card=card_case,
                ancestry=anc,
                merged_prs={1743: True, 99: True},
            )
            self.assertEqual(act_bad.state, "blocked", (claims_case, card_case))
            self.assertIn("reconcile lineage", act_bad.reason)

        # (5) Live producer hold stays held even with inherited merged PR.
        live_hold = {"c": ("s", {"live": True, "holder": "prod", "base": BASE})}
        act_live = p.integration_action(
            1903,
            H,
            "c",
            claims=trunk_open,
            all_holds=live_hold,
            live=live,
            card=card_open,
            ancestry=anc,
            merged_prs={1743: True},
        )
        self.assertEqual(act_live.state, "held")

    def test_follow_up_pr_after_terminal_merge_projection(self):
        """pressure_relief agrees with take-review on a follow-up after a terminal merge."""
        H = "a" * 40
        BASE = "b" * 40
        T = "c" * 40
        live = lambda lease: bool(lease.get("live"))
        trunk = {"c": {"id": "c", "status": "review", "pr": 2643}}
        card = {"id": "c", "status": "review", "pr": 2720}
        terminal = {
            "c": (
                "s",
                {
                    "live": False,
                    "holder": "prod",
                    "released": True,
                    "base": BASE,
                    "phase": "integration",
                    "pr": 2643,
                    "terminal": T,
                },
            )
        }

        def act(holds=terminal, card=card, merged=None):
            return p.integration_action(
                2720,
                H,
                "c",
                claims=trunk,
                all_holds=holds,
                live=live,
                card=card,
                ancestry={},
                merged_prs={2643: True} if merged is None else merged,
            )

        ok = act()
        self.assertEqual(ok.state, "eligible")
        self.assertIn(f"take-review c --pr 2720 --head {H} --by AGENT", ok.reason)
        self.assertIn("recovers unreserved work", ok.reason)
        self.assertEqual(act(merged={}).state, "unknown")
        self.assertIn("reconcile lineage", act(merged={2643: False}).reason)
        # A head card still naming the merged PR, or a closed-unmerged / unreleased terminal, stays blocked.
        self.assertEqual(act(card={"id": "c", "status": "review", "pr": 2643}).state, "blocked")
        for change in ({"terminal": "closed-unmerged"}, {"released": False}):
            lease = {**terminal["c"][1], **change}
            self.assertEqual(act(holds={"c": ("s", lease)}).state, "blocked", change)

    def test_inherited_merged_open_pr_end_to_end_and_observe_cache_reset(self):
        """Bare-remote end-to-end check: projection, recovery_supply, take-review and cache reset."""
        from unittest import mock

        tf = self.tf

        c2_path = self.sb.seed / "frontier" / "claims" / "c2.toml"
        c2_path.write_text(
            c2_path.read_text().replace('status = "open"', 'status = "open"\npr = 1743', 1)
        )
        tf._git(self.sb.seed, "commit", "-am", "historical merged pr=1743 on open c2")
        tf._git(self.sb.seed, "push", "origin", "master")

        producer = self._mod("prod-1903", [])
        producer.claim("c2", "producer", 1)
        lease = producer.holds()["c2"][1]
        base = lease["base"]
        (producer.REPO / "docs" / "c2-inherited.md").write_text("work on c2\n")
        tf._git(producer.REPO, "add", "docs/c2-inherited.md")
        tf._git(producer.REPO, "commit", "-m", "work leaving inherited pr=1743")
        tf._git(producer.REPO, "push", "origin", "HEAD:refs/pull/1903/head")
        head = tf._git(producer.REPO, "rev-parse", "HEAD")
        producer.main(["frontier", "release", "c2", "--session", lease["session"]])

        pr = {
            "number": 1903,
            "state": "open",
            "merged": False,
            "draft": False,
            "body": "Claim: c2\n",
            "base": {"ref": "master", "sha": base},
            "head": {"sha": head},
        }
        merged_1743 = {"number": 1743, "state": "closed", "merged": True}
        taker = self._mod("taker-1903", [pr])
        taker.git("fetch", "-q", "origin", "refs/pull/1903/head")
        claims = {"c2": taker._trunk_item("c2")}
        card = p.head_card(taker, head, "c2")

        # Unknown merge state gives zero eligible supply; verified merged gives 1 eligible remedy.
        unk = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={1903: card},
            ancestry={(base, head): True},
            merged_prs={},
        )
        self.assertFalse(unk["eligible"])
        self.assertEqual(p.recovery_supply(unk, ordinary=0, pending=0, remaining=8), 0)

        blk = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={1903: card},
            ancestry={(base, head): True},
            merged_prs={1743: False},
        )
        self.assertFalse(blk["eligible"])
        self.assertEqual(p.recovery_supply(blk, ordinary=0, pending=0, remaining=8), 0)

        ok = p.sensed_frontier(
            [],
            claims=claims,
            all_holds=taker.holds(),
            live=taker.live,
            prs=[pr],
            head_cards={1903: card},
            ancestry={(base, head): True},
            merged_prs={1743: True},
        )
        self.assertEqual(p.recovery_supply(ok, ordinary=0, pending=0, remaining=8), 1)
        self.assertIn("--recover", "\n".join(p.frontier_lines(ok)))

        # observe() resets OBSERVED_MERGED_PRS on every call so stale entries never leak.
        p.OBSERVED_MERGED_PRS[1743] = True
        with (
            mock.patch.object(taker, "read_open_prs", return_value=([], None)),
            mock.patch.object(
                taker,
                "read_workstation_queue_state",
                return_value={"state": "starved", "runnable": []},
            ),
        ):
            _, _, fresh = p.observe(f=taker)
        self.assertTrue(fresh)
        self.assertNotIn(1743, p.OBSERVED_MERGED_PRS)

        # Live acquisition agrees with the eligible projection.
        def _lookup(num):
            return pr if num == 1903 else merged_1743

        with mock.patch.object(taker, "read_pr", side_effect=_lookup):
            taker.take_review("c2", 1903, head, "taker", 1, recover=True)
        got = taker.holds()["c2"][1]
        self.assertEqual((got["phase"], got["pr"], got["pr_head"]), ("integration", 1903, head))
        self.assertEqual(got["provenance"], "unattested")


class ScanOrderTests(unittest.TestCase):
    """23 December 2026: 34 linked PRs, a bound of 12 and oldest first. PR #3910, a measured
    and released candidate, was the 13th, so every brief read it as unknown."""

    def order(self, numbers, leases):
        return [
            pr["number"]
            for pr in p.scan_order(
                [{"number": n} for n in numbers],
                lambda pr: leases.get(pr["number"]),
                lambda lease: not lease.get("released"),
            )
        ]

    def test_a_free_new_candidate_precedes_old_and_held_ones(self):
        old = list(range(3219, 3231))
        leases = {3911: {}, 3910: {"released": True}, 3912: {"phase": "parked"}}
        got = self.order([*old, 3910, 3911, 3912], leases)
        self.assertEqual(got[:2], [3912, 3910])  # parked and released holds are free
        self.assertEqual(got[-1], 3911)  # the held one is dropped first
        self.assertEqual(sorted(got), [*old, 3910, 3911, 3912])


class RecoveryAdapterParityTests(unittest.TestCase):
    """Frozen matched-state replay of stopped run 3e0dd1; never recruits."""

    def setUp(self):
        from types import SimpleNamespace
        from unittest.mock import patch
        import swarm

        self.swarm = swarm
        self.cid = "bounded-decoder-memory-and-cache"
        self.head = "800b03bcab51da8e46343bcff6181b517ebc734c"
        self.card = {"id": self.cid, "status": "idea", "needs": ["long-context"]}
        self.prs = [
            {
                "number": 2053,
                "head": {"sha": self.head},
                "base": {"sha": "b" * 40, "ref": "master"},
                "body": "Claim: " + self.cid,
                "draft": False,
            }
        ]
        self.holds = {}
        self.f = SimpleNamespace(
            load=lambda name: [] if name == "claims" else [self.card],
            holds=lambda **kw: self.holds,
            open_flags=lambda **kw: [],
            read_open_prs=lambda: (self.prs, None),
            review_projection=lambda *a: ([], []),
            read_workstation_queue_state=lambda **kw: {},
            workstation_pressure=lambda *a, **kw: {},
            result_to_release=lambda *a, **kw: {"release_state": {}},
            _trunk_item=lambda cid: self.card if cid == self.cid else {},
            live=_live,
        )
        self.observe = patch.object(p, "observe", return_value=([], [], True)).start()
        patch.object(
            swarm, "_tool", side_effect=lambda n: p if n == "pressure_relief" else self.f
        ).start()
        patch.dict(p.OBSERVED_SHAPES, {(2053, self.head): False}, clear=True).start()
        self.addCleanup(patch.stopall)

    def test_blog_and_research_use_identical_matched_projection(self):
        for research in (False, True):
            self.f.load = lambda name: [self.card] if (name == "claims") == research else []
            projected, _, _, _ = self.swarm.sense_recovery("long-context")
            self.assertEqual(list(projected["eligible"]), ["consolidate:" + self.cid])
            lines = p.brief_lines(
                self.f, claims=self.f.load("claims"), prs=self.prs, can={"long-context"}
            )
            self.assertTrue(any("**consolidate:" + self.cid in line for line in lines))
            self.assertEqual(self.swarm.recovery_admissions(0, 4, "long-context")[0], 1)
            self.assertEqual(self.swarm.recovery_admissions(1, 4, "long-context")[0], 0)
            self.assertEqual(self.swarm.recovery_admissions(0, 0, "long-context")[0], 0)

    def test_tradeoff_section_is_appended_and_fails_closed(self):
        lines = p.brief_lines(self.f, claims=[], prs=self.prs, can={"long-context"})
        i = lines.index(
            "## Performance trade-off pressure (advisory; never acceptance or dispatch)"
        )
        # This stub has no repository root: the reader says unknown, never "nothing sensed".
        self.assertIn("UNKNOWN: trade-off reader unavailable", lines[i + 1])
        # ...and the unknown comes from the loaded reader, not from a failed module load
        # (an unregistered module once crashed its dataclasses at import on every brief).
        self.assertIn("not an empty frontier", lines[i + 1])
        self.assertTrue(any("**consolidate:" + self.cid in line for line in lines))

    def test_tradeoff_section_renders_pinned_evidence(self):
        self.f.REPO = pathlib.Path(__file__).resolve().parents[1]
        self.f.open_flags = lambda **kw: []
        self.f._flag_matches = lambda *a: False
        lines = p.brief_lines(self.f, claims=[], prs=self.prs, can={"long-context"})
        i = lines.index(
            "## Performance trade-off pressure (advisory; never acceptance or dispatch)"
        )
        section = lines[i + 1 :]
        self.assertFalse(any("UNKNOWN: trade-off reader unavailable" in line for line in section))
        self.assertTrue(any("tradeoff #1819" in line for line in section))

    def test_held_missing_capability_and_unknown_never_supply(self):
        self.assertEqual(self.swarm.recovery_admissions(0, 4, "shell")[0], 0)
        self.holds[self.cid] = ("s", {"holder": "other", "live": True})
        self.assertEqual(self.swarm.recovery_admissions(0, 4, "long-context")[0], 0)
        self.holds.clear()
        self.observe.return_value = ([], ["master moved"], False)
        self.assertIsNone(self.swarm.sense_recovery("long-context")[0])
        self.assertTrue(any("unknown" in line for line in p.brief_lines(self.f)))

    def test_linked_trunk_card_overrides_stale_local_research(self):
        self.f.load = lambda name: [{**self.card, "status": "done"}] if name == "claims" else []
        self.assertEqual(self.swarm.recovery_admissions(0, 4, "long-context")[0], 1)

    def test_regulatory_scope_uses_same_admission_dependency_and_capability(self):
        card = {**self.card, "status": "blocked", "premises": ["frontier/tools/swarm.py"]}
        for caps, expected in (({"long-context"}, ["consolidate:" + self.cid]), ({"shell"}, [])):
            result = self.swarm.regulation_frontier(
                p, [], claims=[card], all_holds={}, live=_live, prs=self.prs, can=caps
            )
            self.assertEqual(list(result["eligible"]), expected)
        result = self.swarm.regulation_frontier(
            p, [], claims=[self.card], all_holds={}, live=_live, prs=self.prs, can={"long-context"}
        )
        self.assertFalse(result["eligible"])

    def test_moved_pr_and_failed_strict_reads_are_unknown(self):
        from unittest.mock import Mock

        self.f.read_open_prs = Mock(side_effect=[(self.prs, None), ([], None)])
        self.assertIsNone(self.swarm.sense_recovery("long-context")[0])
        self.f.read_open_prs = lambda: (None, "offline")
        self.assertIsNone(self.swarm.sense_recovery("long-context")[0])
        self.f.read_open_prs = lambda: (self.prs, None)
        self.f.holds = Mock(side_effect=SystemExit("hold read failed"))
        self.assertIsNone(self.swarm.sense_recovery("long-context")[0])

    def test_brief_resenses_a_moved_snapshot_but_admission_stays_strict(self):
        from unittest.mock import Mock

        moved = [{**self.prs[0], "base": {"sha": "c" * 40, "ref": "master"}}]
        # The brief read self.prs; master then merged, moving every open PR's base.
        self.f.read_open_prs = lambda: (moved, None)
        lines = p.brief_lines(self.f, claims=[], prs=self.prs, can={"long-context"})
        self.assertTrue(any("**consolidate:" + self.cid in line for line in lines), lines)
        self.assertTrue(any("re-sensed on a fresher consistent snapshot" in l for l in lines))
        # Bounded: movement on every attempt stays unknown, never empty.
        self.observe.return_value = ([], ["PR snapshot moved; refresh before projecting"], False)
        lines = p.brief_lines(self.f, claims=[], prs=self.prs, can={"long-context"})
        self.assertEqual(len(lines), 1)
        self.assertIn("unknown: recovery sensor failed (ValueError: snapshot not fresh", lines[0])
        self.assertEqual(self.observe.call_count, 2 + 1 + p.SNAPSHOT_REFRESHES)
        # Other failures are not retried.
        self.observe.reset_mock()
        self.observe.return_value = ([], ["PR discovery unavailable"], False)
        self.assertIn("(ValueError)", p.brief_lines(self.f, claims=[], prs=self.prs)[0])
        self.assertEqual(self.observe.call_count, 1)
        # Admission never re-senses: the strict single-snapshot check is unchanged.
        self.observe.return_value = ([], [], True)
        self.f.read_open_prs = Mock(side_effect=[(self.prs, None), (moved, None)])
        self.assertIsNone(self.swarm.sense_recovery("long-context")[0])


if __name__ == "__main__":
    unittest.main()


class ParkedConsolidationProjectionTests(unittest.TestCase):
    def test_phase_and_lineage_guards(self):
        h = "a" * 40
        base = {
            "purpose": "consolidation",
            "phase": "parked",
            "pr": 7,
            "base": h,
            "holder": "producer",
            "live": True,
        }
        cases = [
            ({}, True, "eligible"),
            ({"phase": None}, True, "held"),
            ({"phase": "integration", "expires": "2999-01-01T00:00:00+00:00"}, True, "held"),
            ({"phase": "integration", "expires": "2000-01-01T00:00:00+00:00"}, True, "eligible"),
            ({"phase": "integration", "expires": "bad"}, True, "unknown"),
            ({"_malformed": "bad"}, True, "blocked"),
            ({"pr": 8}, True, "blocked"),
            ({"phase": None, "live": False, "terminal": h, "pr": 8}, True, "blocked"),
            ({}, False, "blocked"),
            ({}, None, "unknown"),
        ]
        for status in ("idea", "blocked"):
            for change, ancestry, expected in cases:
                with self.subTest(status=status, change=change, ancestry=ancestry):
                    action = p.integration_action(
                        7,
                        h,
                        "c",
                        claims={"c": {"id": "c", "status": status}},
                        all_holds={"c": ("tip", {**base, **change})},
                        live=_live,
                        shape=True,
                        card={"id": "c", "status": status},
                        ancestry={(h, h): ancestry},
                    )
                    self.assertEqual(action.state, expected)


class InvestigationIntegrationTests(unittest.TestCase):
    """A `Claim: PROGRAMME--SLUG` PR is projected by its lease and its reacquisition route."""

    H = "c" * 40
    B = "b" * 40
    ID = "prog--slug"
    claims = {
        "prog": {
            "id": "prog",
            "status": "open",
            "programme": True,
            "needs": ["shell"],
            "investigation_roots": ["research/probes/"],
            "shared_paths": ["frontier/atlas/products/"],
        },
        "other": {
            "id": "other",
            "status": "open",
            "programme": True,
            "investigation_roots": ["research/other/"],
        },
        "plain": {"id": "plain", "status": "open"},
    }

    def lease(self, **change):
        base = {
            "id": self.ID,
            "holder": "codex",
            "released": True,
            "base": self.B,
            "owned_paths": ["research/probes/slug/", "frontier/atlas/products/x.md"],
            "mechanisms": ["m-one", "m-two"],
            "programmes": ["prog"],
            "question": "Does  it\nwork's?",
            "checkpoint": "research/slug",
        }
        base.update(change)
        return base

    def act(
        self,
        holds=None,
        header=None,
        claims=None,
        dead=frozenset(),
        ancestry=True,
        can=None,
        conflicts=None,
    ):
        holds = {self.ID: ("tip", self.lease())} if holds is None else holds
        return p.integration_action(
            9,
            self.H,
            header or self.ID,
            claims=claims or self.claims,
            all_holds=holds,
            live=lambda v: not (v.get("released") or v.get("expired")),
            can=can,
            ancestry={(self.B, self.H): ancestry},
            conflicts=conflicts,
            dead_ends=dead,
        )

    def test_released_investigation_is_eligible_with_exact_reacquisition(self):
        a = self.act()
        self.assertEqual(a.state, "eligible", a.reason)
        self.assertIn(
            "frontier.py claim prog --investigation slug --mechanism m-one "
            "--mechanism m-two --path frontier/atlas/products/x.md",
            a.reason,
        )
        self.assertIn(
            "--question 'Does it work'\"'\"'s?' --checkpoint research/slug --by AGENT", a.reason
        )
        self.assertNotIn("--path research/probes/slug/", a.reason)
        self.assertIn(f"PR #9 at {self.H}", a.reason)
        a = self.act(holds={self.ID: ("tip", self.lease(programmes=["prog", "other"]))})
        self.assertIn("--across other", a.reason)

    def test_released_investigation_pr_stays_a_stranded_root(self):
        pr = {"number": 9, "head": {"sha": self.H}, "body": f"Claim: {self.ID}\n"}
        holds = {self.ID: ("tip", self.lease())}
        live = lambda v: not v.get("released")  # noqa: E731
        sig = p.structural_signals(
            [pr], self.claims, holds, live, ancestry={(self.B, self.H): True}, dead_ends=frozenset()
        )
        self.assertEqual([s.key for s in sig], [f"admission-deadlock:9:{self.H}"])
        out = p.sensed_frontier(
            [],
            claims=self.claims,
            all_holds=holds,
            live=live,
            prs=[pr],
            ancestry={(self.B, self.H): True},
            dead_ends=frozenset(),
        )
        self.assertIn(f"integration:9:{self.H}", out["eligible"])
        held = {self.ID: ("tip", self.lease(released=False))}
        self.assertEqual(
            p.structural_signals(
                [pr],
                self.claims,
                held,
                live,
                ancestry={(self.B, self.H): True},
                dead_ends=frozenset(),
            ),
            [],
        )

    def test_live_lease_is_held(self):
        a = self.act(holds={self.ID: ("tip", self.lease(released=False))})
        self.assertEqual((a.state, a.reason), ("held", f"investigation {self.ID} held by codex"))

    def test_terminal_verdicts_block(self):
        self.assertEqual(self.act(dead={self.ID}).state, "blocked")
        tomb = {
            self.ID: ("tip", self.lease()),
            "prog--older": ("t2", {"mechanisms": ["m-two"], "released": True}),
        }
        a = self.act(holds=tomb, dead={"prog--older"})
        self.assertEqual(a.state, "blocked")
        self.assertIn("m-two", a.reason)
        # As claim_investigation, only a well-formed investigation id's verdict binds a mechanism.
        odd = {self.ID: ("tip", self.lease()), "prog-older": ("t2", {"mechanisms": ["m-two"]})}
        self.assertEqual(self.act(holds=odd, dead={"prog-older"}).state, "eligible")

    def test_unobserved_state_is_unknown_never_eligible(self):
        saved = p.OBSERVED_DEAD_ENDS
        try:
            p.OBSERVED_DEAD_ENDS = None
            self.assertEqual(self.act(dead=None).state, "unknown")
        finally:
            p.OBSERVED_DEAD_ENDS = saved
        # Reacquisition applies no producer-base ancestry test (a re-acquired lease's base is
        # master at re-acquisition), so neither unobserved nor failed ancestry changes the action.
        self.assertEqual(self.act(ancestry=None).state, "eligible")
        self.assertEqual(self.act(ancestry=False).state, "eligible")

    def test_non_programme_or_closed_programme_still_blocks(self):
        for header in (
            "plain--slug",
            "absent--slug",
            "prog--",
            "prog--Bad_Slug",
            "prog--a--b",
            "prog--" + "x" * 41,
        ):
            a = self.act(header=header)
            self.assertEqual(a.state, "blocked", header)
            self.assertIn("not on master", a.reason)
        closed = {**self.claims, "prog": {**self.claims["prog"], "status": "blocked"}}
        self.assertEqual(self.act(claims=closed).state, "blocked")
        owner = {**self.claims, "prog": {**self.claims["prog"], "needs_louis": "x"}}
        self.assertEqual(self.act(claims=owner).state, "external")
        self.assertEqual(self.act(can=["rust"]).state, "external")
        self.assertEqual(self.act(can=["shell"]).state, "eligible")

    def test_damaged_or_absent_lease_and_live_conflict(self):
        absent = self.act(holds={})
        self.assertEqual(absent.state, "eligible", absent.reason)
        self.assertIn("claim prog --investigation slug --mechanism MECHANISM", absent.reason)
        expired = self.act(holds={self.ID: ("tip", self.lease(released=False, expired=True))})
        self.assertEqual(expired.state, "eligible")
        self.assertEqual(self.act(holds={self.ID: ("tip", {"_malformed": "x"})}).state, "blocked")
        self.assertEqual(
            self.act(holds={self.ID: ("tip", self.lease(mechanisms=[]))}).state, "blocked"
        )
        hit = self.act(
            conflicts=lambda cid, paths, mechs, holds: [("prog--z", "gemini", ["m-one"])]
        )
        self.assertEqual(hit.state, "held")
        self.assertIn("prog--z", hit.reason)
