"""Frozen #2378 physical transfer screen; --smoke exercises plumbing, never supplies evidence."""

from __future__ import annotations

import argparse
import bz2
import hashlib
import json
import math
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "bench"))
from ideal_screen import materialize_smoke_corpus, materialize_wikidata_x4  # noqa: E402
from mtf_fold import paired_ratio_ci  # noqa: E402
from text_knee import InvalidRun, check_baseline_env, check_machine  # noqa: E402

SOURCE_PIN = "c3e4b65ed1cccba3ecba34ef5eb9b8479f2582fd"
SOURCE_PATHS = (
    "src",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".cargo",
    "research/fused-scan-mtf",
    "research/composition-probes/maxruns-fused-segmented",
)
REGISTRATION = "docs/journal/2026-12-03-segmented-u24-transfer/registration.md"
ARMS = ("u32", "u24", "ship", "u32-aa")
PRIMARY = ("wikidata", "text")
GUARDS = ("records", "random", "pattern", "onebyte", "runs")
THREADS = (1, 4, 8, 10, 12)
ROUNDS = 12
DEADLINE_S = 1500


def command(*args, cwd=ROOT, timeout=300, env=None):
    return subprocess.run(
        args, cwd=cwd, env=env, check=True, capture_output=True, text=True, timeout=timeout
    )


