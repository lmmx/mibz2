"""Hermetic tests for frontier/tools/release_scope.py (the release swarm scope projection).

Frozen fixtures per the release-swarm-scope stop test: matched snapshots of a current release
with an unread returned preflight, pending integration, a necessary regression repair,
independent eligible preparation, held dependencies, externally pending evidence, unknown or
stale inputs and a complete release. No live state, hold, launch or network is touched.
"""

from __future__ import annotations

import pathlib
import sys
import unittest
from unittest import mock

TOOLS = pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"
sys.path.insert(0, str(TOOLS))

import pressure_relief as pr  # noqa: E402
import release_scope as rs  # noqa: E402
import swarm  # noqa: E402

HEAD = "c" * 40
BASE = "d" * 40


def live(lease):
    return lease.get("live", True)


def card(cid, status="open", kind="build", **kw):
    return {
        "id": cid,
        "status": status,
        "kind": kind,
        "needs": ["shell"],
        "needs_louis": "",
        "owned_paths": [],
        "mechanisms": [],
        **kw,
    }


def release(cid="release-0-6-0", status="open", deps=(), **kw):
    return card(cid, status=status, kind="ops", depends_on=list(deps), **kw)


def item(rid, stage, action="", blockers=()):
    return {
        "id": rid,
        "stage": stage,
        "completion_stage": stage,
        "action": action,
        "blockers": list(blockers),
    }


def state(*items, fail_closed=None):
    return {"items": list(items), "fail_closed": fail_closed}


def scope(
    claims, rel_state, prs=(), holds=None, can=("shell",), fresh=True, open_count=5, max_open=25
):
    return rs.release_frontier(
        pr,
        rel_state,
        claims=claims,
        all_holds=holds or {},
        live=live,
        prs=list(prs),
        can=set(can),
        fresh=fresh,
        open_count=open_count,
        max_open=max_open,
    )


def pr_row(n, cid, draft=False):
    return {"number": n, "draft": draft, "head": {"sha": HEAD}, "body": f"Claim: {cid}\n"}


