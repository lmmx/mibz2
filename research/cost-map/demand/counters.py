"""Comet Lake client PMU. Keep per-pass denominators and unobserved cells distinct."""
from __future__ import annotations

import collections
import statistics
import subprocess

from freeze import measure
from prepare import DEVELOPMENT
import model

import attribute

# Intel SKL-client event select + umask. CYCLE_ACTIVITY additionally needs CMASK in bits 24:31.
PASSES = {
    "lines": {"cycles": "cycles", "instructions": "instructions", "ref-cycles": "ref_cycles",
              "r0151": "l1d_replacements", "r1ff1": "l2_lines_in"},
    "pressure": {"cycles": "cycles", "r2724": "l2_demand_miss", "r3824": "l2_prefetch_miss"},
    "requests": {"cycles": "cycles", "r4f2e": "llc_ref", "r412e": "llc_miss"},
    "stall": {"cycles": "cycles", "r50005a3": "stall_l2_miss", "r60006a3": "stall_l3_miss"},
}
WORKERS = (1, 6, 8, 10)
HZ = 3000
ROUTE_FILES = {m: (m, v["calibrate"]) for m, v in measure.PLAN["modes"].items()}
ROUTE_FILES.update({"whole-" + k: ("whole", k) for k in DEVELOPMENT})


class Binary(attribute.Binary):
    """Keep the published classifier frozen. Label the explicit lazy comparator separately."""

    def symbolise(self, addresses):
        new = set(addresses) - self.stage_of.keys()
        super().symbolise(new)
        for a in new:
            stage, path, fn = self.stage_of[a]
            if path == "cells_lazy_induce.rs" or (path == "cells.rs" and "induce_lazy" in fn):
                self.stage_of[a] = ("lazy_induction", path, fn)
            elif path in ("cells_lazy.rs", "cells_owned.rs", "cells.rs"):
                self.stage_of[a] = ("cells_support", path, fn)


def event_name(event):
    name = event.partition(":")[0].lower()
    if name.startswith("r") and name != "ref-cycles":
        return f"r{int(name[1:], 16):04x}"
    return name


def collect(binary, command, group, data, validate):
    events = PASSES[group]
    binary.maps.clear()
    binary.libc.clear()
    select = [arg for e in events for arg in ("-e", e + ":u")]
    text = measure.sh("perf", "record", "-q", "-F", HZ, "-k", "CLOCK_MONOTONIC",
                      "--call-graph", measure.STACK, *select, "-o", data, "--", *command)
    windows, work = validate(text)
    with subprocess.Popen(["perf", "script", "-i", data, "--ns", "--no-inline",
                           "--show-mmap-events", "--show-lost-events",
                           "-F", "comm,tid,time,period,event,ip"], stdout=subprocess.PIPE, text=True) as perf:
        raw = attribute.samples(perf.stdout, binary, windows)
    if perf.returncode:
        raise ValueError("perf script failed")
    data.unlink()
    return reduce_samples(raw, windows, group) | {"work": work}


def reduce_samples(raw, windows, group):
    events = PASSES[group]
    counts = {event_name(k): n for k, n in raw["samples"].items()}
    if counts.keys() != events.keys() or min(counts.values()) <= 0:
        raise ValueError(f"{group}: missing or unexpected samples {counts}")
    if raw["lost"] > .01 * (sum(counts.values()) + raw["lost"]):
        raise ValueError("lost over 1% of samples")
    stages = collections.defaultdict(collections.Counter)
    for (e, _, _, stage, kernel), value in raw["cells"].items():
        if kernel or e not in raw["user_only"] or value <= 0:
            raise ValueError("expected user-only positive periods")
        stages[stage][events[event_name(e)]] += value
    total = sum(s["cycles"] for s in stages.values())
    if not total or stages.get("unmapped", {}).get("cycles", 0) > .01 * total:
        raise ValueError("insufficient mapped cycles")
    return dict(group=group, periods=stages, windows=windows, samples=counts, lost=raw["lost"],
                cells=[[*k, v] for k, v in raw["cells"].items()],
                places=[[*k, v] for k, v in raw["places"].items()])


