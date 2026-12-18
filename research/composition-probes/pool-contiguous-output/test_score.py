"""Synthetic cases for the frozen direct-placement comparison."""

import json
from pathlib import Path
import tempfile
import unittest

import score

cp = score.cooperative
cm = cp.measure_module()
PIN = "b" * 40


class Screen(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.plan = json.loads(score.RECIPE.read_text())
        cp.validate(self.plan)
        digest = cp.registration_digest(self.plan)
        identity = {"registration": digest, "pin": PIN}
        n = self.plan["batches"]
        cp.save(self.root / "plan.json", self.plan, sort_keys=False)
        cp.save(self.root / "identity.json", identity)
        cp.save(self.root / "roles.json", self.plan["roles"])
        cp.save(self.root / "completeness.json", cp.completeness(score.RECIPE.stem + "/test", digest, n - 1, n))
        self.batches = []
        for i in range(n):
            samples = []
            for cell in cm.expected_cells(self.plan, cm.batch_rounds(self.plan, i)):
                _, path, _, arm, _ = cell
                api = 0.040 if arm == score.CAND else 0.050
                rec = dict(api_s=api, read_s=0.001, verify_s=0.003, wall=api + 0.005,
                           cpu=0.3, rss_kb=200000, hash=score.OUTPUT[Path(path).stem][1],
                           termination="success")
                samples.append(cm.sample_of(rec, cell))
            machine = dict(
                machine="x86_64", affinity=list(range(20)),
                env=dict(cpus=20, cores=10, cpus_allowed=list(range(20)), cpu_quota={"state": "unlimited"}),
                files=self.plan["measure"]["files"], executables={self.plan["measure"]["ab"]: "a" * 64},
            )
            self.batches.append(dict(index=i, samples=samples, machine=machine, identity=identity,
                                     effort_seconds=50))

    def score(self, pin=PIN):
        for batch in self.batches:
            path = self.root / f"batch-{batch['index']:04d}.json"
            path.write_text(json.dumps(batch))
            path.with_suffix(".sha256").write_text(cp.digest(path.read_bytes()))
        return score.decision(score.read(self.root, pin))[0]

    def change(self, name, ratio, t=None):
        for b in self.batches:
            for s in b["samples"]:
                if Path(s["file"]).stem == name and s["arm"] == score.CAND and (t is None or t == s["threads"]):
                    s["api_s"] = 0.050 * ratio
                    s["wall"] = s["api_s"] + 0.005

    def test_win_and_weighted_text_tradeoff(self):
        self.assertEqual(self.score(), "ADVANCE")
        self.change("text", 1.02)
        self.assertEqual(self.score(), "ADVANCE")
        self.change("text-x8", 1.12)
        self.assertEqual(self.score(), "REDESIGN")

    def test_selected_cell_is_binding(self):
        self.change("wikidata", 1, 10)
        self.assertEqual(self.score(), "UNRESOLVED")
        self.change("wikidata", 1.02, 10)
        self.assertEqual(self.score(), "SLOWER")

    def test_wall_guard(self):
        for batch in self.batches:
            for s in batch["samples"]:
                if Path(s["file"]).stem == "wikidata" and s["arm"] == score.CAND:
                    s["wall"] = 0.080
        self.assertEqual(self.score(), "REDESIGN")

    def test_secondary_and_memory_guards(self):
        self.change("random", 1.09)
        self.assertEqual(self.score(), "REDESIGN")
        self.change("random", 0.9)
        for b in self.batches:
            for s in b["samples"]:
                if s["arm"] == score.CAND:
                    s["rss_kb"] = 300000
        self.assertEqual(self.score(), "REDESIGN")

    def test_corrupt_and_nonfinite_measurements(self):
        s = self.batches[0]["samples"][0]
        for key, value in (("rss_kb", 0), ("api_s", float("nan")), ("verify_s", 2), ("read_s", None)):
            with self.subTest(key=key):
                old = s[key]
                s[key] = value
                with self.assertRaises(ValueError):
                    self.score()
                s[key] = old

    def test_wrong_hash_even_when_both_arms_agree(self):
        for batch in self.batches:
            for s in batch["samples"]:
                s["hash"] = "a" * 16
        with self.assertRaisesRegex(ValueError, "hash"):
            self.score()

    def test_pin_and_batch_bounds(self):
        with self.assertRaisesRegex(ValueError, "dispatch"):
            self.score("d" * 40)
        self.batches[0]["effort_seconds"] = self.plan["batch_seconds"] + 1
        with self.assertRaisesRegex(ValueError, "overran"):
            self.score()

    def test_wrong_environment_and_roles(self):
        for b in self.batches:
            b["machine"]["env"]["cpu_quota"]["state"] = "limited"
        with self.assertRaisesRegex(ValueError, "quota"):
            self.score()
        (self.root / "roles.json").write_text("{}")
        with self.assertRaisesRegex(ValueError, "roles"):
            self.score()

    def test_incomplete_grid(self):
        self.batches.pop()
        with self.assertRaisesRegex(ValueError, "incomplete"):
            self.score()


if __name__ == "__main__":
    unittest.main()
