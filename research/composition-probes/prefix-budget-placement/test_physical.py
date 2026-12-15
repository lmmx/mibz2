"""Synthetic final-bundle checks. No measured samples."""

import contextlib
import io
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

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
        self.final = coop.completeness(score.RECIPE + "/fixture", self.identity["registration"],
                                       p["batches"] - 1, p["batches"])
        self.rows = []
        m = p["measure"]
        for b in range(p["batches"]):
            machine = dict(files=m["files"].copy(), executables={m["ab"]: "b" * 64, **m["builds"]},
                           host="fixture", kernel="test", machine="x86_64")
            samples = []
            for r, f, t, a, pos in cm.expected_cells(p, cm.batch_rounds(p, b)):
                name = Path(f).stem
                api = 0.08 if (name, t) in (score.PRIMARY, score.X4) and a == m["arms"][1] else 0.1
                samples.append(dict(round=r, file=f, threads=t, arm=a, position=pos,
                                    termination="success", hash=score.EXPECT[name], cpu=0.25,
                                    wall=api + 0.02, read_s=0.003, api_s=api, verify_s=0.01,
                                    rss_kb=100 * 1024))
            self.rows.append(dict(index=b, identity=self.identity, effort_seconds=3,
                                  machine=machine, samples=samples))

    def run_score(self):
        for name, record in (("identity", self.identity), ("plan", self.plan),
                             ("roles", self.plan["roles"]), ("completeness", self.final)):
            (self.path / f"{name}.json").write_text(json.dumps(record))
        for b, row in enumerate(self.rows):
            data = json.dumps(row).encode()
            path = self.path / f"batch-{b:04d}.json"
            path.write_bytes(data)
            path.with_suffix(".sha256").write_text(hashlib.sha256(data).hexdigest())
        return score.verify(self.path, self.plan, self.pin)

    def original(self):
        return {k: v for k, v in self.run_score().items() if k[0] != score.X4[0]}

    def test_four_copy_decision_is_separate(self):
        out = self.run_score()
        self.assertEqual(len(out), 15)
        self.assertEqual(out[score.X4]["api_s"]["wins"], 16)
        self.assertAlmostEqual(out[score.X4]["api_s"]["saved"], 0.02)
        self.assertEqual(out[score.X4]["peak_cand"], 100)
        def report():
            with contextlib.redirect_stdout(io.StringIO()) as log:
                score.report(out)
            return log.getvalue()
        self.assertIn("8.388→10.485", report())
        self.assertIn("JOINT SCREEN-PASS", report())
        out[score.X4] = out["wikidata-x4", 4]
        self.assertEqual(score.sizes(out)["wikidata-x4"][0], ["NO-WALL-GAIN", "NOT-ESTABLISHED"])
        self.assertEqual(score.sizes(out)["wikidata"][0], ["SCREEN-PASS"])
        self.assertIn("JOINT HOLD", report())
        out[score.X4] = out[score.PRIMARY]
        out[score.PRIMARY] = out["wikidata", 4]
        self.assertEqual(score.sizes(out)["wikidata-x4"][0], ["SCREEN-PASS"])
        self.assertIn("JOINT HOLD", report())
        out["text-x8", 20]["wall"].update(point=1.07, lo=1.01, hi=1.14)
        self.assertTrue(all("OWNER" in d for d, _ in score.sizes(out).values()))
        out.pop(score.X4)
        with self.assertRaises(ValueError):
            score.sizes(out)

    def test_wrong_scale_and_descriptor(self):
        for b, row in enumerate(self.rows):
            for sample in row["samples"]:
                if Path(sample["file"]).stem == score.X4[0]:
                    sample["hash"] = score.EXPECT["wikidata"]
        with self.assertRaises(ValueError):
            self.run_score()
        for row in self.rows:
            for sample in row["samples"]:
                sample["hash"] = score.EXPECT[Path(sample["file"]).stem]
            files = row["machine"]["files"]
            files[next(f for f in files if f.endswith(".concat"))] = "a" * 64
        with self.assertRaises(ValueError):
            self.run_score()

    def test_grid_and_primary_gain(self):
        coop.validate(self.plan)
        self.assertFalse(cm.validate_measure(self.plan))
        results = self.original()
        self.assertEqual(len(results), 12)
        self.assertAlmostEqual(results[score.PRIMARY]["api_s"]["point"], 0.8)
        self.assertEqual(score.verdict(results)[0], ["SCREEN-PASS"])
        # A/A cells and a 20-thread gain cannot grant a 10-thread pass.
        results["wikidata", 20] = results[score.PRIMARY]
        results[score.PRIMARY] = results["wikidata", 4]
        self.assertEqual(score.verdict(results)[0], ["NOT-ESTABLISHED"])

    def test_invalid_samples(self):
        first = self.rows[0]["samples"][0]
        for field, bad in (("api_s", 0.0), ("api_s", float("nan")), ("verify_s", 1),
                           ("hash", "0000000000000000"), ("termination", "signal"),
                           ("cpu", -1), ("rss_kb", 0), ("position", 172)):
            with self.subTest(field=field, bad=bad):
                good, first[field] = first[field], bad
                with self.assertRaises(ValueError):
                    self.original()
                first[field] = good
        self.rows[1]["samples"].pop()
        with self.assertRaises(ValueError):
            self.original()

    def test_invalid_bundle(self):
        for item, key, value in ((self.final, "completeness", "partial"),
                                 (self.identity, "pin", "0" * 40),
                                 (self.rows[1], "effort_seconds", 1201),
                                 (self.rows[1]["machine"], "files", {})):
            with self.subTest(key=key):
                old, item[key] = item[key], value
                with self.assertRaises(ValueError):
                    self.original()
                item[key] = old

    def test_wall_and_size(self):
        results = self.original()
        results[score.PRIMARY]["wall"] = results["wikidata", 4]["wall"]
        self.assertEqual(score.verdict(results)[0], ["NO-WALL-GAIN"])
        results["text", 10].update(rss=1.20, worst=15)
        self.assertIn("WEIGH-MEMORY", score.verdict(results)[0])
        with self.assertRaises(ValueError):
            score.stats({}, ["a", "b"])

    def test_guards(self):
        for corpus, key, point, want in (
            ("text-x8", "api_s", 1.04, "SCREEN-PASS"),
            ("text-x8", "wall", 1.07, "OWNER"),
            ("wikidata", "api_s", 1.001, "OWNER"),
            ("random", "api_s", 1.051, "DEFER"),
            ("random", "wall", 1.11, "OWNER"),
        ):
            with self.subTest(corpus=corpus, key=key):
                results = self.original()
                results[corpus, 20][key].update(point=point, lo=point, hi=point)
                self.assertEqual(score.verdict(results)[0], [want])
        results = self.original()
        results["random", 4].update(rss=1.2, delta=20, worst=30)
        self.assertEqual(score.verdict(results)[0], ["SCREEN-PASS"])
        results["random", 4]["worst"] = 65
        self.assertEqual(score.verdict(results)[0], ["WEIGH-MEMORY"])


if __name__ == "__main__":
    unittest.main()
