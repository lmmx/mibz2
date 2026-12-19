#!/usr/bin/env python3
"""Build, exactness-check, malformed-check, and benchmark all worker-side levers on 10t_par_fused.

Arms (all built on top of `par-fused` via `worker_stack_bench.rs`, real public API):
  - pf_base:   --features par-fused
  - pf_v6b:    --features par-fused,elim-v6b
  - pf_p6:     --features par-fused,spell-inline-long
  - pf_v6b_p6: --features par-fused,elim-v6b,spell-inline-long
  - pf_r7a:    --features par-fused,wire-branchless
  - pf_r7b:    --features par-fused,chase-wide-const-bits
  - pf_stack:  --features par-fused,worker-kernel-stack (V6b + P6 + r7a + r7b)
"""

from __future__ import annotations

import json
import os
import random
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
HARNESS = HERE / "i9" / "harness" / "worker_stack_bench.rs"
OUT = HERE / "results"
BINS = ROOT / "target" / "wks-bins"

ARMS: list[tuple[str, str]] = [
    ("pf_base", "par-fused"),
    ("pf_v6b", "par-fused,elim-v6b"),
    ("pf_p6", "par-fused,spell-inline-long"),
    ("pf_v6b_p6", "par-fused,elim-v6b,spell-inline-long"),
    ("pf_r7a", "par-fused,wire-branchless"),
    ("pf_r7b", "par-fused,chase-wide-const-bits"),
    ("pf_stack", "par-fused,worker-kernel-stack"),
]

BUILDS: dict[str, dict[str, str]] = {
    "default": {},
    "jcc32": {"RUSTFLAGS": "-C llvm-args=-x86-branches-within-32B-boundaries"},
}


def build_arms(build_names: list[str], arm_names: list[str]) -> None:
    """Build the requested par-fused benchmark arms across selected compiler profiles."""
    BINS.mkdir(parents=True, exist_ok=True)
    tmp_ex = ROOT / "examples" / "worker_stack_bench.rs"
    shutil.copy2(HARNESS, tmp_ex)
    try:
        arm_map = dict(ARMS)
        for b in build_names:
            tdir = ROOT / f"target-wks-{b}"
            env = os.environ.copy()
            env.pop("RUSTFLAGS", None)
            env.update(BUILDS[b])
            for arm in arm_names:
                feats = arm_map[arm]
                dst = BINS / f"wsb-{b}-{arm}"
                cmd = [
                    "cargo",
                    "build",
                    "--release",
                    "--target-dir",
                    str(tdir),
                    "--features",
                    feats,
                    "--example",
                    "worker_stack_bench",
                ]
                print(f"[build] {b}/{arm}: features={feats}", flush=True)
                subprocess.run(cmd, cwd=ROOT, env=env, check=True)
                shutil.copy2(tdir / "release" / "examples" / "worker_stack_bench", dst)
    finally:
        if tmp_ex.exists():
            tmp_ex.unlink()


def run_one(exe: Path, mode: str, threads: int, corpus: Path, verify: bool = False) -> dict:
    """Execute one worker_stack_bench child process and return its parsed JSON record."""
    cmd = []
    if mode == "1t_oneshot":
        cmd = ["taskset", "-c", "0"]
    elif mode == "1t_fused":
        cmd = ["taskset", "-c", "0,1"]
    cmd += [str(exe), "--mode", mode, "--threads", str(threads), "--file", str(corpus)]
    if verify:
        cmd.append("--verify-sha")
    res = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=True)
    return json.loads(res.stdout.strip().splitlines()[-1])


def bootstrap_ci(vals: list[float], n_boot: int = 2000) -> tuple[float, float, float]:
    """Compute the median and bootstrap 95% confidence interval for a sample sequence."""
    med = statistics.median(vals)
    rng = random.Random(42)
    n = len(vals)
    boots = sorted(statistics.median(rng.choices(vals, k=n)) for _ in range(n_boot))
    return med, boots[int(0.025 * n_boot)], boots[int(0.975 * n_boot)]


def cmd_exact() -> None:
    """Verify SHA-256 exactness across all builds, arms, corpora, and decode modes."""
    OUT.mkdir(parents=True, exist_ok=True)
    corpora = [
        ROOT / "corpora/wikidata.bz2",
        ROOT / "corpora/gen/text.bz2",
        ROOT / "corpora/gen/random.bz2",
        ROOT / "corpora/gen/onebyte.bz2",
        ROOT / "corpora/gen/pattern.bz2",
        ROOT / "corpora/gen/runs.bz2",
        ROOT / "corpora/gen/records.bz2",
    ]
    modes = [("10t_par_fused", 4), ("1t_oneshot", 1), ("1t_fused", 1)]
    ref: dict[tuple[str, str], tuple[int, str]] = {}
    rows = []
    for b in BUILDS:
        for arm, _ in ARMS:
            exe = BINS / f"wsb-{b}-{arm}"
            for c in corpora:
                for mode, thr in modes:
                    d = run_one(exe, mode, thr, c, verify=True)
                    key = (c.name, mode)
                    val = (d["out_bytes"], d["sha256"])
                    if key not in ref:
                        ref[key] = val
                    else:
                        assert val == ref[key], f"MISMATCH {b}/{arm} {key}: {val} != {ref[key]}"
                    rows.append((b, arm, c.name, mode, d["out_bytes"], d["sha256"]))
    (OUT / "par-fused-exactness.tsv").write_text(
        "build\tarm\tcorpus\tmode\tout_bytes\tsha256\n"
        + "\n".join("\t".join(map(str, r)) for r in rows)
        + "\n"
    )
    print(f"[exact] PASS: {len(rows)}/{len(rows)} cells SHA-256 identical to pf_base", flush=True)


