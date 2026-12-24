#!/usr/bin/env python3
"""wcomp2_check.py: independent adversarial check of W2 `w-best-exact-stack` (synth/C/w-feed-w-composition.md, the
best exact stack at ten workers, recombination). Build-free: Python 3 + numpy on the shared captures; reads
research/cost-map/results/i9-prices.json and synth/tools.py. Imports none of the inventor's scripts.

Sections
  A. the inventor's arithmetic, recomputed from the inputs it states (body table, interference, projection)
  B. the route excess E1 recovers, from the 0.5.33 stage counters (direct minus stream), split into retired
     instructions (at the stream route's CPI) and a CPI-type remainder
  C. #3940 (held PR) measured against the value the stack credits it
  D. exactness probe of FJ1 as stated: a block holding symbol 256, with an MTF/RLE2 decoder validated on 16 captures
  E. the fold's identification counts on the captures (absorbed strips, chains, cycles)
  F. the stack re-priced on checked inputs: refuted or superseded inputs replaced, no-body oracles removed, overlaps
     charged, #3940 treated as the baseline of its own head; x1 on both heads and held-out
  G. charges the stack omits: vocabulary bookkeeping margins, the fault-traffic coupling tax, the calibrated
     realisation factor, composition factors; projected walls

Usage (repository root):  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/wcomp2_check.py
Outputs: synth/C/scripts/out/wcomp2_check.{txt,json}
"""
import json
import os
import random
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
INV = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
REPO = os.path.abspath(os.path.join(INV, "..", "..", ".."))
sys.path.insert(0, os.path.join(INV, "synth"))
sys.path.insert(0, os.path.join(INV, "captures"))
import tools as T  # noqa: E402
from load import blocks, load  # noqa: E402

OUT = os.path.join(HERE, "out")
ANCHOR = 0.38534            # ms wall per model ms x1 (135.9 / 352.677), single stage
WALL = 135.9                # ms, measured in-situ call (map/prices.md:24)
OUT_BYTES = 838_800_784
BAR = T.BAR_MS
TOTAL = T.TOTAL_MS
L_ = []


def say(s=""):
    print(s, flush=True)
    L_.append(s)


# ------------------------------------------------------------------------------------------------------------------
# A. Inventor's arithmetic from its stated inputs (w-feed-w-composition.md:254-283; its script's constant table)
FOLD_STEPS = 740_600 / 2_670_000     # fold+PPL step share (INV1/bands.md C2)
FOLD_BANDS = 0.182                   # removed (literal) bands
INVENTOR = [  # id, realistic, ceiling, kept, held-out scale (or (r, c))
    ("#3940", 0.05 * TOTAL, 23.8 * TOTAL / 329.38, 1.0, 1.425),
    ("FJ1", 1.7, 23.4, 1.0, 1.425),
    ("MTF-slot", 2.5, 8.53, 0.75, 1.425),
    ("Huffman", 0.0, 2.7, 1.0, 1.425),
    ("magic", 0.0, 3.60, 1.0, 1.425),
    ("fold+PPL", 5.74 + 0.54, 12.64 + 1.72, 1.0, (4.37, 10.33)),
    ("P0", 1.57, 3.04, 1.0, 1.59),
    ("misp", 2.5, 8.69, 1 - FOLD_STEPS, 1.59),
    ("aa-int", 3.2, 7.6, 1 - FOLD_BANDS, 1.59),
    ("rope-V4", 0.81, 8.07, 0.6, (0.55, 8.35)),
    ("sched", 0.0, 2.5, 1.0, 1.0),
    ("crc", 0.0, 4.9, 1.0, 1.0),
]
E1_EXCESS_X4_INV = {"mtf_rle2": 7.37, "pass1": 15.85, "induction": 23.96, "wiring": 33.83, "chase_or_walk": 22.83}
E1_COST_INV = (0.81, 3.94)
E1_REMOVED = 0.835
C_FACTORS = {"1.051 (0.5.35 stack / registered)": 1.051, "0.836 (planner 1 - alpha)": 1 - 0.1641,
             "0.669 (#3940 realisation x planner)": 0.80 * (1 - 0.1641)}


def e1_inventor(ex_x4, head):
    ex = {k: v / 4 for k, v in ex_x4.items()}
    if head == "3940":
        ex["pass1"] = 0.0
    ex["induction"] *= 1 - FOLD_STEPS
    ex["wiring"] *= 1 - FOLD_BANDS
    att = ex["mtf_rle2"] + ex["pass1"] + ex["induction"] + ex["chase_or_walk"]
    return att * E1_REMOVED - E1_COST_INV[1], sum(ex.values()) - E1_COST_INV[0]


