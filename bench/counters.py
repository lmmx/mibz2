#!/usr/bin/env python3
"""Hardware counters for two decoder arms, single-threaded and at T threads: where the time
goes, not how much (`just bench-stop-walk-counters`; #145, the Coordinator's approval of the
Pathfinder's request in REVIEW 6924288835). A diagnostic: it records and decides nothing.
Standard library only.

    counters.py run --ab AB --arm A --arm B --threads 1,10 --reps 10 --file F --out C.jsonl [--events l2]
    counters.py report C.jsonl --ref A --cand B --threads 1,10 --reps 10 [--events l2]
    counters.py cores C.jsonl --primary A --control B --low 8 --high 10 --reps 12 --events walk

**Arms.** `NAME` runs `AB child NAME`; `NAME@EXE` runs another build's harness, `EXE child NAME`
(as `ab run`'s arms), its records keeping the arm as given.

**Events.** The default: the three groups below. `--events l2`: one group, cycles, instructions,
L2 demand-request misses and references (`l2_rqsts.miss`, `l2_rqsts.references`), for W12's L2
diagnostic (#145, the Coordinator's ruling on #506). `--events walk`: the default's three groups
and a fourth, cycles, user and kernel cycles (`cycles:u`, `cycles:k`) and `task-clock`, for
`fallback-walk-footprint`'s cross-core cell (`cores` below).

**How it counts.** Each rep runs each arm (`ab child ARM T FILE`) once per event group under
`perf stat -x,` as this user (the workstation's `kernel.perf_event_paranoid` at 1 or less),
pinned as `ab run --spread` pins: the first CPU of each of the first T cores. The groups hold
four events each, cycles in every one, so no event is multiplexed. The arms alternate in order
from rep to rep. `--settle S` sleeps S seconds before every run, the same in every cell. Each
record also carries the run's resource usage (`getrusage(RUSAGE_CHILDREN)` around it: user and
system CPU, voluntary and involuntary context switches).

**VOID** (exit 1, nothing reported), the report checks before it reads:
- any (arm, threads, rep, group) missing or duplicated;
- a run whose perf or decode failed;
- any event of a group not counted, unsupported or multiplexed (enabled below 100%);
- the arms' outputs differing.

**What it reports.** For each arm and thread count, the median over the reps of each event per
output byte. Then the candidate over the reference, as the median of the reps' paired ratios.
Then derived figures: instructions a cycle, branch misses a thousand instructions, store-forward
blocks a thousand instructions, and the stall fractions of cycles.

**`cores`** (`--events walk`): the same arm at two pinned core counts, `--high` over `--low`, as
the median of the reps' paired ratios with a bootstrap 95% interval, for the primary arm and the
control arm: cycles, instructions, `task-clock`, user and system CPU, context switches, and the
L3-miss and memory stalls, as fractions of cycles and as time (`stalls_l3_miss / cycles` of the
third group's run times that cell's `task-clock` of the fourth group's run). Then the verdict
frozen in `docs/journal/2026-11-30-text-walk-l3/registration.md` (`VERDICT_RULE`).

**`--events snoop`** (`cores` too): `walk`'s four groups and four more, for question (3): where
the added memory stall goes. Retired loads by source (L2 hit, L3 hit, L3 hit with no snoop, with a
snoop that missed, hit clean or hit modified in another core), L2-miss demand data reads (count,
summed occupancy, cycles with one outstanding), L2 and RFO misses, and memory-ordering machine
clears. These go in by encoding with a `name=` (`raw`), as perf's symbolic names for them differ
between perf releases. `cores --events snoop` scores them under the rule frozen in
`docs/journal/2026-11-30-text-walk-snoop/registration.md` (`SNOOP_RULE`).
"""

import argparse
import json
import math
import os
import random
import resource
import statistics
import subprocess
import sys
import tempfile
import time

EVENT_SETS = {
    "default": [
        ["cycles", "instructions", "branches", "branch-misses"],
        ["cycles", "L1-dcache-load-misses", "LLC-load-misses", "ld_blocks.store_forward"],
        [
            "cycles",
            "cycle_activity.stalls_total",
            "cycle_activity.stalls_mem_any",
            "cycle_activity.stalls_l3_miss",
        ],
    ],
    "l2": [["cycles", "instructions", "l2_rqsts.miss", "l2_rqsts.references"]],
}
WALK_GROUP = ["cycles", "cycles:u", "cycles:k", "task-clock"]
EVENT_SETS["walk"] = EVENT_SETS["default"] + [WALK_GROUP]


