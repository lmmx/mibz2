"""Comet Lake client PMU. Keep per-pass denominators and unobserved cells distinct."""
from __future__ import annotations

import collections
import statistics
import subprocess

from freeze import measure

import attribute

# Intel SKL-client event select + umask. CYCLE_ACTIVITY additionally needs CMASK in bits 24:31.
PASSES = {
    "lines": {"cycles": "cycles", "instructions": "instructions",
              "r0151": "l1d_replacements", "r1ff1": "l2_lines_in"},
    "requests": {"cycles": "cycles", "r4f2e": "llc_ref", "r412e": "llc_miss"},
    "stall": {"cycles": "cycles", "r050005a3": "stall_l2_miss", "r060006a3": "stall_l3_miss"},
}
WORKERS = (1, 6, 8, 10)
HZ = 3000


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
    return event.partition(":")[0].lower()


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
    for k, value in v.items():
        if k == "cycles" and row["group"] != "lines":
            continue
        result[k + "_per_call"] = value / len(row["windows"])
        if k in ("llc_ref", "llc_miss"):
            result[k + "_per_wall_ns"] = value / (1e6 * ms)
        if k != "cycles" and v.get("cycles"):
            result[k + "_per_cycle"] = value / v["cycles"]
        if k != "cycles" and row["work"]:
            result[k + "_per_block"] = value / row["work"]["blocks"]
    return result


def profile(rows, rounds):
    """Require a complete, balanced grid. Give a range across rounds and no zero filling."""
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
        stages = {}
        for stage in sorted({s for r in trials for s in r["periods"]}):
            metrics = collections.defaultdict(list)
            for r in trials:
                for key, value in ratios(r, stage).items():
                    metrics[key].append(value)
            stages[stage] = {k: dict(median=statistics.median(v), span=[min(v), max(v)])
                             for k, v in metrics.items() if len(v) == rounds}
        target = {"open": "chase_or_walk", "lazy": "lazy_induction"}.get(cell.split("-")[0])
        required = {"instructions_per_call", "llc_ref_per_wall_ns", "stall_l2_miss_per_cycle"}
        observed = not target or required <= stages.get(target, {}).keys()
        out[cell] = dict(work=trials[0]["work"], stages=stages, target=target,
                         coverage="observed" if observed else "insufficient")
    return out
