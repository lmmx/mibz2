#!/usr/bin/env python3
"""End-to-end exactness, malformed parity, and interleaved A/B timing benchmark for
`par-fused` vs `par-fused,split-flatq` across default and JCC-32B builds."""
from __future__ import annotations

import json
import math
import os
import shutil
import statistics
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WS = Path(__file__).resolve().parent
RUNNER = WS / "e2e-runner"
RES = WS / "results"

CORPORA = [
    ("wikidata", ROOT / "corpora/wikidata.bz2"),
    ("text", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"),
    ("runs", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2"),
    ("pattern", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2"),
    ("onebyte", ROOT / "research/composition-probes/middle-workers-open/onebyte.bz2"),
    ("random", ROOT / "research/pooled-division/corpora/random.bz2"),
    ("records", ROOT / "research/pooled-division/corpora/records.bz2"),
]

MALFORMED_DIR = ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"


def build_bin(tag: str, split: bool, jcc32: bool) -> Path:
    env = os.environ.copy()
    if jcc32:
        env["RUSTFLAGS"] = "-C llvm-args=-x86-branches-within-32B-boundaries"
    else:
        env.pop("RUSTFLAGS", None)
    scratch_root = ROOT / "target" / "split-flatq-e2e-build"
    scratch_runner = scratch_root / f"runner-{tag}"
    target_dir = scratch_root / f"target-{tag}"
    if scratch_runner.exists():
        shutil.rmtree(scratch_runner)
    scratch_runner.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(RUNNER, scratch_runner)
    toml = scratch_runner / "Cargo.toml"
    text = toml.read_text()
    old = 'path = "../../.."'
    assert old in text, f"expected {old!r} in {toml}"
    toml.write_text(text.replace(old, f'path = "{ROOT}"', 1))
    env["CARGO_TARGET_DIR"] = str(target_dir)
    cmd = ["cargo", "build", "--release", "--locked", "--manifest-path", str(toml)]
    if split:
        cmd += ["--features", "split-flatq"]
    subprocess.run(cmd, cwd=ROOT, env=env, check=True)
    dst = scratch_root / f"split-flatq-e2e-{tag}"
    shutil.copy2(target_dir / "release/split-flatq-e2e", dst)
    return dst


def run_bench_once(exe: Path, corpus: Path, threads: int, reps: int) -> tuple[float, float, int]:
    out = subprocess.check_output([str(exe), "bench", str(corpus), str(threads), str(reps)], text=True).strip()
    med_s, min_s, n_s = out.split("\t")
    return float(med_s), float(min_s), int(n_s)


def paired_ab(base_exe: Path, cand_exe: Path, corpus: Path, threads: int, rounds: int = 10, reps: int = 3) -> dict:
    base_ms, cand_ms, ratios = [], [], []
    for r in range(rounds):
        if r % 2 == 0:
            bm, _, n = run_bench_once(base_exe, corpus, threads, reps)
            cm, _, n2 = run_bench_once(cand_exe, corpus, threads, reps)
        else:
            cm, _, n2 = run_bench_once(cand_exe, corpus, threads, reps)
            bm, _, n = run_bench_once(base_exe, corpus, threads, reps)
        assert n == n2
        base_ms.append(bm)
        cand_ms.append(cm)
        ratios.append(cm / bm)
    logs = [math.log(x) for x in ratios]
    gmean = math.exp(sum(logs) / len(logs))
    sd = statistics.stdev(logs) if len(logs) > 1 else 0.0
    se = sd / math.sqrt(len(logs))
    # t_0.975,df=9 = 2.262
    tcrit = 2.262 if len(logs) == 10 else 2.0
    lo = math.exp(sum(logs) / len(logs) - tcrit * se)
    hi = math.exp(sum(logs) / len(logs) + tcrit * se)
    return {
        "base_med_ms": statistics.median(base_ms),
        "cand_med_ms": statistics.median(cand_ms),
        "gmean_ratio": gmean,
        "ci95": [lo, hi],
        "pct_change": (gmean - 1.0) * 100.0,
        "wins": sum(1 for x in ratios if x < 1.0),
        "rounds": rounds,
    }


def main() -> None:
    bins = {
        "base_default": build_bin("base-default", split=False, jcc32=False),
        "cand_default": build_bin("cand-default", split=True, jcc32=False),
        "base_jcc32": build_bin("base-jcc32", split=False, jcc32=True),
        "cand_jcc32": build_bin("cand-jcc32", split=True, jcc32=True),
    }

    print("\n=== 1. EXACTNESS VERIFICATION (1T + 4T vs mibz2::decode) ===")
    for build_name in ("cand_default", "cand_jcc32"):
        for cname, cpath in CORPORA:
            out = subprocess.check_output([str(bins[build_name]), "verify", str(cpath), "4"], text=True).strip()
            print(f"  [{build_name}] {cname:10s}: {out}")

    print("\n=== 2. MALFORMED PARITY VERIFICATION ===")
    for mpath in sorted(MALFORMED_DIR.glob("*.bz2")):
        out = subprocess.check_output([str(bins["cand_jcc32"]), "malformed", str(mpath), "4"], text=True).strip()
        print(f"  {out}")

    print("\n=== 3. INTERLEAVED PAIRED A/B TIMING (10 rotated rounds) ===")
    summary: dict = {}
    for build_tag, bkey, ckey in [
        ("default", "base_default", "cand_default"),
        ("jcc32", "base_jcc32", "cand_jcc32"),
    ]:
        summary[build_tag] = {}
        for cname, cpath, threads, reps in [
            ("wikidata_1t", ROOT / "corpora/wikidata.bz2", 1, 3),
            ("wikidata_4t", ROOT / "corpora/wikidata.bz2", 4, 3),
            ("text_4t", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", 4, 5),
            ("runs_4t", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2", 4, 5),
        ]:
            res = paired_ab(bins[bkey], bins[ckey], cpath, threads=threads, rounds=10, reps=reps)
            summary[build_tag][cname] = res
            print(
                f"  [{build_tag:7s}] {cname:12s}: base={res['base_med_ms']:7.2f} ms | cand={res['cand_med_ms']:7.2f} ms | "
                f"ratio={res['gmean_ratio']:.4f}x [{res['ci95'][0]:.4f}, {res['ci95'][1]:.4f}] ({res['pct_change']:+5.2f}%) wins={res['wins']}/{res['rounds']}"
            )

    (RES / "e2e-split-flatq-vm.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"\nWrote {RES / 'e2e-split-flatq-vm.json'}")


if __name__ == "__main__":
    main()