def ratios(row, stage):
    """Rates are contributions per wall ns across *all* workers, not per-thread load latency."""
    v = row["periods"].get(stage, {})
    ms = sum(w[2] for w in row["windows"])
    result = {}
    if row["work"]:
        unit = {"chase_or_walk": "m", "lazy_induction": "letters"}.get(stage, "blocks")
        count = row["work"][unit]
    else:
        unit = model.UNITS.get(stage, "out")
        _, file = ROUTE_FILES[row["cell"]]
        count = measure.PLAN["files"][file]["counts"][unit] * len(row["windows"])
    if not count and v:
        raise ValueError(f"{stage}: no {unit} denominator")
    for k, value in v.items():
        if k == "cycles" and row["group"] != "lines":
            continue
        result[k + "_per_call"] = value / len(row["windows"])
        if k in ("llc_ref", "llc_miss", "l2_demand_miss", "l2_prefetch_miss", "l1d_replacements", "l2_lines_in"):
            result[k + "_per_wall_ns"] = value / (1e6 * ms)
        if k in ("l1d_replacements", "l2_lines_in"):
            result[k + "_line_gb_s"] = value * 64 / (1e6 * ms)
        result[k + "_per_" + unit] = value / count
        if k != "cycles" and v.get("cycles"):
            result[k + "_per_cycle"] = value / v["cycles"]
        if row["work"]:
            result[k + "_per_block"] = value / row["work"]["blocks"]
    return result


def profile(rows, rounds):
    """Require a complete, balanced grid. Give a range across rounds and no zero filling."""
    from release_account import Account
    release = Account().cal
    by = collections.defaultdict(list)
    for r in rows:
        by[r["cell"]].append(r)
    out = {}
    for cell, trials in by.items():
        grid = {(r["round"], r["group"]) for r in trials}
        if len(grid) != len(trials) or grid != {(i, g) for i in range(rounds) for g in PASSES}:
            raise ValueError(f"{cell}: incomplete passes")
        if any(r["work"] != trials[0]["work"] for r in trials):
            raise ValueError(f"{cell}: changing work")
        target = {"open": "chase_or_walk", "lazy": "lazy_induction"}.get(cell.split("-")[0])
        series = {}
        stages = {}
        trials.sort(key=lambda r: r["round"])
        for stage in sorted({s for r in trials for s in r["periods"]}):
            metrics = collections.defaultdict(list)
            for r in trials:
                for key, value in ratios(r, stage).items():
                    metrics[key].append(value)
            # Multiple passes have different windows. Ratios of per-call counts are
            # proxies, never an estimate of the service latency of one cache miss.
            for metric in ("stall_l2_miss", "stall_l3_miss"):
                stalls = metrics.get(metric + "_per_call", [])
                refs = metrics.get("llc_ref_per_call", [])
                if len(stalls) == len(refs) == rounds:
                    metrics[metric + "_cycles_per_llc_ref"] = [x/y for x,y in zip(stalls,refs)]
            stages[stage] = {k: dict(median=statistics.median(v), span=[min(v), max(v)])
                             for k, v in metrics.items() if len(v) == rounds}
            if stage == target:
                series = {k: v for k, v in metrics.items() if len(v) == rounds}
        required = {"instructions_per_call", "l2_lines_in_per_call", "llc_ref_per_wall_ns",
                    "l2_demand_miss_per_call", "stall_l2_miss_per_cycle"}
        # API coverage refers to the dominant user stages of that actual route.
        expected = [target] if target else [
            k for k, v in release["modes"][ROUTE_FILES[cell][0]]["stages"].items()
            if k not in ("libc", "driver", "unmapped", "other_overhead")
            and v["cpu_ms"] - v["kernel_ms"] >= 10]
        if cell == "whole-c02":
            expected.append("fallback_bwt")
        missing = {s: sorted(required - stages.get(s, {}).keys()) for s in expected
                   if not required <= stages.get(s, {}).keys()}
        observed = not missing
        out[cell] = dict(work=trials[0]["work"], stages=stages, target=target, missing=missing, target_rounds=series,
                         coverage="observed" if observed else "insufficient")
    return out
