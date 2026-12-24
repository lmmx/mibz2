#!/usr/bin/env python3
"""Witness for synth/C/w-feed-w-composition.md (climb instance w, feed item: whole-call composition at ten workers).

Build-free: Python 3 (+ numpy) only; reads one immutable evidence bundle with `git show` (no fetch, no ref change).

Inputs
  * origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz (sha256 6239a09c...50fed8): the fresh public
    `decode_parallel` x4 call at ten threads on the i9-10900K (v0.5.35 sources de62367f, commit 4ec4a8a9), its rusage,
    core PMU (priv/stall/rfo/llc/tlb groups) and uncore IMC, plus the W = 1/4/10 fresh-page micro cells;
  * synth/tools.py: T.STAGE_MS (the planner's 0.5.35 direct stage table, x1 ms), T.TOTAL_MS, T.BAR_MS;
  * research/cost-map/results/i9-prices.json: the 0.5.33 stage counters (10t_direct, 10t_stream, 1t), for IPC and
    route factors only;
  * constants below, each with its file:line, for the corrected stage prices and for the pool bodies.

Outputs: scripts/out/w_composition.json and scripts/out/w_composition.txt (also printed).

Usage (repository root):  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/w_composition.py
"""
import ast
import hashlib
import io
import itertools
import json
import os
import statistics
import subprocess
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
SYNTH = os.path.join(REPO, "research/explorations/paid-inversion-climb/synth")
sys.path.insert(0, SYNTH)
import tools as T  # noqa: E402

BLOB = "origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz"
SHA = "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8"
MEMBER = "run-20261223T164557Z/counts.jsonl"
OUT_BYTES = 838_800_784        # Wikidata x4 output (bundle rows, "len")
PAGES_X4 = OUT_BYTES / 4096    # 204,785 output pages
CEIL_GBS = 33.9                # highest whole-machine IMC rate in the bundle (readback/extras.txt)
WALL_NOW = 135.9               # ms, measured in-situ median (map/prices.md:24; this bundle's time phase agrees)
TARGET = 83.88                 # ms, 10 GB/s on Wikidata x4 (map/prices.md:30)
OUT = os.path.join(HERE, "out")


def med(xs):
    return statistics.median(xs)


def bundle_rows():
    raw = subprocess.run(["git", "-C", REPO, "show", BLOB], capture_output=True, check=True).stdout
    got = hashlib.sha256(raw).hexdigest()
    if got != SHA:
        sys.exit(f"bundle sha256 {got} != {SHA}")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        text = tf.extractfile(MEMBER).read().decode()
    rows = []
    for line in text.splitlines():
        if not line.strip():
            continue
        r = json.loads(line)
        for k in ("result", "counts", "cellspec"):
            if isinstance(r.get(k), str):
                r[k] = ast.literal_eval(r[k])  # tolerate python-literal dicts (rows are JSON objects today)
        rows.append(r)
    return rows


def cell(rows, name, phase, group=None):
    return [r for r in rows if r.get("cell") == name and r.get("phase") == phase and r.get("group") == group]


