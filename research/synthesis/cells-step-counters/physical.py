#!/usr/bin/env python3
"""The Cells step under hardware counters on the i9 (swarm task T5).

Investigation grothendieckian-synthesis--cells-step-counters. Registration: README.md beside
this file, frozen before any i9 data. Recipe: `just bench-cells-step-counters` (physical.sh).
Diagnostic only: no production change, adoption or release gate.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR

`run` builds the harness (harness/, the unchanged examples/rauzy.rs kernel), then for each
repeat, each copies cell (1, then 10 pinned copies, the order alternating by repeat), each
event group and both modes (`slots`, `step`, alternating by repeat), runs every copy under
its own `perf stat -x,`, pinned to the first CPU of one physical core. `score` applies the
frozen rule (README.md §5) to `runs.jsonl` and writes `score.json` and `outcome.txt`.
`--smoke` (no PMU, a cloud VM) runs the same plumbing with software events and a shortened
grid; it never scores a verdict.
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

RECIPE = "bench-cells-step-counters"
CORPUS_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
EVERY, MIN_ROWS = 1, 65536
LOOP_REPS = 40
REPEATS = 5
COPIES = (1, 10)
SOLO_CORE = 2  # the single copy runs on the first CPU of physical core 2 (MONODROMY 1's pin)
SETTLE_S = 1.0
TIMEOUT_S = 240.0
MEASUREMENT_CAP_S = 2700.0
MODES = ("slots", "step")
MIN_ENABLED_PCT = 99.9

R = ctr.raw
# Six groups: cycles in each, at most three programmable events, and at most one of the
# events some Skylake-family parts restrict to one counter (L1D_PEND_MISS.*, the L1D-miss
# stall) a group, so nothing is multiplexed. Encodings: Intel SDM vol. 3B, 6th to 10th
# generation Core. `task-clock` is a software event and takes no counter.
GROUPS: list[list[str]] = [
    ["cycles", "instructions", R("uops_retired_slots", 0xC2, 0x02), "branch-misses", "task-clock"],
    ["cycles", R("uops_issued_any", 0x0E, 0x01), R("idq_uops_not_delivered", 0x9C, 0x01),
     R("recovery_cycles", 0x0D, 0x01)],
    ["cycles", R("stalls_total", 0xA3, 0x04, cmask=4), R("stalls_mem_any", 0xA3, 0x14, cmask=20),
     R("stalls_l1d_miss", 0xA3, 0x0C, cmask=12)],
    ["cycles", R("l1d_pend_miss_pending", 0x48, 0x01), R("load_l1_miss", 0xD1, 0x08),
     R("stalls_l2_miss", 0xA3, 0x05, cmask=5)],
    ["cycles", R("l1d_pend_miss_cycles", 0x48, 0x01, cmask=1), R("load_l2_miss", 0xD1, 0x10),
     R("load_l3_miss", 0xD1, 0x20)],
    ["cycles", R("offcore_ddr", 0xB0, 0x01), R("offcore_ddr_occupancy", 0x60, 0x01),
     R("offcore_ddr_cycles", 0x60, 0x01, cmask=1)],
]
SMOKE_GROUPS: list[list[str]] = [["task-clock", "page-faults", "context-switches"]]


class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is measured or scored."""


def package_temp_c() -> float | None:
    """The hottest coretemp package sensor in degrees C, or None if unreadable"""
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
    """Wikidata x1 (bench/wikidata.json): the cached copy if its SHA-256 matches, else built from
    the bench-data windows into `tmp` (ideal_screen's materialisation), and checked"""
    wiki = base._find_cached_wikidata_single(ROOT, CORPUS_SHA256)
    if wiki is None:
        base.materialize_wikidata_x4(tmp, root=ROOT, verify_x4_sha=False)
        wiki = tmp / "wikidata-single.bz2"
    if not wiki.is_file() or base.sha256_file(wiki) != CORPUS_SHA256:
        raise InvalidRun(f"no Wikidata x1 corpus with SHA-256 {CORPUS_SHA256}")
    return wiki