def raw(name, event, umask, cmask=0):
    """A Skylake-family core event by its encoding, named: perf's symbolic names for these have
    changed between perf releases (`xsnp_hit`/`xsnp_hitm` became `xsnp_no_fwd`/`xsnp_fwd` in some),
    while the encodings have not (Intel SDM vol. 3B, 6th to 10th generation Core)"""
    return f"cpu/event={event:#04x},umask={umask:#04x}{f',cmask={cmask}' if cmask else ''},name={name}/"


# Where text's added memory stall goes on ten cores (fallback-walk-footprint question (3),
# docs/journal/2026-11-30-text-walk-snoop/registration.md): `walk`'s four groups and four more,
# cycles in each and three programmable events a group, so nothing is multiplexed.
SNOOP_GROUPS = [
    # retired loads by where they hit: the L2, the L3, and the L3 with no snoop needed
    [
        "cycles",
        raw("load_l2_hit", 0xD1, 0x02),
        raw("load_l3_hit", 0xD1, 0x04),
        raw("xsnp_none", 0xD2, 0x08),
    ],
    # retired L3-hit loads that needed a snoop: missed in the other core, hit clean, hit modified
    [
        "cycles",
        raw("xsnp_miss", 0xD2, 0x01),
        raw("xsnp_hit", 0xD2, 0x02),
        raw("xsnp_hitm", 0xD2, 0x04),
    ],
    # L2-miss demand data reads: their number, their summed occupancy, and cycles with one outstanding
    [
        "cycles",
        raw("offcore_ddr", 0xB0, 0x01),
        raw("offcore_ddr_occupancy", 0x60, 0x01),
        raw("offcore_ddr_cycles", 0x60, 0x01, cmask=1),
    ],
    # L2 misses, L2 RFO (store) misses, and memory-ordering machine clears (a cross-core write
    # to a line a load has speculatively read)
    [
        "cycles",
        raw("l2_miss", 0x24, 0x3F),
        raw("l2_rfo_miss", 0x24, 0x22),
        raw("mo_clears", 0xC3, 0x02),
    ],
]
EVENT_SETS["snoop"] = EVENT_SETS["walk"] + SNOOP_GROUPS
GROUPS = EVENT_SETS["default"]


def label(event):
    """An event's name in the counts: its `name=` for a raw encoding, else the event as given"""
    if event.startswith("cpu/") and "name=" in event:
        return event.split("name=", 1)[1].split(",", 1)[0].rstrip("/")
    return event


def relabel(parsed, events):
    """perf's counts keyed by `label`; perf prints a raw event's `name=`, and lists the events in
    the order asked, which serves when it prints something else (`counts_by` records which)"""
    labels = [label(e) for e in events]
    if all(l in parsed for l in labels):
        return {l: parsed[l] for l in labels}, "name"
    if len(parsed) == len(labels):
        return dict(zip(labels, parsed.values())), "order"
    return parsed, "name"


def harness(ab, arm):
    """The harness and the arm's name for `ab child`: `NAME@EXE` runs EXE"""
    name, at, exe = arm.partition("@")
    return (exe, name) if at else (ab, arm)


def spread(t):
    """The first CPU of each of the first t cores, as `ab run --spread`; None past the cores"""
    status = open("/proc/self/status").read()
    allowed = next(l for l in status.splitlines() if l.startswith("Cpus_allowed_list:")).split(":")[
        1
    ]
    cpus = []
    for part in allowed.strip().split(","):
        a, _, b = part.partition("-")
        cpus.extend(range(int(a), int(b or a) + 1))
    cores = []
    for c in cpus:
        try:
            sib = (
                open(f"/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list").read().strip()
            )
        except OSError:
            sib = str(c)
        core = []
        for part in sib.split(","):
            a, _, b = part.partition("-")
            core.extend(x for x in range(int(a), int(b or a) + 1) if x in cpus)
        core = sorted(core) or [c]
        if core not in cores:
            cores.append(core)
    cores.sort()
    return ",".join(str(c[0]) for c in cores[:t]) if t <= len(cores) else None