def sha256_file(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def reference(path):
    h, size = hashlib.sha256(), 0
    with bz2.open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
            size += len(block)
    return h.hexdigest(), size


def grid(smoke=False):
    if smoke:
        return [("smoke", 1), ("smoke", 4)]
    return [(c, t) for c in PRIMARY for t in THREADS] + [(c, t) for c in GUARDS for t in (1, 8)]


def analyse(rows, cells, rounds, *, validate_aa=True):
    """Fail closed on missing, duplicate, nonpositive or non-finite paired observations."""
    index = {}
    for row in rows:
        key = (row["corpus"], row["threads"], row["round"], row["arm"])
        if key in index or row["wall_ns"] <= 0 or not math.isfinite(row["wall_ns"]):
            raise InvalidRun("duplicate or invalid timing row")
        if not row.get("parity") or row["rss_kib"] <= 0:
            raise InvalidRun("missing parity or RSS")
        index[key] = row
    expected = {(c, t, r, a) for c, t in cells for r in range(rounds) for a in ARMS}
    if set(index) != expected:
        raise InvalidRun("incomplete or unexpected paired cells")
    results = []
    for corpus, threads in cells:
        by_arm = {a: [index[corpus, threads, r, a] for r in range(rounds)] for a in ARMS}
        aa = paired_ratio_ci(
            [v["wall_ns"] for v in by_arm["u32-aa"]], [v["wall_ns"] for v in by_arm["u32"]]
        )
        if validate_aa and not 0.95 <= aa[0] <= 1.05:
            raise InvalidRun(f"A/A offset exceeds 5%: {corpus}/{threads}: {aa[0]}")
        for candidate, base in (
            ("u24", "u32"),
            ("u24", "ship"),
            ("u32", "ship"),
            ("u32-aa", "u32"),
        ):
            cand, ctrl = by_arm[candidate], by_arm[base]
            ratio, lo, hi = paired_ratio_ci(
                [v["wall_ns"] for v in cand], [v["wall_ns"] for v in ctrl]
            )
            rss = paired_ratio_ci([v["rss_kib"] for v in cand], [v["rss_kib"] for v in ctrl])
            results.append(
                {
                    "corpus": corpus,
                    "threads": threads,
                    "candidate": candidate,
                    "base": base,
                    "ratio": ratio,
                    "lo": lo,
                    "hi": hi,
                    "candidate_ms": statistics.median(v["wall_ns"] for v in cand) / 1e6,
                    "base_ms": statistics.median(v["wall_ns"] for v in ctrl) / 1e6,
                    "rss_ratio": rss,
                    "candidate_rss_kib": statistics.median(v["rss_kib"] for v in cand),
                    "base_rss_kib": statistics.median(v["rss_kib"] for v in ctrl),
                    "class": "REGRESSES" if lo > 1 else "GAINS" if hi < 1 else "UNCERTAIN",
                }
            )
    matched = [
        r
        for r in results
        if r["corpus"] in PRIMARY and r["candidate"] == "u24" and r["base"] == "u32"
    ]
    if not matched:
        verdict = "SMOKE"
    elif any(r["class"] == "REGRESSES" for r in matched):
        verdict = "REGRESSES"
    elif any(r["class"] == "GAINS" for r in matched):
        verdict = "PROMISING-TRANSFER"
    else:
        verdict = "INCONCLUSIVE"
    return {"verdict": verdict, "cells": results}


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def summary(out, result):
    lines = [
        "| corpus | threads | comparison | base ms | candidate ms | wall ratio [95% CI] | class |",
        "|---|---:|---|---:|---:|---|---|",
    ]
    for r in result["cells"]:
        lines.append(
            f"| {r['corpus']} | {r['threads']} | {r['candidate']}/{r['base']} | "
            f"{r['base_ms']:.3f} | {r['candidate_ms']:.3f} | "
            f"{r['ratio']:.4f} [{r['lo']:.4f}, {r['hi']:.4f}] | {r['class']} |"
        )
    (out / "summary.md").write_text(result["verdict"] + "\n\n" + "\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    out = args.out.resolve()
    started = time.monotonic()
    meta = {
        "smoke": args.smoke,
        "source_pin": SOURCE_PIN,
        "registration": REGISTRATION,
        "source_paths": SOURCE_PATHS,
        "rounds": 3 if args.smoke else ROUNDS,
        "threads": THREADS,
        "arms": ARMS,
    }
    try:
        check_baseline_env()
        meta["head"] = command("git", "rev-parse", "HEAD").stdout.strip()
        meta["rustc"] = command("rustc", "-Vv").stdout
        meta["dirty"] = command("git", "status", "--porcelain").stdout
        meta["registration_sha256"] = sha256_file(ROOT / REGISTRATION)
        if not args.smoke:
            check_machine(out)
            if "Hypervisor vendor:" in (out / "lscpu.txt").read_text():
                raise InvalidRun("physical target required")
            if not meta["rustc"].startswith("rustc 1.99.1 "):
                raise InvalidRun("registered compiler is rustc 1.99.1")
            if meta["dirty"]:
                raise InvalidRun("dirty ready checkout")
            if command("git", "diff", SOURCE_PIN, "HEAD", "--", *SOURCE_PATHS).stdout:
                raise InvalidRun("decoder sources differ from registered source pin")
            quota = Path("/sys/fs/cgroup/cpu.max")
            if quota.exists() and quota.read_text().split()[0] != "max":
                raise InvalidRun("finite cgroup CPU quota")
        save(out / "meta.json", meta)
        target = ROOT / "target" / "segmented-u24-transfer"
        buildenv = dict(os.environ, CARGO_TARGET_DIR=str(target / "driver"))
        build = command(
            "cargo", "build", "--release", "--locked", cwd=HERE / "driver", env=buildenv
        )
        (out / "build-driver.txt").write_text(build.stdout + build.stderr)
        driver = target / "driver/release/segmented-u24-transfer-driver"
        meta["driver_sha256"] = sha256_file(driver)
        corp = target / f"corpora-{out.name}"
        corp.mkdir()
        if args.smoke:
            files = {"smoke": materialize_smoke_corpus(corp)}
        else:
            buildenv["CARGO_TARGET_DIR"] = str(target / "root")
            build = command(
                "cargo",
                "build",
                "--release",
                "--locked",
                "--example",
                "ab",
                "--example",
                "windows",
                env=buildenv,
            )
            (out / "build-root.txt").write_text(build.stdout + build.stderr)
            examples = target / "root/release/examples"
            files = {"wikidata": materialize_wikidata_x4(corp, windows_exe=examples / "windows")}
            gen = command(str(examples / "ab"), "gen", str(corp), "4")
            (out / "generator.txt").write_text(gen.stdout + gen.stderr)
            if "text source: pinned" not in gen.stderr:
                raise InvalidRun("corpus generator did not use pinned text")
            files.update({c: corp / f"{c}.bz2" for c in ("text", *GUARDS)})
        refs = {c: reference(p) for c, p in files.items()}
        meta["corpora"] = {
            c: {"bz2_sha256": sha256_file(p), "raw_sha256": refs[c][0], "raw_bytes": refs[c][1]}
            for c, p in files.items()
        }
        save(out / "meta.json", meta)
        cells = grid(args.smoke)
        random.Random(2378).shuffle(cells)
        rows = []
        with (out / "raw.jsonl").open("w") as raw:
            for corpus, threads in cells:
                for round_no in range(-1, meta["rounds"]):
                    # One full unmeasured warmup round, then complete balanced rotations.
                    for step in range(len(ARMS)):
                        arm = ARMS[(round_no + 1 + step) % len(ARMS)]
                        remaining = DEADLINE_S - (time.monotonic() - started)
                        if remaining <= 0:
                            raise InvalidRun("finite 25-minute budget exhausted")
                        proc = command(
                            str(driver),
                            "u32" if arm == "u32-aa" else arm,
                            str(files[corpus]),
                            str(threads),
                            str(refs[corpus][1]),
                            refs[corpus][0],
                            timeout=min(120, remaining),
                        )
                        fields = proc.stdout.strip().split("\t")
                        if (
                            len(fields) != 4
                            or fields[3] != refs[corpus][0]
                            or int(fields[2]) != refs[corpus][1]
                        ):
                            raise InvalidRun("driver parity or output record mismatch")
                        row = {
                            "corpus": corpus,
                            "threads": threads,
                            "round": round_no,
                            "arm": arm,
                            "position": step,
                            "wall_ns": int(fields[0]),
                            "rss_kib": int(fields[1]),
                            "parity": True,
                        }
                        raw.write(json.dumps(row) + "\n")
                        raw.flush()
                        if round_no >= 0:
                            rows.append(row)
                    if not args.smoke:
                        time.sleep(0.25)
        result = analyse(rows, cells, meta["rounds"], validate_aa=not args.smoke)
        if args.smoke:
            result["verdict"] = "SMOKE (not evidence)"
        save(out / "results.json", result)
        summary(out, result)
        (out / "outcome.txt").write_text(result["verdict"] + "\n")
        print(result["verdict"])
        return 0
    except (InvalidRun, subprocess.SubprocessError, OSError, ValueError) as error:
        save(out / "meta.json", meta)
        (out / "outcome.txt").write_text(f"VOID: {error}\n")
        print(f"VOID: {error}", file=sys.stderr)
        if isinstance(error, subprocess.CalledProcessError):
            (out / "failure.txt").write_text((error.stdout or "") + (error.stderr or ""))
        return 1


if __name__ == "__main__":
    sys.exit(main())
