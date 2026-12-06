"""Unit tests for bench/a6b_aos6_perch_i9.py (scoring, route-scoped guards, fail-closed VOID,
non-vacuous objdump). Adapted from #1795's tests for bench/a6b_overlay_dict_i9.py."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import a6b_aos6_perch_i9 as mod  # noqa: E402

CAND_EXE = "/tmp/cand-ab"
REFS = {
    c: {"out": 1000 + i, "sha256": f"{i:064x}", "hash": f"h{i}"}
    for i, c in enumerate(("wikidata", *mod.GUARD_CORPORA))
}
# the scale-4 guards reach no Open block (the #1795 readback's census); Wikidata x4's 932
CENSUS = {
    "base": mod.BASE,
    "corpora": {c: {"open_blocks": 932 if c == "wikidata" else 0} for c in REFS},
}


def census_with(**counts: int) -> dict:
    c = json.loads(json.dumps(CENSUS))
    for corpus, n in counts.items():
        c["corpora"][corpus]["open_blocks"] = n
    return c


def score(rows: list[dict], census: dict | None = CENSUS) -> dict:
    return mod.score(rows, REFS, cand_exe=CAND_EXE, census=census)


def make_rows(
    *,
    rounds: int = mod.ROUNDS,
    cells: tuple[tuple[str, str, int], ...] = mod.CELLS,
    wall_overrides: dict[tuple[str, str, int], float] | None = None,
    cpu_overrides: dict[tuple[str, str, int], float] | None = None,
    rss_overrides: dict[tuple[str, str, int], float] | None = None,
    scan_s: float = 0.05,
    sequential: tuple[tuple[str, str, int], ...] | None = None,
) -> list[dict]:
    """Paired rows. The cells in `sequential` (default: `mibz2` at one thread, as `ab` runs it,
    `BzReader::new`) record no worker thread; every other cell records one."""
    seq = (
        {c for c in cells if c[0] == mod.DEFAULT_ARM and c[2] == 1}
        if sequential is None
        else set(sequential)
    )
    w_ov = wall_overrides or {}
    c_ov = cpu_overrides or {}
    r_ov = rss_overrides or {}
    rows: list[dict] = []
    for arm_mode, corpus, k in cells:
        w_ratio = w_ov.get((arm_mode, corpus, k), 0.960 if corpus == "wikidata" else 1.000)
        c_ratio = c_ov.get((arm_mode, corpus, k), 0.960 if corpus == "wikidata" else 1.000)
        r_ratio = r_ov.get((arm_mode, corpus, k), 1.000)
        ref = REFS[corpus]
        for r in range(rounds):
            jitter = 1.0 + (0.001 if r % 2 == 0 else -0.001)
            base_row = {
                "arm_mode": arm_mode,
                "arm": arm_mode,
                "corpus": corpus,
                "threads": k,
                "round": r,
                "wall": 1.0 * jitter,
                "cpu": 1.0 * jitter,
                "rss_kb": 40_000.0,
                "out": ref["out"],
                "hash": ref["hash"],
                "err": "",
                "thread_cpu": "main=0.95"
                if (arm_mode, corpus, k) in seq
                else f"mibz2-scan={scan_s} mibz2-0=0.80",
                "cpus": "1" if k == 1 else "all",
            }
            cand_row = {
                **base_row,
                "arm": f"{arm_mode}@{CAND_EXE}",
                "wall": base_row["wall"] * w_ratio,
                "cpu": base_row["cpu"] * c_ratio,
                "rss_kb": base_row["rss_kb"] * r_ratio,
                "thread_cpu": "main=0.95"
                if (arm_mode, corpus, k) in seq
                else f"mibz2-scan={scan_s} mibz2-0={0.80 * c_ratio:.4f}",
            }
            if r % 2 == 0:
                rows.extend([base_row, cand_row])
            else:
                rows.extend([cand_row, base_row])
    return rows


def good_identity() -> dict:
    rec = {"instructions": 300, "rsp_refs": 20, "bounds_checks": 0}
    return {
        "base": {
            "candidate_symbol_count": 0,
            **{name: dict(rec) for name in mod.BASE_SYMBOLS},
        },
        "cand": {"narrow_symbol_count": 0, **{name: dict(rec) for name in mod.CAND_SYMBOLS}},
    }


class ScoringAndHardeningTests(unittest.TestCase):
    def registered_prov(self) -> dict:
        return {
            "base": mod.BASE,
            "head": "a" * 40,
            "strict_i9": True,
            "smoke": False,
            "allow_any_host": False,
            "rounds": mod.ROUNDS,
            "settle_s": mod.SETTLE_S,
            "prespin_ms": mod.PRESPIN_MS,
            "features": mod.FEATURES,
            "lazy_wikidata_counts": list(mod.LAZY_WIKIDATA_COUNTS),
            "default_wikidata_counts": list(mod.DEFAULT_WIKIDATA_COUNTS),
            "guard_corpora": list(mod.GUARD_CORPORA),
            "guard_counts": list(mod.GUARD_COUNTS),
        }

    def _write_run_dir(
        self,
        out: Path,
        prov: dict,
        *,
        rows: list[dict] | None = None,
        write_parity: bool = True,
        write_env_facts: bool = True,
        env_facts: dict | None = None,
        identity: dict | None = None,
        distinct_binaries: bool = True,
        census: dict | None = CENSUS,
    ) -> None:
        if rows is None:
            rows = make_rows(rounds=int(prov["rounds"]))
        mod.save_strict(out / "provenance.json", prov)
        mod.save_strict(
            out / "binaries.json",
            {
                "base": {"path": "/tmp/base-ab", "sha256": "1" * 64},
                "cand": {"path": CAND_EXE, "sha256": "2" * 64 if distinct_binaries else "1" * 64},
                "distinct_binaries": distinct_binaries,
            },
        )
        inputs = {c: {k: v for k, v in ref.items() if k != "hash"} for c, ref in REFS.items()}
        mod.save_strict(out / "inputs.json", inputs)
        if write_parity:
            (out / "parity.jsonl").write_text(
                "".join(
                    json.dumps({"side": side, "corpus": c, "hash": ref["hash"]}) + "\n"
                    for c, ref in REFS.items()
                    for side in ("base", "cand")
                ),
                encoding="utf-8",
            )
        (out / "runs.jsonl").write_text(
            "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
        )
        if write_env_facts:
            facts = (
                {"cpu_quota": {"state": "unlimited", "cpus": None}}
                if env_facts is None
                else env_facts
            )
            mod.save_strict(out / "env-facts.json", facts)
        mod.save_strict(out / "identity.json", good_identity() if identity is None else identity)
        if census is not None:
            mod.save_strict(out / "census.json", census)

    def test_pass_when_all_rules_hold(self):
        res = score(make_rows())
        self.assertEqual(res["verdict"], "PASS")
        self.assertEqual(res["findings"], [])

    def test_stop_on_rule1_thresholds(self):
        cases = [
            ("lazy1_wall", {(mod.LAZY_ARM, "wikidata", 1): 0.972}, {}),
            ("wiki6_wall", {(mod.DEFAULT_ARM, "wikidata", 6): 0.982}, {}),
            ("wiki8_cpu", {}, {(mod.DEFAULT_ARM, "wikidata", 8): 0.977}),
            ("wiki8_wall_worker_bound", {(mod.DEFAULT_ARM, "wikidata", 8): 0.990}, {}),
        ]
        for label, w_ov, c_ov in cases:
            with self.subTest(label=label):
                res = score(make_rows(wall_overrides=w_ov, cpu_overrides=c_ov))
                self.assertEqual(res["verdict"], "STOP")
                self.assertTrue(any("rule 1" in f for f in res["findings"]))

    def test_lazy8_has_no_speed_bar(self):
        res = score(make_rows(wall_overrides={(mod.LAZY_ARM, "wikidata", 8): 1.004}))
        self.assertEqual(res["verdict"], "PASS", res["findings"])

    def test_wiki8_wall_bar_follows_the_station_gap(self):
        w8 = {(mod.DEFAULT_ARM, "wikidata", 8): 0.990}
        # scanner-bound base (S > W/k): the 1.000x bar applies and 0.990x passes
        res = score(make_rows(wall_overrides=w8, scan_s=2.0))
        self.assertEqual(res["verdict"], "PASS", res["findings"])
        self.assertFalse(res["cells"]["mibz2/wikidata/8"]["worker_bound"])
        # worker-bound base (W/k > S): the 0.985x bar applies and 0.990x fails
        res = score(make_rows(wall_overrides=w8, scan_s=0.05))
        self.assertEqual(res["verdict"], "STOP")
        self.assertTrue(res["cells"]["mibz2/wikidata/8"]["worker_bound"])

    def test_missing_station_record_takes_the_stricter_bar(self):
        rows = make_rows(wall_overrides={(mod.DEFAULT_ARM, "wikidata", 8): 0.990}, scan_s=2.0)
        for r in rows:
            r["thread_cpu"] = "mibz2-0=0.8"
        res = score(rows)
        self.assertEqual(res["verdict"], "STOP")
        self.assertIsNone(res["cells"]["mibz2/wikidata/8"]["base_station_gap_ms"])

    def test_rule2_k1_eager_ratio_or_delta(self):
        # 40 000 KiB base: 1.006x is +240 KiB, inside the 256 KiB delta allowance
        ok = score(make_rows(rss_overrides={(mod.DEFAULT_ARM, "text", 1): 1.006}))
        self.assertEqual(ok["verdict"], "PASS", ok["findings"])
        # 1.007x is +280 KiB: both the ratio and the delta fail
        bad = score(make_rows(rss_overrides={(mod.DEFAULT_ARM, "text", 1): 1.007}))
        self.assertEqual(bad["verdict"], "STOP")
        self.assertTrue(any("rule 2" in f and "text/1" in f for f in bad["findings"]))

    def test_rule2_lazy1_floor_and_gm(self):
        key = (mod.LAZY_ARM, "wikidata", 1)
        ok = score(make_rows(rss_overrides={key: 1.012}))
        self.assertEqual(ok["verdict"], "PASS", ok["findings"])  # +480 KiB floor, GM 1.012
        bad = score(make_rows(rss_overrides={key: 1.014}))
        self.assertEqual(bad["verdict"], "STOP")  # +560 KiB floor
        self.assertTrue(any("floor" in f for f in bad["findings"]))

    def test_rule2_multi_worker_bars(self):
        cases = [
            ((mod.DEFAULT_ARM, "wikidata", 8), 1.029, "PASS"),
            ((mod.DEFAULT_ARM, "wikidata", 8), 1.031, "STOP"),
            ((mod.LAZY_ARM, "wikidata", 8), 1.031, "STOP"),
            ((mod.DEFAULT_ARM, "text", 8), 1.031, "STOP"),
            ((mod.DEFAULT_ARM, "runs", 8), 1.031, "STOP"),
            ((mod.DEFAULT_ARM, "random", 8), 1.049, "PASS"),
            ((mod.DEFAULT_ARM, "records", 8), 1.051, "STOP"),
        ]
        for key, ratio, want in cases:
            with self.subTest(key=key, ratio=ratio):
                res = score(make_rows(rss_overrides={key: ratio}))
                self.assertEqual(res["verdict"], want, res["findings"])

    def test_rule3_cells_reaching_the_open_kernel_keep_the_tight_bar(self):
        # a parallel Wikidata cell (932 Open blocks), and a guard whose census is positive
        for key, census in (
            ((mod.DEFAULT_ARM, "wikidata", 10), CENSUS),
            ((mod.DEFAULT_ARM, "wikidata", 4), CENSUS),
            ((mod.DEFAULT_ARM, "text", 8), census_with(text=3)),
        ):
            with self.subTest(key=key):
                res = score(make_rows(wall_overrides={key: 1.012}), census)
                self.assertEqual(res["verdict"], "STOP")
                self.assertTrue(any("rule 3" in f and "Open blocks" in f for f in res["findings"]))

    def test_rule3_layout_sentinels(self):
        # zero Open blocks on the route: 1.012 (inside 1.020) passes; past both bars it fails
        for key in (
            (mod.DEFAULT_ARM, "random", 1),
            (mod.DEFAULT_ARM, "runs", 8),
            (mod.DEFAULT_ARM, "wikidata", 1),
        ):
            with self.subTest(key=key):
                ok = score(make_rows(wall_overrides={key: 1.012}))
                self.assertEqual(ok["verdict"], "PASS", ok["findings"])
                name = "/".join(map(str, key))
                self.assertEqual(ok["cells"][name]["open_blocks"], 0)
                bad = score(make_rows(wall_overrides={key: 1.025}))
                self.assertEqual(bad["verdict"], "STOP")
                self.assertTrue(any("sentinel" in f for f in bad["findings"]))

    def test_rule3_sentinel_needs_its_interval_above_one(self):
        key = (mod.DEFAULT_ARM, "onebyte", 8)
        rows = make_rows(wall_overrides={key: 1.025})
        # a noisy cell: GM above 1.020 but the interval straddles 1
        for r in rows:
            if (r["arm_mode"], r["corpus"], r["threads"]) == key and "@" in r["arm"]:
                r["wall"] *= 1.15 if r["round"] % 2 else 0.90
        res = score(rows)
        cell = res["cells"]["mibz2/onebyte/8"]
        self.assertGreater(cell["wall_ratio"], mod.SENTINEL_WALL_GM_MAX)
        self.assertLessEqual(cell["wall_ci95"][0], 1.0)
        self.assertEqual(res["verdict"], "PASS", res["findings"])

    def test_rule3_route_is_read_from_the_runs(self):
        # mibz2/wikidata/1 with worker threads in its runs takes the corpus census (932)
        key = (mod.DEFAULT_ARM, "wikidata", 1)
        rows = make_rows(wall_overrides={key: 1.012}, sequential=())
        res = score(rows)
        self.assertEqual(res["verdict"], "STOP")
        self.assertEqual(res["cells"]["mibz2/wikidata/1"]["open_blocks"], 932)

    def test_rule3_parallel_cell_without_worker_record_is_never_a_sentinel(self):
        # C6 review correction: a k >= 2 cell whose runs lack a worker-thread record (a dropped
        # `thread_cpu` field) still takes the census count and the tight bar, not the sentinel's
        key = (mod.DEFAULT_ARM, "wikidata", 4)
        rows = make_rows(wall_overrides={key: 1.012}, sequential=(key,))
        res = score(rows)
        self.assertFalse(res["cells"]["mibz2/wikidata/4"]["worker_threads_seen"])
        self.assertEqual(res["cells"]["mibz2/wikidata/4"]["open_blocks"], 932)
        self.assertEqual(res["verdict"], "STOP")
        self.assertTrue(any("rule 3: mibz2/wikidata/4" in f for f in res["findings"]))

    def test_missing_census_is_void(self):
        res = score(make_rows(), None)
        self.assertEqual(res["verdict"], "VOID")
        self.assertIn("census", res["reason"])
        partial = json.loads(json.dumps(CENSUS))
        del partial["corpora"]["records"]
        res = score(make_rows(), partial)
        self.assertEqual(res["verdict"], "VOID")
        self.assertIn("records", res["reason"])

    def test_identity_record_requires_every_candidate_symbol(self):
        self.assertIsNone(mod.validate_identity_record(good_identity()))
        for name in mod.CAND_SYMBOLS:
            with self.subTest(name=name):
                bad = good_identity()
                bad["cand"][name]["instructions"] = 0
                self.assertIn(name, mod.validate_identity_record(bad) or "")
        for name in mod.BASE_SYMBOLS:
            bad = good_identity()
            bad["base"][name]["instructions"] = 0
            self.assertIn(name, mod.validate_identity_record(bad) or "")
        bad = good_identity()
        bad["base"]["candidate_symbol_count"] = 1
        self.assertIsNotNone(mod.validate_identity_record(bad))
        bad = good_identity()
        bad["cand"]["narrow_symbol_count"] = 2
        self.assertIsNotNone(mod.validate_identity_record(bad))

    def test_score_dir_roundtrip_pass(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov())
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "PASS")
            self.assertTrue((out / "outcome.txt").read_text().startswith("PASS:"))

    def test_score_dir_missing_parity_is_void(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov(), write_parity=False)
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("parity.jsonl", res["reason"])

    def test_score_dir_vacuous_objdump_identity_is_void(self):
        bad_id = good_identity()
        bad_id["cand"]["eliminate_plain"]["instructions"] = 0
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov(), identity=bad_id)
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("vacuous", res["reason"])

    def test_score_dir_census_from_another_base_is_void(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov(), census={**CENSUS, "base": "0" * 40})
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("census", res["reason"])

    def test_score_dir_missing_census_is_void(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov(), census=None)
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")

    def test_score_dir_identical_binaries_is_void(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov(), distinct_binaries=False)
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("distinct", res["reason"])

    def test_score_dir_quota_limited_is_void(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(
                out,
                self.registered_prov(),
                env_facts={"cpu_quota": {"state": "limited", "cpus": 2.0}},
            )
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")

    def test_unregistered_run_marks_void(self):
        live = {"verdict": "PASS", "reason": "all frozen Clause 2 C6 verification rules hold"}
        self.assertEqual(mod.mark_unregistered(live, True)["verdict"], "PASS")
        voided = mod.mark_unregistered(live, False)
        self.assertEqual(voided["verdict"], "VOID")
        self.assertIn("not the registered run", voided["reason"])
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            prov = {**self.registered_prov(), "strict_i9": False, "smoke": True}
            self._write_run_dir(out, prov)
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertTrue((out / "outcome.txt").read_text().startswith("VOID:"))

    def test_non_strict_run_writes_void_and_exits_1(self):
        rows = make_rows()
        with (
            mock.patch.object(
                mod, "check_source", return_value={"base": mod.BASE, "head": "b" * 40}
            ),
            mock.patch.object(mod, "check_host_i9", return_value={"pin_cpu": 0}),
            mock.patch.object(
                mod,
                "check_identity",
                return_value=({"distinct_binaries": True}, good_identity()),
            ),
            mock.patch.object(
                mod,
                "prepare_inputs",
                return_value=({c: Path(f"/tmp/{c}.bz2") for c in REFS}, dict(REFS)),
            ),
            mock.patch.object(mod, "verify_parity"),
            mock.patch.object(mod, "run_census", return_value=CENSUS),
            mock.patch.object(
                mod,
                "output",
                side_effect=lambda *a, **kw: "rustc 1.99.1 (test)" if a[0] == "rustc" else "{}",
            ),
            mock.patch.object(mod, "run_ab_group", side_effect=[rows, [], []]),
            tempfile.TemporaryDirectory() as td,
        ):
            out = Path(td) / "run"
            rc = mod.main(
                [
                    "run",
                    str(out),
                    "--allow-any-host",
                    "--base-ab",
                    "/tmp/base-ab",
                    "--cand-ab",
                    CAND_EXE,
                ]
            )
            self.assertEqual(rc, 1)
            self.assertTrue((out / "outcome.txt").read_text().startswith("VOID:"))

    def test_disassemble_symbol_rejects_zero_instructions(self):
        pairs = [("_ZN5mibz24elimE", mod.ELIM_PLAIN_SYMBOL)]
        with mock.patch.object(mod, "output", return_value="file format elf64-x86-64\n"):
            with self.assertRaises(mod.InvalidRun) as ctx:
                mod.disassemble_symbol(Path("/tmp/fake"), pairs, mod.ELIM_PLAIN_SYMBOL)
            self.assertIn("vacuous", str(ctx.exception))

    def test_ambient_rustflags_and_profile_overrides_rejected(self):
        for var in ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_PROFILE_RELEASE_LTO"):
            with self.subTest(var=var):
                with self.assertRaises(mod.InvalidRun):
                    mod.check_baseline_env_strict({var: "1"})

    def test_save_strict_rejects_nan(self):
        with tempfile.TemporaryDirectory() as td:
            with self.assertRaises(mod.InvalidRun):
                mod.save_strict(Path(td) / "bad.json", {"x": float("nan")})


if __name__ == "__main__":
    unittest.main()