def parse_perf(path):
    """perf stat -x, output: {event: (value or None, enabled percent, raw)}"""
    got = {}
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        f = line.split(",")
        # a raw event printed by its encoding carries commas inside `cpu/.../`: rejoin it
        if len(f) > 2 and f[2].startswith("cpu/") and not f[2].endswith("/"):
            end = next((i for i in range(3, len(f)) if f[i].endswith("/")), None)
            if end is not None:
                f = f[:2] + [",".join(f[2 : end + 1])] + f[end + 1 :]
        if len(f) < 5:
            continue
        value, event = f[0], f[2]
        try:
            pct = float(f[4]) if f[4] else 100.0
        except ValueError:
            pct = 0.0
        try:
            v = int(value)
        except ValueError:
            try:
                v = float(value)
                v = int(v) if v.is_integer() else v
                if not math.isfinite(v):
                    v = None
            except ValueError:
                v = None
        got[event] = (v, pct, value)
    return got


def usage(before, after):
    """The resources spent between two `getrusage(RUSAGE_CHILDREN)` readings"""
    return {
        "utime": after.ru_utime - before.ru_utime,
        "stime": after.ru_stime - before.ru_stime,
        "nvcsw": after.ru_nvcsw - before.ru_nvcsw,
        "nivcsw": after.ru_nivcsw - before.ru_nivcsw,
    }


def run(a):
    global GROUPS
    GROUPS = EVENT_SETS[a.events]
    threads = [int(t) for t in a.threads.split(",")]
    with open(a.out, "w") as out:
        for rep in range(a.reps):
            arms = a.arm if rep % 2 == 0 else list(reversed(a.arm))
            for t in threads:
                for arm in arms:
                    for g, events in enumerate(GROUPS):
                        rec = {"arm": arm, "threads": t, "rep": rep, "group": g, "events": events}
                        with tempfile.NamedTemporaryFile("r", suffix=".csv") as tf:
                            cmd = [
                                "perf",
                                "stat",
                                "-x,",
                                "-o",
                                tf.name,
                                "-e",
                                ",".join(events),
                                "--",
                            ]
                            cpus = spread(t)
                            if cpus:
                                cmd += ["taskset", "-c", cpus]
                            exe, name = harness(a.ab, arm)
                            cmd += [exe, "child", name, str(t), a.file]
                            if a.settle > 0:
                                time.sleep(a.settle)
                            before = resource.getrusage(resource.RUSAGE_CHILDREN)
                            try:
                                p = subprocess.run(cmd, capture_output=True, text=True)
                                rec["rusage"] = usage(
                                    before, resource.getrusage(resource.RUSAGE_CHILDREN)
                                )
                            except OSError as e:
                                rec["err"] = f"perf did not start: {e}"
                                out.write(json.dumps(rec) + "\n")
                                continue
                            rec["rc"] = p.returncode
                            rec["cpus"] = cpus or "unpinned"
                            if p.returncode != 0:
                                rec["err"] = (p.stderr.strip().splitlines() or ["failed"])[-1][:300]
                            else:
                                try:
                                    child = json.loads(p.stdout.strip().splitlines()[-1])
                                    rec.update(
                                        out=child.get("out"),
                                        hash=child.get("sha256") or child.get("hash"),
                                        wall=child.get("wall"),
                                        child_err=child.get("err"),
                                    )
                                except (ValueError, IndexError):
                                    rec["err"] = "no child record"
                                parsed = parse_perf(tf.name)
                                counts, rec["counts_by"] = relabel(parsed, events)
                                rec["counts"] = {e: list(v) for e, v in counts.items()}
                                if rec["counts_by"] != "name":
                                    rec["perf_names"] = list(parsed)
                        out.write(json.dumps(rec) + "\n")
                        print(
                            f"  rep {rep} t={t} {arm} group {g}: {rec.get('err') or 'counted'}",
                            flush=True,
                        )
    return 0