class ReleaseScopeTests(unittest.TestCase):
    def test_returned_unread_preflight_offers_the_release_claim_only(self):
        claims = [release(), card("unrelated-p1", priority=1)]
        out = scope(claims, state(item("release-0-6-0", "returned-unread")))
        self.assertEqual(list(out["eligible"]), ["claim:release-0-6-0"])
        self.assertEqual(out["demand"], ["release-0-6-0"])

    def test_only_an_open_completion_recovers_admission_at_the_cap(self):
        release_id = "release-0-6-0"
        release_card = release()
        waiting = card("waiting", status="idea")
        booked_run = card("booked-run", kind="run")
        stale_review = card("stale-review", status="review")
        claims = [release_card, waiting, booked_run, stale_review]

        def eligible(stage):
            snapshot = state(item(release_id, stage))
            open_count = sum(c["status"] == "open" for c in claims)
            return scope(claims, snapshot, open_count=open_count, max_open=2)["eligible"]

        self.assertIn(f"claim:{release_id}", eligible("returned-unread"))
        release_card["depends_on"] = ["waiting"]
        self.assertNotIn("admit:waiting", eligible("blocked-on-named-gate"))

        stale_review["status"] = "done"
        self.assertNotIn("admit:waiting", eligible("blocked-on-named-gate"))

        booked_run["status"] = "done"
        self.assertIn("admit:waiting", eligible("blocked-on-named-gate"))

        waiting["status"] = "open"
        self.assertIn("claim:waiting", eligible("blocked-on-named-gate"))

    def test_downstream_release_waits_while_a_dependency_is_unmet(self):
        claims = [release(deps=["regression-repair"]), card("regression-repair", status="idea")]
        out = scope(claims, state(item("release-0-6-0", "blocked-on-named-gate")))
        self.assertEqual(list(out["eligible"]), ["admit:regression-repair"])
        self.assertNotIn("claim:release-0-6-0", out["eligible"])

    def test_independent_preparation_is_parallel_and_met_dependencies_release_the_gate(self):
        claims = [
            release(deps=["prep-a", "prep-b", "done-c"]),
            card("prep-a"),
            card("prep-b"),
            card("done-c", status="done"),
        ]
        out = scope(claims, state(item("release-0-6-0", "blocked-on-named-gate")))
        self.assertEqual(sorted(out["eligible"]), ["claim:prep-a", "claim:prep-b"])
        claims = [release(deps=["done-c"]), card("done-c", status="done")]
        out = scope(claims, state(item("release-0-6-0", "preparing")))
        self.assertEqual(list(out["eligible"]), ["claim:release-0-6-0"])

    def test_pending_integration_routes_through_take_review_once(self):
        claims = [release(deps=["fix"]), card("fix", status="review", pr=7)]
        holds = {"fix": (None, {"holder": "producer", "live": False, "base": BASE})}
        with mock.patch.dict(pr.OBSERVED_ANCESTRY, {(BASE, HEAD): True}):
            out = scope(
                claims,
                state(item("release-0-6-0", "blocked-on-named-gate")),
                prs=[pr_row(7, "fix"), pr_row(8, "elsewhere")],
                holds=holds,
            )
        key = f"integration:7:{HEAD}"
        self.assertEqual(list(out["eligible"]), [key])
        self.assertIn("take-review fix --pr 7", out["actions"][key].reason)

    def test_shared_dependency_counts_once_across_releases(self):
        claims = [
            release(deps=["shared"]),
            release("release-0-6-1", deps=["shared"]),
            card("shared"),
        ]
        out = scope(
            claims,
            state(
                item("release-0-6-0", "blocked-on-named-gate"),
                item("release-0-6-1", "blocked-on-named-gate"),
            ),
        )
        self.assertEqual(
            out["eligible"], {"claim:shared": ("release:release-0-6-0", "release:release-0-6-1")}
        )
        self.assertEqual(swarm.regulatory_bound(out["eligible"], 0, 49, 9)[0], 1)

    def test_duplicate_prs_fail_closed(self):
        claims = [release(deps=["fix"]), card("fix")]
        out = scope(
            claims,
            state(item("release-0-6-0", "blocked-on-named-gate")),
            prs=[pr_row(7, "fix"), {**pr_row(9, "fix"), "head": {"sha": "e" * 40}}],
        )
        self.assertEqual(out["eligible"], {})
        self.assertTrue(any("duplicate open PRs" in why for _, why in out["blocked"]))

    def test_held_external_and_capability_blocked_supply_nothing(self):
        claims = [
            release(deps=["held", "owner", "rust"]),
            card("held"),
            card("owner", needs_louis="decide"),
            card("rust", needs=["rust"]),
        ]
        out = scope(
            claims,
            state(item("release-0-6-0", "blocked-on-named-gate")),
            holds={"held": (None, {"holder": "x"})},
        )
        self.assertEqual(out["eligible"], {})
        self.assertEqual(len(out["blocked"]), 3)
        claims = [release(needs_louis="decide")]
        out = scope(claims, state(item("release-0-6-0", "gate-failed")))
        self.assertEqual(out["eligible"], {})

    def test_externally_pending_evidence_supplies_nothing(self):
        claims = [release()]
        for it in (
            item("release-0-6-0", "queued-exact-candidate"),
            item(
                "release-0-6-0",
                "published-awaiting-reporting",
                action="tagged v0.6.0: bench-release-scaling pinned at abcd awaiting i9 bundle",
            ),
        ):
            out = scope(claims, state(it))
            self.assertEqual(out["eligible"], {})
            self.assertTrue(any("workstation owes" in why for _, why in out["blocked"]))
        out = scope(
            claims,
            state(
                item(
                    "release-0-6-0",
                    "published-awaiting-reporting",
                    action="tagged v0.6.0: verify SHA-256 and record",
                )
            ),
        )
        self.assertEqual(list(out["eligible"]), ["claim:release-0-6-0"])

    def test_unknown_stale_and_malformed_inputs_fail_closed(self):
        claims = [release(deps=["prep"]), card("prep")]
        ok = state(item("release-0-6-0", "blocked-on-named-gate"))
        for out in (
            scope(claims, ok, fresh=False),
            scope(claims, state(item("release-0-6-0", "unknown"), fail_closed="unknown (q)")),
            scope(claims, None),
        ):
            self.assertEqual(out["eligible"], {})
            self.assertTrue(out["unavailable"])
            self.assertTrue(rs.release_report(out)[0].startswith("unavailable; launch nobody"))
        out = scope(
            claims, state(item("release-0-6-0", "unknown", blockers=["evidence unreadable"]))
        )
        self.assertEqual(out["eligible"], {})
        self.assertIn("evidence unreadable", out["blocked"][0][1])
        out = scope([release(deps=["missing"])], ok)
        self.assertEqual(out["eligible"], {})
        self.assertIn("unknown dependency", out["blocked"][0][1])
        out = scope(claims, state())  # release not rendered by release_completion_state
        self.assertEqual(out["eligible"], {})
        out = scope([release()], state(item("release-0-6-0", "preparing", blockers=["open flag"])))
        self.assertEqual(out["eligible"], {})
        out = scope(claims, ok, open_count=None)  # unknown admission count: never eligible
        self.assertEqual(sorted(out["eligible"]), ["claim:prep"])
        claims = [release(deps=["idea-dep"]), card("idea-dep", status="idea")]
        self.assertEqual(scope(claims, ok, open_count=None)["eligible"], {})
        self.assertEqual(scope(claims, ok, open_count=25, max_open=25)["eligible"], {})

    def test_complete_release_and_non_releases_launch_nobody(self):
        claims = [
            release(status="done"),
            card("release-swarm-scope", kind="build"),
            card("release-0-5-24-history", kind="write"),
            card("release-scaling-x", kind="ops"),
            card("unrelated-p1", priority=1),
        ]
        out = scope(claims, state(item("release-swarm-scope", "gate-failed")))
        self.assertEqual(out["demand"], [])
        self.assertEqual(out["eligible"], {})
        self.assertEqual(
            out["excluded"], ["release-0-5-24-history", "release-scaling-x", "release-swarm-scope"]
        )
        self.assertIn("no live release: launch nobody", rs.release_report(out))

    def test_worker_scope_agrees_with_launch_projection(self):
        claims = [release(deps=["prep-a", "prep-b"]), card("prep-a"), card("prep-b")]
        st = state(item("release-0-6-0", "blocked-on-named-gate"))
        launch = scope(claims, st)
        n, _ = swarm.regulatory_bound(launch["eligible"], 0, 49, 9)
        self.assertEqual(n, 2)
        # The first peer acquires prep-a; the second peer's fresh read offers only prep-b.
        after = scope(claims, st, holds={"prep-a": (None, {"holder": "peer-1"})})
        self.assertEqual(list(after["eligible"]), ["claim:prep-b"])
        # A pending arrival consumes supply; nothing fills spare launch slots.
        self.assertEqual(swarm.regulatory_bound(launch["eligible"], 1, 49, 9)[0], 1)
        self.assertEqual(swarm.regulatory_bound(launch["eligible"], 0, 49, 9, headroom=0)[0], 0)
        self.assertEqual(swarm.regulatory_bound({}, 0, 49, 9)[0], 0)

    def test_version_shape(self):
        self.assertTrue(rs.is_version_release(release("release-0-5-24-a6a")))
        self.assertFalse(rs.is_version_release(card("release-0-5-24-history", kind="write")))
        self.assertFalse(rs.is_version_release(card("release-swarm-scope", kind="ops")))


class SwarmReleaseCommand(unittest.TestCase):
    """`swarm.py release` is the documented launcher entry; it only forwards to this module."""

    def test_forwards_flags_to_the_projection(self):
        with mock.patch.object(rs, "main", return_value=7) as main:
            with mock.patch.object(swarm, "_tool", return_value=rs):
                rc = swarm.main(
                    ["swarm.py", "release", "--arrivals", "0", "--headroom", "2", "--can", "shell"]
                )
        self.assertEqual(rc, 7)
        main.assert_called_once_with(["--arrivals", "0", "--headroom", "2", "--can", "shell"])

    def test_unknown_arrivals_refuse_through_the_command(self):
        with (
            mock.patch.object(swarm, "fetch_master", return_value=None),
            mock.patch.object(swarm, "settings", return_value=({}, [])),
            mock.patch.object(swarm, "tempo", return_value=("open", "")),
            mock.patch.object(swarm, "drained", return_value=None),
            mock.patch.object(rs, "_sense") as sense,
        ):
            rc = rs.main([])
        self.assertEqual(rc, 1)
        sense.assert_not_called()


if __name__ == "__main__":
    unittest.main()
