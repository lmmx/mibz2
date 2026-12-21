#!/usr/bin/env python3
"""Offline & local pre-dispatch validator for bench-factorial-sstar-guardrail-followup-i9."""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARENT = HERE.parent
ROOT = PARENT.parent.parent.parent
ASM_CHECK = PARENT / "asm_check.py"
RUNNER_SRC = HERE / "runner.rs"
ALIGN = "-C llvm-args=-x86-branches-within-32B-boundaries"
BASE_FEATS = "par-fused,worker-kernel-stack"
CAND_FEATS = "par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2"

RUNS = ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2"
PATTERN = ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2"
ONEBYTE = ROOT / "research/composition-probes/middle-workers-open/onebyte.bz2"
MALFORMED_DIR = ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"


def git_status() -> str:
    """Return porcelain git status of the repository root."""
    return subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True)


def main() -> None:
    """Run syntax, schema, self-test, #3820 asm, exactness, malformed, and smoke checks."""
    subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
    print("OK: bash -n run.sh")

    pred = json.loads((HERE / "prediction.json").read_text())
    assert pred["baseline_features"] == BASE_FEATS
    assert pred["candidate_features"] == CAND_FEATS
    assert set(pred["cells"].keys()) == {"runs_10t", "pattern_10t"}
    print("OK: prediction.json schema")

    subprocess.run([sys.executable, str(HERE / "score.py"), "--self-test"], check=True)

    has_corpora = (ROOT / "corpora/wikidata.bz2").is_file()
    builds = ("default", "jcc32") if has_corpora else ("default",)

    status_before = git_status()
    target_cache = ROOT / "target/factorial-sstar-guardrail-followup-validate"
    with tempfile.TemporaryDirectory() as td:
        tree = Path(td) / "src"
        tree.mkdir(parents=True)
        for name in ("Cargo.toml", "Cargo.lock", "README.md", "rust-toolchain.toml"):
            src = ROOT / name
            if src.exists():
                shutil.copy2(src, tree / name)
        for dname in ("src", "benches", "tests", "examples"):
            src = ROOT / dname
            if src.exists():
                shutil.copytree(src, tree / dname)
        (tree / "src/bin").mkdir(parents=True, exist_ok=True)
        shutil.copy2(RUNNER_SRC, tree / "src/bin/guardrail_followup_e2e.rs")

        for build in builds:
            bins = {}
            for arm, feats, asm_flags in (
                ("base", BASE_FEATS, ""),
                ("cand", CAND_FEATS, "R,B,S,M"),
            ):
                tdir = target_cache / f"{build}-{arm}"
                env = dict(os.environ, CARGO_TARGET_DIR=str(tdir))
                if build == "jcc32":
                    env["RUSTFLAGS"] = ALIGN
                subprocess.run(
                    ["cargo", "build", "--quiet", "--release", "--locked", "--features", feats, "--bin", "guardrail_followup_e2e"],
                    cwd=tree, env=env, check=True,
                )
                bin_path = tdir / "release/guardrail_followup_e2e"
                asm_cmd = [sys.executable, str(ASM_CHECK), str(bin_path), build]
                if asm_flags:
                    asm_cmd.append(asm_flags)
                asm_cmd.append("--require-h2")
                asm_res = subprocess.run(asm_cmd, text=True, capture_output=True)
                assert asm_res.returncode == 0, f"#3820 asm_check failed for {build}:{arm}:\n{asm_res.stdout}\n{asm_res.stderr}"
                bins[arm] = bin_path
                print(f"OK #3820 asm_check: {build}:{arm} flags=[{asm_flags}]")

            for cname, cpath, fmult in (
                ("runs_x8", RUNS, "8"),
                ("pattern_x8", PATTERN, "8"),
                ("onebyte", ONEBYTE, "1"),
            ):
                if not cpath.exists():
                    print(f"SKIP missing corpus {cname}: {cpath}")
                    continue
                for t in ("1", "10"):
                    ob = subprocess.check_output([str(bins["base"]), "--check", t, str(cpath), fmult], text=True).strip()
                    oc = subprocess.check_output([str(bins["cand"]), "--check", t, str(cpath), fmult], text=True).strip()
                    assert ob == oc, f"EXACTNESS MISMATCH {build}:{cname}_{t}t: base=[{ob}] cand=[{oc}]"
                print(f"OK exactness: {build}:{cname} (1T & 10T)")

            if RUNS.exists():
                jb = json.loads(subprocess.check_output([str(bins["base"]), "--bench", "10", str(RUNS), "8", "2"], text=True))
                jc = json.loads(subprocess.check_output([str(bins["cand"]), "--bench", "10", str(RUNS), "8", "2"], text=True))
                assert jb["sha256"] == jc["sha256"] and jb["inner_reps"] == 2 and jc["file_mult"] == 8
                sb = json.loads(subprocess.check_output([str(bins["base"]), "--stat", "10", str(RUNS), "8", "2"], text=True))
                assert sb["file_mult"] == 8 and sb["stat_reps"] == 2
                print(f"OK smoke --bench/--stat: {build}:runs_x8 (inner_reps=2)")

            mal_files = sorted(MALFORMED_DIR.glob("*.bz2")) if MALFORMED_DIR.exists() else []
            for mf in mal_files:
                for t in ("1", "10"):
                    mb = subprocess.check_output([str(bins["base"]), "--malformed", t, str(mf)], text=True).strip()
                    mc = subprocess.check_output([str(bins["cand"]), "--malformed", t, str(mf)], text=True).strip()
                    assert mb == mc, f"MALFORMED MISMATCH {build}:{mf.name}_{t}t: base=[{mb}] cand=[{mc}]"
            print(f"OK malformed parity: {build} ({len(mal_files)} files, 1T & 10T)")

    status_after = git_status()
    assert status_before == status_after, f"validate.py mutated git status!\nbefore:\n{status_before}\nafter:\n{status_after}"
    print("OK: git status unchanged before/after scratch --locked build")
    print("VALIDATION PASS")


if __name__ == "__main__":
    main()