def load(runs, arms, threads, reps, need_rusage=False):
    """The registered run's records by (arm, threads, rep, group), and every reason it is VOID"""
    roster = {
        (arm, t, r, g)
        for arm in arms
        for t in threads
        for r in range(reps)
        for g in range(len(GROUPS))
    }
    rows, errors, outputs = {}, [], set()
    if not os.path.exists(runs):
        errors.append(f"{runs}: missing")
    else:
        for ln, line in enumerate(open(runs), 1):
            if not line.strip():
                continue
            try:
                r = json.loads(line)
                key = (r["arm"], int(r["threads"]), int(r["rep"]), int(r["group"]))
            except (ValueError, KeyError, TypeError):
                errors.append(f"line {ln}: not a record")
                continue
            if key in rows:
                errors.append(f"{key} duplicated")
                continue
            if key not in roster:
                errors.append(f"{key} not in the roster")
                continue
            rows[key] = r
            if r.get("err") or r.get("rc") != 0 or r.get("child_err"):
                errors.append(
                    f"{key}: the run failed: {r.get('err') or r.get('child_err') or r.get('rc')}"
                )
                continue
            outputs.add((r.get("out"), r.get("hash")))
            if not isinstance(r.get("out"), int) or r["out"] <= 0:
                errors.append(f"{key}: no output size")
            counts = r.get("counts") or {}
            for e in map(label, GROUPS[key[3]]):
                c = counts.get(e)
                if c is None:
                    errors.append(f"{key}: {e} missing")
                elif c[0] is None or c[0] < 0:
                    errors.append(f"{key}: {e} not counted ({c[2]!r})")
                elif c[1] < 100.0:
                    errors.append(f"{key}: {e} multiplexed ({c[1]}% enabled)")
            if need_rusage:
                u = r.get("rusage")
                if not isinstance(u, dict) or any(
                    not isinstance(u.get(k), (int, float)) or u[k] < 0
                    for k in ("utime", "stime", "nvcsw", "nivcsw")
                ):
                    errors.append(f"{key}: no resource usage")
    missing = sorted(roster - set(rows))
    if missing:
        errors.append(f"{len(missing)} of {len(roster)} runs missing, e.g. {missing[:3]}")
    if len(outputs) > 1:
        errors.append(f"the arms' outputs differ: {sorted(outputs, key=str)[:3]}")
    return rows, errors


def report(a):
    global GROUPS
    GROUPS = EVENT_SETS[a.events]
    threads = [int(t) for t in a.threads.split(",")]
    arms = [a.ref, a.cand]
    rows, errors = load(a.runs, arms, threads, a.reps)
    if errors:
        print(
            f"VOID: the counters do not make the registered run ({len(errors)} problems); nothing reported"
        )
        for e in errors[:25]:
            print(f"  {e}")
        return 1

    def per_byte(arm, t, r, e):
        g = next(i for i, ev in enumerate(GROUPS) if e in ev)
        rec = rows[(arm, t, r, g)]
        return rec["counts"][e][0] / rec["out"]

    events = []
    for ev in GROUPS:
        events += [e for e in ev if e not in events]
    for t in threads:
        print(
            f"\n{t} thread{'s' if t > 1 else ''}: the median over {a.reps} reps, a byte of output; "
            f"{a.cand} over {a.ref} as the median of the reps' paired ratios"
        )
        print(f"  {'event':32s} {a.ref:>22s} {a.cand:>22s}   ratio")
        for e in events:
            ref = [per_byte(a.ref, t, r, e) for r in range(a.reps)]
            cand = [per_byte(a.cand, t, r, e) for r in range(a.reps)]
            ratio = (
                statistics.median(c / x for c, x in zip(cand, ref) if x > 0)
                if any(ref)
                else float("nan")
            )
            print(
                f"  {e:32s} {statistics.median(ref):22.6f} {statistics.median(cand):22.6f}   {ratio:.4f}"
            )
        for arm in arms:

            def med(e):
                return statistics.median(per_byte(arm, t, r, e) for r in range(a.reps))

            cyc, ins = med("cycles"), med("instructions")
            if a.events == "l2":
                refs = med("l2_rqsts.references")
                print(
                    f"  {arm}: IPC {ins / cyc:.3f}; L2 misses {med('l2_rqsts.miss'):.5f} a byte, "
                    f"{med('l2_rqsts.miss') / refs:.1%} of L2 references"
                )
                continue
            stall = med("cycle_activity.stalls_total")
            print(
                f"  {arm}: IPC {ins / cyc:.3f}; branch misses {1000 * med('branch-misses') / ins:.2f} a thousand "
                f"instructions; store-forward blocks {1000 * med('ld_blocks.store_forward') / ins:.3f}; stalls "
                f"{stall / cyc:.1%} of cycles (memory {med('cycle_activity.stalls_mem_any') / cyc:.1%}, "
                f"L3 miss {med('cycle_activity.stalls_l3_miss') / cyc:.1%})"
            )
    return 0