def measured_call(rows):
    """Medians of the in-situ ten-thread call: time phase (7 reps), count phase (3 reps a group), imc (3 reps)."""
    t = [r["result"] for r in cell(rows, "insitu-10", "time")]
    priv = cell(rows, "insitu-10", "count", "priv")
    stall = cell(rows, "insitu-10", "count", "stall")
    rfo = cell(rows, "insitu-10", "count", "rfo")
    imc = cell(rows, "insitu-10", "imc", "imc")
    ghz = med([r["counts"]["cycles"] / (r["counts"]["task-clock"] * 1e6) for r in priv])
    cyc = med([r["counts"]["cycles"] for r in priv])
    cyc_u = med([r["counts"]["cycles:u"] for r in priv])
    cyc_k = med([r["counts"]["cycles:k"] for r in priv])
    flt = med([r["counts"]["minor-faults"] for r in priv])
    ins = med([r["counts"]["instructions"] for r in rfo])
    to_x1 = lambda c: c / ghz / 1e6 / 4  # cycles of the x4 call -> x1 ms at the call's clock
    reads = med([r["counts"]["uncore_imc/data_reads/"] for r in imc]) * 2 ** 20
    writes = med([r["counts"]["uncore_imc/data_writes/"] for r in imc]) * 2 ** 20
    win_ms = med([r["result"]["call_us"] / 1e3 for r in imc])
    return {
        "reps_time": len(t), "reps_count": len(priv),
        "call_ms_time_phase": med([x["call_us"] / 1e3 for x in t]),
        "call_ms_range": [min(x["call_us"] / 1e3 for x in t), max(x["call_us"] / 1e3 for x in t)],
        "rusage_user_ms_x1": med([x["ut_us"] / 1e3 for x in t]) / 4,
        "rusage_sys_ms_x1": med([x["st_us"] / 1e3 for x in t]) / 4,
        "minflt": med([x["minflt"] for x in t]),
        "ghz": ghz,
        "task_clock_ms_x1": med([r["counts"]["task-clock"] for r in priv]) / 4,
        "cpu_ms_x1": to_x1(cyc), "user_ms_x1": to_x1(cyc_u), "kernel_ms_x1": to_x1(cyc_k),
        "kernel_cycles_per_fault": cyc_k / flt,
        "instructions_x1": ins / 4, "ipc": ins / cyc,
        "stall_mem_any_ms_x1": to_x1(med([r["counts"]["stall_mem"] for r in stall])),
        "store_buffer_full_ms_x1": to_x1(med([r["counts"]["rs_sb"] for r in stall])),
        "imc_B_per_B": (reads + writes) / OUT_BYTES, "imc_read_B_per_B": reads / OUT_BYTES,
        "imc_write_B_per_B": writes / OUT_BYTES, "imc_GBs": (reads + writes) / (win_ms * 1e6),
    }


def fault_cells(rows):
    """Kernel cycles a fault against the whole-machine IMC rate, fresh-page cells (W, mapping, pace)."""
    out = []
    names = sorted({r["cell"] for r in rows if r.get("cell", "").startswith("micro-") and "-fresh-" in r["cell"]})
    for name in names:
        priv = cell(rows, name, "count", "priv")
        imc = cell(rows, name, "imc", "imc")
        if not priv or not imc:
            continue
        kc = med([r["counts"]["cycles:k"] / r["counts"]["minor-faults"] for r in priv])
        ghz = med([r["counts"]["cycles"] / (r["counts"]["task-clock"] * 1e6) for r in priv])
        byts = med([(r["counts"]["uncore_imc/data_reads/"] + r["counts"]["uncore_imc/data_writes/"]) * 2 ** 20
                    for r in imc])
        win = med([r["result"].get("call_us", r["result"].get("wall_us", 0)) / 1e3 for r in imc])
        spec = priv[0]["cellspec"]
        out.append({"cell": name, "W": spec.get("workers", spec.get("w")), "kappa": kc, "ghz": ghz,
                    "GBs": byts / (win * 1e6) if win else None})
    return out


def stage_counters():
    d = json.load(open(os.path.join(REPO, "research/cost-map/results/i9-prices.json")))["stage_counters_i9"]["default"]
    rows = {}
    for st, x in d["10t_direct"]["stages"].items():
        s = d["10t_stream"]["stages"].get(st, {})
        o = d["1t"]["stages"].get(st, {})
        rows[st] = {
            "ipc": x.get("ipc"), "ms_x1": x["ms_x4"]["median"] / 4,
            "cyc_direct": x.get("cyc_per_unit", {}).get("median"),
            "direct_over_stream": (x["cycles_x4_med"] / s["cycles_x4_med"]) if s.get("cycles_x4_med") else None,
            "direct_over_1t": (x["cycles_x4_med"] / o["cycles_x4_med"]) if o.get("cycles_x4_med") else None,
            "insns_x1": x.get("insns_x4_med", 0) / 4,
        }
    return rows


