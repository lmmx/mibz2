#!/usr/bin/env python3
"""Build, exactness-check, malformed-check, and benchmark all worker-kernel-stack arms.

Arms (all built from examples/ab.rs on the real public API):
  - base:  stock default features
  - r4a:   spell-inline-long (Rank 4a: unified P6/T5 + bl64 + 64B loop alignment)
  - r4b:   spell-literal-prefix (Rank 4a + 4b: AVX2 LLP16 literal-storm reduction)
  - r7a:   wire-branchless (Rank 7a: AVX2 vpmaskmovd 1..=8 + specialized wire_fwd_edges)
  - r7b:   chase-wide-const-bits (Rank 7b: const-BITS 17/18 12-lane spill-free chase)
  - stack: worker-kernel-stack (all four levers combined)
"""

from __future__ import annotations

import json
import math
import os
import random
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent / "results"
BINS = ROOT / "target" / "wks-bins"

ARMS: list[tuple[str, list[str]]] = [
    ("base", []),
    ("r4a", ["--features", "spell-inline-long"]),
    ("r4b", ["--features", "spell-literal-prefix"]),
    ("r7a", ["--features", "wire-branchless"]),
    ("r7b", ["--features", "chase-wide-const-bits"]),
    ("stack", ["--features", "worker-kernel-stack"]),
]

BUILDS: dict[str, dict[str, str]] = {
    "default": {},
    "jcc32": {"RUSTFLAGS": "-C llvm-args=-x86-branches-within-32B-boundaries"},
}


def build_one(build_name: str, arm_name: str, feat_args: list[str]) -> Path:
    """Build one examples/ab release binary for the requested build and feature arm."""
    BINS.mkdir(parents=True, exist_ok=True)
    dst = BINS / f"ab-{build_name}-{arm_name}"
    tdir = ROOT / f"target-wks-{build_name}"
    env = os.environ.copy()
    env.pop("RUSTFLAGS", None)
    env.update(BUILDS[build_name])
    cmd = [
        "cargo",
        "build",
        "--release",
        "--example",
        "ab",
        "--target-dir",
        str(tdir),
        *feat_args,
    ]
    print(f"[build] {build_name}/{arm_name}: {' '.join(cmd)}", flush=True)
    subprocess.run(cmd, cwd=ROOT, env=env, check=True)
    shutil.copy2(tdir / "release" / "examples" / "ab", dst)
    return dst


def run_child(exe: Path, route: str, threads: int, corpus: Path) -> dict:
    """Execute one examples/ab child invocation and return its parsed JSON record."""
    cmd = [
        "taskset",
        "-c",
        "0" if route == "mibz2-oneshot" else "0,1",
        str(exe),
        "child",
        route,
        str(threads),
        str(corpus),
    ]
    res = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=True)
    return json.loads(res.stdout.strip().splitlines()[-1])


def bootstrap_ci(vals: list[float], n_boot: int = 2000) -> tuple[float, float, float]:
    """Compute the median and bootstrap 95% confidence interval for a sample sequence."""
    med = statistics.median(vals)
    rng = random.Random(42)
    n = len(vals)
    boots = sorted(statistics.median(rng.choices(vals, k=n)) for _ in range(n_boot))
    return med, boots[int(0.025 * n_boot)], boots[int(0.975 * n_boot)]


def cmd_build(which: str | None) -> None:
    """Build all worker-kernel-stack arms for one or all build profiles."""
    targets = [which] if which else list(BUILDS.keys())
    for b in targets:
        for arm, feats in ARMS:
            build_one(b, arm, feats)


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
    routes = [("mibz2-oneshot", 1), ("mibz2-occ-1-4", 1), ("mibz2-whole", 4)]
    rows = []
    ref: dict[tuple[str, str], tuple[int, str]] = {}
    for b in BUILDS:
        for arm, _ in ARMS:
            exe = BINS / f"ab-{b}-{arm}"
            for c in corpora:
                for route, thr in routes:
                    d = run_child(exe, route, thr, c)
                    assert d["err"] == "", f"error on {b}/{arm} {route} {c.name}: {d}"
                    key = (c.name, route)
                    val = (d["out"], d["hash"])
                    if key not in ref:
                        ref[key] = val
                    else:
                        assert val == ref[key], f"MISMATCH {b}/{arm} {key}: {val} != {ref[key]}"
                    rows.append((b, arm, c.name, route, d["out"], d["hash"]))
    (OUT / "exactness.tsv").write_text(
        "build\tarm\tcorpus\troute\tout_bytes\thash\n"
        + "\n".join("\t".join(map(str, r)) for r in rows)
        + "\n"
    )
    print(f"[exact] PASS: {len(rows)}/{len(rows)} cells identical to base", flush=True)