# The frozen (1) rule (docs/journal/2026-11-30-text-walk-l3/registration.md), on medians of the
# reps' paired high-over-low ratios. Frozen before data; not to be changed once a bundle exists.
VERDICT_RULE = {
    "cliff_min": 1.15,  # the primary's task-clock ratio: below it the cliff is absent here
    "l3_time_min": 1.5,  # the primary's L3-miss stall time ratio
    "l3_reps_above_one": 10 / 12,  # the share of its reps whose ratio exceeds 1
    "instructions_band": (0.98, 1.02),  # the primary's instructions ratio
    "over_control_min": 1.3,  # the primary's L3-miss stall time ratio over the control's
    "explained_min": 0.5,  # the primary's added L3-miss stall time over its added task-clock
}


def bootstrap(xs, n=4000, seed=0):
    """The median and a 95% percentile-bootstrap interval of it"""
    rng = random.Random(seed)
    meds = sorted(statistics.median(rng.choices(xs, k=len(xs))) for _ in range(n))
    return statistics.median(xs), meds[int(0.025 * n)], meds[int(0.975 * n) - 1]


def cell_metrics(rows, arm, t, r):
    """One (arm, cores, rep) cell's figures, a byte of output; times in nanoseconds a byte"""
    g = {i: rows[(arm, t, r, i)] for i in range(len(GROUPS))}
    out = g[0]["out"]

    def c(i, e):
        return g[i]["counts"][e][0]

    walk = g[3]
    clock = c(3, "task-clock") * 1e6  # perf reports msec
    l3_frac = c(2, "cycle_activity.stalls_l3_miss") / c(2, "cycles")
    mem_frac = c(2, "cycle_activity.stalls_mem_any") / c(2, "cycles")
    u = walk["rusage"]
    return {
        "cycles": c(0, "cycles") / out,
        "instructions": c(0, "instructions") / out,
        "task-clock": clock / out,
        "cycles:u": c(3, "cycles:u") / out,
        "cycles:k": c(3, "cycles:k") / out,
        "l3_stall_cycles": c(2, "cycle_activity.stalls_l3_miss") / out,
        "l3_stall_frac": l3_frac,
        "l3_stall_time": l3_frac * clock / out,
        "mem_stall_frac": mem_frac,
        "mem_stall_time": mem_frac * clock / out,
        "non_l3_mem_stall_time": (mem_frac - l3_frac) * clock / out,
        "llc_misses": c(1, "LLC-load-misses") / out,
        "utime": u["utime"] * 1e9 / out,
        "stime": u["stime"] * 1e9 / out,
        "nvcsw": u["nvcsw"],
        "nivcsw": u["nivcsw"],
        **(snoop_metrics(g, out, clock) if len(GROUPS) == len(EVENT_SETS["snoop"]) else {}),
    }


def snoop_metrics(g, out, clock):
    """The `snoop` groups' figures for one cell (groups 4 to 7), a byte of output unless a ratio"""

    def c(i, e):
        return g[i]["counts"][e][0]

    snoops = c(5, "xsnp_hit") + c(5, "xsnp_hitm")
    ddr = c(6, "offcore_ddr")
    return {
        "load_l2_hit": c(4, "load_l2_hit") / out,
        "load_l3_hit": c(4, "load_l3_hit") / out,
        "xsnp_none": c(4, "xsnp_none") / out,
        "xsnp_miss": c(5, "xsnp_miss") / out,
        "xsnp_hit": c(5, "xsnp_hit") / out,
        "xsnp_hitm": c(5, "xsnp_hitm") / out,
        "snoop_hits": snoops / out,
        # the share of L3-hit loads served by another core's cache (groups 5 and 4: two runs)
        "snoop_share": snoops / c(4, "load_l3_hit") if c(4, "load_l3_hit") else float("nan"),
        "offcore_ddr": ddr / out,
        # cycles an L2-miss demand data read is outstanding, on average: its latency
        "offcore_latency": c(6, "offcore_ddr_occupancy") / ddr if ddr else float("nan"),
        # time with at least one L2-miss demand data read outstanding, as the stalls are timed
        "offcore_busy_time": c(6, "offcore_ddr_cycles") / c(6, "cycles") * clock / out,
        "l2_miss": c(7, "l2_miss") / out,
        "l2_rfo_miss": c(7, "l2_rfo_miss") / out,
        "mo_clears": c(7, "mo_clears") / out,
    }


