"""Prices from a physical run, the predictions they make, and how those did (README.md).

A stage's price is processor time a unit of its work: what its own code took, by the unit in `UNITS`,
and what the kernel took on its behalf, by the byte of output. A call's wall is the sum of prices
times counts, over the parallelism seen on the calibration file. By construction that gives the
calibration file's own wall exactly, so only a held-out file says anything of its accuracy.
"""

from __future__ import annotations

import collections
import csv
import gzip
import io
import json
import random
import statistics
from pathlib import Path

HERE = Path(__file__).resolve().parent
FROZEN_REFERENCE = HERE.parent / "results/i9-stage-counters.json"

# What each stage's own code is priced by: a count of the file's, never of the release's
UNITS = {
    "magic_scan": "bytes",
    "huffman_scan": "syms",
    "joined_front": "syms",
    "mtf_rle2": "records",
    "rank_front": "records",
    "pass1": "records",
    "induction": "strips",
    "wiring": "m",
    "chase_or_walk": "m",
    "fallback_bwt": "out",
    "spelling": "m",
    "rle1": "out",
    "crc": "out",
    "other_overhead": "out",
    "libc": "out",
    "driver": "out",
    "unmapped": "out",
}
UNMAPPED_LIMIT = 0.01
# Sampling and brackets must agree on each group's share of the reference's cycles to this many points
REFERENCE_POINTS = 2.0
REFERENCE_RULE = "callers"  # README.md, "The rule and the first i9 run"; the first run's was "libc-allowance"
# December's window on a decode to a whole output held the freeing of the last one, as `other_overhead`. The
# reference is sampled with it there (`one-free`, `whole-free`), so the driver's own time in these is `other`.
FREED = ("one", "whole")
SETTLED = ("spelling", "rle1", "crc")
LOST_LIMIT = 0.01
LIBC_LIMIT = 0.5
REFERENCE_MODES = {"one": "1t", "whole": "10t_direct", "stream": "10t_stream"}
GROUPS = {
    "magic_scan": "magic", "huffman_scan": "huffman", "mtf_rle2": "mtf", "pass1": "pass1", "induction": "induction",
    "wiring": "wiring", "chase_or_walk": "chase", "spelling": "spell+settle", "spell_settle": "spell+settle",
    "rle1": "spell+settle", "crc": "spell+settle", "fallback_bwt": "other", "other_overhead": "other", "libc": "libc",
    "unmapped": "other", "rank_front": "mtf", "joined_front": "huffman",
}
BOOTSTRAPS = 2000


def sum_counts(text: str, size: int) -> dict[str, int]:
    rows = list(csv.DictReader(io.StringIO(text), delimiter="\t"))
    got = {k: sum(int(r[k]) for r in rows) for k in ("bits", "syms", "records", "n", "m", "strips", "quads", "out")}
    return {"bytes": size, "blocks": len(rows), **got}


def _read(out: Path) -> tuple[dict, list[dict], list[dict]]:
    meta = json.loads((out / "run.json").read_text())
    with gzip.open(out / "samples.jsonl.gz", "rt") as f:
        rows = [json.loads(x) for x in f]
    walls = [json.loads(x) for x in (out / "walls.jsonl").read_text().splitlines()]
    return meta, rows, walls


def _interval(values: list[float]) -> list[float]:
    s = sorted(values)
    return [s[int(0.025 * (len(s) - 1))], s[int(0.975 * (len(s) - 1))]]


def _clock(rows: list[dict]) -> dict[int, tuple[collections.Counter, float]]:
    """By round: processor ms by (stage, kernel), and the sampled calls' wall ms."""
    got = {}
    for r in rows:
        c: collections.Counter = collections.Counter()
        for _, _, _, stage, kernel, period in r["cells"]:
            c[stage, bool(kernel)] += period / 1e6
        got[r["round"]] = (c, sum(r["ms"]))
    return got


