#!/usr/bin/env python3
"""Offline pre-dispatch validator for research/retained-rank-stack/i9.

Checks:
  1. `bash -n run.sh`
  2. `prediction.json` schema, timing predictions, and registered counter predictions
  3. `score.py` on synthetic PROMOTE, UNEXPLAINED (counter absent), STOP (hash/fallback),
     and HOLD (guardrail breach) bundles
  4. Scratch `--locked` build of `runner.rs` for BOTH `par-fused,worker-kernel-stack` and
     `par-fused,worker-kernel-stack,retained-ranks`, confirming `git status --porcelain`
     is identical before and after
  5. Exact SHA-256 byte-for-byte parity on all 6 corpora + `onebyte.bz2` (1T & 10T) and
     exact malformed-input parity across all files in malformed/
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
PKG = HERE.parent
ROOT = PKG.parent.parent
sys.path.insert(0, str(HERE))
from score import score_run  # noqa: E402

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


def make_synth_dir(
    tmp: Path,
    name: str,
    *,
    wd_ratio: float = 0.962,
    guard_ratio: float = 1.000,
    inst_ratio: float = 0.975,
    l1_ratio: float = 0.970,
    l2_ratio: float = 0.980,
    hash_mismatch: bool = False,
    fallback: bool = False,
) -> Path:
    d = tmp / name
    d.mkdir(parents=True, exist_ok=True)
    rows = []
    cells = [
        ("wikidata_x4_10t", 100.0, wd_ratio),
        ("wikidata_x1_1t", 210.0, wd_ratio),
        ("text_10t", 12.0, 1.0),
        ("text_1t", 24.0, 1.0),
        ("runs_10t", 1.5, guard_ratio),
        ("runs_1t", 0.7, 1.0),
        ("pattern_10t", 5.8, 1.0),
        ("pattern_1t", 5.1, 1.0),
        ("records_10t", 12.4, 1.0),
        ("records_1t", 23.7, 1.0),
        ("random_10t", 12.6, 1.0),
        ("random_1t", 20.7, 1.0),
    ]
    for build in ("default", "jcc32"):
        for cell, base_ms, ratio in cells:
            for r in range(1, 7):
                jitter = 1.0 + (r - 3.5) * 0.0005
                rows.append({
                    "build": build,
                    "cell": cell,
                    "round": r,
                    "base": {"wall_ms": base_ms, "cpu_s": 0.1, "rss_kb": 10000, "bytes": 100, "blocks": 1, "fallback": False, "sha256": "aaa"},
                    "cand": {"wall_ms": base_ms * ratio * jitter, "cpu_s": 0.1, "rss_kb": 10000, "bytes": 100, "blocks": 1, "fallback": fallback, "sha256": "bbb" if hash_mismatch else "aaa"},
                })
    (d / "timings.jsonl").write_text("\n".join(json.dumps(x) for x in rows) + "\n")
    perf = {}
    for build in ("default", "jcc32"):
        perf[f"{build}:wikidata_x4_10t"] = {
            "instructions": {"base": 1e10, "cand": 1e10 * inst_ratio},
            "cycles": {"base": 5e9, "cand": 5e9 * wd_ratio},
            "L1-dcache-load-misses": {"base": 2e8, "cand": 2e8 * l1_ratio},
            "l2_rqsts.miss": {"base": 1.7e8, "cand": 1.7e8 * l2_ratio},
            "l2_rqsts.references": {"base": 3.8e8, "cand": 3.8e8 * l2_ratio},
            "branch-misses": {"base": 4.2e7, "cand": 4.2e7 * 0.99},
            "LLC-load-misses": {"base": 1e6, "cand": 1e6 * 1.00},
        }
    (d / "perf_stat.json").write_text(json.dumps(perf))
    (d / "exactness.txt").write_text("OK dummy\n")
    return d


def git_status() -> str:
    return subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True)


def main() -> None:
    # 1. Shell syntax check
    subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
    print("OK: bash -n run.sh")

    # 2. prediction.json schema check
    pred = json.loads((HERE / "prediction.json").read_text())
    for key in ("timing_predictions", "counter_predictions_10t_x4", "mechanism_confirmation_rule"):
        assert key in pred, f"missing {key} in prediction.json"
    for build in ("default", "jcc32"):
        assert "wikidata_x4_10t" in pred["timing_predictions"][build]
        for c in ("text", "runs", "pattern", "records", "random"):
            assert f"{c}_10t" in pred["timing_predictions"][build]
            assert f"{c}_1t" in pred["timing_predictions"][build]
    for ev in ("instructions", "L1-dcache-load-misses", "l2_rqsts.miss"):
        assert pred["counter_predictions_10t_x4"][ev]["required_for_mechanism"] is True
    print("OK: prediction.json schema and counter predictions")

    # 3. Synthetic score.py verdict boundary checks
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        assert score_run(make_synth_dir(tmp, "promote"))["verdict"] == "PROMOTE"
        assert score_run(make_synth_dir(tmp, "unexplained", inst_ratio=1.001, l1_ratio=1.001, l2_ratio=1.001))["verdict"] == "UNEXPLAINED"
        assert score_run(make_synth_dir(tmp, "hold_guard", guard_ratio=1.12))["verdict"] == "HOLD"
        assert score_run(make_synth_dir(tmp, "hold_noise", wd_ratio=1.005))["verdict"] == "HOLD"
        assert score_run(make_synth_dir(tmp, "stop_hash", hash_mismatch=True))["verdict"] == "STOP"
        assert score_run(make_synth_dir(tmp, "stop_fb", fallback=True))["verdict"] == "STOP"
        # Missing exactness.txt -> STOP
        d_noex = make_synth_dir(tmp, "stop_noex")
        (d_noex / "exactness.txt").unlink()
        assert score_run(d_noex)["verdict"] == "STOP"
        # Passing malformed exactness line containing "ERR " -> PROMOTE
        d_malok = make_synth_dir(tmp, "promote_mal_err")
        (d_malok / "exactness.txt").write_text("OK default:wikidata_x4_10t abc\nOK malformed:default:foo.bz2_1t ERR RunTooLong\n")
        assert score_run(d_malok)["verdict"] == "PROMOTE"
        # Mismatch malformed exactness line -> STOP
        d_malbad = make_synth_dir(tmp, "stop_mal_mismatch")
        (d_malbad / "exactness.txt").write_text("MISMATCH malformed:default:foo.bz2_1t base=[ERR BlockCrc] cand=[ERR RunTooLong]\n")
        assert score_run(d_malbad)["verdict"] == "STOP"
        # Incomplete cell (only 1 round) -> STOP
        d_inc = make_synth_dir(tmp, "stop_inc")
        kept = [ln for ln in (d_inc / "timings.jsonl").read_text().splitlines() if not (json.loads(ln)["build"] == "jcc32" and json.loads(ln)["cell"] == "runs_1t" and json.loads(ln)["round"] > 1)]
        (d_inc / "timings.jsonl").write_text("\n".join(kept) + "\n")
        assert score_run(d_inc)["verdict"] == "STOP"
        # Missing cell -> STOP
        d_miss = make_synth_dir(tmp, "stop_miss")
        kept2 = [ln for ln in (d_miss / "timings.jsonl").read_text().splitlines() if '"random_1t"' not in ln]
        (d_miss / "timings.jsonl").write_text("\n".join(kept2) + "\n")
        assert score_run(d_miss)["verdict"] == "STOP"
        # Multiplexed required counter (<95% enabled) -> UNEXPLAINED
        d_mux = make_synth_dir(tmp, "unexplained_mux")
        perf_m = json.loads((d_mux / "perf_stat.json").read_text())
        perf_m["default:wikidata_x4_10t"]["instructions"]["base_pct_enabled"] = 80.0
        (d_mux / "perf_stat.json").write_text(json.dumps(perf_m))
        assert score_run(d_mux)["verdict"] == "UNEXPLAINED"
    print("OK: score.py synthetic verdicts (PROMOTE / UNEXPLAINED / mux / HOLD / STOP / incomplete / malformed)")

    # 4. Real scratch --locked build + exactness & malformed parity
    status_before = git_status()
    target_cache = ROOT / "target/retained-rank-stack-validate"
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
        shutil.copy2(PKG / "runner.rs", tree / "src/bin/retained_stack_e2e.rs")

        bins = {}
        for arm, feats in (
            ("base", "par-fused,worker-kernel-stack"),
            ("cand", "par-fused,worker-kernel-stack,retained-ranks"),
        ):
            tdir = target_cache / arm
            env = dict(os.environ, CARGO_TARGET_DIR=str(tdir))
            subprocess.run(
                ["cargo", "build", "--quiet", "--release", "--locked", "--features", feats, "--bin", "retained_stack_e2e"],
                cwd=tree, env=env, check=True,
            )
            bins[arm] = tdir / "release/retained_stack_e2e"

        for cname, cpath in CORPORA:
            if not cpath.exists():
                print(f"SKIP missing corpus {cname}: {cpath}")
                continue
            for t in ("1", "10"):
                ob = subprocess.check_output([str(bins["base"]), "--check", t, str(cpath)], text=True).strip()
                oc = subprocess.check_output([str(bins["cand"]), "--check", t, str(cpath)], text=True).strip()
                assert ob == oc, f"EXACTNESS MISMATCH {cname}_{t}t: base=[{ob}] cand=[{oc}]"
            print(f"OK exactness: {cname} (1T & 10T)")

        mal_files = sorted(MALFORMED_DIR.glob("*.bz2"))
        for mf in mal_files:
            for t in ("1", "10"):
                mb = subprocess.check_output([str(bins["base"]), "--malformed", t, str(mf)], text=True).strip()
                mc = subprocess.check_output([str(bins["cand"]), "--malformed", t, str(mf)], text=True).strip()
                assert mb == mc, f"MALFORMED MISMATCH {mf.name}_{t}t: base=[{mb}] cand=[{mc}]"
        print(f"OK malformed parity: {len(mal_files)} files (1T & 10T)")

    status_after = git_status()
    assert status_before == status_after, f"validate.py mutated git status!\nbefore:\n{status_before}\nafter:\n{status_after}"
    print("OK: git status unchanged before/after scratch --locked build")
    print("VALIDATION PASS")


if __name__ == "__main__":
    main()
