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
                for key in ("state", "pressure", "accepted", "verdict", "next_kind", "required_open"):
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
                if c["state"] in ("owner-gate", "dispositioned", "unknown", "held", "moving",
                                  "capability-blocked", "immature"):
                    self.assertFalse(c["pressure"], (case["name"], c))

    def test_source_writes_nothing(self):
        """The sensor is read-only: no file writes, pushes, dispatches or claim edits."""
        src = SRC.read_text(encoding="utf-8")
        for pat in (r"write_text\(", r"open\([^)]*['\"][wa]", r"\bpush\b", r"\bdispatch\b\s*\(",
                    r"update-ref", r"commit-tree", r"gh\s+api\s+-X\s+(POST|PATCH|PUT|DELETE)"):
            self.assertIsNone(re.search(pat, src), pat)

    def test_format_lines(self):
        case = cases("fixtures.json")[4]
        out = self.conv.sense(case["chains"], case["env"])
        lines = self.conv.format_lines(out)
        self.assertTrue(lines and all(line.startswith("- ") for line in lines))
        self.assertTrue(any("**M**" in line for line in lines))


if __name__ == "__main__":
    unittest.main()