def _prices(clock: list, walls: list[float], counts: dict[str, int]) -> dict:
    cpu: collections.Counter = collections.Counter()
    sampled = 0.0
    for c, ms in clock:
        cpu.update(c)
        sampled += ms
    total = sum(cpu.values())
    wall = statistics.median(walls)
    parallelism = total / sampled
    ms = {k: v / total * wall * parallelism for k, v in cpu.items()}
    stages = {}
    for s in UNITS:
        user, kernel = ms.get((s, False), 0.0), ms.get((s, True), 0.0)
        if user + kernel > 0:
            stages[s] = {
                "cpu_ms": user + kernel, "kernel_ms": kernel, "share": (user + kernel) / (wall * parallelism),
                "user_ns_per_unit": user * 1e6 / counts[UNITS[s]], "kernel_ns_per_byte": kernel * 1e6 / counts["out"],
            }
    return {"wall_ms": wall, "parallelism": parallelism, "cpu_ms": wall * parallelism, "stages": stages}


def _wall(prices: dict, counts: dict[str, int]) -> float:
    cpu = sum(p["user_ns_per_unit"] * counts[UNITS[s]] + p["kernel_ns_per_byte"] * counts["out"] for s, p in prices["stages"].items())
    return cpu / 1e6 / prices["parallelism"]


def _threads(rows: list[dict]) -> list[dict]:
    """Processor time a thread, by what the thread did. A thread that mostly reads Huffman codes and
    spells nothing is the scanner. What a thread was not running for is waiting: measured as absence."""
    roles: dict = collections.defaultdict(list)
    for r in rows:
        by: dict = collections.defaultdict(collections.Counter)
        for _, call, tid, stage, _, period in r["cells"]:
            by[call, tid][stage] += period / 1e6
        for (call, _), c in by.items():
            busy = sum(c.values())
            if busy < 0.02 * r["ms"][call]:
                role = "idle"
            elif c["huffman_scan"] > 0.6 * busy and c["spelling"] < 0.01 * busy:
                role = "scanner"
            elif c["driver"] > 0.3 * busy:
                role = "consumer"
            else:
                role = "worker"
            roles[role].append((busy, busy / r["ms"][call]))
    calls = sum(len(r["ms"]) for r in rows)
    return [
        {"role": k, "threads": len(v) / calls, "busy_ms": statistics.mean(b for b, _ in v), "busy_share_of_wall": statistics.mean(w for _, w in v)}
        for k, v in sorted(roles.items()) if k != "idle"
    ]


def _counters(rows: list[dict]) -> dict[str, dict]:
    """Per stage, each event's total a call, from the pass that counted it (with that pass's cycles)."""
    out: dict = collections.defaultdict(lambda: collections.defaultdict(float))
    calls: collections.Counter = collections.Counter()
    for r in rows:
        if r["pass"] == "clock":
            continue
        calls[r["pass"]] += len(r["ms"])
        for event, _, _, stage, _, period in r["cells"]:
            out[stage][r["pass"], event_name(event)] += period
    done = {}
    for stage, c in out.items():
        e = {k: v / calls[k[0]] for k, v in c.items()}
        row = {}
        cycles = e.get(("core", "cycles"))
        if cycles:
            instructions, branches = e.get(("core", "instructions"), 0.0), e.get(("core", "branches"), 0.0)
            row = {"cycles": cycles, "instructions": instructions, "ipc": instructions / cycles,
                   "branch_misses": e.get(("core", "branch-misses"), 0.0),
                   "branch_miss_pct": 100 * e.get(("core", "branch-misses"), 0.0) / branches if branches else 0.0}
        a, b = e.get(("slots-a", "cycles")), e.get(("slots-b", "cycles"))
        if a and b:
            # four slots a cycle, the core's other thread idle (stage-counters-i9/README.md §5)
            retiring = e.get(("slots-a", "topdown-slots-retired"), 0.0) / (4 * a)
            front = e.get(("slots-a", "topdown-fetch-bubbles"), 0.0) / (4 * a)
            issued = e.get(("slots-b", "topdown-slots-issued"), 0.0) / (4 * b)
            bad = issued - retiring + e.get(("slots-b", "topdown-recovery-bubbles"), 0.0) / b
            row |= {"retiring_pct": 100 * retiring, "fe_bound_pct": 100 * front, "bad_spec_pct": 100 * bad,
                    "be_bound_pct": 100 * (1 - retiring - front - bad)}
        if row:
            done[stage] = row
    return done


