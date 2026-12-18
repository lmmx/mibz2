"""Synthetic final-bundle unit tests for `score.py`. Zero measured workstation samples."""

import contextlib
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest

import score
from score import cm, coop


class TestCrossStageScore(unittest.TestCase):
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

    def _build_bundle(self, api_fn, wall_pad=0.02, rss_fn=None, bad_hash=None, effort=500.0):
        p = self.plan
        m = p["measure"]
        efforts = effort if isinstance(effort, (list, tuple)) else [effort] * p["batches"]
        rows = []
        for b in range(p["batches"]):
            machine = dict(
                files=m["files"].copy(),
                executables={m["ab"]: "b" * 64, **m["builds"]},
                host="fixture",
                kernel="test",
                machine="x86_64",
            )
            samples = []
            for r, f, t, a, pos in cm.expected_cells(p, cm.batch_rounds(p, b)):
                name = Path(f).stem
                short = score.arm_short(a)
                api = api_fn(name, short, r)
                rss_mib = rss_fn(name, short) if rss_fn else 250.0
                h = bad_hash if bad_hash and name == "wikidata-x4" else score.EXPECT[name]
                samples.append(
                    dict(
                        round=r,
                        file=f,
                        threads=t,
                        arm=a,
                        position=pos,
                        termination="success",
                        hash=h,
                        cpu=api * 8.0,
                        wall=api + wall_pad,
                        read_s=0.005,
                        api_s=api,
                        verify_s=0.010,
                        rss_kb=int(rss_mib * 1024),
                    )
                )
            rows.append(
                dict(
                    index=b,
                    identity=self.identity,
                    effort_seconds=efforts[b],
                    machine=machine,
                    samples=samples,
                )
            )
        for name, record in (
            ("identity", self.identity),
            ("plan", self.plan),
            ("roles", self.plan["roles"]),
            ("completeness", self.final),
        ):
            (self.path / f"{name}.json").write_text(json.dumps(record))
        for b, row in enumerate(rows):
            data = json.dumps(row).encode()
            path = self.path / f"batch-{b:04d}.json"
            path.write_bytes(data)
            path.with_suffix(".sha256").write_text(hashlib.sha256(data).hexdigest())
        return score.verify(self.path, self.plan, self.pin)

    def test_combined_screen_pass_and_interaction(self):
        # stock=0.184, direct=0.172, spell=0.175, spell-direct=0.156 on wikidata-x4
        def api_fn(name, short, r):
            jitter = 1.0 + (r % 3 - 1) * 0.002
            if name == "wikidata-x4":
                base = {"stock": 0.184, "direct": 0.172, "spell": 0.175, "spell-direct": 0.156}[short]
            elif name == "wikidata":
                base = {"stock": 0.052, "direct": 0.049, "spell": 0.050, "spell-direct": 0.046}[short]
            elif name == "text-x8":
                base = {"stock": 0.074, "direct": 0.069, "spell": 0.073, "spell-direct": 0.068}[short]
            else:
                base = 0.017
            return base * jitter

        def rss_fn(name, short):
            # Reproduce #3486's ~17 MiB text RSS increase on direct/spell-direct, 0 bloat from spell
            if name == "text":
                return 69.5 if "direct" in short else 52.3
            if name == "wikidata-x4":
                return 904.5 if "direct" in short else 887.5
            return 100.0

        res = self._build_bundle(api_fn, wall_pad=0.02, rss_fn=rss_fn)
        j = score.decide(res)
        self.assertEqual(j["verdict"], "SCREEN-PASS-COMBINED")
        # Super-additive interaction on wikidata-x4: (0.156/0.172) / (0.175/0.184) < 1
        iv = res["interaction"]["wikidata-x4", 10]["api_s"]
        self.assertLess(iv["point"], 0.96)
        self.assertLess(iv["hi"], 1.0)
        with contextlib.redirect_stdout(io.StringIO()) as buf:
            score.report(res)
        text = buf.getvalue()
        self.assertIn("FINAL VERDICT: SCREEN-PASS-COMBINED", text)
        self.assertIn("Exact paired 2x2 interaction", text)

    def test_fallback_checks_spell_alone_guards(self):
        # spell-direct regresses wikidata x1 (blocked by OWNER), while spell alone passes cleanly.
        def api_fn(name, short, r):
            if name == "wikidata-x4":
                return {"stock": 0.184, "direct": 0.172, "spell": 0.170, "spell-direct": 0.160}[short]
            if name == "wikidata":
                return {"stock": 0.052, "direct": 0.049, "spell": 0.050, "spell-direct": 0.055}[short]
            return 0.020

        res = self._build_bundle(api_fn)
        j = score.decide(res)
        self.assertIn("OWNER", j["combo_vs_direct"][0])
        self.assertEqual(j["verdict"], "SCREEN-PASS-SPELL-ALONE")

        # Now ALSO regress random on `spell` alone -> fallback MUST refuse (HOLD), never pass unguarded!
        def api_fn_bad_random(name, short, r):
            if name == "random" and short == "spell":
                return 0.025  # +25% regression on random
            return api_fn(name, short, r)

        res2 = self._build_bundle(api_fn_bad_random)
        j2 = score.decide(res2)
        self.assertIn("OWNER", j2["spell_vs_stock"][0])
        self.assertEqual(j2["verdict"], "HOLD")

    def test_strict_spell_rss_gate_blocks_bloat(self):
        def api_fn(name, short, r):
            if name == "wikidata-x4":
                return {"stock": 0.184, "direct": 0.172, "spell": 0.170, "spell-direct": 0.156}[short]
            return 0.050

        def rss_bloat(name, short):
            return 270.0 if short == "spell-direct" else 250.0  # +20 MiB > 8 MiB strict spell bound

        res = self._build_bundle(api_fn, rss_fn=rss_bloat)
        j = score.decide(res)
        self.assertIn("WEIGH-MEMORY", j["combo_vs_direct"][0])
        self.assertEqual(j["verdict"], "SCREEN-PASS-SPELL-ALONE")

    def test_wall_not_established_blocks_pass(self):
        # Tiny API win masked by large wall noise -> neither passes
        def api_fn(name, short, r):
            return 0.180 if r % 2 == 0 else 0.181

        res = self._build_bundle(api_fn)
        j = score.decide(res)
        self.assertEqual(j["verdict"], "HOLD")
        self.assertIn("NOT-ESTABLISHED-API", j["combo_vs_direct"][0])
        self.assertIn("NOT-ESTABLISHED-WALL", j["combo_vs_direct"][0])

    def test_rejects_bad_hash_and_overrun(self):
        api_fn = lambda name, short, r: 0.100  # noqa: E731
        with self.assertRaisesRegex(ValueError, "wrong bytes"):
            self._build_bundle(api_fn, bad_hash="0000000000000000")
        with self.assertRaisesRegex(ValueError, "batch overrun"):
            self._build_bundle(api_fn, effort=[self.plan["batch_seconds"] + 1, 500.0])
        with self.assertRaisesRegex(ValueError, "cumulative budget exceeded"):
            self._build_bundle(api_fn, effort=self.plan["batch_seconds"] + 1)

    def test_rejects_impossible_timing_sum(self):
        api_fn = lambda name, short, r: 0.100  # noqa: E731
        with self.assertRaisesRegex(ValueError, "impossible timing"):
            self._build_bundle(api_fn, wall_pad=0.005)  # read(0.005) + verify(0.010) > 0.005


if __name__ == "__main__":
    unittest.main()
