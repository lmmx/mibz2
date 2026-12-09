#!/usr/bin/env python3
"""Frozen i9 paired benchmark for T91 canonical birth-interning in W16 Cells.

Investigation grothendieckian-synthesis--cells-birth-interning. Registration: README.md beside
this file, frozen before any i9 data. Recipe: `just bench-cells-birth-interning` (physical.sh).
Diagnostic only: no production change, adoption or release gate.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR

Measures the unchanged W16 Cells one-scan baseline (`base`) against:
  - `intern_bw_local`: register fast-path + deferred 512-slot (8 KiB L1D) direct-mapped
    `bw`-local pure-`(aw, bw)` interner + 1-bit L1D `seen`-bitset canonical one-scan writer
  - `intern_full`: global open-addressed arena (`2..=16`) + rule (`> 16`) hash-consing at birth
    + L1D `seen`-bitset canonical one-scan writer (literal T91 baseline)
  - `bigram_greedy`: `intern_bw_local` + canonical first-occurrence token stream + no-threshold
    one-probe bigram-hash greedy (01:52Z amended T91 optional arm)

Primary cell: 1 copy pinned on core 2 (5 repeats x 15 loop reps on all 196 eager Wikidata blocks).
Secondary cell: 10 copies pinned on cores 0..9 (3 repeats x 10 loop reps, contended L3/DRAM).
"""

from __future__ import annotations

import argparse
import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))

import counters as ctr  # noqa: E402
import ideal_screen as base  # noqa: E402

RECIPE = "bench-cells-birth-interning"
CORPUS_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
SAMPLE = "eager"
ARMS: tuple[str, ...] = ("base", "intern_bw_local", "intern_full", "bigram_greedy")
CANDIDATES: tuple[str, ...] = ("intern_bw_local", "intern_full", "bigram_greedy")
COPIES: tuple[int, ...] = (1, 10)
REPEATS_BY_COPIES: dict[int, int] = {1: 5, 10: 3}
LOOP_REPS_BY_COPIES: dict[int, int] = {1: 15, 10: 10}
SOLO_CORE = 2
SETTLE_S = 1.0
TIMEOUT_S = 240.0
MEASUREMENT_CAP_S = 2100.0
MIN_ENABLED_PCT = 99.9

R = ctr.raw
# One non-multiplexed group: 2 fixed counters (cycles, instructions), 2 programmable counters
# (branch-misses, stalls_mem_any), and 1 software event (task-clock).
EVENTS: list[str] = [
    "cycles",
    "instructions",
    "branch-misses",
    R("stalls_mem_any", 0xA3, 0x14, cmask=20),
    "task-clock",
]
SMOKE_EVENTS: list[str] = ["task-clock", "page-faults", "context-switches"]


class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is measured or scored."""


def package_temp_c() -> float | None:
    """The hottest coretemp package sensor in degrees C, or None if unreadable."""
    best = None
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (hw / "name").read_text().strip() != "coretemp":
                continue
        except OSError:
            continue
        for lab in hw.glob("temp*_label"):
            try:
                if not lab.read_text().startswith("Package"):
                    continue
                v = int((hw / lab.name.replace("_label", "_input")).read_text()) / 1000
            except (OSError, ValueError):
                continue
            best = v if best is None else max(best, v)
    return best


def find_corpus(tmp: Path) -> Path:
    """Wikidata x1 (bench/wikidata.json), SHA-256 verified."""
    wiki = base._find_cached_wikidata_single(ROOT, CORPUS_SHA256)
    if wiki is None:
        base.materialize_wikidata_x4(tmp, root=ROOT, verify_x4_sha=False)
        wiki = tmp / "wikidata-single.bz2"
    if not wiki.is_file() or base.sha256_file(wiki) != CORPUS_SHA256:
        raise InvalidRun(f"no Wikidata x1 corpus with SHA-256 {CORPUS_SHA256}")
    return wiki


def build(root: Path) -> tuple[Path, dict[str, Any]]:
    """Build the `#![forbid(unsafe_code)]` harness `--locked --release`."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    exe = base._cargo_build_artifact(
        [
            "cargo",
            "build",
            "--manifest-path",
            str(HERE / "harness/Cargo.toml"),
            "--locked",
            "--release",
        ],
        target_name="cells-birth-interning",
        target_kind="bin",
        cwd=root,
        env=env,
    )
    return exe, {
        "path": str(exe),
        "sha256": base.sha256_file(exe),
        "kernel_rs_sha256": base.sha256_file(HERE / "harness/src/kernel.rs"),
        "main_rs_sha256": base.sha256_file(HERE / "harness/src/main.rs"),
    }


