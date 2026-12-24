"""Frozen fixtures for the convergence-pressure sensor (claim convergence-pressure).

The fixtures in frontier/convergence/ were committed before frontier/tools/convergence.py
existed. They drive the pure `sense()` core; the live adapter is exercised read-only.
"""

from __future__ import annotations

import copy
import importlib.util
import json
import pathlib
import re
import sys
import unittest

REPO_ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC = REPO_ROOT / "frontier" / "tools" / "convergence.py"
FIXTURES = REPO_ROOT / "frontier" / "convergence"


def load_module():
    spec = importlib.util.spec_from_file_location("convergence", SRC)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["convergence"] = mod
    spec.loader.exec_module(mod)
    return mod


def cases(name):
    return json.loads((FIXTURES / name).read_text(encoding="utf-8"))["cases"]


class FixtureCases(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.conv = load_module()

    def check_case(self, case):
        out = self.conv.sense(case["chains"], case["env"])
        by_id = {c["id"]: c for c in out["chains"]}
        exp = case["expect"]
        for cid, want in exp.get("chains", {}).items():
            with self.subTest(case=case["name"], chain=cid):
                self.assertIn(cid, by_id)
                got = by_id[cid]
                for key in (
                    "state",
                    "pressure",
                    "accepted",
                    "verdict",
                    "next_kind",
                    "required_open",
                ):
                    if key in want:
                        self.assertEqual(got[key], want[key], f"{key}: {got}")
                if "opportunities" in want:
                    self.assertEqual(sorted(got["opportunities"]), sorted(want["opportunities"]))
                text = " | ".join(got["reasons"])
                for frag in want.get("reasons_include", []):
                    self.assertIn(frag, text, got)
                nxt = (got.get("next") or "").lower()
                for frag in want.get("next_excludes", []):
                    self.assertNotIn(frag, nxt, got)
        if "order" in exp:
            self.assertEqual([c["id"] for c in out["chains"]], exp["order"], case["name"])
        if "duplicates" in exp:
            self.assertEqual(out["duplicates"], exp["duplicates"], case["name"])
        if "owner_decisions" in exp:
            self.assertEqual(len(out["owner_decisions"]), exp["owner_decisions"], case["name"])

    def test_fixtures(self):
        for case in cases("fixtures.json"):
            self.check_case(case)

    def test_replays(self):
        for case in cases("replay.json"):
            self.check_case(case)

    def test_clause_coverage(self):
        seen = {c["clause"] for c in cases("fixtures.json")}
        self.assertEqual(seen, set(range(1, 8)))


class Invariants(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.conv = load_module()

    def test_pure_and_deterministic(self):
        for case in cases("fixtures.json") + cases("replay.json"):
            chains = copy.deepcopy(case["chains"])
            env = copy.deepcopy(case["env"])
            a = self.conv.sense(chains, env)
            self.assertEqual(chains, case["chains"], "sense() mutated its chains")
            self.assertEqual(env, case["env"], "sense() mutated its env")
            b = self.conv.sense(list(reversed(copy.deepcopy(case["chains"]))), env)
            if not case["expect"].get("duplicates"):
                self.assertEqual(a, b, f"order-dependent output in {case['name']}")

    def test_never_grants_acceptance(self):
        """accepted is copied from the record, never derived from pressure or clause counts."""
        for case in cases("fixtures.json") + cases("replay.json"):
            out = self.conv.sense(case["chains"], case["env"])
            want = {c["id"]: bool(c.get("accepted")) for c in case["chains"]}
            for c in out["chains"]:
                self.assertEqual(c["accepted"], want[c["id"]], case["name"])

    def test_owner_gate_never_pressures(self):
        for case in cases("fixtures.json") + cases("replay.json"):
            out = self.conv.sense(case["chains"], case["env"])
            for c in out["chains"]:
                if c["state"] in (
                    "owner-gate",
                    "dispositioned",
                    "unknown",
                    "held",
                    "moving",
                    "capability-blocked",
                    "immature",
                ):
                    self.assertFalse(c["pressure"], (case["name"], c))

    def test_source_writes_nothing(self):
        """The sensor is read-only: no file writes, pushes, dispatches or claim edits."""
        src = SRC.read_text(encoding="utf-8")
        for pat in (
            r"write_text\(",
            r"open\([^)]*['\"][wa]",
            r"\bpush\b",
            r"\bdispatch\b\s*\(",
            r"update-ref",
            r"commit-tree",
            r"gh\s+api\s+-X\s+(POST|PATCH|PUT|DELETE)",
        ):
            self.assertIsNone(re.search(pat, src), pat)

    def test_format_lines(self):
        case = cases("fixtures.json")[4]
        out = self.conv.sense(case["chains"], case["env"])
        lines = self.conv.format_lines(out)
        self.assertTrue(lines and all(line.startswith("- ") for line in lines))
        self.assertTrue(any("**M**" in line for line in lines))


class ReviewRegressionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.conv = load_module()

    def test_passed_over_excludes_own_claim_and_keeps_string_compat(self):
        chain = {
            "id": "chain-a",
            "kind": "release",
            "result": {"kind": "evidence-returned", "at": "2026-11-28T06:00:00Z"},
            "accepted": False,
            "obligations": [],
            "pins": [],
            "next": {
                "action": "read the bundle",
                "kind": "readback",
                "eligible_since": "2026-11-28T07:00:00Z",
                "needs": ["shell"],
            },
            "history": "complete",
        }
        env_self_only = {
            "now": "2026-11-28T12:00:00Z",
            "quiet": False,
            "can": ["shell"],
            "acquisitions": [{"claim": "chain-a", "at": "2026-11-28T08:00:00Z"}],
        }
        out = self.conv.sense([chain], env_self_only)
        self.assertFalse(out["chains"][0]["pressure"])

        env_mixed = {
            "now": "2026-11-28T12:00:00Z",
            "quiet": False,
            "can": ["shell"],
            "acquisitions": [
                {"claim": "chain-a", "at": "2026-11-28T08:00:00Z"},
                {"claim": "other-claim", "at": "2026-11-28T09:00:00Z"},
                "2026-11-28T10:00:00Z",
            ],
        }
        out2 = self.conv.sense([chain], env_mixed)
        self.assertTrue(out2["chains"][0]["pressure"])
        self.assertTrue(
            any("passed over by 2 acquisitions" in r for r in out2["chains"][0]["reasons"])
        )

    def test_acquisitions_fails_closed_when_holds_exist_but_refs_missing(self):
        class FakeFrontier:
            def git(self, *args):
                return 0, ""

        self.assertIsNone(self.conv._acquisitions(FakeFrontier(), has_holds=True))
        self.assertEqual(self.conv._acquisitions(FakeFrontier(), has_holds=False), [])

    def test_release_chain_includes_post_tag_recipes(self):
        class FakeFrontier:
            def _read_delta_records(self):
                return []

            def _inspect_recipe_evidence(self, recipe, pin, queue_state):
                return {"matched": [{"ev_commit": "abcdef1234567890" + "0" * 24}]}

            def _delta_disposes_bundle(self, deltas, b):
                return None

            def git(self, *args):
                return 0, "2026-11-29T00:10:43+00:00"

        claim = {"id": "release-0-5-19", "needs": ["shell"]}
        qs = {"ready_tags": {"bench-release-scaling": "d7f1e388" + "0" * 32}}
        rec = self.conv._release_chain(FakeFrontier(), claim, qs, {}, "complete")
        self.assertEqual(rec["result"]["kind"], "evidence-returned")
        self.assertIn("bench-release-scaling", rec["next"]["action"])


if __name__ == "__main__":
    unittest.main()
