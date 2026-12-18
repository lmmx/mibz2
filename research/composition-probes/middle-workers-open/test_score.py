"""Exercise the exact registered grid on synthetic rows, without a decoder run."""

import hashlib
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

import score

PLAN = score.PLAN
PIN = PLAN["roles"]["candidate"]
EAGER, OPEN, SHIPPED = PLAN["measure"]["arms"]
ATTEMPT = f"{score.RECIPE}/20261215T000000Z-{PIN[:12]}"
DIGEST = score.cooperative.registration_digest(PLAN)
IDENTITY = {"pin": PIN, "registration": DIGEST, "host": "louis-3xs"}


def batch(i):
    machine = {
        "host": "louis-3xs",
        "machine": "x86_64",
        "affinity": list(range(20)),
        "executables": {PLAN["measure"]["ab"]: "b" * 64},
        "files": PLAN["measure"]["files"],
        "env": {
            "cpus_allowed": list(range(20)),
            "cores": 10,
            "core_cpus": [f"{i},{i + 10}" for i in range(10)],
            "cpu_quota": {"state": "unlimited", "cpus": None},
        },
    }
    samples = []
    rounds = score.coop_measure.batch_rounds(PLAN, i)
    for r, f, t, arm, pos in score.coop_measure.expected_cells(PLAN, rounds):
        factor = 0.8 if arm == OPEN and Path(f).stem == "wikidata" else 1.0
        samples.append(
            {
                "round": r,
                "file": f,
                "threads": t,
                "arm": arm,
                "position": pos,
                "wall": factor * (r + 1),
                "cpu": r + 1,
                "rss_kb": 2048,
                "hash": score.HASHES[Path(f).stem],
                "termination": "success",
                "err": "",
            }
        )
    return {
        "samples": samples,
        "machine": machine,
        "index": i,
        "identity": IDENTITY,
        "effort_seconds": 60,
    }


class Screen(unittest.TestCase):
    def setUp(self):
        self.batches = [batch(i) for i in range(PLAN["batches"])]

    def test_grid_and_summary(self):
        score.cooperative.validate(PLAN)
        summary = score.score(self.batches)
        self.assertEqual(len(summary["cells"]), 28)
        self.assertTrue(summary["pinned_5_wikidata_gain_vs_both"])
        self.assertEqual(summary["fixed_count_primary_tradeoff"][0], "none")
        for cell in summary["cells"]:
            self.assertEqual(cell["n"], 18)
            self.assertAlmostEqual(cell["open_over_eager"]["rss"]["base_median"], 2)
            if cell["corpus"] == "wikidata":
                self.assertAlmostEqual(cell["open_over_shipped"]["throughput"]["lo"], 1.25)

    def test_guard_and_public_arm_are_independent(self):
        for b in self.batches:
            for s in b["samples"]:
                if s["threads"] == 5 and s["arm"] == SHIPPED and "wikidata" in s["file"]:
                    s["wall"] *= 0.7
        summary = score.score(self.batches)
        self.assertFalse(summary["pinned_5_wikidata_gain_vs_both"])
        self.assertEqual(summary["pinned_5_primary_tradeoff"][0], "owner")
        self.assertEqual(summary["fixed_count_primary_tradeoff"][0], "none")

    def test_incomplete_and_quota(self):
        with self.assertRaises(ValueError):
            score.score(self.batches[:-1])
        for b in self.batches:
            b["machine"]["env"]["cpu_quota"]["state"] = "limited"
        with self.assertRaisesRegex(ValueError, "quota"):
            score.score(self.batches)

    def test_consistently_wrong_bytes(self):
        for b in self.batches:
            for s in b["samples"]:
                s["hash"] = "0" * 16
        with self.assertRaisesRegex(ValueError, "hash"):
            score.score(self.batches)

    def test_bundle_and_receipt(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp) / "bundle"
            directory.mkdir()
            for name, obj in [
                ("plan.json", PLAN),
                ("identity.json", IDENTITY),
                ("completeness.json", score.cooperative.completeness(ATTEMPT, DIGEST, 2, 3)),
            ]:
                (directory / name).write_text(json.dumps(obj))
            for i, b in enumerate(self.batches):
                row = directory / f"batch-{i:04d}.json"
                row.write_text(json.dumps(b))
                row.with_suffix(".sha256").write_text(hashlib.sha256(row.read_bytes()).hexdigest())
            path = Path(tmp) / "fixture.tar.gz"
            with tarfile.open(path, mode="w:gz") as tf:
                tf.add(directory, arcname="fixture")
            receipt = {
                "attempt": ATTEMPT,
                "head": PIN,
                "roles": PLAN["roles"],
                "registration": DIGEST,
                "event": "evidence",
                "completeness": "final",
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            }
            self.assertTrue(score.read_bundle(path, PIN, receipt)["pinned_5_wikidata_gain_vs_both"])
            receipt["sha256"] = "f" * 64
            with self.assertRaisesRegex(ValueError, "digest"):
                score.read_bundle(path, PIN, receipt)


if __name__ == "__main__":
    unittest.main()