def judge(primary, control, reps):
    """The frozen verdict from the two arms' {metric: (ratios, low medians, high medians)}"""
    rule = VERDICT_RULE
    cliff = statistics.median(primary["task-clock"][0])
    l3 = statistics.median(primary["l3_stall_time"][0])
    above = sum(x > 1.0 for x in primary["l3_stall_time"][0])
    ins = statistics.median(primary["instructions"][0])
    ctl = statistics.median(control["l3_stall_time"][0])
    d_clock = primary["task-clock"][2] - primary["task-clock"][1]
    d_l3 = primary["l3_stall_time"][2] - primary["l3_stall_time"][1]
    explained = d_l3 / d_clock if d_clock > 0 else float("nan")
    checks = [
        (
            f"cliff present: task-clock ratio {cliff:.3f} >= {rule['cliff_min']}",
            cliff >= rule["cliff_min"],
        ),
        (f"L3-miss stall time ratio {l3:.3f} >= {rule['l3_time_min']}", l3 >= rule["l3_time_min"]),
        (
            f"{above} of {reps} reps' L3-miss stall time ratios above 1 (at least "
            f"{math.ceil(rule['l3_reps_above_one'] * reps)})",
            above >= math.ceil(rule["l3_reps_above_one"] * reps),
        ),
        (
            f"instructions ratio {ins:.4f} within {rule['instructions_band']}",
            rule["instructions_band"][0] <= ins <= rule["instructions_band"][1],
        ),
        (
            f"over the control: {l3:.3f} / {ctl:.3f} = {l3 / ctl:.3f} >= {rule['over_control_min']}",
            ctl > 0 and l3 / ctl >= rule["over_control_min"],
        ),
        (
            f"explained: added L3-miss stall time {explained:.1%} of added task-clock >= {rule['explained_min']:.0%}",
            explained >= rule["explained_min"],
        ),
    ]
    if not checks[0][1]:
        verdict = "NO-CLIFF"
    elif all(ok for _, ok in checks):
        verdict = "PASS"
    else:
        verdict = "NOT-L3"
    return verdict, checks


# The frozen (3) rule (docs/journal/2026-11-30-text-walk-snoop/registration.md), on medians of
# the reps' paired high-over-low ratios. Frozen before data; not to be changed once a bundle exists.
SNOOP_RULE = {
    "cliff_min": 1.15,  # the primary's task-clock ratio: below it the cliff is absent here
    "replicated_min": 1.3,  # the primary's non-L3 memory stall time ratio (1.565 in (1))
    "offcore_explained_min": 0.4,  # added offcore-busy time over added task-clock
    "snoop_min": 1.5,  # the primary's snoop hits a byte, ratio
    "snoop_share_min": 0.10,  # the primary's snoop hits over its L3-hit loads at the high count
    "latency_min": 1.2,  # the primary's L2-miss demand-read latency, ratio
    "reps_above_one": 10 / 12,  # the share of reps whose deciding ratio exceeds 1
    "over_control_snoop_min": 1.3,  # the primary's snoop ratio over the control's
    "over_control_latency_min": 1.15,  # the primary's latency ratio over the control's
    "traffic_band": (0.9, 1.1),  # the primary's L2-miss demand reads a byte, ratio
}


