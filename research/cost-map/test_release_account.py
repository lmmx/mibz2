"""v0.5.42 planner, prediction freeze and probe tests. No access to a PMU."""
import bz2
import gzip
import json
import math
import tempfile
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE / "demand")]
import plan
import release_account as current
import study
import readback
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

    def test_untimed_coverage_and_gate(self):
        for key, modes in self.a.census["files"].items():
            for mode, census in modes.items():
                counts = self.a.plan["files"][key]["counts"]
                for field, count in (("rows", "n"), ("blocks", "blocks")):
                    self.assertEqual(sum(census[k].get(field, 0) for k in ("built", "cells", "segmented")),
                                     counts[count])
                self.assertEqual(census["built"]["xor_blocks"], 0)
                if mode == "whole":
                    self.assertEqual(census["built"]["sealed_long"], census["edited"]["before_long"])
                self.assertEqual(bool(self.a.coverage(mode, key)["missing_price"]), key == "c02")
        header = "block bits syms records n m strips quads out".replace(" ", "\t") + "\n"
        for rows, m, excluded in ((65535, 20000, False), (100000, 27000, False), (100000, 27001, True)):
            raw = header + f"0 100000 20000 12000 {rows} {m} 150 0 {rows}".replace(" ", "\t")
            _, gate = current.input_work(raw, 20000)
            self.assertEqual(gate["rows"], rows if excluded else 0)
        for bad in (header, raw + "\n" + raw, raw.replace("27001", "-1"), raw.replace("bits", "foo")):
            with self.assertRaises(ValueError):
                current.input_work(bad, 20000)
        with self.assertRaises(ValueError):
            current.input_work(raw, 10)

    def test_native_counts_do_not_become_prices(self):
        registry = json.loads((HERE / "price-provenance.json").read_text())["entries"]
        migration = plan.migration_report(self.a, registry)
        wiring = migration["wiring band_ns"]["cells"]
        self.assertNotEqual(wiring["whole"]["edge_counts"]["bands"], wiring["stream"]["edge_counts"]["bands"])
        self.assertEqual(migration["long_visit ns (10 threads)"]["cells"]["whole"]["tag_counts"],
                         {"sealed": 6832532, "after_edit": 6832204})
        self.assertIsNone(migration["first_touch per page"]["cells"]["whole"]["fault_count"])
        self.assertFalse(any(e["legacy_price_used"] for e in migration.values()))

    def test_damaged_input_refused_before_pricing(self):
        with tempfile.TemporaryDirectory() as root:
            p = Path(root) / "bad.bz2"
            data = bz2.compress(b"checked stream" * 4000)
            broken = bytearray(data)
            broken[10] ^= 1
            for case in (broken, data + data[:30]):
                p.write_bytes(case)
                with self.assertRaises((OSError, EOFError)):
                    plan.count_input(p)

    def test_fixed_mix_is_conditional(self):
        for mode, row in current.screen(self.a).items():
            self.assertGreater(row["slot_floor_ms"], 0)
            self.assertLess(row["slot_floor_ms"], row["wall_ms"])
            var = row["stages"]["spelling"]["fixed_mix_10pct_user_ms"]
            counts = self.a.plan["files"][row["file"]]["counts"]
            pred = self.a.predict(mode, counts, {"spelling": .9})
            self.assertAlmostEqual(row["wall_ms"] - pred["wall_ms"], var)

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
                     windows=[[10 + i*10**9, 100000010 + i*10**9, 100.]
                              for i in range(study.PLAN["calls"][c["mode"]])])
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

    def test_synthetic_roundtrip(self):
        # Exercise the serialization formats with toy periods in a temporary directory.
        # No invocation of the collector or persistent result.
        account = current.Account()
        pin = study.measure.commit_of("HEAD")
        files = {**account.plan["files"], **account.frozen["files"]}
        machine = account.cal["run"]["machine"]
        manifest = dict(data=readback.BENCH, source=current.COMMIT, predictions=study.FROZEN,
                        rustc=account.identity["rustc"], build="--release --locked default",
                        inputs={k: files[k]["sha256"] for k in files},
                        binaries={k: "0"*64 for k in ("kernel", "windows", "recal_driver")},
                        scripts=readback.recipe())

        def windows(n):
            return [[10 + i*10**9, 100000010 + i*10**9, 100.] for i in range(n)]

        kernels = {f"{name}-{w}": study.kernel_work(w) for w in counters.WORKERS for name in ("open", "lazy")}
        controls, trials, walls = [], [], []
        for i in range(study.ROUNDS):
            for cell in account.frozen["cells"]:
                mode = cell["mode"]
                walls.append(dict(file=cell["file"], round=i, mode=mode, windows=windows(study.PLAN["calls"][mode])))
            for cell in (*counters.ROUTE_FILES, *kernels):
                work = kernels.get(cell)
                if work:
                    controls.append(dict(cell=cell, round=i, ms=100., work=work))
                stage = "lazy_induction" if cell.startswith("lazy") else "chase_or_walk"
                for group, events in counters.PASSES.items():
                    raw = dict(samples={k: 1 for k in events}, lost=0,
                               cells={(k+":u", 0, 1, stage, False): 50 for k in events},
                               places={(k+":u", 10, False): 50 for k in events},
                               user_only={k+":u" for k in events})
                    trial = counters.reduce_samples(raw, windows(1 if work else study.PLAN["calls"][cell.split("-")[0]]), group)
                    trials.append(dict(round=i, cell=cell, work=work, **trial))

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "outcome.txt").write_text("RECORDED test")
            (root / "commit.txt").write_text(pin)
            study.write(root / "run.json", dict(machine=machine, pin=pin, manifest=manifest,
                        cores=list(range(10)), passes=counters.PASSES, hz=counters.HZ, preflight=counters.PASSES))
            study.write(root / "predictions.json", account.frozen)
            study.write(root / "freeze.json", dict(sha256=study.FROZEN, written_at_monotonic_ns=9))
            for name, rows in (("walls", walls), ("control", controls)):
                (root / (name + ".jsonl")).write_text("".join(json.dumps(r) + "\n" for r in rows))
            with gzip.open(root / "samples.jsonl.gz", "wt") as f:
                for row in trials:
                    print(json.dumps(row), file=f)
            profiles = counters.profile(trials, study.ROUNDS)
            study.write(root / "profiles.json", profiles)
            study.write(root / "perturbations.json", study.perturbations(controls, profiles))
            study.write(root / "scores.json", study.score(account.frozen, 9, walls))
            result = readback.verify(root)
            self.assertEqual(result["trials"], 336)
            self.assertEqual(result["coverage"]["lazy-10"], "observed")
            self.assertEqual(result["coverage"]["whole"], "insufficient")
            (root / "scores.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "score drift"):
                readback.verify(root)
            trials[0]["places"][0][-1] += 1
            with self.assertRaisesRegex(ValueError, "sums differ"):
                readback.trial(trials[0], 9)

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
            rows.append(dict(cell="lazy-1", round=0, work={"blocks": 20, "letters": 200}, **row))
            with self.assertRaises(ValueError):
                counters.reduce_samples(raw | {"lost": 1}, windows, group)
            with self.assertRaises(ValueError):
                counters.reduce_samples(raw | {"samples": {}}, windows, group)
        profile = counters.profile(rows, 1)["lazy-1"]
        self.assertEqual(profile["coverage"], "observed")
        target = profile["stages"]["lazy_induction"]
        self.assertEqual(target["llc_ref_per_wall_ns"]["median"], .01)
        self.assertEqual(target["instructions_per_block"]["median"], 500)
        self.assertEqual(target["cycles_per_block"]["median"], 500)
        self.assertEqual(target["l2_lines_in_line_gb_s"]["median"], .64)
        self.assertEqual(target["l2_prefetch_miss_per_wall_ns"]["median"], .01)
        self.assertEqual(target["stall_l2_miss_per_cycle"]["median"], 1)
        with self.assertRaises(ValueError):
            counters.profile(rows[:-1], 1)
        del next(r for r in rows if r["group"] == "requests")["periods"]["lazy_induction"]["llc_ref"]
        self.assertEqual(counters.profile(rows, 1)["lazy-1"]["coverage"], "insufficient")


if __name__ == "__main__":
    unittest.main()