def section_a(res):
    say("== A. Inventor's arithmetic, recomputed from its stated inputs (model ms x1)")
    out = {}
    for head in ("3940", "master"):
        rr = cc = 0.0
        rows = []
        for bid, r, c, k, _ho in INVENTOR:
            if head == "master" and bid == "#3940":
                continue
            if head == "master" and bid == "FJ1":
                r, c = 0.2, 14.5
            rows.append((bid, r * k, c * k))
            rr += r * k
            cc += c * k
        er, ec = e1_inventor(E1_EXCESS_X4_INV, head)
        rows.append(("E1", er, ec))
        rr += er
        cc += ec
        own_r = rr - (0.05 * TOTAL if head == "3940" else 0)
        own_c = cc - (23.8 * TOTAL / 329.38 if head == "3940" else 0)
        say("  head %-6s: " % head + "; ".join("%s %.2f/%.2f" % (b, r, c) for b, r, c in rows))
        say("     sum realistic %.2f, ceiling %.2f (inventor: %s); without #3940's own saving: %.2f / %.2f" % (
            rr, cc, "39.9 / 121.7" if head == "3940" else "24.1 / 91.3", own_r, own_c))
        out[head] = {"rows": rows, "sum_real": rr, "sum_ceil": cc, "own_real": own_r, "own_ceil": own_c}
    for lbl, c in C_FACTORS.items():
        w = WALL - ANCHOR * c * out["3940"]["sum_real"]
        say("  projection c %-38s wall %.1f ms -> %.2f GB/s (inventor: 119.7/123.0/125.6)" % (
            lbl, w, OUT_BYTES / w / 1e6))
    noBody = 2.7 + 2.5 + 4.9
    say("  of the 121.7 ceiling: #3940 %.2f (held PR), no-body family bounds %.1f (Huffman 2.7, sched 2.5, crc 4.9),"
        " free oracles in place of bodies: magic stage 3.60, misp 6.28, MTF family floor 6.40" % (
            23.8 * TOTAL / 329.38, noBody))
    say("  counts: n %d, m %d, bands %d (T.N); E1 output lines n/64 = %d (inventor 3,276,526); route excess "
        "x4 sum %.2f -> x1 %.2f (inventor 25.96); fold step share %.4f of steps (740.6k/2.67M, the C2 fold+PPL count; "
        "1a-bf alone 545,245/2,668,970 = %.4f)" % (T.N["n"], T.N["m"], T.N["bands"], T.N["n"] // 64,
                                                   sum(E1_EXCESS_X4_INV.values()), sum(E1_EXCESS_X4_INV.values()) / 4,
                                                   FOLD_STEPS, 545_245 / 2_668_970))
    res["A"] = out


# ------------------------------------------------------------------------------------------------------------------
# B. Route excess (E1's credit base) from the 0.5.33 stage counters
def section_b(res):
    d = json.load(open(os.path.join(REPO, "research/cost-map/results/i9-prices.json")))["stage_counters_i9"]["default"]
    say("")
    say("== B. Direct minus stream route excess, 0.5.33 stage counters (E1's credit base), ms x1")
    g = 4.9e9
    tot = {"ms": 0.0, "cyc": 0.0, "insn": 0.0, "cpi": 0.0}
    rows = {}
    for st in ("mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk"):
        D, S = d["10t_direct"]["stages"][st], d["10t_stream"]["stages"][st]
        ms = (D["ms_x4"]["median"] - S["ms_x4"]["median"]) / 4
        cyc = (D["cycles_x4_med"] - S["cycles_x4_med"]) / g / 4 * 1e3
        dins = D["insns_x4_med"] - S["insns_x4_med"]
        insn = dins * (S["cycles_x4_med"] / S["insns_x4_med"]) / g / 4 * 1e3
        cpi = cyc - insn
        rows[st] = {"ms": ms, "cyc": cyc, "insn_part": insn, "cpi_part": cpi, "d_insns_pct": 100 * dins / S["insns_x4_med"],
                    "ipc_direct": D["ipc"], "ipc_stream": S["ipc"]}
        for k, v in (("ms", ms), ("cyc", cyc), ("insn", insn), ("cpi", cpi)):
            tot[k] += v
        say("  %-14s ms-median excess %5.2f (inventor x4 %.2f -> %.2f); cycles %5.2f = instructions %4.2f (%+.2f%%) +"
            " CPI-type %5.2f; IPC stream/direct %.3f/%.3f" % (st, ms, E1_EXCESS_X4_INV[st], E1_EXCESS_X4_INV[st] / 4,
                                                             cyc, insn, rows[st]["d_insns_pct"], cpi, S["ipc"], D["ipc"]))
    say("  total: ms-median %.2f (inventor 25.96); cycles %.2f = instructions %.2f + CPI-type %.2f "
        "(E1 checker: 6.22 + 19.13)" % (tot["ms"], tot["cyc"], tot["insn"], tot["cpi"]))
    say("  wiring runs %+.1f%% instructions on direct only (scalar wire_fwd_edges_aa, open.rs:2128): the same kernel "
        "difference aa-interval exists to remove" % rows["wiring"]["d_insns_pct"])
    res["B"] = {"rows": rows, "total": tot}
    return rows, tot