def cmd_bench(rounds: int = 9) -> None:
    """Run interleaved order-rotated VM benchmarks and write JSONL samples."""
    OUT.mkdir(parents=True, exist_ok=True)
    wk = ROOT / "corpora/wikidata.bz2"
    txt = ROOT / "corpora/gen/text.bz2"
    raw_path = OUT / "par-fused-vm-timings.jsonl"
    arm_names = [a for a, _ in ARMS]
    records = []

    cells = [
        ("wikidata", wk, "10t_par_fused", 4, rounds),
        ("wikidata", wk, "1t_fused", 1, rounds),
        ("wikidata", wk, "1t_oneshot", 1, rounds),
        ("text", txt, "1t_oneshot", 1, min(rounds, 7)),
    ]

    for b in BUILDS:
        for cname, cpath, mode, thr, n_rounds in cells:
            print(
                f"\n=== BENCH build={b} corpus={cname} mode={mode} (T={thr}) rounds={n_rounds} ===",
                flush=True,
            )
            for r in range(n_rounds):
                order = arm_names[r % len(arm_names) :] + arm_names[: r % len(arm_names)]
                if r % 2 == 1:
                    order = list(reversed(order))
                for arm in order:
                    exe = BINS / f"wsb-{b}-{arm}"
                    d = run_one(exe, mode, thr, cpath, verify=False)
                    records.append(
                        {
                            "build": b,
                            "corpus": cname,
                            "mode": mode,
                            "threads": thr,
                            "round": r,
                            "arm": arm,
                            "wall_s": d["wall_s"],
                            "cpu_s": d["cpu_s"],
                            "sys_s": d["sys_s"],
                            "minflt": d["minflt"],
                            "rss_kb": d["rss_kb"],
                        }
                    )
            print(
                f"  {'arm':10s} {'wall_ms':>9s} {'ratio_wall [95% CI]':>26s} {'cpu_ms':>9s} {'ratio_cpu [95% CI]':>26s} {'rss_kb':>8s}"
            )
            by_ra = {
                (x["round"], x["arm"]): x
                for x in records
                if x["build"] == b and x["corpus"] == cname and x["mode"] == mode
            }
            for arm in arm_names:
                ws = [by_ra[(r, arm)]["wall_s"] * 1000.0 for r in range(n_rounds)]
                cs = [by_ra[(r, arm)]["cpu_s"] * 1000.0 for r in range(n_rounds)]
                rw = [
                    by_ra[(r, arm)]["wall_s"] / by_ra[(r, "pf_base")]["wall_s"]
                    for r in range(n_rounds)
                ]
                rc = [
                    by_ra[(r, arm)]["cpu_s"] / by_ra[(r, "pf_base")]["cpu_s"]
                    for r in range(n_rounds)
                ]
                wm, _, _ = bootstrap_ci(ws)
                cm, _, _ = bootstrap_ci(cs)
                rwm, rwlo, rwhi = bootstrap_ci(rw)
                rcm, rclo, rchi = bootstrap_ci(rc)
                rss = int(statistics.median(by_ra[(r, arm)]["rss_kb"] for r in range(n_rounds)))
                print(
                    f"  {arm:10s} {wm:9.2f} {rwm:8.4f} [{rwlo:.4f}, {rwhi:.4f}] "
                    f"{cm:9.2f} {rcm:8.4f} [{rclo:.4f}, {rchi:.4f}] {rss:8d}",
                    flush=True,
                )
    raw_path.write_text("\n".join(json.dumps(x) for x in records) + "\n")
    print(f"\n[bench] wrote {len(records)} samples to {raw_path}", flush=True)


if __name__ == "__main__":
    act = sys.argv[1] if len(sys.argv) > 1 else "all"
    if act == "build":
        bs = [sys.argv[2]] if len(sys.argv) > 2 else list(BUILDS.keys())
        arms = sys.argv[3].split(",") if len(sys.argv) > 3 else [a for a, _ in ARMS]
        build_arms(bs, arms)
    elif act == "exact":
        cmd_exact()
    elif act == "bench":
        cmd_bench(int(sys.argv[2]) if len(sys.argv) > 2 else 9)
    elif act == "all":
        build_arms(list(BUILDS.keys()), [a for a, _ in ARMS])
        cmd_exact()
        cmd_bench(9)
    else:
        raise SystemExit(f"unknown action: {act}")