def event_name(e: str) -> str:
    """`cycles:P`, `cpu/cycles/`, `cpu_core/cycles/u` as `cycles`"""
    return (e.split("/")[1] if "/" in e else e).split(":")[0]


def compare(groups: dict) -> dict:
    """The groups whose shares differ by more than the points, `libc` (what no stage was seen to call) among them."""
    off = {k: v["sampled_pct"] - v["bracketed_pct"] for k, v in groups.items()}
    if "spelling" in off:  # the three read apart are held to the points together as well, as they first were
        off["spell+settle"] = sum(off.get(k, 0.0) for k in SETTLED)
    return {"groups": groups, "apart": sorted(k for k, d in off.items() if abs(d) > REFERENCE_POINTS)}


def reference_check(meta: dict, rows: list[dict]) -> dict:
    """The reference's cycles by sampling, against the counters read inside it in December."""
    frozen = json.loads(FROZEN_REFERENCE.read_text())
    out: dict = {"release": meta["reference"], "rule": REFERENCE_RULE, "against": frozen["source"], "points": REFERENCE_POINTS, "modes": {}}
    if meta["reference_commit"] != frozen["source"]["decoder_commit"]:
        return out | {"verdict": "NOT_CHECKED", "reason": "the reference is not the release the counters were read in"}
    asked = json.loads((HERE / "plan.json").read_text())["reference_modes"]
    asked = [m for m in asked if m in meta["modes"]] or asked  # (measure.reference_modes: what the run samples)
    for mode in asked:
        mine = [r for r in rows if (r["release"], r["mode"]) == (meta["reference"], mode)]
        stages_ = frozen["builds"]["default"][REFERENCE_MODES[mode]]["roles"]["all"]["stages"]
        # December read spelling, RLE1 and CRC apart but where one loop does all three (`spell_settle`)
        group = GROUPS if "spell_settle" in stages_ else GROUPS | {s: s for s in SETTLED}
        got: collections.Counter = collections.Counter()
        for r in mine:
            if r["pass"] == "core":
                for event, _, _, stage, _, period in r["cells"]:
                    if event_name(event) == "cycles" and (stage != "driver" or mode in FREED):
                        got["other" if stage == "driver" else group[stage]] += period
        lost = {"lost": sum(r["lost"] for r in mine), "samples": sum(sum(r["samples"].values()) for r in mine)}
        if not got:
            out.setdefault("missing", []).append(mode)
            continue

        want: collections.Counter = collections.Counter()
        for stage, v in stages_.items():
            want[group[stage]] += v["cycles_med"]
        g, w = sum(got.values()), sum(want.values())
        groups = {k: {"sampled_pct": 100 * got[k] / g, "bracketed_pct": 100 * want[k] / w} for k in sorted(set(got) | set(want))}
        out["modes"][mode] = compare(groups) | lost
    if "missing" in out:
        return out | {"verdict": "NOT_CHECKED", "reason": f"no cycles of the reference were sampled in {'+'.join(out['missing'])}"}
    return out | {"verdict": "DIFFERS" if any(m["apart"] for m in out["modes"].values()) else "AGREES"}