# ---------------------------------------------------------------------------------------------------------------
# Corrected stage prices (x1 ms, real CPU), vocab/prices.md "Corrections from the climb's first cells".
CORR = {
    "scan+huffman": (37.9, 39.2),   # synth/INV1/huffman.md:27 (magic scan DRAM-bound 3.60, cached 2.31)
    "eliminate": (18.2, 24.6),      # synth/INV1/induction.md:18-24
    "chase": (29.2, 29.2),          # map/prices.md:117-119 (twelve-lane chase, about 1.10 ns a hop on direct)
}
P6_PAR_FUSED_X1 = 13.9              # map/prices.md:119 (P6 saved about 55.7 ms CPU x4 on par_fused); direct UNKNOWN

# The 0.5.35 member arms on par_fused (map/prices.md:107-113): registered and measured whole-call ratios.
ARMS = {"r7b": (0.9721, 0.9559), "p6": (0.9771, 0.949), "v6b": (0.9844, 0.9783), "r7a": (0.9841, 0.9779)}
STACK = (0.9177, 0.9135)

# Pool bodies (x1 ms, realistic, charged ceiling), with the file:line each number comes from.
POOL = [
    # id, family, realistic, ceiling, overlap factor kept under the stack, source
    ("P3940", "front", 13.2, 23.8, 1.0,
     "map/live.md:20 (x4 0.960 [0.952, 0.967] -> 5.44 ms wall / 0.4126); INV1/front-joint.md:18 (CPU 0.934 = 23.8)"),
    ("FJ1", "front", 1.7, 23.4, 1.0, "INV1/front-joint.md:160-162 (on #3940 only)"),
    ("MTF-LS", "front", 2.5, 3.81, 0.7, "INV1/mtf--2--check.md:4 (kept 0.7 under FJ1's fused stream; UNKNOWN)"),
    ("MAGIC-S", "front", 0.7, 3.60, 1.0, "INV1/huffman--2--check.md:16-23 (inventor 1.5, checker -0.1; family 3.60)"),
    ("FOLD", "construction", 5.74, 11.68, 1.0,
     "C/b-seed-words-chainfold-nodebuild.md:13 (1a-bf 5.74); INV1/bands.md:162 (C2 ceiling 11.68 at atlas step price)"),
    ("PES-W", "construction", 2.5, 5.8, 0.72, "INV1/induction.md:4 (kept 0.72: the fold removes 27.7% of steps)"),
    ("AAI", "construction", 5.4, 7.6, 0.82,
     "W00/seed-seed-words.md:200 (3.2 at the 0.65 wire price .. 7.6 real; kept 0.82: fold removes 18.2% of bands)"),
    ("ROPE-V4", "construction", 0.81, 8.07, 0.6, "C/b-seed-dyn-rope-elim-fused-sealwire.md:12,294 (kept 0.6: fold puts)"),
    ("E1", "output-memory", 10.67, 25.15, None,
     "C/b-seed-sys-output-l3-evict.md:215-216 (recovered term shrinks with Pass 1 and steps removed: see below)"),
]
# E1's recovered term is the direct-minus-stream route excess, 25.96 ms x1 = mtf 7.37 + pass1 15.85 + induction 23.96
# + wiring 33.83 + chase 22.83 ms x4 (C/b-seed-sys-output-l3-evict.md, "Recovered construction time").  Under the
# stack #3940 deletes Pass 1 (its 3.96 x1 of excess goes with it) and the fold removes 27.7% of induction steps.
E1_EXCESS_X4 = {"mtf": 7.37, "pass1": 15.85, "induction": 23.96, "wiring": 33.83, "chase": 22.83}