# ------------------------------------------------------------------------------------------------------------------
# C. #3940
def section_c(res):
    say("")
    say("== C. #3940 front-ranks (held PR, map/live.md:20): what the stack credits it against what was measured")
    meas_wall = (1 - 0.960) * WALL
    meas_model = meas_wall / ANCHOR
    pred = 0.05 * TOTAL
    cpu_real = (1 - 0.934) * 1444 / 4
    inv_ho = pred * 1.425
    say("  credited realistic %.2f model ms (planner 0.9500); measured x4 0.960 -> %.2f ms wall -> %.2f model ms x1 "
        "(planner %.2fx high)" % (pred, meas_wall, meas_model, pred / meas_model))
    say("  CPU saved %.1f real ms x1 (0.934 of 1444 ms x4) but wall only 4.0%%: CPU-to-wall realisation %.2f" % (
        cpu_real, meas_wall / (cpu_real * 4 / 10)))
    say("  held-out: the stack credits %.1f (x1.425 a byte); measured distinct 0.987, about 4.6 ms x1 (CAL/VERDICT.md) "
        "-> %.1fx high" % (inv_ho, inv_ho / 4.6))
    say("  on #3940's head the held PR is the baseline (live-hold rule): the candidate's own saving excludes it")
    res["C"] = {"credited": pred, "measured_x4": meas_model, "cpu_real": cpu_real, "held_credited": inv_ho,
                "held_measured": 4.6}


# ------------------------------------------------------------------------------------------------------------------
# D. FJ1 exactness: symbol 256 (own bzip2 MTF/RLE2 model)
def mtf_rle2_decode(syms, used):
    """bzip2 inverse MTF + RLE2: 0 RUNA, 1 RUNB, s in 2..nInUse an MTF index s-1, nInUse+1 EOB."""
    lst = list(used)
    eob = len(used) + 1
    out = bytearray()
    run, pw = 0, 1
    for s in syms:
        s = int(s)
        if s <= 1:
            run += (s + 1) * pw
            pw <<= 1
            continue
        if run:
            out.extend(bytes([lst[0]]) * run)
            run, pw = 0, 1
        if s == eob:
            break
        j = s - 1
        b = lst.pop(j)
        lst.insert(0, b)
        out.append(b)
    if run:
        out.extend(bytes([lst[0]]) * run)
    return bytes(out)


def mtf_rle2_encode(data, used):
    lst = list(used)
    syms = []
    zeros = 0

    def flush(z):
        # bijective base-2 run code (RUNA = 1, RUNB = 2 at each power)
        while z > 0:
            if z & 1:
                syms.append(0)
                z = (z - 1) >> 1
            else:
                syms.append(1)
                z = (z - 2) >> 1
    for b in data:
        j = lst.index(b)
        if j == 0:
            zeros += 1
            continue
        flush(zeros)
        zeros = 0
        lst.pop(j)
        lst.insert(0, b)
        syms.append(j + 1)
    flush(zeros)
    syms.append(len(used) + 1)
    return syms


def runs_of(b):
    out = []
    i = 0
    while i < len(b):
        j = i
        while j < len(b) and b[j] == b[i]:
            j += 1
        out.append((b[i], j - i))
        i = j
    return out


