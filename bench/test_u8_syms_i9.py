"""Unit tests for bench/u8_syms_i9.py's frozen C6 scoring, quota, source, and hardening guards."""

from __future__ import annotations

import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import u8_syms_i9 as u8  # noqa: E402

CAND = "/tmp/cand-ab"
REFS = {
    name: {"out": 1000, "sha256": "deadbeef", "hash": "h0"}
    for name in ("wikidata", *u8.GUARD_CORPORA)
}


def make_rows(
    *,
    wall_ratios: dict[tuple[str, int, str], float] | None = None,
    rss_ratios: dict[tuple[str, int, str], float] | None = None,
    scan_ratios: dict[tuple[str, int, str], float] | None = None,
    rounds: int = u8.ROUNDS,
    cells: tuple[tuple[str, int, str], ...] = u8.CELLS,
    jitter: float = 0.002,
) -> list[dict]:
    wall_ratios = wall_ratios or {}
    rss_ratios = rss_ratios or {}
    scan_ratios = scan_ratios or {}
    rows: list[dict] = []
    for corpus, k, arm_name in cells:
        w_ratio = wall_ratios.get(
            (corpus, k, arm_name),
            0.975 if (corpus == "wikidata" and k in (6, 8)) else 0.995,
        )
        r_ratio = rss_ratios.get(
            (corpus, k, arm_name),
            0.950 if (corpus == "wikidata" and k == 8) else 0.985,
        )
        s_ratio = scan_ratios.get((corpus, k, arm_name), 0.930)
        for r in range(rounds):
            base_w = 1.0 + jitter * ((r * 7) % 5 - 2)
            cand_w = base_w * w_ratio * (1 + jitter * (-1) ** (r // 2) / 4)
            base_scan = 0.300 + 0.002 * (r % 3)
            cand_scan = base_scan * s_ratio
            t_base = f"mibz2-0=0.50 mibz2-scan={base_scan:.4f} main=0.01" if k > 1 else "main=1.00"
            t_cand = f"mibz2-0=0.48 mibz2-scan={cand_scan:.4f} main=0.01" if k > 1 else "main=0.98"
            arms = [
                (arm_name, base_w, base_w * k, 100_000.0, t_base),
                (f"{arm_name}@{CAND}", cand_w, cand_w * k, 100_000.0 * r_ratio, t_cand),
            ]
            if r % 2:
                arms.reverse()
            for arm, wall, cpu, kib, tcpu in arms:
                rows.append(
                    {
                        "arm": arm,
                        "corpus": corpus,
                        "threads": k,
                        "round": r,
                        "wall": wall,
                        "cpu": cpu,
                        "rss_kb": kib,
                        "thread_cpu": tcpu,
                        "out": 1000,
                        "hash": "h0",
                        "err": "",
                    }
                )
    return rows


class ScoreTests(unittest.TestCase):
    def test_pass_when_all_frozen_criteria_hold(self):
        s = u8.score(make_rows(), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "PASS", s["findings"])

    def test_pass_when_one_of_6t_8t_hits_0985_and_other_hits_0995(self):
        rows = make_rows(
            wall_ratios={
                ("wikidata", 6, "mibz2"): 0.992,
                ("wikidata", 8, "mibz2"): 0.980,
                ("wikidata", 6, "mibz2-workers-lazy"): 0.980,
                ("wikidata", 8, "mibz2-workers-lazy"): 0.992,
            }
        )
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "PASS", s["findings"])

    def test_stop_when_neither_6t_nor_8t_hits_0985(self):
        rows = make_rows(
            wall_ratios={
                ("wikidata", 6, "mibz2"): 0.990,
                ("wikidata", 8, "mibz2"): 0.990,
            }
        )
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 1 (mibz2)" in f for f in s["findings"]))

    def test_stop_when_other_mt_cell_exceeds_0995(self):
        rows = make_rows(
            wall_ratios={
                ("wikidata", 6, "mibz2"): 0.998,
                ("wikidata", 8, "mibz2"): 0.975,
            }
        )
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 1 (mibz2)" in f for f in s["findings"]))

    def test_stop_when_scan_cpu_exceeds_0970(self):
        rows = make_rows(scan_ratios={("wikidata", 8, "mibz2"): 0.975})
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("mibz2-scan CPU" in f for f in s["findings"]))

    def test_stop_when_wikidata_8t_rss_exceeds_0975(self):
        rows = make_rows(rss_ratios={("wikidata", 8, "mibz2"): 0.980})
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 2: wikidata/8/mibz2" in f for f in s["findings"]))

    def test_stop_when_other_cell_rss_exceeds_1005(self):
        rows = make_rows(rss_ratios={("text", 8, "mibz2"): 1.008})
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 2: text/8/mibz2" in f for f in s["findings"]))

    def test_stop_when_guard_wall_exceeds_1010(self):
        rows = make_rows(wall_ratios={("records", 1, "mibz2"): 1.015})
        s = u8.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 3: records/1/mibz2" in f for f in s["findings"]))

    def test_void_guards(self):
        rows = make_rows()
        self.assertEqual(
            u8.score(rows, REFS, cand_exe=CAND, distinct_binaries=False)["verdict"], "VOID"
        )
        self.assertEqual(u8.score(rows, REFS, cand_exe=CAND, quota_ok=False)["verdict"], "VOID")
        self.assertEqual(u8.score(rows, REFS, cand_exe=CAND, source_ok=False)["verdict"], "VOID")
        self.assertEqual(u8.score(rows, REFS, cand_exe=CAND, identity_ok=False)["verdict"], "VOID")
        with self.assertRaises(u8.InvalidRun):
            u8.score(rows[:-1], REFS, cand_exe=CAND)
        bad = [dict(r) for r in rows]
        bad[3]["hash"] = "wrong"
        with self.assertRaises(u8.InvalidRun):
            u8.score(bad, REFS, cand_exe=CAND)


