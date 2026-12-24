"""bench/settle_policy.py and the recipes that read it."""

import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import settle_policy as sp  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]


def policy(pinned=2, unpinned=2, pinned_at=None, unpinned_at=None):
    return {
        "verdict": None,
        "families": {
            "pinned": {"settle": pinned, "settle_at": pinned_at or {}},
            "unpinned": {"settle": unpinned, "settle_at": unpinned_at or {}},
        },
    }


class SettlePolicy(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = Path(self.tmp.name)
        self.gated = self.d / "ab-new"
        self.gated.write_bytes(b"\0usage\0" + sp.GATE_MARKER + b"\0")
        self.old = self.d / "ab-old"
        self.old.write_bytes(b"\0--settle\0--prespin-ms\0")

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_committed_policy_is_valid(self):
        sp.load()

    def test_an_old_driver_gets_nothing_and_keeps_its_default(self):
        p = policy(0, 0)
        self.assertEqual(sp.ab_args(p, "pinned", self.old, None), [])
        self.assertFalse(sp.settle_free(p, "unpinned", self.old, None))
        self.assertIn("no windowed gate", sp.describe(p, "pinned", self.old, None))

    def test_a_gated_driver_gets_the_family_and_only_its_threads_pauses(self):
        p = policy(0, 0, unpinned_at={"20": 2, "1": 2})
        self.assertEqual(sp.ab_args(p, "pinned", self.gated, [1, 4]), ["--settle", "0"])
        self.assertEqual(
            sp.ab_args(p, "unpinned", self.gated, None),
            ["--settle", "0", "--settle-at", "1=2,20=2"],
        )
        self.assertEqual(
            sp.ab_args(p, "unpinned", self.gated, [10, 20]),
            ["--settle", "0", "--settle-at", "20=2"],
        )
        self.assertFalse(sp.settle_free(p, "unpinned", self.gated, [10, 20]))
        self.assertTrue(sp.settle_free(p, "unpinned", self.gated, [10, 12]))
        self.assertTrue(sp.settle_free(p, "pinned", self.gated, None))

    def test_the_current_settle_two_is_passed_explicitly_and_changes_nothing(self):
        p = policy()
        self.assertEqual(sp.ab_args(p, "pinned", self.gated, None), ["--settle", "2"])
        self.assertFalse(sp.settle_free(p, "pinned", self.gated, None))

    def test_refuses_gaps_inside_the_clock_ramp_and_malformed_policies(self):
        for bad in (
            policy(0.2),
            policy(0, 0, pinned_at={"10": 1}),
            policy(-1),
            policy("2"),
            policy(0, 0, pinned_at={"x": 2}),
            {"families": {"pinned": {"settle": 0}}},
        ):
            with self.assertRaises(sp.PolicyError, msg=bad):
                sp.validate(bad)

    def test_cli(self):
        f = self.d / "p.json"
        f.write_text(json.dumps(policy(0, 0, unpinned_at={"20": 2})))
        out = subprocess.run(
            [
                sys.executable,
                str(ROOT / "bench/settle_policy.py"),
                "args",
                "--policy",
                str(f),
                "--driver",
                str(self.gated),
                "--family",
                "unpinned",
                "--threads",
                "10,20",
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.split()
        self.assertEqual(out, ["--settle", "0", "--settle-at", "20=2"])


class RecipesReadThePolicy(unittest.TestCase):
    """Every recipe the release runs takes its settle from the policy (task: switch the
    preflight, screen, sweep and History recipes), and none passes a fixed short gap."""

    def test_history_and_screen_recipes(self):
        text = (ROOT / ".just/bench.just").read_text()
        for recipe in (
            "bench-release-scaling",
            "bench-release-decode-parallel",
            "bench-release-in-memory",
        ):
            body = re.search(rf"^{recipe} [^\n]*:\n(.*?)(?=^\S)", text, re.M | re.S).group(1)
            self.assertIn("settle_policy.py args", body, recipe)
            self.assertIn('"${settle[@]}"', body, recipe)

    def test_preflight(self):
        src = (ROOT / "bench/release_preflight.py").read_text()
        self.assertEqual(src.count("*settle_primary,"), 1)
        self.assertEqual(src.count("*settle_secondary,"), 1)

    def test_worker_count_sweeps_after_0533(self):
        text = "".join(p.read_text() for p in sorted((ROOT / ".just").glob("*.just")))
        for m in re.finditer(r"^bench-recalibrate-(\d{4})[^\n]*:\n(.*?)(?=^\S)", text, re.M | re.S):
            if int(m.group(1)) > 533:
                self.assertIn(
                    "settle_policy.py args", m.group(2), f"bench-recalibrate-{m.group(1)}"
                )


if __name__ == "__main__":
    unittest.main()
