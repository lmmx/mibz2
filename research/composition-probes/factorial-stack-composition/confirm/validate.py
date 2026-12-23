#!/usr/bin/env python3
"""Offline & local pre-dispatch validator for bench-factorial-sstar-confirm-i9.

Checks:
  1. `bash -n run.sh`
  2. `prediction.json` schema, all 12 cells in both builds, and Comet Lake counter specs
  3. `score.py --self-test` covering PROMOTE, delegated text, unresolved_1p5, UNEXPLAINED, mux, HOLD, and STOP
  4. Scratch `--locked` build of `research/retained-rank-stack/runner.rs` for base (`arm00_BASE`) and
     cand (`arm15_RBSM`) in `default` (plus `jcc32` when `corpora/wikidata.bz2` is present locally),
     Standing Rule #3820 `asm_check.py` parity, exactness on all available corpora, and malformed
     parity across all files in malformed/, leaving `git status --porcelain` identical.
"""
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
RUNNER_SRC = ROOT / "research/retained-rank-stack/runner.rs"
ALIGN = "-C llvm-args=-x86-branches-within-32B-boundaries"
BASE_FEATS = "par-fused,worker-kernel-stack"
CAND_FEATS = "par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2"

CORPORA = [
    ("wikidata", ROOT / "corpora/wikidata.bz2"),
    ("text", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"),
    ("runs", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2"),
    ("pattern", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2"),
    ("records", ROOT / "research/pooled-division/corpora/records.bz2"),
    ("random", ROOT / "research/pooled-division/corpora/random.bz2"),
    ("onebyte", ROOT / "research/composition-probes/middle-workers-open/onebyte.bz2"),
]
MALFORMED_DIR = ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"


def git_status() -> str:
    """Return porcelain git status of the repository root."""
    return subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True)


def main() -> None:
    """Run syntax, schema, self-test, #3820 asm, exactness, and malformed checks."""
    subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
    print("OK: bash -n run.sh")

    pred = json.loads((HERE / "prediction.json").read_text())
    for key in (
        "baseline_features",
        "candidate_features",
        "timing_predictions",
        "counter_predictions_10t_x4",
        "mechanism_confirmation_rule",
    ):
        assert key in pred, f"missing {key} in prediction.json"
    assert pred["baseline_features"] == BASE_FEATS
    assert pred["candidate_features"] == CAND_FEATS
    for build in ("default", "jcc32"):
        assert "wikidata_x4_10t" in pred["timing_predictions"][build]
        assert "wikidata_x1_1t" in pred["timing_predictions"][build]
        for c in ("text", "runs", "pattern", "records", "random"):
            assert f"{c}_10t" in pred["timing_predictions"][build]
            assert f"{c}_1t" in pred["timing_predictions"][build]
    for ev in ("instructions", "cycles", "branch-misses", "L1-dcache-load-misses", "l2_rqsts.miss"):
        assert pred["counter_predictions_10t_x4"][ev]["required_for_mechanism"] is True
    print("OK: prediction.json schema and counter predictions")

    subprocess.run([sys.executable, str(HERE / "score.py"), "--self-test"], check=True)

    has_corpora = (ROOT / "corpora/wikidata.bz2").is_file()
    builds = ("default", "jcc32") if has_corpora else ("default",)

    status_before = git_status()
    target_cache = ROOT / "target/factorial-sstar-confirm-validate"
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
        shutil.copy2(RUNNER_SRC, tree / "src/bin/sstar_confirm_e2e.rs")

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
                    ["cargo", "build", "--quiet", "--release", "--locked", "--features", feats, "--bin", "sstar_confirm_e2e"],
                    cwd=tree, env=env, check=True,
                )
                bin_path = tdir / "release/sstar_confirm_e2e"
                asm_cmd = [sys.executable, str(ASM_CHECK), str(bin_path), build]
                if asm_flags:
                    asm_cmd.append(asm_flags)
                asm_cmd.append("--require-h2")
                asm_res = subprocess.run(asm_cmd, text=True, capture_output=True)
                assert asm_res.returncode == 0, f"#3820 asm_check failed for {build}:{arm}:\n{asm_res.stdout}\n{asm_res.stderr}"
                bins[arm] = bin_path
                print(f"OK #3820 asm_check: {build}:{arm} flags=[{asm_flags}]")

            for cname, cpath in CORPORA:
                if not cpath.exists():
                    print(f"SKIP missing corpus {cname}: {cpath}")
                    continue
                for t in ("1", "10"):
                    ob = subprocess.check_output([str(bins["base"]), "--check", t, str(cpath)], text=True).strip()
                    oc = subprocess.check_output([str(bins["cand"]), "--check", t, str(cpath)], text=True).strip()
                    assert ob == oc, f"EXACTNESS MISMATCH {build}:{cname}_{t}t: base=[{ob}] cand=[{oc}]"
                print(f"OK exactness: {build}:{cname} (1T & 10T)")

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