def build(root: Path) -> tuple[Path, dict[str, Any]]:
    """The harness, `--locked --release` with its own profile (the root's: fat LTO, one unit)."""
    env = {k: v for k, v in os.environ.items()
           if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")}
    exe = base._cargo_build_artifact(
        ["cargo", "build", "--manifest-path", str(HERE / "harness/Cargo.toml"), "--locked", "--release"],
        target_name="cells-step-counters", target_kind="bin", cwd=root, env=env)
    return exe, {"path": str(exe), "sha256": base.sha256_file(exe),
                 "kernel_source_sha256": base.sha256_file(root / "examples/rauzy.rs")}


def cpus_for(copies: int) -> list[int] | None:
    """The first CPU of each physical core: core SOLO_CORE for one copy, cores 0..9 for ten"""
    listed = ctr.spread(max(copies, SOLO_CORE + 1))
    if listed is None:
        return None
    cpus = [int(c) for c in listed.split(",")]
    return [cpus[SOLO_CORE]] if copies == 1 else cpus[:copies]


def schedule(repeats: int, groups: int) -> list[dict[str, Any]]:
    """Every (repeat, copies, group, mode), the copies cells and the modes alternating by repeat"""
    out = []
    for rep in range(repeats):
        cells = COPIES if rep % 2 == 0 else tuple(reversed(COPIES))
        modes = MODES if rep % 2 == 0 else tuple(reversed(MODES))
        for copies in cells:
            for g in range(groups):
                for mode in modes:
                    out.append({"rep": rep, "copies": copies, "group": g, "mode": mode})
    return out


def launch(exe: Path, corpus: Path, cell: dict[str, Any], events: list[str], cpus: list[int],
           loop_reps: int, tmp: Path) -> dict[str, Any]:
    """One cell: every copy under its own perf stat, started together, each pinned"""
    procs = []
    for i, cpu in enumerate(cpus):
        csv = tmp / f"perf-{i}.csv"
        cmd = ["perf", "stat", "-x,", "-o", str(csv), "-e", ",".join(events), "--",
               "taskset", "-c", str(cpu), str(exe), cell["mode"], str(corpus), str(EVERY),
               str(MIN_ROWS), str(loop_reps)]
        procs.append((cpu, csv, subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                                 text=True)))
    copies = []
    deadline = time.monotonic() + TIMEOUT_S
    for cpu, csv, p in procs:
        rec: dict[str, Any] = {"cpu": cpu}
        try:
            stdout, stderr = p.communicate(timeout=max(1.0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired:
            p.kill()
            stdout, stderr = p.communicate()
            rec["err"] = "timeout"
        rec["rc"] = p.returncode
        if p.returncode != 0 and "err" not in rec:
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
        copies.append(rec)
    return {**cell, "events": [ctr.label(e) for e in events], "copies_detail": copies}


def run(out: Path, smoke: bool) -> int:
    root = ROOT
    base.check_baseline_env()
    host = base.check_host(out, require_i9=not smoke, require_perf=True)
    corpus_tmp = tempfile.TemporaryDirectory(prefix="cells-step-corpus-")
    corpus = find_corpus(Path(corpus_tmp.name))
    exe, harness = build(root)
    groups = SMOKE_GROUPS if smoke else GROUPS
    repeats, loop_reps = (2, 2) if smoke else (REPEATS, LOOP_REPS)
    plan = schedule(repeats, len(groups))
    cpus = {c: cpus_for(c) for c in COPIES}
    if smoke:
        allowed = sorted(os.sched_getaffinity(0))
        cpus = {c: [allowed[i % len(allowed)] for i in range(c)] for c in COPIES}
    missing = [c for c, v in cpus.items() if v is None]
    if missing:
        raise InvalidRun(f"fewer physical cores than the registered copies {missing}")
    meta = {"recipe": RECIPE, "smoke": smoke, "host": host, "harness": harness,
            "corpus": {"path": str(corpus), "sha256": CORPUS_SHA256}, "every": EVERY, "min_rows": MIN_ROWS,
            "loop_reps": loop_reps, "repeats": repeats, "copies": list(COPIES), "cpus": cpus,
            "groups": [[ctr.label(e) for e in g] for g in groups], "raw_groups": groups,
            "settle_s": SETTLE_S, "cells_planned": len(plan)}
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    start = time.monotonic()
    with (out / "runs.jsonl").open("w") as fh, tempfile.TemporaryDirectory() as td:
        for i, cell in enumerate(plan):
            if time.monotonic() - start > MEASUREMENT_CAP_S:
                print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached after {i} cells")
                break
            time.sleep(SETTLE_S)
            temp = package_temp_c()
            rec = launch(exe, corpus, cell, groups[cell["group"]], cpus[cell["copies"]], loop_reps,
                         Path(td))
            rec["temp_c"] = temp
            fh.write(json.dumps(rec) + "\n")
            fh.flush()
            bad = [c for c in rec["copies_detail"] if c.get("err")]
            print(f"[{i + 1}/{len(plan)}] rep {cell['rep']} copies {cell['copies']} group {cell['group']} "
                  f"{cell['mode']}{' ERR ' + bad[0]['err'] if bad else ''}", flush=True)
    return score(out)


# ---------------------------------------------------------------------------------------------
# Scoring (README.md §4 and §5, frozen)

def total(rec: dict[str, Any], event: str) -> float:
    """An event summed over a cell's copies"""
    return float(sum(c["counts"][event][0] for c in rec["copies_detail"]))


def check(meta: dict[str, Any], runs: list[dict[str, Any]]) -> list[str]:
    """The VOID checks: an empty list when the grid is complete and clean"""
    why = []
    plan = schedule(meta["repeats"], len(meta["groups"]))
    seen = {}
    for r in runs:
        k = (r["rep"], r["copies"], r["group"], r["mode"])
        if k in seen:
            why.append(f"duplicate cell {k}")
        seen[k] = r
    for cell in plan:
        k = (cell["rep"], cell["copies"], cell["group"], cell["mode"])
        if k not in seen:
            why.append(f"missing cell {k}")
    shape = None
    folds = set()
    for k, r in seen.items():
        if len(r["copies_detail"]) != k[1]:
            why.append(f"{k}: {len(r['copies_detail'])} copies, not {k[1]}")
        for c in r["copies_detail"]:
            if c.get("err") or c.get("rc") != 0:
                why.append(f"{k} cpu {c.get('cpu')}: {c.get('err') or 'rc ' + str(c.get('rc'))}")
                continue
            ch = c["child"]
            s = (ch["blocks"], ch["rows"], ch["records"], ch["cells"], ch["reps"])
            shape = shape or s
            if s != shape:
                why.append(f"{k}: blocks/rows/records/cells/reps {s} differ from {shape}")
            if ch["mode"] == "step":
                folds.add(ch["fold"])
            for e in r["events"]:
                v = c.get("counts", {}).get(e)
                if v is None or v[0] is None:
                    why.append(f"{k} cpu {c['cpu']}: {e} not counted")
                elif v[1] < MIN_ENABLED_PCT:
                    why.append(f"{k} cpu {c['cpu']}: {e} enabled {v[1]}% (multiplexed)")
    if len(folds) > 1:
        why.append(f"the step mode's results differ between runs ({len(folds)} distinct folds)")
    return why


def per_step(meta: dict[str, Any], runs: list[dict[str, Any]], rep: int, copies: int) -> dict[str, Any]:
    """One repeat's differential (step less slots) of every event, per Cells step"""
    cell = {(r["group"], r["mode"]): r for r in runs if r["rep"] == rep and r["copies"] == copies}
    any_step = cell[(0, "step")]["copies_detail"][0]["child"]
    steps = float(any_step["cells"]) * any_step["reps"] * copies
    d: dict[str, float] = {}
    for g, events in enumerate(meta["groups"]):
        for e in events:
            if e == "task-clock":
                continue
            key = e if e != "cycles" else f"cycles_g{g}"
            d[key] = (total(cell[(g, "step")], e) - total(cell[(g, "slots")], e)) / steps
    g0 = cell[(0, "step")]
    ghz = total(g0, "cycles") / (total(g0, "task-clock") * 1e6) if total(g0, "task-clock") else None
    induce_ns = sum(c["child"]["induce_ns"] for c in g0["copies_detail"]) / steps
    slots_share = total(cell[(0, "slots")], "cycles") / total(g0, "cycles")
    return {"diff": d, "ghz": ghz, "induce_ns_per_step": induce_ns, "slots_share": slots_share}


def metrics(p: dict[str, Any]) -> dict[str, float]:
    """The registered figures from one repeat's differentials (README.md §4)"""
    d = p["diff"]
    c0, c1, c2, c3, c4, c5 = (d[f"cycles_g{g}"] for g in range(6))
    m = {
        "cycles": c0,
        "instructions": d["instructions"],
        "uops": d["uops_retired_slots"],
        "ipc": d["instructions"] / c0,
        "branch_misses": d["branch-misses"],
        "retiring": d["uops_retired_slots"] / (4 * c0),
        "frontend": d["idq_uops_not_delivered"] / (4 * c1),
        "bad_spec": (d["uops_issued_any"] - d["uops_retired_slots"] + 4 * d["recovery_cycles"]) / (4 * c1),
        "stalls_total": d["stalls_total"] / c2,
        "stalls_mem_any": d["stalls_mem_any"] / c2,
        "stalls_l1d_miss": d["stalls_l1d_miss"] / c2,
        "stalls_l2_miss": d["stalls_l2_miss"] / c3,
        "l1_miss_loads": d["load_l1_miss"],
        "l2_miss_loads": d["load_l2_miss"],
        "l3_miss_loads": d["load_l3_miss"],
        "mlp_l1d": d["l1d_pend_miss_pending"] / d["l1d_pend_miss_cycles"] if d["l1d_pend_miss_cycles"] > 0 else float("nan"),
        "l1d_pending_cycles": d["l1d_pend_miss_cycles"] / c4,
        "mlp_offcore": d["offcore_ddr_occupancy"] / d["offcore_ddr_cycles"] if d["offcore_ddr_cycles"] > 0 else float("nan"),
        "offcore_reads": d["offcore_ddr"],
        "cycles_spread": max(c0, c1, c2, c3, c4, c5) / min(c0, c1, c2, c3, c4, c5),
        "ghz": p["ghz"],
        "induce_ns": p["induce_ns_per_step"],
        "slots_share": p["slots_share"],
    }
    m["backend"] = 1.0 - m["retiring"] - m["frontend"] - m["bad_spec"]
    m["overlap_ceiling"] = 1.0 / m["retiring"] if m["retiring"] > 0 else float("inf")
    m["clock_cycles"] = p["induce_ns_per_step"] * p["ghz"] if p["ghz"] else float("nan")
    m["clock_disagreement"] = abs(c0 - m["clock_cycles"]) / m["clock_cycles"] if p["ghz"] else float("nan")
    return m


def classify(m: dict[str, float]) -> str:
    """README.md §5, in order; the first that holds"""
    if m["bad_spec"] >= 0.20:
        return "BRANCH-BOUND"
    if m["frontend"] >= 0.30:
        return "FRONTEND-BOUND"
    if m["retiring"] >= 0.60:
        return "INSTRUCTION-BOUND"
    if m["retiring"] <= 0.40 and m["stalls_mem_any"] >= 0.30:
        return "LATENCY-BOUND-MEMORY"
    if m["retiring"] <= 0.40:
        return "LATENCY-BOUND-CORE"
    return "MIXED"


ANSWER = {
    "BRANCH-BOUND": "overlap is not enough: lanes need branch-free steps (selects or SIMD), since interleaving does not remove mispredicts",
    "FRONTEND-BOUND": "neither: the step is fetch/decode-limited, and lanes that grow the loop body make it worse",
    "INSTRUCTION-BOUND": "lanes need SIMD or fewer uops a step: overlap has under 1.67x of issue headroom",
    "LATENCY-BOUND-MEMORY": "overlap is enough: independent lanes have at least 2.5x of issue headroom, and the stall is memory",
    "LATENCY-BOUND-CORE": "overlap is enough: independent lanes have at least 2.5x of issue headroom, and the stall is the core's dependency chain",
    "MIXED": "partly: overlap has 1.67x to 2.5x of issue headroom; SIMD is not required for a first lane gain, nor excluded beyond it",
}


def score(out: Path) -> int:
    meta = json.loads((out / "meta.json").read_text())
    runs = [json.loads(l) for l in (out / "runs.jsonl").read_text().splitlines() if l.strip()]
    res: dict[str, Any] = {"recipe": RECIPE, "smoke": meta["smoke"]}
    if meta["smoke"]:
        why = check(meta, runs)
        res["outcome"] = "SMOKE (no verdict): " + ("plumbing clean" if not why else f"{len(why)} problems")
        res["problems"] = why[:50]
        (out / "score.json").write_text(json.dumps(res, indent=1))
        (out / "outcome.txt").write_text(res["outcome"] + "\n")
        print(res["outcome"])
        return 0 if not why else 1
    why = check(meta, runs)
    if why:
        res["outcome"] = f"VOID: {why[0]}" + (f" (and {len(why) - 1} more)" if len(why) > 1 else "")
        res["problems"] = why[:200]
    else:
        cells = {}
        for copies in meta["copies"]:
            reps = [metrics(per_step(meta, runs, r, copies)) for r in range(meta["repeats"])]
            med = {k: statistics.median(x[k] for x in reps) for k in reps[0]}
            cyc = [x["cycles"] for x in reps]
            spread = max(cyc) / min(cyc) if min(cyc) > 0 else float("inf")
            unresolved = []
            if min(cyc) <= 0:
                unresolved.append("a repeat's differential cycles a step are not positive")
            if spread > 1.10:
                unresolved.append(f"cycles a step vary {spread:.3f}x across repeats (> 1.10)")
            if not med["clock_disagreement"] <= 0.15:
                unresolved.append(f"counter and clock cycles a step disagree by {med['clock_disagreement']:.3f} (> 0.15)")
            if med["cycles_spread"] > 1.10:
                unresolved.append(f"the groups' cycles a step differ {med['cycles_spread']:.3f}x (> 1.10)")
            cls = "UNRESOLVED" if unresolved else classify(med)
            cells[str(copies)] = {"class": cls, "answer": ANSWER.get(cls, "no answer: " + "; ".join(unresolved)),
                                  "unresolved": unresolved, "median": med, "repeats": reps,
                                  "repeat_cycles_spread": spread}
        res["cells"] = cells
        prim = cells["1"]
        m = prim["median"]
        res["outcome"] = (
            f"VALID {prim['class']} (1 copy): {prim['answer']}. Per Cells step: {m['cycles']:.1f} cycles, "
            f"{m['instructions']:.1f} instructions, {m['uops']:.1f} uops, IPC {m['ipc']:.2f}; top-down "
            f"retiring {m['retiring']:.2f}, frontend {m['frontend']:.2f}, bad speculation {m['bad_spec']:.2f}, "
            f"backend {m['backend']:.2f}; memory stalls {m['stalls_mem_any']:.2f} of cycles, MLP(L1D) "
            f"{m['mlp_l1d']:.2f}. 10 copies (secondary): {cells['10']['class']}, "
            f"{cells['10']['median']['cycles']:.1f} cycles a step."
        )
    (out / "score.json").write_text(json.dumps(res, indent=1, default=str))
    (out / "outcome.txt").write_text(res["outcome"] + "\n")
    print(res["outcome"])
    return 0 if res["outcome"].startswith("VALID") else 1


def main(argv: list[str]) -> int:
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
