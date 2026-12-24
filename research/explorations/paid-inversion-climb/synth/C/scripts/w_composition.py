#!/usr/bin/env python3
"""Witness for synth/C/w-feed-w-composition.md (climb instance w, feed item: whole-call composition at ten workers).

Build-free: Python 3 only. Reads one immutable evidence bundle with `git show` (no fetch, no ref change).

Inputs
  * origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz (sha256 6239a09c...50fed8): the fresh public
    `decode_parallel` x4 call at ten threads on the i9-10900K (v0.5.35 sources de62367f, commit 4ec4a8a9), with its
    rusage, core PMU groups (priv, stall, rfo, llc, tlb) and uncore IMC, plus the W = 1/4/10 fresh-page micro cells;
  * synth/tools.py: T.STAGE_MS (the planner's 0.5.35 direct stage table, x1 ms), T.TOTAL_MS, T.BAR_MS, T.FLOORS;
  * research/cost-map/results/i9-prices.json: the 0.5.33 stage counters (1t, 10t_stream, 10t_direct);
  * constants below, each with the file:line it comes from (corrected stage prices, pool bodies, family bounds).

Outputs: scripts/out/w_composition.json and scripts/out/w_composition.txt (also printed).

Units. "real x1" = measured CPU ms of the 0.5.35 call / 4. "model x1" = the planner's units (352.677 for the call),
in which every priced body of the pool is stated; 1 model ms is 0.38534 ms wall (anchored, single stage).
Evidence classes: MEASURED (bundle, counters), PRICED (counts x prices; written below), UNKNOWN (flagged).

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
OUT_BYTES = 838_800_784        # Wikidata x4 output ("len" in the bundle rows)
CEIL_GBS = 33.9                # highest whole-machine IMC rate seen (readback/extras.txt:24)
WALL_NOW = 135.9               # ms, in-situ median (map/prices.md:24; this bundle's time phase agrees)
TARGET = 83.88                 # ms, 10 GB/s on Wikidata x4 (map/prices.md:30)
ANCHOR = 0.38534               # ms wall per model ms x1, single stage (135.9 / 352.677)
VISITS = 26_567_581            # m, x1 (task statement; captures)
OUT = os.path.join(HERE, "out")


def med(xs):
    return statistics.median(xs)


# --------------------------------------------------------------------------------------------------------------
# Bundle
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
                r[k] = ast.literal_eval(r[k])
        rows.append(r)
    return rows


def cell(rows, name, phase, group=None):
    return [r for r in rows if r.get("cell") == name and r.get("phase") == phase and r.get("group") == group]


def measured_call(rows):
    t = [r["result"] for r in cell(rows, "insitu-10", "time")]
    priv = cell(rows, "insitu-10", "count", "priv")
    stall = cell(rows, "insitu-10", "count", "stall")
    rfo = cell(rows, "insitu-10", "count", "rfo")
    imc = cell(rows, "insitu-10", "imc", "imc")
    ghz = med([r["counts"]["cycles"] / (r["counts"]["task-clock"] * 1e6) for r in priv])
    to_x1 = lambda c: c / ghz / 1e6 / 4  # cycles of the x4 call -> x1 ms at the call's clock
    cyc_k = med([r["counts"]["cycles:k"] for r in priv])
    flt = med([r["counts"]["minor-faults"] for r in priv])
    ins = med([r["counts"]["instructions"] for r in rfo])
    cyc = med([r["counts"]["cycles"] for r in priv])
    reads = med([r["counts"]["uncore_imc/data_reads/"] for r in imc]) * 2 ** 20
    writes = med([r["counts"]["uncore_imc/data_writes/"] for r in imc]) * 2 ** 20
    win_ms = med([r["result"]["call_us"] / 1e3 for r in imc])
    return {
        "reps_time": len(t), "reps_count": len(priv),
        "call_ms": med([x["call_us"] / 1e3 for x in t]),
        "call_ms_range": [min(x["call_us"] / 1e3 for x in t), max(x["call_us"] / 1e3 for x in t)],
        "rusage_user_ms_x1": med([x["ut_us"] / 1e3 for x in t]) / 4,
        "rusage_sys_ms_x1": med([x["st_us"] / 1e3 for x in t]) / 4,
        "minflt": med([x["minflt"] for x in t]),
        "ghz": ghz,
        "task_clock_ms_x1": med([r["counts"]["task-clock"] for r in priv]) / 4,
        "cpu_ms_x1": to_x1(cyc),
        "user_ms_x1": to_x1(med([r["counts"]["cycles:u"] for r in priv])),
        "kernel_ms_x1": to_x1(cyc_k),
        "faults": flt, "kernel_cycles_per_fault": cyc_k / flt,
        "instructions_x1": ins / 4, "ipc": ins / cyc,
        "stall_mem_any_ms_x1": to_x1(med([r["counts"]["stall_mem"] for r in stall])),
        "store_buffer_full_ms_x1": to_x1(med([r["counts"]["rs_sb"] for r in stall])),
        "imc_B_per_B": (reads + writes) / OUT_BYTES, "imc_read_B_per_B": reads / OUT_BYTES,
        "imc_write_B_per_B": writes / OUT_BYTES, "imc_GBs": (reads + writes) / (win_ms * 1e6),
    }


def fault_cells(rows):
    """Kernel cycles a fault against the whole-machine IMC rate, fresh-page micro cells."""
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
        win = med([r["result"]["wall_us"] / 1e3 for r in imc])
        out.append({"cell": name, "W": priv[0]["cellspec"]["w"], "kappa": kc, "ghz": ghz, "GBs": byts / (win * 1e6)})
    return out


def stage_counters():
    d = json.load(open(os.path.join(REPO, "research/cost-map/results/i9-prices.json")))["stage_counters_i9"]["default"]
    rows = {}
    for route in ("1t", "10t_stream", "10t_direct"):
        for st, x in d[route]["stages"].items():
            rows.setdefault(st, {})[route] = {"cycles_x4": x.get("cycles_x4_med") or 0.0,
                                              "insns_x4": x.get("insns_x4_med") or 0.0,
                                              "ms_x4": x["ms_x4"]["median"], "ipc": x.get("ipc")}
    return rows


# --------------------------------------------------------------------------------------------------------------
# Corrected stage prices (model x1 ms), vocab/prices.md "Corrections from the climb's first cells".
CORR = {
    "scan+huffman": (37.9, 39.2),   # synth/INV1/huffman.md:27
    "eliminate": (18.2, 24.6),      # synth/INV1/induction.md:18-24
    "chase": (29.2, 29.2),          # map/prices.md:117-119
}
P6_PAR_FUSED = 13.9                 # map/prices.md:119 (P6 saved ~55.7 ms CPU x4 on par_fused); direct UNKNOWN
VISIT_WORK = 14.65                  # L257, map/stops-c.md:593 (all visit work 14.5-14.8 ms x1)
SPELL_PARTS = {                     # spell+check 127.829 (task statement; T.FLOORS; L257)
    "first touch": 41.34, "CRC": 12.752, "RLE1": 3.628, "stores": 3.56, "visit work": VISIT_WORK,
}

# The 0.5.35 member arms on par_fused (map/prices.md:107-113): registered and measured whole-call ratios.
ARMS = {"r7b": (0.9721, 0.9559), "p6": (0.9771, 0.949), "v6b": (0.9844, 0.9783), "r7a": (0.9841, 0.9779)}
STACK_0535 = (0.9177, 0.9135)
# #3940 on direct: planner 0.9500 against measured 0.960 [0.952, 0.967] (map/prices.md:441; map/live.md:20).
P3940_PRED, P3940_MEAS = 0.9500, (0.960, 0.952, 0.967)

# Route excess that E1 recovers (C/b-seed-sys-output-l3-evict.md "Recovered construction time"), ms x4.
E1_EXCESS_X4 = {"mtf": 7.37, "pass1": 15.85, "induction": 23.96, "wiring": 33.83, "chase": 22.83}
E1_COST = (0.81, 3.94)              # floor / realistic flush cost, ms x1 (same file, charged-cost table)
E1_REMOVED = 0.835                  # QLRU-A central share of the excess that eviction removes
FOLD_STEP_SHARE = 740_600 / 2_670_000   # synth/INV1/bands.md: the fold removes 740.6k of 2.67M steps
FOLD_BAND_SHARE = 0.182             # synth/INV1/bands.md: removed bands are 18.2% (all literal)

# Bodies: id, family, realistic, charged ceiling (model ms x1), kept-under-stack rule, held-out scale or (r, c),
# exactness, source.  Realistic values are each body's own central estimate; ceilings are charged at floor prices.
FRONT_HO = 1.425                    # INV1/front-joint.md:166 (savings and costs scale 1.41-1.44x a byte held out)
CONS_HO = 1.59                      # construction per byte held out: between 1.41 and the visit ratio 1.77 (UNKNOWN)
VIS_HO = 0.2247 / (VISITS / 209_697_662)
BODIES = [
    ("#3940", "front", (1 - P3940_PRED) * T.TOTAL_MS, 23.8 * T.TOTAL_MS / 329.38, "1", FRONT_HO,
     "exact (held PR, its tests)", "map/live.md:20; map/prices.md:441; INV1/front-joint.md:18"),
    ("FJ1", "front", 1.7, 23.4, "1", FRONT_HO, "exact (same operations, one stream)", "INV1/front-joint.md:157-166"),
    ("MTF-slot", "front", 2.5, 8.53, "fj1", FRONT_HO, "lane swap PROVED", "INV1/mtf.md:128; INV1/mtf--2--check.md:4"),
    ("Huffman", "front", 0.0, 2.7, "1", FRONT_HO, "no body", "INV1/huffman.md:145"),
    ("magic", "front", 0.0, 3.60, "1", FRONT_HO, "exact; checker -0.1, so not stacked",
     "INV1/huffman--2--check.md:16-23"),
    ("fold+PPL", "construction", 5.74 + 0.54, 12.64 + 1.72, "1", (4.37, 10.33), "exact",
     "C/b-seed-words-chainfold-nodebuild.md:13 (1a-bf); INV1/bands.md:162-164 (PPL increment)"),
    ("P0", "construction", 1.57, 3.04, "1", CONS_HO, "exact layout; VM only, no i9 verdict",
     "C/b-seed-words-chainfold-nodebuild.md:255-270"),
    ("misp", "construction", 2.5, 8.69, "fold_steps", CONS_HO, "PES-W exact", "INV1/induction.md:4,165"),
    ("aa-int", "construction", 3.2, 7.6, "fold_bands", CONS_HO, "UNKNOWN",
     "W00/seed-seed-words.md Pick 3 (3.2 at the 0.65 wire price, 7.6 at the old one)"),
    ("rope-V4", "construction", 0.81, 8.07, "0.6", (0.55, 8.35), "exact",
     "C/b-seed-dyn-rope-elim-fused-sealwire.md:12,294"),
    ("E1", "output-memory", None, None, "e1", 1.0, "value-neutral (b file)", "C/b-seed-sys-output-l3-evict.md:215-216"),
    ("sched", "scheduling", 0.0, 2.5, "1", 1.0, "no body", "map/stops-c.md:733"),
    ("crc", "crc", 0.0, 4.9, "1", 1.0, "no body (STOP)", "map/stops-c.md:640"),
    ("visits", "visits", 0.0, VISITS * (2.6 - 0.557) * 1e-6, "1", VIS_HO, "no positive exact body",
     "vocab/prices.md:97-100; L245 and L257 (the spelling share is hidden at >=4 workers)"),
]
VISIT_SENS = {"not hidden (2.6 ns a visit)": VISITS * 2.6e-6, "phrase-copy free oracle (#4010)": 96.2}
FJ1_MASTER = (0.2, 14.5)            # INV1/front-joint.md:158,165 (master MTF front: 0.2 at IPC 2.9, 14.5 at 4.0)


def kept(rule):
    """Interference factor of a body inside the full stack."""
    return {"1": 1.0, "0.6": 0.6,            # rope joins partly removed by the fold (UNKNOWN share)
            "fj1": 0.75,                     # under FJ1's 4-wide fused stream a slot is worth 0.25 / 0.334 cycle
            "fold_steps": 1 - FOLD_STEP_SHARE, "fold_bands": 1 - FOLD_BAND_SHARE}[rule]


def e1_value(fams, head="3940"):
    """E1 under the stack: the recovered route excess shrinks where Pass 1 is gone (#3940) or steps/bands fold."""
    ex = {k: v / 4 for k, v in E1_EXCESS_X4.items()}
    if "front" in fams and head == "3940":
        ex["pass1"] = 0.0
    if "construction" in fams:
        ex["induction"] *= 1 - FOLD_STEP_SHARE
        ex["wiring"] *= 1 - FOLD_BAND_SHARE
    attributed = ex["mtf"] + ex["pass1"] + ex["induction"] + ex["chase"]   # wiring excluded centrally (b file)
    return attributed * E1_REMOVED - E1_COST[1], sum(ex.values()) - E1_COST[0]


def family_values(fams, visit_cap=None, head="3940", held=False):
    real, ceil, rows = {}, {}, []
    for bid, f, r, c, rule, ho, exact, src in BODIES:
        if f not in fams:
            continue
        if head == "master" and bid == "#3940":
            continue
        if head == "master" and bid == "FJ1":
            r, c = FJ1_MASTER
        if bid == "E1":
            rr, cc = e1_value(fams, head)
            k = None
        else:
            k = kept(rule)
            if held:
                if isinstance(ho, tuple):
                    r, c = ho
                else:
                    r, c = r * ho, c * ho
            rr, cc = r * k, c * k
            if bid == "visits" and visit_cap is not None:
                cc = visit_cap * (VIS_HO if held else 1.0)
        real[f] = real.get(f, 0.0) + rr
        ceil[f] = ceil.get(f, 0.0) + cc
        rows.append({"id": bid, "family": f, "realistic": round(rr, 3), "ceiling": round(cc, 3),
                     "kept": None if k is None else round(k, 3), "exactness": exact, "source": src})
    return real, ceil, rows


def kappa_curve(F, M):
    """Piecewise-linear kernel cycles a fault against IMC rate through the W = 10 shared cells and the call."""
    pts = sorted([(f["GBs"], f["kappa"]) for f in F if f["cell"].startswith("micro-w10-shared-fresh")]
                 + [(M["imc_GBs"], M["kernel_cycles_per_fault"])])

    def k(g):
        seg = 0 if g <= pts[1][0] else 1
        (g0, k0), (g1, k1) = pts[seg], pts[seg + 1]
        return k0 + (k1 - k0) * (g - g0) / (g1 - g0)
    return pts, k


def main():
    os.makedirs(OUT, exist_ok=True)
    rows = bundle_rows()
    M = measured_call(rows)
    L = []
    say = L.append
    res = {"bundle": BLOB, "sha256": SHA}

    # ---- 1. measured whole call -----------------------------------------------------------------------------
    cpu = M["cpu_ms_x1"]
    serial = WALL_NOW - cpu * 4 / 10
    conv = WALL_NOW / (cpu * 4 / 10) * 0.4          # ms wall per real ms x1 at the measured efficiency
    say("== 1. Measured fresh decode_parallel x4 at ten threads (bundle %s, v0.5.35 sources)" % SHA[:12])
    say("  call %.1f ms median of %d [%.1f, %.1f]; clock %.3f GHz" % (M["call_ms"], M["reps_time"],
                                                                    *M["call_ms_range"], M["ghz"]))
    say("  CPU %.1f ms x1 (task-clock %.1f): user %.1f, kernel %.1f (rusage user %.1f, sys %.1f)" % (
        cpu, M["task_clock_ms_x1"], M["user_ms_x1"], M["kernel_ms_x1"], M["rusage_user_ms_x1"],
        M["rusage_sys_ms_x1"]))
    say("  instructions %.0f M x1, IPC %.2f; %d faults at %.0f kernel cycles each" % (
        M["instructions_x1"] / 1e6, M["ipc"], M["faults"], M["kernel_cycles_per_fault"]))
    say("  cycles stalled on memory %.1f ms x1 (%.1f%%); store buffer full %.1f ms x1 (%.1f%%)" % (
        M["stall_mem_any_ms_x1"], 100 * M["stall_mem_any_ms_x1"] / cpu, M["store_buffer_full_ms_x1"],
        100 * M["store_buffer_full_ms_x1"] / cpu))
    say("  DRAM %.3f B/B (read %.3f, write %.3f) at %.2f GB/s = %.1f%% of %.1f" % (
        M["imc_B_per_B"], M["imc_read_B_per_B"], M["imc_write_B_per_B"], M["imc_GBs"],
        100 * M["imc_GBs"] / CEIL_GBS, CEIL_GBS))
    say("  serial + idle S = %.2f ms (stops-c.md:737 records 4.2 of 136.5); %.4f ms wall per real ms x1" % (
        serial, conv))
    res.update(measured=M, serial_idle_ms=serial, conv_wall_per_real_ms=conv)

    # ---- 2. ledger -----------------------------------------------------------------------------------------
    st = dict(T.STAGE_MS)
    model = T.TOTAL_MS
    lo = hi = model
    for k, (a, b) in CORR.items():
        lo += a - st[k]
        hi += b - st[k]
    say("")
    say("== 2. Ledger. Model %.3f vs measured %.1f ms x1: the model is %.1f higher (%.1f%%)" % (
        model, cpu, model - cpu, 100 * (model - cpu) / model))
    say("  corrections (%s) bring the table to %.1f .. %.1f; the measured call is %+.1f .. %+.1f above it" % (
        ", ".join(CORR), lo, hi, cpu - hi, cpu - lo))
    say("  if P6's par_fused spelling saving (%.1f) also holds on direct: %+.1f .. %+.1f above it" % (
        P6_PAR_FUSED, cpu - hi + P6_PAR_FUSED, cpu - lo + P6_PAR_FUSED))
    rem = st["spell+check"] - sum(SPELL_PARTS.values())
    say("  spell+check %.3f = %s + byte-proportional memory remainder %.2f" % (
        st["spell+check"], " + ".join("%s %.2f" % kv for kv in SPELL_PARTS.items()), rem))
    model_ft_kernel = OUT_BYTES / 4096 / 4 * 3049 / 4.881e9 * 1e3
    say("  PMU of the same call: kernel %.1f (model's first-touch kernel share %.1f, so %+.1f), store buffer "
        "full %.1f, memory-stalled %.1f ms x1" % (M["kernel_ms_x1"], model_ft_kernel,
                                                  M["kernel_ms_x1"] - model_ft_kernel,
                                                  M["store_buffer_full_ms_x1"], M["stall_mem_any_ms_x1"]))
    # In-situ first touch against the model's one-thread price (map/prices.md:100, 104-106; extras.txt:10-17, 25).
    copy_w10 = 1053                 # user cycles a fresh page, W=10 paced micro, spin removed (extras.txt:25)
    pages_x1 = OUT_BYTES / 4096 / 4
    ft_insitu = M["kernel_ms_x1"] + pages_x1 * copy_w10 / (M["ghz"] * 1e9) * 1e3
    chain = [119.8, 137.9, 142.6, 176.1, 237.0]   # kernel CPU ms x4 (extras.txt:11-15)
    say("  in-situ first touch: kernel %.1f + fresh-line user work %.1f = %.1f ms x1 against the model's %.2f -> "
        "%+.1f (plan.py:372-376 leaves 29.2 ms x1 of spelling unexplained)" % (
            M["kernel_ms_x1"], ft_insitu - M["kernel_ms_x1"], ft_insitu, SPELL_PARTS["first touch"],
            ft_insitu - SPELL_PARTS["first touch"]))
    say("  kernel chain x1: one-core split %.1f -> W=1 %.1f -> W=1 paced %.1f -> W=10 paced %.1f -> in situ %.1f "
        "(13,666 scratch faults %.1f; beyond the matched-pace micro %.1f)" % (
            *[c / 4 for c in chain], 11.8 / 4, 49.0 / 4))
    res["first_touch_insitu"] = {"ms_x1": ft_insitu, "excess_vs_model": ft_insitu - SPELL_PARTS["first touch"],
                                 "chain_x1": [c / 4 for c in chain]}
    SC = stage_counters()
    g = 4.9e9

    def cyc_x1(route, names):
        return sum(SC[n][route]["cycles_x4"] for n in names if n in SC) / 4 / g * 1e3
    fin_direct = cyc_x1("10t_direct", ["spelling", "rle1", "crc"])
    fin_stream = cyc_x1("10t_stream", ["spell_settle", "rle1", "crc"])
    plan = ["huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk"]
    plan_direct, plan_stream = cyc_x1("10t_direct", plan), cyc_x1("10t_stream", plan)
    tot = {r: cyc_x1(r, list(SC)) for r in ("1t", "10t_stream", "10t_direct")}
    say("  0.5.33 counters (cycles at 4.9 GHz, x1): Finish path direct %.1f vs stream (reused buffers) %.1f -> "
        "fresh-output excess %.1f; Plan stages %.1f vs %.1f -> route excess %.1f" % (
            fin_direct, fin_stream, fin_direct - fin_stream, plan_direct, plan_stream, plan_direct - plan_stream))
    say("  totals: direct %.1f, stream %.1f, one thread %.1f (direct/1t cycles %.3f, instructions %.3f)" % (
        tot["10t_direct"], tot["10t_stream"], tot["1t"], tot["10t_direct"] / tot["1t"],
        sum(SC[n]["10t_direct"]["insns_x4"] for n in SC) / sum(SC[n]["1t"]["insns_x4"] for n in SC)))
    ins033 = sum(SC[n]["10t_direct"]["insns_x4"] for n in SC) / 4
    say("  instructions: 0.5.33 stage sum %.0f M x1, measured 0.5.35 call %.0f M x1 (%+.1f%%)" % (
        ins033 / 1e6, M["instructions_x1"] / 1e6, 100 * (M["instructions_x1"] / ins033 - 1)))
    res["ledger"] = {"model": model, "corrected": [lo, hi], "measured_minus_corrected": [cpu - hi, cpu - lo],
                     "if_p6_transfers": [cpu - hi + P6_PAR_FUSED, cpu - lo + P6_PAR_FUSED],
                     "spell_remainder": rem, "kernel_minus_model_ft_kernel": M["kernel_ms_x1"] - model_ft_kernel,
                     "finish_fresh_excess_033": fin_direct - fin_stream,
                     "plan_route_excess_033": plan_direct - plan_stream, "totals_033": tot}

    # ---- 3. requirement --------------------------------------------------------------------------------------
    d_wall = WALL_NOW - TARGET
    need_real = (d_wall / conv, (cpu * 4 / 10 - (TARGET - serial)) * 10 / 4)
    need_model = d_wall / ANCHOR
    reg = sum(1 - a for a, _ in ARMS.values())
    ind = sum(1 - b for _, b in ARMS.values())
    stk = 1 - STACK_0535[1]
    r3940 = (1 - P3940_MEAS[0]) / (1 - P3940_PRED)
    C = {"optimistic (0.5.35 stack / registered)": stk / (1 - STACK_0535[0]),
         "planner (1 - alpha 0.164)": 1 - 0.1641,
         "direct (#3940 realisation x planner)": r3940 * (1 - 0.1641)}
    say("")
    say("== 3. Requirement. 10 GB/s = %.2f ms: %.1f ms wall off" % (TARGET, d_wall))
    say("  real CPU: %.1f (S proportional) .. %.1f (S fixed) ms x1 = %.1f%% .. %.1f%% of the call; CPU budget "
        "%.1f .. %.1f" % (*need_real, 100 * need_real[0] / cpu, 100 * need_real[1] / cpu,
                          cpu - need_real[1], cpu - need_real[0]))
    say("  model units: %.1f ms x1 at the single-stage anchor %.5f" % (need_model, ANCHOR))
    say("  0.5.35 arms on par_fused: registered %.2f%%, individually measured %.2f%%, stacked %.2f%% -> the stack "
        "is %.3f of registered and %.3f of the measured arms" % (100 * reg, 100 * ind, 100 * stk,
                                                                 stk / (1 - STACK_0535[0]), stk / ind))
    say("  #3940 on direct: planner %.4f, measured %.3f [%.3f, %.3f] -> realisation %.2f [%.2f, %.2f]" % (
        P3940_PRED, *P3940_MEAS, r3940, (1 - P3940_MEAS[2]) / (1 - P3940_PRED),
        (1 - P3940_MEAS[1]) / (1 - P3940_PRED)))
    for k, c in C.items():
        say("    c = %.3f %-40s priced savings needed %.1f model ms x1" % (c, k, need_model / c))
    cap = CEIL_GBS * TARGET * 1e6 / OUT_BYTES
    say("  DRAM: %.3f B/B now -> wall >= %.1f ms at %.1f GB/s; 10 GB/s allows %.2f B/B (%.2f at 85%%)" % (
        M["imc_B_per_B"], M["imc_B_per_B"] * OUT_BYTES / (CEIL_GBS * 1e6), CEIL_GBS, cap, 0.85 * cap))
    res["requirement"] = {"wall_ms": d_wall, "real_x1": list(need_real), "model_x1": need_model,
                          "c": C, "r3940": r3940, "traffic_cap_B_per_B": cap,
                          "needed_model_x1": {k: need_model / c for k, c in C.items()}}

    # ---- 4. DRAM-rate coupling of the fault path ----------------------------------------------------------------
    F = fault_cells(rows)
    pts, kap = kappa_curve(F, M)
    say("")
    say("== 4. Kernel cycles a fault against the whole-machine DRAM rate")
    for f in F:
        say("  %-32s %6.0f cycles at %5.2f GB/s (%.2f GHz)" % (f["cell"], f["kappa"], f["GBs"], f["ghz"]))
    say("  %-32s %6.0f cycles at %5.2f GB/s" % ("insitu-10 (the call)", M["kernel_cycles_per_fault"], M["imc_GBs"]))
    s_lo = (pts[1][1] - pts[0][1]) / (pts[1][0] - pts[0][0])
    s_hi = (pts[2][1] - pts[1][1]) / (pts[2][0] - pts[1][0])
    ms_per_cycle = M["faults"] / (M["ghz"] * 1e9) / 4 * 1e3       # ms x1 per kernel cycle a fault
    dgbs = M["imc_B_per_B"] * OUT_BYTES / 1e6 / WALL_NOW ** 2      # GB/s per ms of wall, traffic fixed
    tax = [s * ms_per_cycle * dgbs * conv for s in (s_lo, s_hi)]
    say("  slope %.1f below the call, %.1f above (cycles a fault per GB/s): at fixed traffic each real ms x1 "
        "saved adds %.3f .. %.3f ms x1 of fault time" % (s_lo, s_hi, *tax))

    def kernel_at(bpb, wall):
        rate = bpb * OUT_BYTES / (wall * 1e6)
        return rate, kap(rate), (kap(rate) - M["kernel_cycles_per_fault"]) * ms_per_cycle
    probes = {}
    for lbl, bpb, wall in (("now, E1 realistic traffic 2.707", 2.707, WALL_NOW),
                           ("now, E1 optimistic traffic 1.787", 1.787, WALL_NOW),
                           ("target, shipped traffic", M["imc_B_per_B"], TARGET),
                           ("target, E1 realistic traffic", 2.707, TARGET),
                           ("target, E1 optimistic traffic", 1.787, TARGET)):
        rate, k, dk = kernel_at(bpb, wall)
        probes[lbl] = [rate, k, dk]
        say("  %-34s %5.2f GB/s -> %5.0f cycles a fault -> kernel %+5.1f ms x1 against now%s" % (
            lbl, rate, k, dk, " (above the ceiling: impossible)" if rate > CEIL_GBS else ""))
    res["coupling"] = {"points": pts, "slopes": [s_lo, s_hi], "tax_per_real_ms": tax, "probes": probes}

    # ---- 5. best exact stack ------------------------------------------------------------------------------------
    allf = {"front", "construction", "output-memory", "visits", "scheduling", "crc"}
    NEED = {"real (0.4126 a real ms)": need_real[0], "anchor (0.38534 a model ms)": need_model}
    stacks = {}
    for head in ("3940", "master"):
        real, ceil, table = family_values(allf, head=head)
        sr, sc = sum(real.values()), sum(ceil.values())
        sc_nv = sc - ceil["visits"]
        stacks[head] = {"rows": table, "real": real, "ceil": ceil, "sum_real": sr, "sum_ceil": sc,
                        "sum_ceil_no_visits": sc_nv}
        say("")
        say("== 5%s. Best exact stack on %s (model ms x1; interference applied; visits have no body)" % (
            "a" if head == "3940" else "b", "#3940's head 3e28f5db" if head == "3940" else "master"))
        for t in table:
            say("  %-9s %-14s realistic %6.2f  ceiling %6.2f  kept %-5s  %s" % (
                t["id"], t["family"], t["realistic"], t["ceiling"],
                "-" if t["kept"] is None else "%.2f" % t["kept"], t["source"]))
        say("  families realistic / ceiling: " + "; ".join("%s %.1f / %.1f" % (f, real[f], ceil[f]) for f in real))
        say("  sum: realistic %.1f; ceiling %.1f without visits, %.1f with the visit oracle" % (sr, sc_nv, sc))
        proj = {}
        for k, c in C.items():
            for lbl, sm in (("realistic", sr), ("ceiling w/o visits", sc_nv), ("ceiling + visit oracle", sc)):
                w = WALL_NOW - ANCHOR * c * sm
                proj["%s|%s" % (k, lbl)] = {"sum": sm, "wall": w, "GBs": OUT_BYTES / w / 1e6}
                say("  c %.3f %-24s %6.1f -> wall %6.1f ms -> %5.2f GB/s" % (c, lbl, sm, w, OUT_BYTES / w / 1e6))
        stacks[head]["proj"] = proj
        say("  composition factor c at which the stack reaches 10 GB/s: realistic %.2f .. %.2f; ceilings without "
            "visits %.2f .. %.2f; with the visit oracle %.2f .. %.2f" % tuple(
                x for sm in (sr, sc_nv, sc) for x in (NEED["real (0.4126 a real ms)"] / sm, need_model / sm)))
    sr = stacks["3940"]["sum_real"]
    w_r = WALL_NOW - ANCHOR * C["planner (1 - alpha 0.164)"] * sr
    coup_r, coup_r0 = kernel_at(2.707, w_r), kernel_at(M["imc_B_per_B"], w_r)
    say("  coupling at the realistic #3940 stack (planner c, wall %.1f): with E1's traffic %.2f GB/s -> kernel "
        "%+.1f; without E1 %.2f GB/s -> %+.1f ms x1 (UNKNOWN transfer from the micro; not credited)" % (
            w_r, coup_r[0], coup_r[2], coup_r0[0], coup_r0[2]))
    stacks["coupling_realistic"] = [coup_r, coup_r0]
    res["stack"] = stacks

    # ---- 6. minimum set ---------------------------------------------------------------------------------------------
    say("")
    say("== 6. Minimum set on #3940's head: smallest family sets whose charged ceilings reach the requirement "
        "(the traffic cut is mandatory, E2)")
    fams = sorted(allf)
    mins = {}
    for vlabel, vcap in (("visits hidden-share oracle", None),
                         ("visits phrase-copy free oracle", VISIT_SENS["phrase-copy free oracle (#4010)"])):
        for nk, nv in NEED.items():
            for k, c in C.items():
                need = nv / c
                found = []
                for n in range(1, len(fams) + 1):
                    for sub in itertools.combinations(fams, n):
                        if "output-memory" not in sub:
                            continue
                        _, cc, _ = family_values(set(sub), vcap)
                        if sum(cc.values()) >= need:
                            found.append(sub)
                    if found:
                        break
                rr_all, cc_all, _ = family_values(allf, vcap)
                v_need = need - (sum(cc_all.values()) - cc_all["visits"])
                v_need_r = need - (sum(rr_all.values()) - rr_all["visits"])
                key = "%s|%s|%s" % (vlabel, nk, k)
                mins[key] = {"need": need, "minimal_sets": found, "union": sum(cc_all.values()),
                             "visit_cap": cc_all["visits"], "visit_needed_others_at_ceiling": v_need,
                             "visit_needed_others_realistic": v_need_r}
                say("  %-31s %-27s c %.3f need %6.1f union %6.1f | %s | visit body needed %5.1f (others at "
                    "ceiling), %5.1f (others realistic)" % (
                        vlabel, nk, c, need, sum(cc_all.values()),
                        "; ".join("+".join(x) for x in found) or "NONE", v_need, v_need_r))
    res["min_set"] = mins

    # ---- 7. held-out regime -----------------------------------------------------------------------------------------
    say("")
    say("== 7. Held-out regime (m/n 0.2247 against 0.1267; 4.45 B a visit), per 838.8 MB of output")
    parts = {  # model ms x1 on Wikidata, scale per output byte in the held-out regime (lo, hi)
        "front (scan+Huffman, MTF, Pass 1)": (sum(CORR["scan+huffman"]) / 2 + st["mtf"] + st["pass1"], 1.41, 1.44),
        "construction (arena, eliminate, seal, wire)": (st["arena"] + sum(CORR["eliminate"]) / 2 + st["seal"]
                                                         + st["wire"], 1.41, VIS_HO),
        "chase + visit work": (29.2 + VISIT_WORK, VIS_HO, VIS_HO),
        "fresh output, CRC, RLE1, stores, byte memory, other": (st["spell+check"] - VISIT_WORK
                                                                 + (T.TOTAL_MS - sum(st.values())), 1.0, 1.0),
    }
    lo_h = sum(v * a for v, a, b in parts.values())
    hi_h = sum(v * b for v, a, b in parts.values())
    base = sum(v for v, a, b in parts.values())
    for kname, (v, a, b) in parts.items():
        say("  %-52s %6.1f x %.2f .. %.2f" % (kname, v, a, b))
    walls = [WALL_NOW * x / base for x in (lo_h, hi_h)]
    needs = [(w - TARGET) / ANCHOR for w in walls]
    say("  Wikidata %.1f -> held-out %.1f .. %.1f model ms (x %.2f .. %.2f): projected wall %.1f .. %.1f ms "
        "(%.2f .. %.2f GB/s); 10 GB/s needs %.1f .. %.1f model ms x1 before composition" % (
            base, lo_h, hi_h, lo_h / base, hi_h / base, *walls, OUT_BYTES / walls[0] / 1e6,
            OUT_BYTES / walls[1] / 1e6, *needs))
    rh, ch, _ = family_values(allf, held=True)
    say("  held-out stack: realistic %.1f, ceiling %.1f without visits, %.1f with the visit oracle" % (
        sum(rh.values()), sum(ch.values()) - ch["visits"], sum(ch.values())))
    for k, c in C.items():
        say("    c %.3f: need %.1f .. %.1f against the union of ceilings %.1f -> %s" % (
            c, needs[0] / c, needs[1] / c, sum(ch.values()),
            "reachable only at every ceiling" if sum(ch.values()) >= needs[0] / c else "UNREACHABLE"))
    res["held_out"] = {"base": base, "range": [lo_h, hi_h], "walls": walls, "needs": needs,
                       "stack_real": sum(rh.values()), "stack_ceil": sum(ch.values()),
                       "stack_ceil_no_visits": sum(ch.values()) - ch["visits"]}

    # ---- 8. stage classes ---------------------------------------------------------------------------------------------
    say("")
    say("== 8. Stage classes at ten workers (0.5.33 10t_direct counters; direct/stream cycle ratio)")
    for n in ("magic_scan", "huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk",
              "spelling", "rle1", "crc", "other_overhead"):
        x = SC[n]["10t_direct"]
        s = SC[n]["10t_stream"]["cycles_x4"]
        ratio = x["cycles_x4"] / s if s > 1e7 else None
        say("  %-15s %6.1f ms x1  IPC %4.2f  direct/stream %s" % (n, x["ms_x4"] / 4, x["ipc"] or 0,
                                                               "%.2f" % ratio if ratio else "  - "))
    res["stage_counters"] = SC

    with open(os.path.join(OUT, "w_composition.json"), "w") as f:
        json.dump(res, f, indent=1, default=str)
    with open(os.path.join(OUT, "w_composition.txt"), "w") as f:
        f.write("\n".join(L) + "\n")
    print("\n".join(L))


if __name__ == "__main__":
    main()