# Families: realistic incumbents and charged ceilings come from POOL; the rest are bounds from the record.
VISIT_ORACLE = (26_567_581 * 2.17e-6, 26_567_581 * 2.6e-6)   # vocab/prices.md:97-100: 57.7 / 69.1 ms x1
SCHED_CEIL = 2.5      # map/stops-c.md:733 (any whole-block reordering <= 0.7% x4)
CRC_CEIL = 4.9        # map/stops-c.md:640 (CRC with a free ring <= 1.4% of the call)
COMPOSE = {"stack_vs_registered": None, "model_alpha": 1 - 0.1641, "stack_vs_individual": None}


def main():
    os.makedirs(OUT, exist_ok=True)
    rows = bundle_rows()
    M = measured_call(rows)
    lines = []
    say = lines.append

    # ---- 1. measured whole call -------------------------------------------------------------------------------
    say("== 1. Measured fresh decode_parallel x4, ten threads (bundle %s)" % SHA[:12])
    say("  call %.1f ms median of %d reps [%.1f, %.1f]; clock %.3f GHz" % (
        M["call_ms_time_phase"], M["reps_time"], *M["call_ms_range"], M["ghz"]))
    say("  CPU %.1f ms x1 (task-clock %.1f): user %.1f, kernel %.1f; rusage user %.1f sys %.1f" % (
        M["cpu_ms_x1"], M["task_clock_ms_x1"], M["user_ms_x1"], M["kernel_ms_x1"],
        M["rusage_user_ms_x1"], M["rusage_sys_ms_x1"]))
    say("  instructions %.0f M x1, IPC %.2f; minflt %d, kernel cycles a fault %.0f" % (
        M["instructions_x1"] / 1e6, M["ipc"], M["minflt"], M["kernel_cycles_per_fault"]))
    say("  STALLS_MEM_ANY %.1f ms x1 (%.1f%%), store-buffer-full %.1f ms x1 (%.1f%%)" % (
        M["stall_mem_any_ms_x1"], 100 * M["stall_mem_any_ms_x1"] / M["cpu_ms_x1"],
        M["store_buffer_full_ms_x1"], 100 * M["store_buffer_full_ms_x1"] / M["cpu_ms_x1"]))
    say("  IMC %.3f B/B (read %.3f, write %.3f) at %.2f GB/s = %.1f%% of %.1f" % (
        M["imc_B_per_B"], M["imc_read_B_per_B"], M["imc_write_B_per_B"], M["imc_GBs"],
        100 * M["imc_GBs"] / CEIL_GBS, CEIL_GBS))

    cpu = M["cpu_ms_x1"]
    serial = WALL_NOW - cpu * 4 / 10           # wall not explained by ten-way CPU: serial + idle
    conv = WALL_NOW / (cpu * 4 / 10) * 0.4     # ms wall per ms x1 at the measured efficiency
    say("  serial + idle S = 135.9 - CPU_x4/10 = %.2f ms (record: 4.2 of 136.5, stops-c.md:737)" % serial)
    say("  measured conversion: %.4f ms wall per ms x1 (model 0.41627; anchored 0.38534 per model ms)" % conv)

    # ---- 2. ledger --------------------------------------------------------------------------------------------
    st = dict(T.STAGE_MS)
    model_total = T.TOTAL_MS
    other = model_total - sum(st.values())
    lo = sum(st.values()) + other
    hi = lo
    for k, (a, b) in CORR.items():
        lo += a - st[k]
        hi += b - st[k]
    say("")
    say("== 2. Ledger: model %.3f, measured %.1f -> model overstatement %.1f ms x1 (%.1f%%)" % (
        model_total, cpu, model_total - cpu, 100 * (model_total - cpu) / model_total))
    say("  corrections (%s) move the table to %.1f .. %.1f" % (", ".join(CORR), lo, hi))
    say("  measured - corrected = %+.1f .. %+.1f ms x1 (no hidden pool at this level)" % (cpu - hi, cpu - lo))
    say("  if P6's par_fused saving (%.1f) also holds on direct: residual %+.1f .. %+.1f ms x1" % (
        P6_PAR_FUSED_X1, cpu - hi + P6_PAR_FUSED_X1, cpu - lo + P6_PAR_FUSED_X1))
    ft_model_kernel = PAGES_X4 / 4 * 3049 / 4.881e9 * 1e3
    ft_model = PAGES_X4 / 4 * (3049 + 892) / 4.881e9 * 1e3
    say("  kernel: measured %.1f ms x1 against the model's first-touch kernel share %.1f (%.1f total) -> %+.1f" % (
        M["kernel_ms_x1"], ft_model_kernel, ft_model, M["kernel_ms_x1"] - ft_model_kernel))

    # ---- 3. requirement -------------------------------------------------------------------------------------------
    d_wall = WALL_NOW - TARGET
    r_prop = d_wall / conv                                   # S scales with the call
    r_fixed = (WALL_NOW - serial - (TARGET - serial)) * 10 / 4  # S fixed: CPU_x4/10 must fall by d_wall
    r_fixed = (cpu * 4 / 10 - (TARGET - serial)) * 10 / 4
    say("")
    say("== 3. 10 GB/s (%.2f ms) needs %.1f ms wall off: %.1f ms x1 of real CPU (S proportional) .. %.1f (S fixed)" % (
        TARGET, d_wall, r_prop, r_fixed))
    say("  that is %.1f%% .. %.1f%% of the measured call; model units %.1f (x %.4f)" % (
        100 * r_prop / cpu, 100 * r_fixed / cpu, r_prop * model_total / cpu, model_total / cpu))
    reg = sum(1 - a for a, _ in ARMS.values())
    ind = sum(1 - b for _, b in ARMS.values())
    stk_reg, stk_meas = 1 - STACK[0], 1 - STACK[1]
    COMPOSE["stack_vs_registered"] = stk_meas / stk_reg
    COMPOSE["stack_vs_individual"] = stk_meas / ind
    say("  composition (0.5.35 arms on par_fused): registered sum %.2f%%, individually measured sum %.2f%%, stack %.2f%%"
        % (100 * reg, 100 * ind, 100 * stk_meas))
    say("    c = stack/registered %.3f, model 1-alpha %.3f, stack/individual %.3f" % (
        COMPOSE["stack_vs_registered"], COMPOSE["model_alpha"], COMPOSE["stack_vs_individual"]))
    need = {k: (r_prop / c, r_fixed / c) for k, c in COMPOSE.items()}
    for k, (a, b) in need.items():
        say("    priced savings needed under %-20s %.1f .. %.1f ms x1" % (k, a, b))
    traffic_cap = TARGET * 1e6 * CEIL_GBS / OUT_BYTES / 1e3 * 1e3 / 1e3
    traffic_cap = CEIL_GBS * TARGET / 1e3 * 1e9 / OUT_BYTES
    say("  DRAM: %.3f B/B now -> min wall %.1f ms at %.1f GB/s; 10 GB/s affords %.2f B/B (%.2f at 85%%)" % (
        M["imc_B_per_B"], M["imc_B_per_B"] * OUT_BYTES / (CEIL_GBS * 1e6), CEIL_GBS, traffic_cap,
        0.85 * traffic_cap))

    # ---- 4. fault cost against DRAM load ----------------------------------------------------------------------------
    F = fault_cells(rows)
    say("")
    say("== 4. Kernel cycles a fault against whole-machine IMC rate (fresh cells)")
    for f in F:
        say("  %-34s kappa %6.0f at %5.2f GB/s, %.2f GHz" % (f["cell"], f["kappa"], f["GBs"] or -1, f["ghz"]))
    say("  %-34s kappa %6.0f at %5.2f GB/s" % ("insitu-10 (the call)", M["kernel_cycles_per_fault"], M["imc_GBs"]))
    w10 = {f["cell"]: f for f in F if f["cell"].startswith("micro-w10-shared")}
    paced = w10.get("micro-w10-shared-fresh-p4500")
    burst = w10.get("micro-w10-shared-fresh-p0")
    slopes = []
    if paced and burst:
        s_lo = (M["kernel_cycles_per_fault"] - paced["kappa"]) / (M["imc_GBs"] - paced["GBs"])
        s_hi = (burst["kappa"] - M["kernel_cycles_per_fault"]) / (burst["GBs"] - M["imc_GBs"])
        slopes = [s_lo, s_hi]
        per_gbs = [s * M["minflt"] / (M["ghz"] * 1e9) / 4 * 1e3 for s in slopes]
        dgbs_per_wall_ms = M["imc_B_per_B"] * OUT_BYTES / 1e6 / WALL_NOW ** 2    # GB/s per ms of wall cut
        loss = [p * dgbs_per_wall_ms * conv for p in per_gbs]   # kernel ms x1 per ms x1 saved, traffic fixed
        say("  slope below the call %.1f, above %.1f kernel cycles a fault per GB/s -> %.2f .. %.2f ms x1 per GB/s"
            % (s_lo, s_hi, *per_gbs))
        say("  at fixed traffic each ms x1 saved raises the fault cost by %.3f .. %.3f ms x1 (%.1f%% .. %.1f%%)" % (
            loss[0], loss[1], 100 * loss[0], 100 * loss[1]))
    else:
        per_gbs, loss = [None, None], [None, None]

    # ---- 5. pool under the stack ------------------------------------------------------------------------------------
    say("")
    say("== 5. Best exact stack (on #3940's head), interference applied")
    e1_kept = 1 - (E1_EXCESS_X4["pass1"] / 4 + 0.277 * E1_EXCESS_X4["induction"] / 4) / (sum(E1_EXCESS_X4.values()) / 4)
    fam = {}
    table = []
    for pid, f, r, c, k, src in POOL:
        kk = e1_kept if k is None else k
        rr, cc = r * kk, c * kk
        fam.setdefault(f, [0.0, 0.0])
        fam[f][0] += rr
        fam[f][1] += cc
        table.append({"id": pid, "family": f, "realistic": r, "ceiling": c, "kept": round(kk, 3),
                      "realistic_kept": round(rr, 2), "ceiling_kept": round(cc, 2), "source": src})
        say("  %-8s %-13s realistic %5.2f ceiling %5.2f kept %.2f -> %5.2f / %5.2f" % (pid, f, r, c, kk, rr, cc))
    fam["visits"] = [0.0, 0.0]
    fam["scheduling"] = [0.0, SCHED_CEIL]
    fam["crc"] = [0.0, CRC_CEIL]
    real_sum = sum(v[0] for v in fam.values())
    ceil_sum = sum(v[1] for v in fam.values())
    say("  families (realistic / charged ceiling): " + "; ".join(
        "%s %.1f / %.1f" % (k, v[0], v[1]) for k, v in fam.items()))
    stack = {}
    for k, c in COMPOSE.items():
        for tag, s in (("realistic", real_sum), ("ceiling", ceil_sum)):
            w = WALL_NOW - c * s * conv
            stack[(k, tag)] = (c * s, w, OUT_BYTES / w / 1e6)
            say("  %-20s %-9s sum %.1f -> composed %.1f ms x1 -> wall %.1f ms -> %.2f GB/s" % (
                k, tag, s, c * s, w, OUT_BYTES / w / 1e6))

    # ---- 6. minimum set ---------------------------------------------------------------------------------------------
    say("")
    say("== 6. Minimum set: which families must exceed today's incumbents, and by how much")
    upgrade = {k: v[1] - v[0] for k, v in fam.items()}
    upgrade["visits"] = VISIT_ORACLE[1]       # no body: the free oracle is the most a visit body could be worth
    names = list(upgrade)
    minsets = {}
    for ck, c in COMPOSE.items():
        for rk, R in (("S proportional", r_prop), ("S fixed", r_fixed)):
            gap = R / c - real_sum
            best = None
            for n in range(0, len(names) + 1):
                for sub in itertools.combinations(names, n):
                    if sum(upgrade[x] for x in sub) >= gap:
                        best = sub
                        break
                if best is not None:
                    break
            nonvisit = sum(v for x, v in upgrade.items() if x != "visits")
            visits_needed = gap - nonvisit
            minsets[(ck, rk)] = {"gap": gap, "min_set": best, "visits_needed_with_all_else_at_ceiling": visits_needed,
                                 "feasible": best is not None}
            say("  %-20s %-15s gap %.1f; smallest set %s; visit body needed with all else at ceiling: %.1f "
                "(oracle %.1f .. %.1f)%s" % (ck, rk, gap, best, visits_needed, *VISIT_ORACLE,
                                             "" if best is not None else "  INFEASIBLE"))
    say("  every family except visits upgraded to its ceiling adds %.1f; the visit oracle adds at most %.1f" % (
        sum(v for x, v in upgrade.items() if x != "visits"), VISIT_ORACLE[1]))

    # ---- 7. stages: critical versus memory --------------------------------------------------------------------------
    say("")
    say("== 7. Stage classes at ten workers (0.5.33 counters: IPC, direct/stream and direct/1T cycle ratios)")
    SC = stage_counters()
    for k in ("magic_scan", "huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk", "spelling",
              "rle1", "crc", "other_overhead"):
        x = SC.get(k)
        if not x:
            continue
        say("  %-15s %6.1f ms x1  IPC %4.2f  direct/stream %s  direct/1T %s" % (
            k, x["ms_x1"], x["ipc"] or 0,
            "%.2f" % x["direct_over_stream"] if x["direct_over_stream"] else "  - ",
            "%.2f" % x["direct_over_1t"] if x["direct_over_1t"] else "  - "))
    ins033 = sum(x["insns_x1"] for x in SC.values())
    say("  instructions: 0.5.33 stage sum %.0f M x1 against the measured 0.5.35 call %.0f M x1 (%.1f%%)" % (
        ins033 / 1e6, M["instructions_x1"] / 1e6, 100 * (M["instructions_x1"] / ins033 - 1)))

    res = {
        "bundle": BLOB, "sha256": SHA, "measured": M, "serial_idle_ms": serial, "conv_ms_wall_per_ms_x1": conv,
        "ledger": {"model": model_total, "corrected": [lo, hi], "residual": [cpu - hi, cpu - lo],
                   "residual_if_p6": [cpu - hi + P6_PAR_FUSED_X1, cpu - lo + P6_PAR_FUSED_X1],
                   "kernel_vs_model_ft_kernel": M["kernel_ms_x1"] - ft_model_kernel},
        "requirement_ms_x1": [r_prop, r_fixed], "compose": COMPOSE,
        "need": {k: list(v) for k, v in need.items()}, "traffic_cap_B_per_B": traffic_cap,
        "fault_cells": F, "fault_slopes": slopes, "fault_ms_per_GBs": per_gbs, "fault_loss_per_ms_saved": loss,
        "pool": table, "families": fam, "e1_kept": e1_kept,
        "stack": {"%s|%s" % k: v for k, v in stack.items()},
        "min_set": {"%s|%s" % k: v for k, v in minsets.items()},
        "stage_counters": SC,
    }
    with open(os.path.join(OUT, "w_composition.json"), "w") as f:
        json.dump(res, f, indent=1, default=list)
    with open(os.path.join(OUT, "w_composition.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