def cpus_for(copies: int) -> list[int] | None:
    """First CPU of each physical core: core SOLO_CORE for 1 copy, cores 0..9 for 10."""
    listed = ctr.spread(max(copies, SOLO_CORE + 1))
    if listed is None:
        return None
    cpus = [int(c) for c in listed.split(",")]
    return [cpus[SOLO_CORE]] if copies == 1 else cpus[:copies]


def schedule(repeats_by_copies: dict[int, int]) -> list[dict[str, Any]]:
    """Plan every (copies, rep, arm, stage) cell with rotated & reversed arm ordering."""
    out: list[dict[str, Any]] = []
    for copies in COPIES:
        reps = repeats_by_copies[copies]
        for rep in range(reps):
            # Shared `slots` baseline for this (copies, rep)
            out.append({"copies": copies, "rep": rep, "arm": "base", "stage": "slots"})
            rot = [ARMS[(i + rep) % len(ARMS)] for i in range(len(ARMS))]
            if rep % 2 == 1:
                rot.reverse()
            stages = ("induce", "all") if rep % 2 == 0 else ("all", "induce")
            for arm in rot:
                for stage in stages:
                    out.append({"copies": copies, "rep": rep, "arm": arm, "stage": stage})
    return out


def launch(
    exe: Path,
    corpus: Path,
    cell: dict[str, Any],
    events: list[str],
    cpus: list[int],
    loop_reps: int,
    tmp: Path,
) -> dict[str, Any]:
    """Run one cell: every copy pinned under its own `perf stat -x,`."""
    procs = []
    for i, cpu in enumerate(cpus):
        csv = tmp / f"perf-{i}.csv"
        cmd = [
            "perf",
            "stat",
            "-x,",
            "-o",
            str(csv),
            "-e",
            ",".join(events),
            "--",
            "taskset",
            "-c",
            str(cpu),
            str(exe),
            "run-arm",
            cell["arm"],
            str(corpus),
            SAMPLE,
            str(loop_reps),
            cell["stage"],
        ]
        procs.append(
            (
                cpu,
                csv,
                subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True),
            )
        )
    copies_detail = []
    deadline = time.monotonic() + TIMEOUT_S
    for cpu, csv, proc in procs:
        rec: dict[str, Any] = {"cpu": cpu}
        try:
            stdout, stderr = proc.communicate(timeout=max(1.0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired:
            proc.kill()
            stdout, stderr = proc.communicate()
            rec["err"] = "timeout"
        rec["rc"] = proc.returncode
        if proc.returncode != 0 and "err" not in rec:
            rec["err"] = (stderr.strip().splitlines() or ["failed"])[-1][:300]
        try:
            rec["child"] = json.loads(stdout.strip().splitlines()[-1])
        except (ValueError, IndexError):
            rec.setdefault("err", "no child record")
        if csv.exists():
            parsed = ctr.parse_perf(str(csv))
            counts, rec["counts_by"] = ctr.relabel(parsed, events)
            rec["counts"] = {e: list(v) for e, v in counts.items()}
        else:
            rec.setdefault("err", "no perf output")
        copies_detail.append(rec)
    return {**cell, "events": [ctr.label(e) for e in events], "copies_detail": copies_detail}


def run(out: Path, smoke: bool) -> int:
    """Execute the full i9 paired measurement grid (or --smoke) and score it."""
    root = ROOT
    base.check_baseline_env()
    host = base.check_host(out, require_i9=not smoke, require_perf=True)
    corpus_tmp = tempfile.TemporaryDirectory(prefix="cells-birth-corpus-")
    corpus = find_corpus(Path(corpus_tmp.name))
    exe, harness = build(root)

    # Run exhaustive small-case exactness check once before timing.
    ex_out = subprocess.check_output([str(exe), "exhaustive"], text=True)
    ex_rec = json.loads(ex_out.strip().splitlines()[-1])
    if ex_rec.get("failures") != 0:
        raise InvalidRun(f"exhaustive exactness check failed: {ex_rec}")

    # Run full byte-exact corpus audit across all arms on every admitted Wikidata block.
    audit_out = subprocess.check_output([str(exe), "audit", str(corpus), SAMPLE], text=True)
    audit_recs = [json.loads(line) for line in audit_out.strip().splitlines() if line.strip()]
    if not audit_recs or audit_recs[0].get("exact_failures") != 0:
        raise InvalidRun(f"corpus audit failed: {audit_recs[:1]}")

    events = SMOKE_EVENTS if smoke else EVENTS
    repeats_by_copies = {1: 2, 10: 1} if smoke else dict(REPEATS_BY_COPIES)
    loop_reps_by_copies = {1: 1, 10: 1} if smoke else dict(LOOP_REPS_BY_COPIES)
    plan = schedule(repeats_by_copies)

    if smoke:
        allowed = sorted(os.sched_getaffinity(0))
        cpus = {c: [allowed[i % len(allowed)] for i in range(c)] for c in COPIES}
    else:
        cpus = {c: cpus_for(c) for c in COPIES}
        missing = [c for c, v in cpus.items() if v is None]
        if missing:
            raise InvalidRun(f"fewer physical cores than the registered copies {missing}")

    meta = {
        "recipe": RECIPE,
        "smoke": smoke,
        "sample": SAMPLE,
        "host": host,
        "harness": harness,
        "exhaustive": ex_rec,
        "audit": audit_recs,
        "corpus": {"path": str(corpus), "sha256": CORPUS_SHA256},
        "arms": list(ARMS),
        "copies": list(COPIES),
        "repeats_by_copies": {str(k): v for k, v in repeats_by_copies.items()},
        "loop_reps_by_copies": {str(k): v for k, v in loop_reps_by_copies.items()},
        "cpus": {str(k): v for k, v in cpus.items()},
        "events": [ctr.label(e) for e in events],
        "raw_events": events,
        "settle_s": SETTLE_S,
        "cells_planned": len(plan),
    }
    (out / "meta.json").write_text(json.dumps(meta, indent=1))

    start = time.monotonic()
    with (out / "runs.jsonl").open("w") as fh, tempfile.TemporaryDirectory() as td:
        for i, cell in enumerate(plan):
            if time.monotonic() - start > MEASUREMENT_CAP_S:
                print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached after {i} cells")
                break
            time.sleep(0.1 if smoke else SETTLE_S)
            temp = package_temp_c()
            c_n = cell["copies"]
            rec = launch(
                exe,
                corpus,
                cell,
                events,
                cpus[c_n],
                loop_reps_by_copies[c_n],
                Path(td),
            )
            rec["temp_c"] = temp
            fh.write(json.dumps(rec) + "\n")
            fh.flush()
            bad = [c for c in rec["copies_detail"] if c.get("err")]
            print(
                f"[{i + 1}/{len(plan)}] copies {c_n} rep {cell['rep']} "
                f"{cell['arm']} {cell['stage']}{' ERR ' + bad[0]['err'] if bad else ''}",
                flush=True,
            )
    return score(out)


# ---------------------------------------------------------------------------------------------
# Scoring (README.md frozen decision rule)


def total_event(rec: dict[str, Any], event: str) -> float:
    """Sum a perf event across all copies in one cell record."""
    return float(sum(c["counts"][event][0] for c in rec["copies_detail"]))


def check(meta: dict[str, Any], runs: list[dict[str, Any]]) -> list[str]:
    """VOID checks: empty list when the grid is complete, exact and unmultiplexed."""
    why: list[str] = []
    repeats_by_copies = {int(k): v for k, v in meta["repeats_by_copies"].items()}
    plan = schedule(repeats_by_copies)
    seen: dict[tuple[int, int, str, str], dict[str, Any]] = {}
    for r in runs:
        k = (r["copies"], r["rep"], r["arm"], r["stage"])
        if k in seen:
            why.append(f"duplicate cell {k}")
        seen[k] = r
    for cell in plan:
        k = (cell["copies"], cell["rep"], cell["arm"], cell["stage"])
        if k not in seen:
            why.append(f"missing cell {k}")

    shape_by_copies: dict[int, tuple[int, int, int, int]] = {}
    all_folds: dict[int, set[int]] = {}
    induce_folds: dict[tuple[int, str], set[int]] = {}

    for k, r in seen.items():
        copies, _rep, arm, stage = k
        if len(r["copies_detail"]) != copies:
            why.append(f"{k}: {len(r['copies_detail'])} copies, not {copies}")
        for c in r["copies_detail"]:
            if c.get("err") or c.get("rc") != 0:
                why.append(f"{k} cpu {c.get('cpu')}: {c.get('err') or 'rc ' + str(c.get('rc'))}")
                continue
            ch = c["child"]
            s = (ch["blocks"], ch["rows"], ch["records"], ch["reps"])
            prev_s = shape_by_copies.setdefault(copies, s)
            if s != prev_s:
                why.append(f"{k}: shape {s} differs from {prev_s}")
            if stage == "all":
                all_folds.setdefault(copies, set()).add(ch["fold"])
            elif stage == "induce":
                induce_folds.setdefault((copies, arm), set()).add(ch["fold"])
            for e in r["events"]:
                v = c.get("counts", {}).get(e)
                if v is None or v[0] is None:
                    why.append(f"{k} cpu {c['cpu']}: {e} not counted")
                elif v[1] < MIN_ENABLED_PCT:
                    why.append(f"{k} cpu {c['cpu']}: {e} enabled {v[1]}% (multiplexed)")

    for copies, folds in all_folds.items():
        if len(folds) > 1:
            why.append(
                f"copies={copies}: output folds differ across arms/repeats ({len(folds)} distinct)"
            )
    for (copies, arm), folds in induce_folds.items():
        if len(folds) > 1:
            why.append(f"copies={copies} arm={arm}: induce folds differ across repeats")
    return why


def rep_metrics(runs: list[dict[str, Any]], copies: int, rep: int) -> dict[str, dict[str, float]]:
    """Per-pass differentials for every arm in one (copies, rep), averaged over copies x reps."""
    by_key = {(r["arm"], r["stage"]): r for r in runs if r["copies"] == copies and r["rep"] == rep}
    slots = by_key[("base", "slots")]
    loop_reps = int(slots["copies_detail"][0]["child"]["reps"])
    denom = float(copies * loop_reps)
    out: dict[str, dict[str, float]] = {}

    for arm in ARMS:
        ind = by_key[(arm, "induce")]
        all_r = by_key[(arm, "all")]

        def diff(hi: dict[str, Any], lo: dict[str, Any], ev: str) -> float:
            return (total_event(hi, ev) - total_event(lo, ev)) / denom

        ind_cyc = diff(ind, slots, "cycles")
        wr_cyc = diff(all_r, ind, "cycles")
        comb_cyc = diff(all_r, slots, "cycles")

        ind_ins = diff(ind, slots, "instructions")
        wr_ins = diff(all_r, ind, "instructions")
        comb_ins = diff(all_r, slots, "instructions")

        ind_br = diff(ind, slots, "branch-misses")
        wr_br = diff(all_r, ind, "branch-misses")

        ind_mem = diff(ind, slots, "stalls_mem_any")
        wr_mem = diff(all_r, ind, "stalls_mem_any")

        ind_ms = diff(ind, slots, "task-clock")
        wr_ms = diff(all_r, ind, "task-clock")
        comb_ms = diff(all_r, slots, "task-clock")

        ghz = (
            total_event(all_r, "cycles") / (total_event(all_r, "task-clock") * 1e6)
            if total_event(all_r, "task-clock") > 0
            else float("nan")
        )
        # Internal Rust clocks from `all` stage (ms per pass over all 196 blocks)
        clk_ind_ms = sum(c["child"]["induce_ns"] for c in all_r["copies_detail"]) / (denom * 1e6)
        clk_scan_ms = sum(c["child"]["scan_ns"] for c in all_r["copies_detail"]) / (denom * 1e6)
        clk_copy_ms = sum(c["child"]["copy_ns"] for c in all_r["copies_detail"]) / (denom * 1e6)
        clk_wr_ms = clk_scan_ms + clk_copy_ms
        clk_comb_cyc = (clk_ind_ms + clk_wr_ms) * ghz * 1e6 if ghz > 0 else float("nan")
        clk_disagree = (
            abs(comb_cyc - clk_comb_cyc) / clk_comb_cyc if clk_comb_cyc > 0 else float("nan")
        )

        out[arm] = {
            "induce_cycles": ind_cyc,
            "write_cycles": wr_cyc,
            "combined_cycles": comb_cyc,
            "induce_instructions": ind_ins,
            "write_instructions": wr_ins,
            "combined_instructions": comb_ins,
            "induce_branch_misses": ind_br,
            "write_branch_misses": wr_br,
            "induce_stalls_mem": ind_mem,
            "write_stalls_mem": wr_mem,
            "induce_ms": ind_ms,
            "write_ms": wr_ms,
            "combined_ms": comb_ms,
            "clk_induce_ms": clk_ind_ms,
            "clk_scan_ms": clk_scan_ms,
            "clk_copy_ms": clk_copy_ms,
            "clk_write_ms": clk_wr_ms,
            "ghz": ghz,
            "clock_disagreement": clk_disagree,
        }
    return out


def classify_arm(ratios: list[float]) -> str:
    """Classify a candidate arm as GO, STOP, or MARGINAL from paired cycle ratios."""
    med = statistics.median(ratios)
    if med >= 1.00:
        return "STOP"
    if med <= 0.98 and all(r < 1.00 for r in ratios):
        return "GO"
    return "MARGINAL"


def score_cell(meta: dict[str, Any], runs: list[dict[str, Any]], copies: int) -> dict[str, Any]:
    """Compute paired medians, UNRESOLVED checks, and candidate classes for one copy count."""
    n_reps = int(meta["repeats_by_copies"][str(copies)])
    per_rep = [rep_metrics(runs, copies, r) for r in range(n_reps)]

    base_comb = [rep["base"]["combined_cycles"] for rep in per_rep]
    spread = max(base_comb) / min(base_comb) if min(base_comb) > 0 else float("inf")
    med_disagree = statistics.median(rep["base"]["clock_disagreement"] for rep in per_rep)

    unresolved: list[str] = []
    if min(base_comb) <= 0:
        unresolved.append("base combined cycles not positive")
    if spread > 1.10:
        unresolved.append(f"base combined cycles spread {spread:.3f}x (> 1.10)")
    if not med_disagree <= 0.15:
        unresolved.append(f"counter vs clock disagreement {med_disagree:.3f} (> 0.15)")

    arm_summary: dict[str, Any] = {}
    for arm in ARMS:
        arm_summary[arm] = {
            k: statistics.median(rep[arm][k] for rep in per_rep) for k in per_rep[0][arm]
        }

    paired: dict[str, Any] = {}
    for cand in CANDIDATES:
        comb_ratios = [
            rep[cand]["combined_cycles"] / rep["base"]["combined_cycles"] for rep in per_rep
        ]
        ind_ratios = [rep[cand]["induce_cycles"] / rep["base"]["induce_cycles"] for rep in per_rep]
        wr_ratios = [rep[cand]["write_cycles"] / rep["base"]["write_cycles"] for rep in per_rep]
        d_ind_ms = [rep[cand]["induce_ms"] - rep["base"]["induce_ms"] for rep in per_rep]
        d_wr_saved_ms = [rep["base"]["write_ms"] - rep[cand]["write_ms"] for rep in per_rep]
        net_saved_ms = [w - c for c, w in zip(d_ind_ms, d_wr_saved_ms)]
        cls = "UNRESOLVED" if unresolved else classify_arm(comb_ratios)
        paired[cand] = {
            "class": cls,
            "combined_ratio_median": statistics.median(comb_ratios),
            "combined_ratios": comb_ratios,
            "induce_ratio_median": statistics.median(ind_ratios),
            "write_ratio_median": statistics.median(wr_ratios),
            "d_construct_ms_median": statistics.median(d_ind_ms),
            "d_write_saved_ms_median": statistics.median(d_wr_saved_ms),
            "net_saved_ms_median": statistics.median(net_saved_ms),
        }

    return {
        "copies": copies,
        "unresolved": unresolved,
        "base_spread": spread,
        "base_clock_disagreement": med_disagree,
        "arms": arm_summary,
        "paired": paired,
    }


def score(out: Path) -> int:
    """Score a completed measurement directory and write score.json and outcome.txt."""
    meta = json.loads((out / "meta.json").read_text())
    runs = [json.loads(l) for l in (out / "runs.jsonl").read_text().splitlines() if l.strip()]
    res: dict[str, Any] = {"recipe": RECIPE, "smoke": meta["smoke"]}
    why = check(meta, runs)
    if meta["smoke"]:
        res["outcome"] = "SMOKE (no verdict): " + (
            "plumbing clean" if not why else f"{len(why)} problems"
        )
        res["problems"] = why[:50]
        (out / "score.json").write_text(json.dumps(res, indent=1))
        (out / "outcome.txt").write_text(res["outcome"] + "\n")
        print(res["outcome"])
        return 0 if not why else 1

    if why:
        res["outcome"] = f"VOID: {why[0]}" + (f" (and {len(why) - 1} more)" if len(why) > 1 else "")
        res["problems"] = why[:200]
    else:
        cells = {str(c): score_cell(meta, runs, c) for c in meta["copies"]}
        res["cells"] = cells
        p1 = cells["1"]
        p10 = cells["10"]
        if p1["unresolved"]:
            res["outcome"] = "VALID UNRESOLVED (1 copy): " + "; ".join(p1["unresolved"])
        else:
            parts = []
            for cand in CANDIDATES:
                pr = p1["paired"][cand]
                pr10 = p10["paired"][cand]
                parts.append(
                    f"{cand}={pr['class']} (1c {pr['combined_ratio_median']:.4f}x, "
                    f"d_construct {pr['d_construct_ms_median']:+.2f}ms, "
                    f"d_write_saved {pr['d_write_saved_ms_median']:+.2f}ms, "
                    f"net {pr['net_saved_ms_median']:+.2f}ms; "
                    f"10c {pr10['class']} {pr10['combined_ratio_median']:.4f}x)"
                )
            res["outcome"] = "VALID: " + " | ".join(parts)

    (out / "score.json").write_text(json.dumps(res, indent=1, default=str))
    (out / "outcome.txt").write_text(res["outcome"] + "\n")
    print(res["outcome"])
    return 0 if res["outcome"].startswith("VALID") else 1


def main(argv: list[str]) -> int:
    """CLI entry point for running or scoring bench-cells-birth-interning."""
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("cmd", choices=["run", "score"])
    ap.add_argument("out", type=Path)
    ap.add_argument("--smoke", action="store_true")
    a = ap.parse_args(argv[1:])
    try:
        if a.cmd == "run":
            return run(a.out, a.smoke)
        return score(a.out)
    except (InvalidRun, base.InvalidRun) as e:
        msg = f"INVALID: {e}"
        (a.out / "outcome.txt").write_text(msg + "\n")
        print(msg)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