def calibrate(out: Path) -> dict:
    meta, rows, walls = _read(out)
    plan = json.loads((HERE / "plan.json").read_text())
    target = [r for r in rows if r["release"] == meta["target"]]
    modes = {}
    rng = random.Random(meta["target_commit"])
    for mode in meta["modes"]:
        file = plan["modes"][mode]["calibrate"]
        counts = plan["files"][file]["counts"]
        clock = _clock([r for r in target if r["mode"] == mode and r["pass"] == "clock"])
        ms = {w["round"]: w["ms"] for w in walls if (w["release"], w["mode"], w["file"]) == (meta["target"], mode, file)}
        rounds = sorted(clock)
        got = _prices([clock[r] for r in rounds], [x for r in rounds for x in ms[r]], counts)
        draws = []
        for _ in range(BOOTSTRAPS):
            pick = [rng.choice(rounds) for _ in rounds]
            draws.append(_prices([clock[r] for r in pick], [x for r in pick for x in ms[r]], counts))
        for s, p in got["stages"].items():
            p["cpu_ms_interval"] = _interval([d["stages"].get(s, {"cpu_ms": 0.0})["cpu_ms"] for d in draws])
            p["unit"] = UNITS[s]
        got["wall_ms_interval"] = _interval([d["wall_ms"] for d in draws])
        got["sampled_wall_ratio"] = statistics.median(x for r in target if r["mode"] == mode and r["pass"] == "clock" for x in r["ms"]) / got["wall_ms"]
        got["file"], got["threads"] = file, plan["modes"][mode]["threads"]
        got["roles"] = _threads([r for r in target if r["mode"] == mode and r["pass"] == "clock"])
        got["counters"] = _counters([r for r in target if r["mode"] == mode])
        cycles = sum(c["cycles"] for c in got["counters"].values() if "cycles" in c)
        got["ghz"] = cycles / (got["cpu_ms"] * 1e6 * got["sampled_wall_ratio"]) if cycles else None
        mine = [r for r in target if r["mode"] == mode]
        got["lost"], got["samples"] = sum(r["lost"] for r in mine), sum(sum(r["samples"].values()) for r in mine)
        got["unmapped_share"] = got["stages"].get("unmapped", {"share": 0.0})["share"]
        modes[mode] = got
    reference = reference_check(meta, rows)
    # a split not shown to agree with the counters is provisional: never the page's default (RELEASING.md 5d)
    return {"schema": 1, "release": meta["target"], "commit": meta["target_commit"], "run": meta, "modes": modes,
            "reference": reference, "provisional": reference["verdict"] != "AGREES"}


def predict(calibration: dict, counts: dict, plan: dict) -> dict:
    """The held-out walls. `by_bytes` is what the calibration file's own speed would give."""
    cells = []
    for mode, prices in calibration["modes"].items():
        for file in plan["modes"][mode]["held_out"]:
            cells.append({"mode": mode, "file": file, "wall_ms": _wall(prices, counts[file]),
                          "by_bytes_ms": prices["wall_ms"] * counts[file]["out"] / counts[prices["file"]]["out"]})
    return {"schema": 1, "release": calibration["release"], "commit": calibration["commit"], "cells": cells}


def validate(out: Path, calibration: dict, predictions: dict) -> dict:
    meta, _, walls = _read(out)
    rng = random.Random(meta["target_commit"])
    cells = []
    for c in predictions["cells"]:
        rows = [w for w in walls if (w["release"], w["mode"], w["file"]) == (meta["target"], c["mode"], c["file"])]
        before = min(w["t0"] for w in rows)
        if before <= predictions["written_at_monotonic_ns"]:
            raise SystemExit(f"VOID: {c['mode']} {c['file']} was timed before its prediction was written")
        measured = statistics.median(x for w in rows for x in w["ms"])
        draws = [statistics.median(x for w in rng.choices(rows, k=len(rows)) for x in w["ms"]) for _ in range(BOOTSTRAPS)]
        cells.append(c | {"measured_ms": measured, "measured_interval": _interval(draws),
                          "error_pct": 100 * (c["wall_ms"] / measured - 1), "by_bytes_error_pct": 100 * (c["by_bytes_ms"] / measured - 1)})
    mean = lambda k: statistics.mean(abs(c[k]) for c in cells)  # noqa: E731
    return {"schema": 1, "release": calibration["release"], "commit": calibration["commit"], "kind": "held-out files, predicted before they were timed",
            "same_run": True, "cells": cells, "mean_abs_error_pct": mean("error_pct"), "by_bytes_mean_abs_error_pct": mean("by_bytes_error_pct")}