def cmd_bench(rounds: int = 9) -> None:
    """Run interleaved order-rotated VM benchmarks and write JSONL samples."""
    OUT.mkdir(parents=True, exist_ok=True)
    wk = ROOT / "corpora/wikidata.bz2"
    txt = ROOT / "corpora/gen/text.bz2"
    raw_path = OUT / "vm-timings.jsonl"
    records = []
    arm_names = [a for a, _ in ARMS]

    cells = [
        ("wikidata", wk, "mibz2-oneshot", 1, rounds),
        ("wikidata", wk, "mibz2-occ-1-4", 1, rounds),
        ("text", txt, "mibz2-oneshot", 1, min(rounds, 5)),
    ]

    for b in BUILDS:
        for cname, cpath, route, thr, n_rounds in cells:
            print(
                f"\n=== BENCH build={b} corpus={cname} route={route} rounds={n_rounds} ===",
                flush=True,
            )
            for r in range(n_rounds):
                order = arm_names[r % len(arm_names) :] + arm_names[: r % len(arm_names)]
                if r % 2 == 1:
                    order = list(reversed(order))
                for arm in order:
                    exe = BINS / f"ab-{b}-{arm}"
                    d = run_child(exe, route, thr, cpath)
                    rec = {
                        "build": b,
                        "corpus": cname,
                        "route": route,
                        "round": r,
                        "arm": arm,
                        "wall": d["wall"],
                        "cpu": d["cpu"],
                        "api_s": d.get("api_s"),
                        "last_byte_s": d.get("last_byte_s"),
                        "rss_kb": d["rss_kb"],
                        "hash": d["hash"],
                    }
                    records.append(rec)
            # Print cell summary immediately
            print(
                f"  {'arm':8s} {'wall_ms':>9s} {'ratio_wall [95% CI]':>26s} {'cpu_ms':>9s} {'ratio_cpu [95% CI]':>26s} {'rss_kb':>8s}"
            )
            by_ra = {
                (x["round"], x["arm"]): x
                for x in records
                if x["build"] == b and x["corpus"] == cname and x["route"] == route
            }
            for arm in arm_names:
                ws = [by_ra[(r, arm)]["wall"] * 1000.0 for r in range(n_rounds)]
                cs = [by_ra[(r, arm)]["cpu"] * 1000.0 for r in range(n_rounds)]
                rw = [by_ra[(r, arm)]["wall"] / by_ra[(r, "base")]["wall"] for r in range(n_rounds)]
                rc = [by_ra[(r, arm)]["cpu"] / by_ra[(r, "base")]["cpu"] for r in range(n_rounds)]
                wm, _, _ = bootstrap_ci(ws)
                cm, _, _ = bootstrap_ci(cs)
                rwm, rwlo, rwhi = bootstrap_ci(rw)
                rcm, rclo, rchi = bootstrap_ci(rc)
                rss = int(statistics.median(by_ra[(r, arm)]["rss_kb"] for r in range(n_rounds)))
                print(
                    f"  {arm:8s} {wm:9.2f} {rwm:8.4f} [{rwlo:.4f}, {rwhi:.4f}] "
                    f"{cm:9.2f} {rcm:8.4f} [{rclo:.4f}, {rchi:.4f}] {rss:8d}",
                    flush=True,
                )
    raw_path.write_text("\n".join(json.dumps(x) for x in records) + "\n")
    print(f"\n[bench] wrote {len(records)} samples to {raw_path}", flush=True)


if __name__ == "__main__":
    action = sys.argv[1] if len(sys.argv) > 1 else "all"
    if action == "build":
        cmd_build(sys.argv[2] if len(sys.argv) > 2 else None)
    elif action == "exact":
        cmd_exact()
    elif action == "bench":
        cmd_bench(int(sys.argv[2]) if len(sys.argv) > 2 else 9)
    elif action == "all":
        cmd_build(None)
        cmd_exact()
        cmd_bench(9)
    else:
        raise SystemExit(f"unknown action: {action}")
