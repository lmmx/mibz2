"""Unit tests for bench/a6b_post1328_i9.py (scoring, fail-closed VOID, non-vacuous objdump)."""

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

import a6b_post1328_i9 as mod  # noqa: E402

CAND_EXE = "/tmp/cand-ab"
REFS = {
    c: {"out": 1000 + i, "sha256": f"{i:064x}", "hash": f"h{i}"}
    for i, c in enumerate(("wikidata", *mod.GUARD_CORPORA))
}


def make_rows(
    *,
    rounds: int = mod.ROUNDS,
    cells: tuple[tuple[str, str, int], ...] = mod.CELLS,
    wall_overrides: dict[tuple[str, str, int], float] | None = None,
    cpu_overrides: dict[tuple[str, str, int], float] | None = None,
    rss_overrides: dict[tuple[str, str, int], float] | None = None,
) -> list[dict]:
    w_ov = wall_overrides or {}
    c_ov = cpu_overrides or {}
    r_ov = rss_overrides or {}
    rows: list[dict] = []
    for arm_mode, corpus, k in cells:
        w_ratio = w_ov.get((arm_mode, corpus, k), 0.980 if corpus == "wikidata" else 1.000)
        c_ratio = c_ov.get((arm_mode, corpus, k), 0.980 if corpus == "wikidata" else 1.000)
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
                "thread_cpu": "mibz2-0=0.80",
            }
            cand_row = {
                **base_row,
                "arm": f"{arm_mode}@{CAND_EXE}",
                "wall": base_row["wall"] * w_ratio,
                "cpu": base_row["cpu"] * c_ratio,
                "rss_kb": base_row["rss_kb"] * r_ratio,
                "thread_cpu": f"mibz2-0={0.80 * c_ratio:.4f}",
            }
            if r % 2 == 0:
                rows.extend([base_row, cand_row])
            else:
                rows.extend([cand_row, base_row])
    return rows


def good_identity() -> dict:
    return {
        "base": {
            "dict_aos_131072": {"instructions": 721, "rsp_refs": 132, "bounds_checks": 9},
            "setup_aos_131072": {"instructions": 310, "rsp_refs": 40, "bounds_checks": 11},
            "dict_ctx_push_short_count": 0,
            "dict_ctx_resolve_ge8_count": 0,
        },
        "cand": {
            "dict_aos_131072": {"instructions": 379, "rsp_refs": 60, "bounds_checks": 2},
            "setup_aos_131072": {"instructions": 280, "rsp_refs": 20, "bounds_checks": 0},
            "dict_ctx_push_short_count": 1,
            "dict_ctx_resolve_ge8_count": 1,
            "dict_ctx_push_short": {"instructions": 45, "rsp_refs": 4, "bounds_checks": 0},
            "dict_ctx_resolve_ge8": {"instructions": 210, "rsp_refs": 24, "bounds_checks": 2},
        },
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

    def test_pass_when_all_rules_hold(self):
        res = mod.score(make_rows(), REFS, cand_exe=CAND_EXE)
        self.assertEqual(res["verdict"], "PASS")
        self.assertEqual(res["findings"], [])

    def test_stop_on_rule1_thresholds(self):
        cases = [
            ("wiki1_wall", {(mod.LAZY_ARM, "wikidata", 1): 0.992}, {}),
            ("wiki8_def_cpu", {}, {(mod.DEFAULT_ARM, "wikidata", 8): 0.992}),
            ("wiki8_lazy_cpu", {}, {(mod.LAZY_ARM, "wikidata", 8): 0.992}),
            ("wiki8_def_wall", {(mod.DEFAULT_ARM, "wikidata", 8): 1.002}, {}),
        ]
        for label, w_ov, c_ov in cases:
            with self.subTest(label=label):
                res = mod.score(
                    make_rows(wall_overrides=w_ov, cpu_overrides=c_ov), REFS, cand_exe=CAND_EXE
                )
                self.assertEqual(res["verdict"], "STOP")
                self.assertTrue(any("rule 1" in f for f in res["findings"]))

    def test_stop_on_rule2_rss_bound(self):
        res = mod.score(
            make_rows(rss_overrides={(mod.DEFAULT_ARM, "wikidata", 8): 1.006}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res["verdict"], "STOP")
        self.assertTrue(any("rule 2" in f for f in res["findings"]))

    def test_stop_on_rule3_guard_regression(self):
        res = mod.score(
            make_rows(wall_overrides={(mod.DEFAULT_ARM, "random", 1): 1.012}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res["verdict"], "STOP")
        self.assertTrue(any("rule 3" in f for f in res["findings"]))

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
        bad_id["cand"]["dict_aos_131072"]["instructions"] = 0
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            self._write_run_dir(out, self.registered_prov(), identity=bad_id)
            res = mod.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("vacuous", res["reason"])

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
        pairs = [("_ZN5mibz24dictE", mod.DICT_AOS_SYMBOL)]
        with mock.patch.object(mod, "output", return_value="file format elf64-x86-64\n"):
            with self.assertRaises(mod.InvalidRun) as ctx:
                mod.disassemble_symbol(Path("/tmp/fake"), pairs, mod.DICT_AOS_SYMBOL)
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