def section_d(res):
    say("")
    say("== D. Exactness of FJ1 as stated: a block holding symbol 256 (own MTF/RLE2 model)")
    ok = 0
    max_alpha = {"x1": 0, "dev": 0}
    any256 = 0
    for b in blocks():
        B = load(b)
        L = bytes(np.asarray(B.L))
        used = sorted(set(L))
        syms = np.asarray(B.syms)
        dec = mtf_rle2_decode(syms, used)
        ok += int(dec == L)
        max_alpha[b[0]] = max(max_alpha[b[0]], len(used) + 2)
        any256 += int((syms == 256).any())
    say("  decoder validation: inverse MTF+RLE2 of the captured symbols equals L on %d/16 captures" % ok)
    say("  largest alphaSize on the captures: x1 %d, dev %d; captures holding symbol 256: %d (the header decline of "
        "alphaSize 258 is free on these corpora)" % (max_alpha["x1"], max_alpha["dev"], any256))
    rng = random.Random(20261224)
    used = list(range(256))
    data = bytes([255]) + bytes(rng.randrange(256) for _ in range(4000)) + bytes([7]) * 40 + bytes(
        rng.randrange(256) for _ in range(2000))
    syms = mtf_rle2_encode(data, used)
    n256 = sum(1 for s in syms if s == 256)
    ref = mtf_rle2_decode(syms, used)
    assert ref == data
    chunk = [0 if s == 256 else s for s in syms]          # huff.rs:111 stages a 256 as 0 in the 1 KiB chunk
    symbuf = [255 if s == 256 else s for s in syms]       # block.rs:93-101 writes 255 and records pos256
    rc, rs = mtf_rle2_decode(chunk, used), mtf_rle2_decode(symbuf, used)
    R, Rc, Rs = runs_of(ref), runs_of(rc), runs_of(rs)

    def first_div(a, b):
        for i, (x, y) in enumerate(zip(a, b)):
            if x != y:
                return i, x, y
        return min(len(a), len(b)), None, None
    say("  synthetic block (nInUse 256, alphaSize 258): %d symbols, %d of them 256; reference %d runs" % (
        len(syms), n256, len(R)))
    say("    read as staged in the chunk (256 -> 0): %d runs, equal %s, first divergence at run %s" % (
        len(Rc), Rc == R, first_div(R, Rc)))
    say("    read from SymBuf.bytes without pos256 (256 -> 255): %d runs, equal %s, first divergence at run %s" % (
        len(Rs), Rs == R, first_div(R, Rs)))
    say("  -> the stack's 'FJ1 exact (same operations, one stream)' is false for the body as stated (fj1 check s3 "
        "agrees); its repair (decline alphaSize 258 from the header) is exact and free here, at the checked value 0.7")
    res["D"] = {"validated": ok, "max_alpha": max_alpha, "captures_with_256": any256, "syms": len(syms), "n256": n256,
                "runs_ref": len(R), "chunk_equal": Rc == R, "symbuf_equal": Rs == R,
                "chunk_first_div": str(first_div(R, Rc)), "symbuf_first_div": str(first_div(R, Rs))}


# ------------------------------------------------------------------------------------------------------------------
# E. Fold identification counts (exact link y -> x iff to_y == from_x and w_y == w_x)
def section_e(res):
    say("")
    say("== E. Exact-chain fold identification on the captures (own code)")
    agg = {}
    for b in blocks():
        B = load(b)
        S = np.asarray(B.strips)
        frm, to, w = S[:, 0], S[:, 1], S[:, 2]
        idx = {int(f): i for i, f in enumerate(frm)}
        succ = [-1] * len(S)
        pred = [-1] * len(S)
        for y in range(len(S)):
            x = idx.get(int(to[y]))
            if x is not None and x != y and w[x] == w[y]:
                succ[y] = x
                pred[x] = y
        absorbed = sum(1 for x in range(len(S)) if pred[x] >= 0)
        reached = 0
        chains = 0
        longest = 0
        for h in range(len(S)):
            if pred[h] >= 0:
                continue
            ln, v = 1, h
            while succ[v] >= 0:
                v = succ[v]
                ln += 1
                reached += 1
            if ln >= 2:
                chains += 1
            longest = max(longest, ln)
        cyc = absorbed - reached
        a = agg.setdefault(b[0], {"strips": 0, "absorbed": 0, "chains": 0, "longest": 0, "cycle_strips": 0})
        a["strips"] += len(S)
        a["absorbed"] += absorbed
        a["chains"] += chains
        a["longest"] = max(a["longest"], longest)
        a["cycle_strips"] += cyc
    for t, a in agg.items():
        say("  %-4s strips %6d absorbed %5d (%.2f%%) chains>=2 %5d longest %d strips in closed cycles %d" % (
            t, a["strips"], a["absorbed"], 100 * a["absorbed"] / a["strips"], a["chains"], a["longest"],
            a["cycle_strips"]))
    say("  inventor (b file s2): x1 21,957 / 7,033 (32.03%) / 3,119 (41); dev 24,469 / 5,760 / 2,874; cycles 0")
    res["E"] = agg