def snoop_judge(primary, control, reps):
    """The frozen (3) verdict from the two arms' {metric: (ratios, low medians, high medians)}"""
    rule = SNOOP_RULE
    need = math.ceil(rule["reps_above_one"] * reps)

    def med(arm, m):
        return statistics.median(arm[m][0])

    def above(arm, m):
        return sum(x > 1.0 for x in arm[m][0])

    def added(m):
        return primary[m][2] - primary[m][1]

    cliff = med(primary, "task-clock")
    repl = med(primary, "non_l3_mem_stall_time")
    explained = (
        added("offcore_busy_time") / added("task-clock")
        if added("task-clock") > 0
        else float("nan")
    )
    snoop, snoop_c = med(primary, "snoop_hits"), med(control, "snoop_hits")
    share = primary["snoop_share"][2]
    lat, lat_c = med(primary, "offcore_latency"), med(control, "offcore_latency")
    traffic = med(primary, "offcore_ddr")
    gates = [
        (
            f"cliff present: task-clock ratio {cliff:.3f} >= {rule['cliff_min']}",
            cliff >= rule["cliff_min"],
        ),
        (
            f"replicated: non-L3 memory stall time ratio {repl:.3f} >= {rule['replicated_min']}",
            repl >= rule["replicated_min"],
        ),
        (
            f"offcore-located: added offcore-busy time {explained:.1%} of added task-clock >= "
            f"{rule['offcore_explained_min']:.0%}",
            explained >= rule["offcore_explained_min"],
        ),
    ]
    sharing = [
        (f"snoop hits a byte ratio {snoop:.3f} >= {rule['snoop_min']}", snoop >= rule["snoop_min"]),
        (
            f"{above(primary, 'snoop_hits')} of {reps} reps' snoop-hit ratios above 1 (at least {need})",
            above(primary, "snoop_hits") >= need,
        ),
        (
            f"over the control: {snoop:.3f} / {snoop_c:.3f} = {snoop / snoop_c if snoop_c else float('nan'):.3f} >= "
            f"{rule['over_control_snoop_min']}",
            snoop_c > 0 and snoop / snoop_c >= rule["over_control_snoop_min"],
        ),
        (
            f"material: snoop hits {share:.1%} of L3-hit loads at the high count >= {rule['snoop_share_min']:.0%}",
            share >= rule["snoop_share_min"],
        ),
    ]
    contention = [
        (
            f"L2-miss demand-read latency ratio {lat:.3f} >= {rule['latency_min']}",
            lat >= rule["latency_min"],
        ),
        (
            f"{above(primary, 'offcore_latency')} of {reps} reps' latency ratios above 1 (at least {need})",
            above(primary, "offcore_latency") >= need,
        ),
        (
            f"over the control: {lat:.3f} / {lat_c:.3f} = {lat / lat_c if lat_c else float('nan'):.3f} >= "
            f"{rule['over_control_latency_min']}",
            lat_c > 0 and lat / lat_c >= rule["over_control_latency_min"],
        ),
        (
            f"the same traffic: L2-miss demand reads a byte ratio {traffic:.3f} within {rule['traffic_band']}",
            rule["traffic_band"][0] <= traffic <= rule["traffic_band"][1],
        ),
    ]
    if not gates[0][1]:
        verdict = "NO-CLIFF"
    elif not gates[1][1]:
        verdict = "SHIFTED"
    elif not gates[2][1]:
        verdict = "IN-CORE"
    elif all(ok for _, ok in sharing):
        verdict = "SHARING"
    elif all(ok for _, ok in contention):
        verdict = "CONTENTION"
    else:
        verdict = "UNLOCATED"
    return verdict, gates + [("SHARING: " + t, ok) for t, ok in sharing] + [
        ("CONTENTION: " + t, ok) for t, ok in contention
    ]


REGISTRATIONS = {
    "walk": (
        "docs/journal/2026-11-30-text-walk-l3/registration.md",
        lambda p, c, r: judge(p, c, r),
        ("task-clock", "l3_stall_time", "instructions"),
    ),
    "snoop": (
        "docs/journal/2026-11-30-text-walk-snoop/registration.md",
        lambda p, c, r: snoop_judge(p, c, r),
        (
            "task-clock",
            "non_l3_mem_stall_time",
            "offcore_busy_time",
            "snoop_hits",
            "offcore_latency",
            "offcore_ddr",
        ),
    ),
}