def outcome(calibration: dict, validation: dict) -> str:
    bad = [m for m, p in calibration["modes"].items() if p["unmapped_share"] > UNMAPPED_LIMIT]
    if bad:
        return f"UNMAPPED: {'+'.join(bad)}: stages.py lacks a rule for code these routes ran"
    for m, p in calibration["modes"].items():
        if p["lost"] > LOST_LIMIT * (p["lost"] + p["samples"]):
            return f"VOID: {m}: perf lost {p['lost']} samples beside {p['samples']} samples"
        if p["stages"].get("libc", {"share": 0.0})["share"] > LIBC_LIMIT:
            return f"VOID: {m}: over half of the time reads as libc's"
        if not any(q["kernel_ms"] for q in p["stages"].values()):
            return f"VOID: {m}: no time in the kernel was seen"
    ref = calibration["reference"]
    for m, p in ref["modes"].items():
        if p["lost"] > LOST_LIMIT * (p["lost"] + p["samples"]):
            return f"VOID: {m}: perf lost {p['lost']} samples of the reference beside {p['samples']}"
    return (f"RECORDED{' PROVISIONAL' if calibration['provisional'] else ''}: {calibration['release']} modes={'+'.join(calibration['modes'])} reference={calibration['reference']['verdict']} "
            f"held_out_error={validation['mean_abs_error_pct']:.1f}% by_bytes={validation['by_bytes_mean_abs_error_pct']:.1f}%")


def report(calibration: dict, validation: dict) -> str:
    lines = [f"{calibration['release']} ({calibration['commit'][:8]})"]
    for mode, p in calibration["modes"].items():
        lines += ["", f"{mode}, {p['threads']} thread(s), {p['file']}: {p['wall_ms']:.2f} ms [{p['wall_ms_interval'][0]:.2f}, {p['wall_ms_interval'][1]:.2f}], "
                  f"{p['parallelism']:.2f} processors, {p['cpu_ms']:.1f} ms of processor time; sampled calls take {p['sampled_wall_ratio']:.3f} of that",
                  f"  {'stage':15}{'ms':>9}{'share':>8}{'kernel':>8}  {'ns a unit':>10} unit"]
        for s, q in sorted(p["stages"].items(), key=lambda kv: -kv[1]["cpu_ms"]):
            lines.append(f"  {s:15}{q['cpu_ms']:9.2f}{100 * q['share']:7.1f}%{100 * q['kernel_ms'] / q['cpu_ms']:7.0f}%  {q['user_ns_per_unit']:10.4f} {q['unit']}")
    lines += ["", f"reference {calibration['reference']['release']}: {calibration['reference']['verdict']}"]
    for mode, m in calibration["reference"]["modes"].items():
        lines.append(f"  {mode}: " + ", ".join(f"{k} {v['sampled_pct']:.1f}/{v['bracketed_pct']:.1f}" for k, v in m["groups"].items()))
    lines += ["", "held-out files, predicted before they were timed"]
    for c in validation["cells"]:
        lines.append(f"  {c['mode']:7} {c['file']}: predicted {c['wall_ms']:.2f}, measured {c['measured_ms']:.2f} ms ({c['error_pct']:+.1f}%); by bytes alone {c['by_bytes_error_pct']:+.1f}%")
    return "\n".join(lines) + "\n"