# ------------------------------------------------------------------------------------------------------------------
# F. The stack re-priced on checked inputs (the smaller of inventor and checker, rule of synth/CAL/VERDICT.md)
P3940_ARENA = (2.35, 3.62)   # 1a-bf arena credit (realistic) and 1b arena ceiling, check 2 s4.3
P0_INC = (0.42, 1.68)        # P0 on the fold, check 2 s4.2 (all realistic value is the stock three-pass build)
P0_ELIM_CEIL = 0.98 - 0.15   # P0's elimination ceiling on BM8 minus its measured wire penalty (check 2 s4.2)
PROBE_PASS = (0.45, 0.38)    # a separate probe pass on #3940's head (check 2: "at least 0.38-0.53")


def section_f(res, brows, btot):
    say("")
    say("== F. Stack re-priced on checked inputs (model ms x1; realistic / ceiling; #3940's own saving excluded)")
    cpi = {k: v["cpi_part"] for k, v in brows.items()}
    fold_step_share = 545_245 / 2_668_970         # 1a-bf alone (M1 all-block census)

    def e1(head, with_aa):
        c = dict(cpi)
        if head == "3940":
            c["pass1"] = 0.0
        c["induction"] *= 1 - fold_step_share
        c["wiring"] *= 1 - FOLD_BANDS
        if with_aa:
            c["wiring"] = 0.0                       # the wiring excess may be claimed once: aa-interval holds it
        base = sum(c.values())
        return base * 0.5 * 0.835 - 9.85, base - 1.89, base
    e1r_m, e1c_m, _ = e1("master", True)
    e1r_h, e1c_h, _ = e1("3940", True)
    e1r_alone = sum(cpi.values()) * 0.5 * 0.835 - 9.85
    say("  E1 on checked inputs (CPI-type credit x attribution 0.5 x removal 0.835 - cost 9.85; ceiling at cost floor "
        "1.89): alone %.2f / %.2f (checker -1.86 / 17.24); in this stack: master %.2f / %.2f, #3940 head %.2f / %.2f" % (
            e1r_alone, sum(cpi.values()) - 1.89, e1r_m, e1c_m, e1r_h, e1c_h))
    # fold 1a-bf + P0 (1c), check 2 (committed d486af060d): master 4.18 / 10.64 (1a-bf), 1b variant 5.85 / 12.10
    fold_m = (4.18, 12.10)
    fold_h = (4.18 - 0.2 * P3940_ARENA[0] - PROBE_PASS[0] - P0_INC[0],
              12.10 - 0.2 * P3940_ARENA[1] - PROBE_PASS[1] - (P0_INC[1] - P0_ELIM_CEIL))
    rows = [
        ("FJ1 (repaired)", 0.0, 4.9, 0.7, 11.1, "PRICED (checked)",
         "front-joint--1--check: as stated -8.4 and NOT exact (symbol 256; section D); repaired 0.7 / 11.1 on "
         "#3940's head; on master ceiling about 4.9, realistic about 0"),
        ("MTF lane swap", 2.5, 3.81, 2.5, 3.81, "PRICED (checked); PROVED exact",
         "mtf--2--check: body 2.5 [0.6, 3.8] / 3.81 (6.40 is c1's family floor x 0.75, not a body). Kept 1.0 under "
         "FJ1, not 0.75: the checked slot price 0.25 x 32.537 / 10.556 is already the 4-wide width price"),
        ("magic (SparseStarts)", 0.0, 2.57, 0.0, 2.57, "PRICED (checked)",
         "huffman--2--check: -0.1 / 2.57 (3.60 is the stage's free oracle)"),
        ("fold 1a-bf + P0 (1c)", fold_m[0], fold_m[1], fold_h[0], fold_h[1], "PRICED (checked); CHECKED exact",
         "b-seed-words-chainfold-nodebuild--2--check: 1c on 1a-bf 4.18 / 10.64, 1c on 1b 5.85 / 12.10 (ceiling taken "
         "from 1b); #3940 head: arena 0.8x, a separate probe pass (no image pass there), P0's build share gone"),
        ("PPL increment", 0.0, 1.72, 0.0, 1.72, "PRICED (checked)",
         "bands--2--check: PPL alone -1.39 (c10); C2 (fold+PPL with K1) checked 2.6, below 1a-bf+P0; 1a-bf has no K1 "
         "walk to share, so the realistic increment is <= 0; the inventor's +1.72 ceiling kept"),
        ("PES-W (repaired rule)", 0.0, 0.2 * (1 - fold_step_share), 0.0, 0.2 * (1 - fold_step_share), "PRICED (checked)",
         "induction--1--check: -1.5 / 0.2, stated TailWindow rule NOT exact (L=(1,0,0), p=0, LIMIT 1); 6.28 is "
         "the 8.69 all-mispredicts-free oracle x 0.723"),
        ("aa-interval", 3.2 * (1 - FOLD_BANDS), 7.6 * (1 - FOLD_BANDS), 3.2 * (1 - FOLD_BANDS),
         7.6 * (1 - FOLD_BANDS), "PRICED (single pricer, W00 p 0.02); exactness UNKNOWN",
         "W00 Pick 3; its SealWireFused is the shipped atlas-fused-seal-wire path (open.rs:977-990, inert here "
         "because try_fused requires !rle_meta.enabled), measured at ten workers as D5: REGRESSED (G)"),
        ("rope V4", 0.0, 5.19 * 0.6, 0.0, 5.19 * 0.6, "PRICED (checked)",
         "b-seed-dyn-rope-elim-fused-sealwire--2--check: -2.45 [-5.25, -0.43] / 5.19 (inventor 0.81 / 8.07); kept 0.6"),
        ("E1 EvictOutput", 0.0, e1c_m, 0.0, e1c_h, "UNKNOWN (checker STOP)",
         "b-seed-sys-output-l3-evict--1--check: -1.86 alone, %.2f / %.2f in this stack (dropped); ceiling without the "
         "instruction part and without the wiring excess aa-interval holds" % (e1r_m, e1r_h)),
        ("Huffman / sched / CRC", 0.0, 0.0, 0.0, 0.0, "no body",
         "c3 STOP, stops-c L259 and L272: 2.7 / 2.5 / 4.9 are family oracles, not body ceilings"),
    ]
    tot = {"rm": 0.0, "cm": 0.0, "rh": 0.0, "ch": 0.0}
    for r in rows:
        say("  %-22s master %5.2f / %5.2f   #3940 head %5.2f / %5.2f   [%s]" % (r[0], r[1], r[2], r[3], r[4], r[5]))
        tot["rm"] += r[1]
        tot["cm"] += r[2]
        tot["rh"] += r[3]
        tot["ch"] += r[4]
    say("  SUM (before margins, tax, composition): master %.2f / %.2f; #3940 head %.2f / %.2f" % (
        tot["rm"], tot["cm"], tot["rh"], tot["ch"]))
    for r in rows:
        say("    %-22s %s" % (r[0], r[6]))
    # walk from the inventor's numbers to mine (#3940 head)
    inv = {r[0]: (r[1], r[2]) for r in res["A"]["3940"]["rows"]}
    walk = [
        ("#3940 is the baseline of its own head (held PR; measured 14.1, not 17.63)", -inv["#3940"][0], -inv["#3940"][1]),
        ("FJ1 at its checked price", 0.7 - inv["FJ1"][0], 11.1 - inv["FJ1"][1]),
        ("MTF lane swap: kept 1.0; body ceiling, not family floor", 2.5 - inv["MTF-slot"][0], 3.81 - inv["MTF-slot"][1]),
        ("Huffman, sched, CRC family oracles removed", 0.0, -(inv["Huffman"][1] + inv["sched"][1] + inv["crc"][1])),
        ("magic at its body ceiling", 0.0, 2.57 - inv["magic"][1]),
        ("fold+PPL+P0 at checked prices, on #3940's constructor", fold_h[0] - inv["fold+PPL"][0] - inv["P0"][0],
         fold_h[1] + 1.72 - inv["fold+PPL"][1] - inv["P0"][1]),
        ("PES-W at its checked price", -inv["misp"][0], 0.2 * (1 - fold_step_share) - inv["misp"][1]),
        ("rope V4 at its checked price", -inv["rope-V4"][0], 5.19 * 0.6 - inv["rope-V4"][1]),
        ("E1 at checked inputs, wiring counted once", -inv["E1"][0], e1c_h - inv["E1"][1]),
    ]
    a, b = res["A"]["3940"]["sum_real"], res["A"]["3940"]["sum_ceil"]
    say("  walk, #3940 head, from the inventor's %.2f / %.2f:" % (a, b))
    for lbl, dr, dc in walk:
        a += dr
        b += dc
        say("    %-66s %+7.2f / %+7.2f -> %6.2f / %6.2f" % (lbl, dr, dc, a, b))
    res["F"] = {"rows": [list(r) for r in rows], "tot": tot, "walk": walk,
                "e1": {"alone": e1r_alone, "master": [e1r_m, e1c_m], "3940": [e1r_h, e1c_h]},
                "fold": {"master": fold_m, "3940": fold_h}}
    return rows, tot


