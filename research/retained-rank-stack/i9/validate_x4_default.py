#!/usr/bin/env python3
"""Dry-run validator for `bench-retained-rank-stack-x4-default-i9`."""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
RUNNER_SRC = ROOT / "research/retained-rank-stack/runner.rs"


def run(cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"command failed ({p.returncode}): {' '.join(cmd)}\nstdout:\n{p.stdout}\nstderr:\n{p.stderr}")
    return p.stdout


def git_status() -> str:
    return subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True)


def write_synth(d: Path, *, rounds: int = 24, ratio: float = 0.965, inst: float = 0.95, l1: float = 0.985, pct: float = 100.0, with_exact: bool = True, with_asm: bool = True, with_perf: bool = True) -> None:
    d.mkdir(parents=True, exist_ok=True)
    if with_exact:
        (d / "exactness.txt").write_text("OK default:wikidata_x4_10t abc 100 1 0\n")
    if with_asm:
        (d / "asm_check.txt").write_text("OK default:base front matches %ymm\nOK default:cand rank_nodes_from_edges=present\n")
    rows = []
    for r in range(1, rounds + 1):
        jitter = 1.0 + (0.002 if r % 2 == 0 else -0.002)
        rows.append(json.dumps({
            "build": "default", "cell": "wikidata_x4_10t", "round": r,
            "base": {"wall_ms": 102.0, "cpu_s": 0.95, "rss_kb": 60000, "bytes": 100, "blocks": 1, "fallback": False, "sha256": "abc"},
            "cand": {"wall_ms": 102.0 * ratio * jitter, "cpu_s": 0.92, "rss_kb": 60000, "bytes": 100, "blocks": 1, "fallback": False, "sha256": "abc"},
        }))
    (d / "timings.jsonl").write_text("\n".join(rows) + "\n")
    if with_perf:
        (d / "perf_stat.json").write_text(json.dumps({
            "default:wikidata_x4_10t": {
                "instructions": {"base": 1000.0, "cand": 1000.0 * inst, "base_pct_enabled": pct, "cand_pct_enabled": pct},
                "cycles": {"base": 1000.0, "cand": 970.0, "base_pct_enabled": pct, "cand_pct_enabled": pct},
                "L1-dcache-load-misses": {"base": 1000.0, "cand": 1000.0 * l1, "base_pct_enabled": pct, "cand_pct_enabled": pct},
                "l2_rqsts.miss": {"base": 1000.0, "cand": 995.0, "base_pct_enabled": pct, "cand_pct_enabled": pct},
                "l2_rqsts.references": {"base": 1000.0, "cand": 990.0, "base_pct_enabled": pct, "cand_pct_enabled": pct},
                "branch-misses": {"base": 1000.0, "cand": 1000.0, "base_pct_enabled": pct, "cand_pct_enabled": pct},
                "LLC-load-misses": {"base": 1000.0, "cand": 1000.0, "base_pct_enabled": pct, "cand_pct_enabled": pct},
            }
        }))


def main() -> None:
    run_sh = HERE / "run-x4-default.sh"
    run(["bash", "-n", str(run_sh)])
    src = run_sh.read_text()
    for token in (
        "exec 3>&1 4>&2",
        "exec 1>&3 2>&4",
        "bash bench/bundle.sh",
        "--locked",
        "git status --porcelain --untracked-files=no",
        "asm_check.txt",
        "retained.rs",
        "induced_out_scratch_flat_with",
        "score_x4_default.py",
    ):
        assert token in src, f"run-x4-default.sh missing required token: {token}"

    status_before = git_status()

    with tempfile.TemporaryDirectory(prefix="validate-rr-x4def-") as td:
        td_path = Path(td)
        tree = td_path / "src"
        (tree / "src/bin").mkdir(parents=True)
        for item in ("Cargo.toml", "Cargo.lock", "README.md", "rust-toolchain.toml", "src", "benches", "tests", "examples"):
            p = ROOT / item
            if p.is_dir():
                shutil.copytree(p, tree / item, dirs_exist_ok=True)
            elif p.is_file():
                shutil.copy2(p, tree / item)
        shutil.copy2(RUNNER_SRC, tree / "src/bin/retained_stack_e2e.rs")

        raw = (b'{"id":"Q1","v":"alpha beta gamma"}\n' * 6000) + (b"Z" * 16_000)
        bz2_path = td_path / "smoke.bz2"
        bz2_path.write_bytes(subprocess.run(["bzip2", "-c", "-1"], input=raw, capture_output=True, check=True).stdout)

        tdir = ROOT / "target/validate-rr-x4def"
        env = dict(os.environ, CARGO_TARGET_DIR=str(tdir))
        bins: dict[str, Path] = {}
        for arm, feats in (("base", "par-fused,worker-kernel-stack"), ("cand", "par-fused,worker-kernel-stack,retained-ranks")):
            run(["cargo", "build", "-q", "--release", "--locked", "--features", feats, "--bin", "retained_stack_e2e"], cwd=tree, env=env)
            dst = td_path / f"bin-{arm}"
            shutil.copy2(tdir / "release/retained_stack_e2e", dst)
            bins[arm] = dst

        # Extract the exact inline asm check from run-x4-default.sh and execute it live.
        marker_start = src.index("python3 - \"$B/bin-default-base\" \"$B/bin-default-cand\" <<'PY'")
        py_body = src[marker_start:].split("\n", 1)[1].split("\nPY\n", 1)[0]
        asm_out = run([sys.executable, "-c", py_body, str(bins["base"]), str(bins["cand"])])
        print(asm_out.strip())

        out_b = run([str(bins["base"]), "--check", "4", str(bz2_path)]).strip()
        out_c = run([str(bins["cand"]), "--check", "4", str(bz2_path)]).strip()
        assert out_b == out_c, f"exactness mismatch: {out_b} vs {out_c}"
        print(f"OK exactness: {out_c}")

        # Unit-test score_x4_default.py
        pred_p = HERE / "prediction.json"
        for label, kw, want in (
            ("pass", {}, "PASS"),
            ("no_win", dict(ratio=1.005), "NO_WIN"),
            ("unexp_noperf", dict(with_perf=False), "UNEXPLAINED"),
            ("unexp_mux", dict(pct=80.0), "UNEXPLAINED"),
            ("unexp_flat", dict(inst=1.001, l1=1.001), "UNEXPLAINED"),
            ("stop_noex", dict(with_exact=False), "STOP"),
            ("stop_noasm", dict(with_asm=False), "STOP"),
            ("stop_inc", dict(rounds=10), "STOP"),
        ):
            d = td_path / f"s-{label}"
            write_synth(d, **kw)
            out = run([sys.executable, str(HERE / "score_x4_default.py"), str(d), str(pred_p)])
            assert f"VERDICT: {want}" in out, f"{label}: got {out!r}, expected {want}"

    status_after = git_status()
    assert status_before == status_after, f"git status changed!\nbefore:\n{status_before}\nafter:\n{status_after}"
    print("validate-bench-retained-rank-stack-x4-default-i9: ALL PASS")


if __name__ == "__main__":
    main()
