"""Synthetic final-bundle checks. No measured samples."""

import contextlib
import hashlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import physical as score
from physical import cm, coop


class TestScore(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        self.plan = p = json.loads(score.REG.read_text())
        self.pin = "1" * 40
        self.identity = {"registration": coop.registration_digest(p), "pin": self.pin}
        self.final = coop.completeness(
            score.RECIPE + "/fixture",
            self.identity["registration"],
            p["batches"] - 1,
            p["batches"],
        )
        self.rows = []
        m = p["measure"]
        for b in range(p["batches"]):
            machine = {
                "files": m["files"].copy(),
                "executables": {m["ab"]: "b" * 64, **m["builds"]},
                "host": "fixture",
                "kernel": "test",
                "machine": "x86_64",
                "env": {
                    "cores": 10,
                    "cpus_allowed": list(range(20)),
                    "cpu_quota": {"state": "unlimited"},
                },
            }
            samples = []
            for r, f, t, a, pos in cm.expected_cells(p, cm.batch_rounds(p, b)):
                name = Path(f).stem
                wall = 0.08 if name in score.DENSE and a == m["arms"][-1] else 0.1
                samples.append(
                    {
                        "round": r,
                        "file": f,
                        "threads": t,
                        "arm": a,
                        "position": pos,
                        "termination": "success",
                        "err": "",
                        "hash": score.EXPECT[name],
                        "cpu": wall * t,
                        "wall": wall,
                        "last_byte_s": wall - 0.001,
                        "rss_kb": 100 * 1024,
                    }
                )
            self.rows.append(
                {
                    "index": b,
                    "identity": self.identity,
                    "effort_seconds": 3,
                    "machine": machine,
                    "samples": samples,
                }
            )

    def run_score(self):
        for name, record in (
            ("identity", self.identity),
            ("plan", self.plan),
            ("roles", self.plan["roles"]),
            ("completeness", self.final),
        ):
            (self.path / f"{name}.json").write_text(json.dumps(record))
        for b, row in enumerate(self.rows):
            data = json.dumps(row).encode()
            path = self.path / f"batch-{b:04d}.json"
            path.write_bytes(data)
            path.with_suffix(".sha256").write_text(hashlib.sha256(data).hexdigest())
        return score.verify(self.path, self.plan, self.pin)

    def test_complete(self):
        coop.validate(self.plan)
        self.assertFalse(cm.validate_measure(self.plan))
        out = self.run_score()
        self.assertEqual(len(out), 3)
        self.assertTrue(all(len(grid) == 12 for grid in out.values()))
        self.assertAlmostEqual(out["stock"]["records", 1]["wall"]["point"], 0.8)
        self.assertEqual(out["stock"]["records", 4]["cpu"]["wins"], 16)
        self.assertEqual(score.verdict(out)[0], ["CONFIRM-DENSE-MECHANISM"])
        text = io.StringIO()
        with contextlib.redirect_stdout(text):
            score.report(out)
        self.assertIn("No independent primary win", text.getvalue())
        self.assertIn("DEVELOPMENT ONLY CONFIRM-DENSE-MECHANISM", text.getvalue())
        out["group-lf"].pop(("records", 10))
        with self.assertRaises(ValueError):
            score.verdict(out)

    def test_primary_and_guard(self):
        for name, t, metric, point, lo, hi, want in (
            ("wikidata", 10, "wall", 1.001, 1.0001, 1.002, "PRIMARY-LOSS"),
            ("text", 4, "wall", 1.03, 1.001, 1.06, "PRIMARY-LOSS"),
            ("random", 10, "wall", 1.051, 0.98, 1.09, "DENSE-LOSS"),
            ("records", 4, "wall", 1.01, 1.001, 1.03, "DENSE-LOSS"),
            ("text", 10, "cpu", 1.031, 1.01, 1.05, "WEIGH-CPU"),
        ):
            with self.subTest(name=name, t=t, metric=metric):
                out = self.run_score()
                out["stock"][name, t][metric].update(point=point, lo=lo, hi=hi)
                self.assertIn(want, score.verdict(out)[0])
        for role, miss in [
            ("dated16", "NO-EDGE-OVER-DATED16"),
            ("group-lf", "NO-EDGE-OVER-GROUP-LF"),
        ]:
            for point, hi, also, want in [
                (1.0, 1.1, False, True),
                (0.94, 1.1, False, False),
                (0.94, 1.1, True, True),
            ]:
                out = self.run_score()
                out[role]["records", 1]["wall"].update(point=point, hi=hi)
                if also:
                    out[role]["random", 1]["wall"].update(hi=hi)
                self.assertEqual(miss in score.verdict(out)[0], want)
        for metric, key, value in [
            ("wall", "point", 0.851),
            ("wall", "hi", 1.0),
            ("cpu", "point", 1.0),
        ]:
            out = self.run_score()
            out["stock"]["random", 1][metric][key] = value
            self.assertIn("NO-STOCK-CONFIRMATION", score.verdict(out)[0])
        for key, value in (("worst", 65), ("rss", 1.11)):
            out = self.run_score()
            out["stock"]["text", 1][key] = value
            self.assertIn("WEIGH-MEMORY", score.verdict(out)[0])
        out = self.run_score()
        out.pop("dated16")
        with self.assertRaises(ValueError):
            score.verdict(out)

    def test_invalid_samples(self):
        first = self.rows[0]["samples"][0]
        for field, bad in (
            ("last_byte_s", 0),
            ("last_byte_s", 1),
            ("last_byte_s", float("nan")),
            ("hash", "0000000000000000"),
            ("err", "unexpected"),
            ("termination", "signal"),
            ("cpu", -1),
            ("wall", -1),
            ("rss_kb", 0),
            ("position", 172),
        ):
            with self.subTest(field=field, bad=bad):
                good, first[field] = first[field], bad
                with self.assertRaises(ValueError):
                    self.run_score()
                first[field] = good
        self.rows[1]["samples"].pop()
        with self.assertRaises(ValueError):
            self.run_score()

    def test_invalid_bundle(self):
        for item, key, value in (
            (self.final, "completeness", "partial"),
            (self.identity, "pin", "0" * 40),
            (self.rows[1], "effort_seconds", 1201),
            (self.rows[1]["machine"], "files", {}),
            (self.rows[1]["machine"]["env"], "cores", 4),
            (self.rows[0]["machine"]["env"]["cpu_quota"], "state", "limited"),
        ):
            with self.subTest(key=key):
                old, item[key] = item[key], value
                with self.assertRaises(ValueError):
                    self.run_score()
                item[key] = old
        with self.assertRaises(ValueError):
            score.stats({}, ["a", "b"])


if __name__ == "__main__":
    unittest.main()
