"""v0.5.42 planner, prediction freeze and probe tests. No access to a PMU."""
import json
import math
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE / "demand")]
import release_account as current
import study
import attribute
import counters
from freeze import HELD


class AccountTests(unittest.TestCase):
    def setUp(self):
        self.a = current.Account()

    def test_published_replay(self):
        r = self.a.replay()
        self.assertEqual((r["n"], r["fast"]), (8, 8))
        self.assertAlmostEqual(r["bias_pct"], -9.01762586)
        self.assertAlmostEqual(r["worst_pct"], 20.59385343)
        for c in r["cells"]:
            lo, hi = c["residual_interval_ms"]
            self.assertLess(lo, c["residual_ms"])
            self.assertGreater(hi, c["residual_ms"])

    def test_each_operation_once(self):
        registry = json.loads((HERE / "price-provenance.json").read_text())["entries"]
        migration = current.audit(self.a, registry)
        self.assertEqual(len(migration), 17)
        with self.assertRaises(ValueError):
            current.audit(self.a, registry[:-1])
        for mode, data in self.a.cal["modes"].items():
            counts = self.a.plan["files"][data["file"]]["counts"]
            base = self.a.predict(mode, counts)
            self.assertAlmostEqual(data["wall_ms"], base["wall_ms"])
            self.assertEqual(set(base["stages"]), set(data["stages"]))
            self.assertEqual(set(data["stages"]), {s for e in migration.values()
                             for s in e["cells"].get(mode, {}).get("stages", {})})
            changed = self.a.predict(mode, counts, {"spelling": 0})
            self.assertAlmostEqual(base["cpu_ms"] - changed["cpu_ms"], base["stages"]["spelling"]["user_ms"])
            self.assertEqual(base["stages"]["spelling"]["kernel_ms"], changed["stages"]["spelling"]["kernel_ms"])

    def test_refusals(self):
        c = self.a.plan["files"]["x4"]["counts"]
        for bad in ({"elim_construct": 1}, {"driver": 0}, {"spelling": -1}, {"spelling": math.nan}):
            with self.assertRaises(ValueError):
                self.a.predict("whole", c, bad)
        for opts in (["--mode", "10t_par_fused"], ["--impl", "elimination=V6"],
                     ["--delta", "steps=-1%"], ["--price-delta", "spell_settle=0.5x"]):
            result = subprocess.run([sys.executable, HERE / "plan.py", "predict", *opts], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"no applicable price", result.stderr)
        with patch.object(current, "TREE", "0" * 64), self.assertRaises(ValueError):
            current.Account()
        with patch.dict(current.PINS, {"recalibration/driver.rs": "bad"}), self.assertRaises(ValueError):
            current.Account()

    def test_disjoint_forecast(self):
        frozen = json.loads(study.PREDICTIONS.read_text())
        self.assertEqual(current.digest(study.PREDICTIONS.read_bytes()), study.FROZEN)
        hashes = {f["sha256"] for f in self.a.plan["files"].values()}
        self.assertTrue(hashes.isdisjoint(v["sha256"] for v in frozen["files"].values()))
        expected = [self.a.forecast(m, frozen["files"][k]["counts"]) | {"file": k}
                    for m in current.ROUTES for k in HELD]
        self.assertEqual(frozen["cells"], expected)


class ProbeTests(unittest.TestCase):
    def test_score_rejects_early_and_partial(self):
        # Synthetic input for the scorer only. These are not measurements.
        frozen = json.loads(study.PREDICTIONS.read_text())
        rows = [dict(mode=c["mode"], file=c["file"], round=i,
                     windows=[[10, 100000010, 100.]] * study.PLAN["calls"][c["mode"]])
                for c in frozen["cells"] for i in range(study.ROUNDS)]
        got = study.score(frozen, 9, rows)["models"]["account_ms"]
        self.assertEqual(got["n"], 8)
        self.assertEqual(got["cells"][0]["measured_interval"], [100., 100.])
        for t, bad in [(10, rows), (9, rows[1:]), (9, rows + rows[:1])]:
            with self.assertRaises(ValueError):
                study.score(frozen, t, bad)

    def test_no_virtual_machine(self):
        with self.assertRaises(ValueError):
            study.check_machine({"cpu": "Xeon"})

    def test_periods_rate_and_incomplete(self):
        class Fixture:
            exe = Path("kernel")
            libc = []
            stage_of = {1: ("lazy_induction", "cells_lazy_induce.rs", "induce_lazy")}

            def symbolise(self, addrs):
                pass

            def address(self, ip):
                return 1

        windows = [(10**9, 1001000000, 1.)]
        rows = []
        for group, events in counters.PASSES.items():
            lines = [f"kernel 3 1.000000100:  10000 {e}:u:\n    1010\n\n" for e in events]
            raw = attribute.samples("".join(lines).splitlines(), Fixture(), windows)
            row = counters.reduce_samples(raw, windows, group)
            rows.append(dict(cell="lazy-1", round=0, work={"blocks": 20}, **row))
            with self.assertRaises(ValueError):
                counters.reduce_samples(raw | {"lost": 1}, windows, group)
            with self.assertRaises(ValueError):
                counters.reduce_samples(raw | {"samples": {}}, windows, group)
        profile = counters.profile(rows, 1)["lazy-1"]
        self.assertEqual(profile["coverage"], "observed")
        target = profile["stages"]["lazy_induction"]
        self.assertEqual(target["llc_ref_per_wall_ns"]["median"], .01)
        self.assertEqual(target["instructions_per_block"]["median"], 500)
        self.assertEqual(target["stall_l2_miss_per_cycle"]["median"], 1)
        with self.assertRaises(ValueError):
            counters.profile(rows[:-1], 1)
        del rows[1]["periods"]["lazy_induction"]["llc_ref"]
        self.assertEqual(counters.profile(rows, 1)["lazy-1"]["coverage"], "insufficient")


if __name__ == "__main__":
    unittest.main()