class EnvQuotaAndJsonTests(unittest.TestCase):
    def test_check_no_quota_scalar_and_dict_shapes(self):
        u8.check_no_quota({"cpu_quota": None})
        u8.check_no_quota({"cpu_quota": {"state": "unlimited", "cpus": None}})
        for bad in (
            {},
            {"cpu_quota": 4.0},
            {"cpu_quota": {"state": "limited", "cpus": 4.0}},
            {"cpu_quota": {"state": "unlimited", "cpus": 4.0}},
            {"cpu_quota": "unknown"},
        ):
            with self.assertRaises(u8.InvalidRun):
                u8.check_no_quota(bad)

    def test_check_baseline_env_rejects_rustflags_and_profile_release(self):
        u8.check_baseline_env({"PATH": "/usr/bin"})
        for key in (
            "RUSTFLAGS",
            "CARGO_BUILD_RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
            "CARGO_PROFILE_RELEASE_LTO",
            "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
            "CARGO_PROFILE_RELEASE_OPT_LEVEL",
        ):
            with self.assertRaises(u8.InvalidRun):
                u8.check_baseline_env({key: "1"})

    def test_sanitize_json_handles_nan_and_inf(self):
        raw = {"a": 1.5, "b": math.nan, "c": [math.inf, -math.inf, {"d": float("nan")}]}
        clean = u8._sanitize_json(raw)
        self.assertEqual(clean, {"a": 1.5, "b": None, "c": [None, None, {"d": None}]})
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "out.json"
            u8.save(p, raw)
            self.assertEqual(json.loads(p.read_text(encoding="utf-8")), clean)