def cores(a):
    global GROUPS
    GROUPS = EVENT_SETS[a.events]
    if a.events not in REGISTRATIONS:
        print("VOID: cores needs --events walk or snoop (task-clock and the stall group)")
        return 1
    registration, verdict_of, needed = REGISTRATIONS[a.events]
    arms = [a.primary, a.control]
    threads = [a.low, a.high]
    rows, errors = load(a.runs, arms, threads, a.reps, need_rusage=True)
    if not errors:
        for arm in arms:
            for t in threads:
                for r in range(a.reps):
                    if not all(
                        rows[(arm, t, r, g)]["counts"]["cycles"][0]
                        for g in range(len(GROUPS))
                        if "cycles" in GROUPS[g]
                    ):
                        errors.append(f"{(arm, t, r)}: no cycles")
    if errors:
        print(
            f"VOID: the counters do not make the registered run ({len(errors)} problems); nothing reported"
        )
        for e in errors[:25]:
            print(f"  {e}")
        return 1
    names = list(cell_metrics(rows, a.primary, a.low, 0))
    table = {}
    for arm in arms:
        lo = [cell_metrics(rows, arm, a.low, r) for r in range(a.reps)]
        hi = [cell_metrics(rows, arm, a.high, r) for r in range(a.reps)]
        table[arm] = {}
        print(
            f"\n{arm}: {a.high} cores over {a.low}, the median of {a.reps} reps' paired ratios [95% bootstrap]"
        )
        print(f"  {'metric':24s} {'at ' + str(a.low):>14s} {'at ' + str(a.high):>14s}   ratio")
        for m in names:
            ratios = [h[m] / l_[m] for l_, h in zip(lo, hi) if l_[m] > 0]
            ml, mh = statistics.median(x[m] for x in lo), statistics.median(x[m] for x in hi)
            table[arm][m] = (ratios, ml, mh)
            if len(ratios) == a.reps:
                med, lo95, hi95 = bootstrap(ratios)
                print(f"  {m:24s} {ml:14.6g} {mh:14.6g}   {med:.3f} [{lo95:.3f}, {hi95:.3f}]")
            else:
                print(
                    f"  {m:24s} {ml:14.6g} {mh:14.6g}   n/a ({a.reps - len(ratios)} reps at zero)"
                )
    for m in needed:
        if len(table[a.primary][m][0]) != a.reps or len(table[a.control][m][0]) != a.reps:
            print(f"VOID: {m} is zero in some rep; no verdict")
            return 1
    if a.events == "snoop" and not all(
        math.isfinite(cell_metrics(rows, arm, t, r)[m])
        for arm in arms
        for t in threads
        for r in range(a.reps)
        for m in ("offcore_latency", "snoop_share")
    ):
        print("VOID: no L2-miss demand reads or no L3-hit loads in some cell; no verdict")
        return 1
    verdict, checks = verdict_of(table[a.primary], table[a.control], a.reps)
    print(f"\nVerdict (registration {registration}): {verdict}")
    for text, ok in checks:
        print(f"  [{'x' if ok else ' '}] {text}")
    return 0


def main(argv):
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--ab", required=True)
    r.add_argument("--arm", action="append", required=True)
    r.add_argument("--threads", required=True)
    r.add_argument("--reps", type=int, default=10)
    r.add_argument("--file", required=True)
    r.add_argument("--out", required=True)
    r.add_argument("--events", choices=sorted(EVENT_SETS), default="default")
    r.add_argument("--settle", type=float, default=0.0)
    p = sub.add_parser("report")
    p.add_argument("runs")
    p.add_argument("--ref", required=True)
    p.add_argument("--cand", required=True)
    p.add_argument("--threads", required=True)
    p.add_argument("--reps", type=int, default=10)
    p.add_argument("--events", choices=sorted(EVENT_SETS), default="default")
    c = sub.add_parser("cores")
    c.add_argument("runs")
    c.add_argument("--primary", required=True)
    c.add_argument("--control", required=True)
    c.add_argument("--low", type=int, required=True)
    c.add_argument("--high", type=int, required=True)
    c.add_argument("--reps", type=int, default=12)
    c.add_argument("--events", choices=sorted(EVENT_SETS), default="walk")
    a = ap.parse_args(argv[1:])
    return {"run": run, "report": report, "cores": cores}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