# ------------------------------------------------------------------------------------------------------------------
# G. Charges the stack omits, D5, realisation, composition, held-out
def section_g(res, rows, tot):
    say("")
    say("== G. Charges the stack omits (vocab/prices.md:155-176), the D5 record, realisation, held-out")
    fold_book = 4.88                       # check 2 s4.3, realistic bookkeeping of 1a-bf (checked)
    aa_book = 0.8 * (1 - FOLD_BANDS)       # AaIntervalTest, single pricer (W00)
    m_fold = 0.3 * fold_book               # checked bookkeeping read with a 1.3x margin
    m_aa = 1.4 * aa_book                   # single pricer: 2.4x
    tax = (0.056, 0.136)
    mid = sum(tax) / 2
    say("  margins: fold bookkeeping %.2f (checked) x0.3 = %.2f; AaIntervalTest %.2f (single pricer) x1.4 = %.2f" % (
        fold_book, m_fold, aa_book, m_aa))
    say("  fault-traffic coupling tax on a traffic-neutral stack (E1 out of the realistic stack): %.1f-%.1f%%, mid %.1f%%"
        % (100 * tax[0], 100 * tax[1], 100 * mid))
    est, pre, hi = {}, {}, {}
    for h, base in (("master", tot["rm"]), ("3940", tot["rh"])):
        pre[h] = base - m_fold - m_aa
        est[h] = pre[h] * (1 - mid)
    # high end: no margins, low tax, MTF 3.8, fold+P0 at its 1b variant (5.85; on #3940 minus the same transfer losses)
    f = res["F"]["fold"]
    loss3940 = 4.18 - f["3940"][0]
    hi["master"] = (3.8 + 5.85 + 3.2 * (1 - FOLD_BANDS)) * (1 - tax[0])
    hi["3940"] = (0.7 + 3.8 + 5.85 - loss3940 + 3.2 * (1 - FOLD_BANDS)) * (1 - tax[0])
    for h in ("master", "3940"):
        say("  ESTIMATE %-6s %.2f ms x1 (sum %.2f, margins -%.2f, mid tax); high end %.2f (no margins, low tax, every "
            "piece at its checked maximum); bar %.2f" % (h, est[h], tot["rm" if h == "master" else "rh"],
                                                         m_fold + m_aa, hi[h], BAR))
    # D5: the only measured fused seal+wire at ten workers (frontier/deltas/2026-12-21-atlas-stack-i9-readback.md:10)
    d5 = {"default": (1.0175, 101.27), "jcc32": (1.0209, 101.54)}
    for k, (r, w) in d5.items():
        say("  D5 atlas-fused-seal-wire %-7s %.4f of a %.2f ms call: +%.2f ms wall = +%.1f model ms x1 at the anchor, "
            "+%.1f as a share of the 352.677 call" % (k, r, w, (r - 1) * w, (r - 1) * w / ANCHOR, (r - 1) * TOTAL))
    d5_lo = (d5["default"][0] - 1) * d5["default"][1] / ANCHOR
    aa_collect = 1.38 + 0.34                # scalar AA collection instructions + bad speculation (INV1/wiring.md s1)
    aa_d5 = aa_collect - d5_lo
    d5_est = {h: (pre[h] - (3.2 * (1 - FOLD_BANDS) - m_aa) + aa_d5) * (1 - mid) for h in pre}
    say("  aa-interval with D5 transferred (D5 point -%.1f, plus the scalar aa collection it also removes, %.2f): %.2f;"
        " stack then: master %.2f, #3940 head %.2f" % (d5_lo, aa_collect, aa_d5, d5_est["master"], d5_est["3940"]))
    say("  calibrated realisation (one point, #3940, 0.67x): master %.2f, #3940 head %.2f" % (
        0.67 * est["master"], 0.67 * est["3940"]))
    base3940 = WALL * 0.960
    proj = {}
    for lbl, c in C_FACTORS.items():
        wm = WALL - ANCHOR * c * est["master"]
        wh = base3940 - ANCHOR * c * est["3940"]
        wcm = WALL - ANCHOR * c * tot["cm"]
        wch = base3940 - ANCHOR * c * tot["ch"]
        proj[lbl] = (wm, wh, wcm, wch)
        say("  projection c %-38s estimate: master %.1f ms (%.2f GB/s), #3940 head %.1f (%.2f); ceiling: master %.1f "
            "(%.2f), #3940 head %.1f (%.2f)" % (lbl, wm, OUT_BYTES / wm / 1e6, wh, OUT_BYTES / wh / 1e6, wcm,
                                                 OUT_BYTES / wcm / 1e6, wch, OUT_BYTES / wch / 1e6))
    # held-out (per 838.8 MB): front per literal (1.413x), fold+P0 from check 2's dev ledger, bands 1.522x
    bands_ho = 41_440 / 27_235
    strips_ho = 24_469 / 21_957
    e1c = res["F"]["e1"]
    ho = {   # (realistic master, ceiling master, realistic #3940, ceiling #3940)
        "FJ1": (0.0, 4.9 * 1.413, 0.7 * 1.413, 11.1 * 1.413),
        "MTF lane swap": (2.5 * 1.413, 3.81 * 1.413, 2.5 * 1.413, 3.81 * 1.413),
        "magic": (0.0, 2.57, 0.0, 2.57),
        "fold+P0 (check 2 dev: 1c 2.61, 1b ceiling 9.11)": (2.61, 9.11, 2.61 - loss3940 * strips_ho,
                                                             9.11 - (12.10 - f["3940"][1]) * strips_ho),
        "PPL increment": (0.0, 1.25, 0.0, 1.25),
        "aa-interval": (3.2 * bands_ho * 0.88, 7.6 * bands_ho * 0.88, 3.2 * bands_ho * 0.88, 7.6 * bands_ho * 0.88),
        "rope V4 (check: -3.58 / 4.83 held out)": (0.0, 4.83 * 0.6, 0.0, 4.83 * 0.6),
        "E1 (no held-out record; x1 ceiling per byte)": (0.0, e1c["master"][1], 0.0, e1c["3940"][1]),
    }
    hs = [sum(v[i] for v in ho.values()) for i in range(4)]
    m_ho = 0.3 * fold_book * strips_ho + 1.4 * 0.8 * bands_ho * 0.88
    ho_est = {"master": (hs[0] - m_ho) * (1 - mid), "3940": (hs[2] - m_ho) * (1 - mid)}
    for k, v in ho.items():
        say("    held-out %-48s master %5.2f / %5.2f   #3940 %5.2f / %5.2f" % (k, *v))
    say("  held-out: paper master %.2f / %.2f, #3940 head %.2f / %.2f; margins -%.2f and mid tax: master %.2f, #3940 "
        "head %.2f. #3940's own held-out realisation was 0.22-0.33x" % (hs[0], hs[1], hs[2], hs[3], m_ho,
                                                                      ho_est["master"], ho_est["3940"]))
    say("  inventor's held-out 50.4 / 153.2 includes #3940 at 25.1 against about 4.6 measured")
    res["G"] = {"margins": {"fold": m_fold, "aa": m_aa}, "est": est, "high": hi, "d5_est": d5_est, "aa_d5": aa_d5,
                "realised": {h: 0.67 * est[h] for h in est}, "projection": proj,
                "held_out": {"paper": hs, "est": ho_est}, "tax": tax}


def main():
    os.makedirs(OUT, exist_ok=True)
    res = {}
    section_a(res)
    brows, btot = section_b(res)
    section_c(res)
    section_d(res)
    section_e(res)
    rows, tot = section_f(res, brows, btot)
    section_g(res, rows, tot)
    with open(os.path.join(OUT, "wcomp2_check.json"), "w") as fh:
        json.dump(res, fh, indent=1, default=str)
    with open(os.path.join(OUT, "wcomp2_check.txt"), "w") as fh:
        fh.write("\n".join(L_) + "\n")


if __name__ == "__main__":
    main()