class SourceAndBuildTests(unittest.TestCase):
    def _init_repo(self):
        tmp = Path(tempfile.mkdtemp())

        def git(*args):
            return subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                cwd=tmp,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()

        git("init", "-q")
        (tmp / "src/parallel").mkdir(parents=True)
        (tmp / "src/runs").mkdir(parents=True)
        for rel in (*u8.CANDIDATE_FILES, "Cargo.toml", "src/extra.rs"):
            p = tmp / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text("base\n", encoding="utf-8")
        git("add", "-A")
        git("commit", "-qm", "base")
        return tmp, git, git("rev-parse", "HEAD")

    def test_check_source_exact_candidate_files_and_shallow_clone(self):
        src, git, base = self._init_repo()
        for rel in u8.CANDIDATE_FILES:
            (src / rel).write_text("cand\n", encoding="utf-8")
        git("add", "-A")
        git("commit", "-qm", "cand")
        info = u8.check_source(src, base)
        self.assertEqual(info["decoder_diff"], sorted(u8.CANDIDATE_FILES))
        self.assertTrue(info["decoder_diff_matches"])
        self.assertTrue(info["ancestry_checked"])

        git("config", "uploadpack.allowAnySHA1InWant", "true")
        dst = Path(tempfile.mkdtemp()) / "shallow"
        subprocess.run(
            ["git", "clone", "-q", "--depth", "1", f"file://{src}", str(dst)],
            check=True,
            capture_output=True,
        )
        sinfo = u8.check_source(dst, base)
        self.assertTrue(sinfo["shallow"])
        self.assertIsNone(sinfo["ancestry_checked"])
        self.assertTrue(sinfo["decoder_diff_matches"])

    def test_check_source_rejects_dirty_and_unexpected_decoder_file(self):
        tmp, git, base = self._init_repo()
        (tmp / "src/extra.rs").write_text("bad\n", encoding="utf-8")
        with self.assertRaises(u8.InvalidRun):
            u8.check_source(tmp, base)
        git("add", "-A")
        git("commit", "-qm", "bad")
        with self.assertRaises(u8.InvalidRun):
            u8.check_source(tmp, base)

    def test_build_arms_isolated_target_dirs_and_distinct_binaries(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            out = root / "out"
            out.mkdir()
            tmp = root / "tmp"
            tmp.mkdir()
            base_root = root / "base"
            cand_root = root / "cand"
            base_root.mkdir()
            cand_root.mkdir()

            seen_targets: list[str] = []

            def fake_run(cmd, cwd, check, env):
                tdir = Path(env["CARGO_TARGET_DIR"])
                seen_targets.append(str(tdir))
                ex = tdir / "release/examples"
                ex.mkdir(parents=True, exist_ok=True)
                tag = b"base" if cwd == base_root else b"cand"
                (ex / "ab").write_bytes(b"ELF-" + tag)
                if "--example" in cmd and "windows" in cmd:
                    (ex / "windows").write_bytes(b"ELF-win")
                return subprocess.CompletedProcess(cmd, 0)

            with mock.patch("subprocess.run", side_effect=fake_run):
                _, meta = u8.build_arms(out, tmp, base_root=base_root, cand_root=cand_root)
            self.assertEqual(len(set(seen_targets)), 2)
            self.assertTrue(meta["distinct_binaries"])

            # Identical binaries -> VOID.
            same = root / "same-ab"
            same.write_bytes(b"IDENTICAL")
            with self.assertRaises(u8.InvalidRun):
                u8.build_arms(
                    out,
                    tmp,
                    base_root=base_root,
                    cand_root=cand_root,
                    prebuilt_base=same,
                    prebuilt_cand=same,
                )


class ScoreDirTests(unittest.TestCase):
    def _write_run_dir(
        self,
        out: Path,
        *,
        smoke: bool = False,
        env_facts: dict | None = None,
        distinct_binaries: bool = True,
    ) -> None:
        out.mkdir(parents=True, exist_ok=True)
        u8.save(
            out / "provenance.json",
            {
                "base": u8.BASE,
                "head": "a" * 40,
                "dirty": False,
                "decoder_diff_matches": True,
                "smoke": smoke,
                "strict_i9": not smoke,
                "rounds": u8.ROUNDS,
                "settle_s": u8.SETTLE_S,
                "prespin_ms": u8.PRESPIN_MS,
                "cells": [list(c) for c in u8.CELLS],
            },
        )
        u8.save(
            out / "binaries.json",
            {
                "base": {"path": "/tmp/base-ab", "sha256": "1" * 64},
                "cand": {"path": CAND, "sha256": "2" * 64},
                "distinct_binaries": distinct_binaries,
            },
        )
        u8.save(out / "refs.json", REFS)
        u8.save(
            out / "identity.json",
            {
                "identity_ok": True,
                "base": {
                    "decode_runs_sym": "_ZN5mibz25block16decode_runs_bmi217h1111111111111111E",
                    "decode_runs": {"instructions": 120, "vzeroupper": 0, "shlx": 15, "shrx": 15},
                    "front_sym": "_ZN5mibz24runs10front_avx217h2222222222222222E",
                    "front": {"instructions": 220, "vpermq": 6, "vpack": 6, "vptest": 1},
                },
                "cand": {
                    "decode_runs_sym": "_ZN5mibz25block24decode_runs_compact_bmi217h3333333333333333E",
                    "decode_runs": {"instructions": 100, "vzeroupper": 0, "shlx": 11, "shrx": 11},
                    "front_sym": "_ZN5mibz24runs13front_avx2_u817h4444444444444444E",
                    "front": {"instructions": 150, "vpermq": 0, "vpack": 0, "vptest": 0},
                },
            },
        )
        if env_facts is not None:
            u8.save(out / "env-facts.json", env_facts)
        with (out / "runs.jsonl").open("w", encoding="utf-8") as fh:
            for row in make_rows():
                fh.write(json.dumps(row, allow_nan=False) + "\n")

    def test_score_dir_passes_valid_dict_and_scalar_quota(self):
        for facts in (
            {"cpu_quota": None},
            {"cpu_quota": {"state": "unlimited", "cpus": None}},
        ):
            with tempfile.TemporaryDirectory() as td:
                out = Path(td) / "run"
                self._write_run_dir(out, smoke=False, env_facts=facts)
                res = u8.score_dir(out)
                self.assertEqual(res["verdict"], "PASS", res)

    def test_score_dir_voids_smoke_and_quota_limited_and_missing_facts(self):
        with tempfile.TemporaryDirectory() as td:
            out_smoke = Path(td) / "smoke"
            self._write_run_dir(out_smoke, smoke=True, env_facts={"cpu_quota": None})
            self.assertEqual(u8.score_dir(out_smoke)["verdict"], "VOID")

            out_quota = Path(td) / "quota"
            self._write_run_dir(
                out_quota, smoke=False, env_facts={"cpu_quota": {"state": "limited", "cpus": 2}}
            )
            self.assertEqual(u8.score_dir(out_quota)["verdict"], "VOID")

            out_missing = Path(td) / "missing"
            self._write_run_dir(out_missing, smoke=False, env_facts=None)
            self.assertEqual(u8.score_dir(out_missing)["verdict"], "VOID")

            out_empty_asm = Path(td) / "empty_asm"
            self._write_run_dir(out_empty_asm, smoke=False, env_facts={"cpu_quota": None})
            ident = json.loads((out_empty_asm / "identity.json").read_text(encoding="utf-8"))
            ident["cand"]["front"]["instructions"] = 0
            u8.save(out_empty_asm / "identity.json", ident)
            self.assertEqual(u8.score_dir(out_empty_asm)["verdict"], "VOID")


class IdentityCheckTests(unittest.TestCase):
    def test_disassemble_uses_nm_p_and_objdump_without_C_and_fails_closed_on_zero_insns(self):
        seen_cmds: list[tuple[str, ...]] = []
        nm_raw = (
            "0000000000001000 t _ZN5mibz25block24decode_runs_compact_bmi217h3333E\n"
            "0000000000002000 t _ZN5mibz24runs13front_avx2_u817h4444E\n"
        )
        nm_dem = (
            "0000000000001000 t mibz2::block::decode_runs_compact_bmi2\n"
            "0000000000002000 t mibz2::runs::front_avx2_u8\n"
        )

        def fake_output_empty(*args, **kwargs):
            seen_cmds.append(args)
            if args[:2] == ("nm", "-p"):
                return nm_raw
            if args[:2] == ("nm", "-pC"):
                return nm_dem
            if args[0] == "objdump":
                # Simulate empty disassembly (0 instructions).
                return "\nbase-ab:     file format elf64-x86-64\n"
            raise AssertionError(f"unexpected command: {args}")

        with mock.patch.object(u8, "output", side_effect=fake_output_empty):
            with self.assertRaises(u8.InvalidRun):
                u8._disassemble_unique(Path("/tmp/cand-ab"), u8.CAND_FRONT_SYM, "cand front")

        objdump_cmds = [c for c in seen_cmds if c[0] == "objdump"]
        self.assertEqual(len(objdump_cmds), 1)
        self.assertIn("-d", objdump_cmds[0])
        self.assertNotIn("-dC", objdump_cmds[0])
        self.assertIn("--disassemble=_ZN5mibz24runs13front_avx2_u817h4444E", objdump_cmds[0])

    def test_check_identity_passes_with_nonzero_instructions(self):
        nm_base_raw = (
            "0000000000001000 t _ZN5mibz25block16decode_runs_bmi217h1111E\n"
            "0000000000002000 t _ZN5mibz24runs10front_avx217h2222E\n"
        )
        nm_base_dem = (
            "0000000000001000 t mibz2::block::decode_runs_bmi2\n"
            "0000000000002000 t mibz2::runs::front_avx2\n"
        )
        nm_cand_raw = (
            "0000000000001000 t _ZN5mibz25block24decode_runs_compact_bmi217h3333E\n"
            "0000000000002000 t _ZN5mibz24runs13front_avx2_u817h4444E\n"
        )
        nm_cand_dem = (
            "0000000000001000 t mibz2::block::decode_runs_compact_bmi2\n"
            "0000000000002000 t mibz2::runs::front_avx2_u8\n"
        )

        def fake_output(*args, **kwargs):
            if args[:2] == ("nm", "-p"):
                return nm_base_raw if "base" in args[2] else nm_cand_raw
            if args[:2] == ("nm", "-pC"):
                return nm_base_dem if "base" in args[2] else nm_cand_dem
            if args[0] == "objdump":
                sym = args[3]
                if "decode_runs_bmi2" in sym:
                    return "  1000:\tshlx %rax,%rbx,%rcx\n  1005:\tshrx %rax,%rbx,%rcx\n"
                if "decode_runs_compact_bmi2" in sym:
                    return "  1000:\tshlx %rax,%rbx,%rcx\n  1005:\tshrx %rax,%rbx,%rcx\n"
                if "front_avx2_u8" in sym:
                    return "  2000:\tvpcmpeqb %ymm0,%ymm1,%ymm2\n  2005:\tvpmovmskb %ymm2,%eax\n"
                if "front_avx2" in sym:
                    return (
                        "  2000:\tvpermq $0xd8,%ymm0,%ymm1\n  2005:\tvpackuswb %ymm1,%ymm2,%ymm3\n"
                    )
            raise AssertionError(f"unexpected command: {args}")

        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            bins = {"base_ab": Path("/tmp/base-ab"), "cand_ab": Path("/tmp/cand-ab")}
            with mock.patch.object(u8, "output", side_effect=fake_output):
                info = u8.check_identity(out, bins)
            self.assertTrue(info["identity_ok"])
            self.assertEqual(info["cand"]["decode_runs"]["vzeroupper"], 0)
            self.assertEqual(info["cand"]["front"]["vpermq"], 0)
            self.assertGreater(info["cand"]["front"]["instructions"], 0)


class RegistrationTests(unittest.TestCase):
    def test_registration_and_just_recipe_match_constants(self):
        reg = u8.REGISTRATION.read_text(encoding="utf-8")
        self.assertIn(u8.BASE, reg)
        self.assertIn("--settle 2", reg)
        self.assertIn("0.985", reg)
        self.assertIn("0.995", reg)
        self.assertIn("0.970", reg)
        self.assertIn("0.975", reg)
        self.assertIn("1.005", reg)
        self.assertIn("1.010", reg)
        just_txt = (u8.ROOT / ".just/u8-syms-i9.just").read_text(encoding="utf-8")
        self.assertIn("bench-u8-syms-i9", just_txt)
        self.assertIn("bench/u8_syms_i9.py", just_txt)
        self.assertIn("bench/bundle.sh", just_txt)
        justfile_txt = (u8.ROOT / "Justfile").read_text(encoding="utf-8")
        self.assertIn('import ".just/u8-syms-i9.just"', justfile_txt)


if __name__ == "__main__":
    unittest.main()
