"""Charged bounds for the joint front (paid-inversion-climb, INV1 cell front-joint).

Build-free. Reads only recorded measurements and the capture counts; prints every term with its
derivation so the numbers in ../../INV1/front-joint.md can be reproduced.

    python3 front_bounds.py

Inputs (pins):
  - research/cost-map/results/i9-prices.json  stage_counters_i9.default.10t_direct (pin 3271d52f,
    21-run medians; insns, cycles and branch misses per stage, x4) and counts_x1.
  - #3940 head 3e28f5db, research/composition-probes/program-retained-ranks/results/stages-final.txt
    (VM Mcycles by stage, base / front-ranks, two runs) and results/i9/split-wall.txt (i9 whole
    process CPU 0.934 [0.924, 0.945] on Wikidata x4).
  - docs/journal/2026-12-19-hot-loop-chain-huffman.md section 2: the 4-lookup batch is 72
    instructions / 74 uops, 7 cycles a lookup on the bit-buffer chain (29 a batch), 93.2% of root
    lookups, 2.08 symbols a lookup.
  - x1 maximal runs 15,141,602 (frontier/dead-ends.tsv L146; stops-b.md section 3).
  - ../vocab/prices.md branch_miss 3.65 ns at ten threads (17.9 cycles at 4.9 GHz).
Evidence class of each line is printed: PRICED (counts x measured prices), UNKNOWN (an estimate).
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[6]
PRICES = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())
ST = PRICES["stage_counters_i9"]["default"]["10t_direct"]["stages"]
C1 = PRICES["counts_x1"]

GHZ = 4.9
MISS_NS = 3.65
MISS_CYC = MISS_NS * GHZ
BAR = 10.58
LIT = 15_141_602            # x1 maximal runs = literals (+ the opening run)
SYMS = C1["huff_syms"]      # 24,970,771 x1 Open symbols
RECS = C1["mtf_runs"]       # 16,320,934 x1 records (runs cut at CAP 127)


def stage(name):
    s = ST[name]
    return dict(
        insns=s["insns_x4_med"] / 4, cycles=s["cycles_x4_med"] / 4, miss=s["br_misses_x4_med"] / 4,
        ms=s["ms_x4"]["median"] / 4, ipc=s["ipc"])


def ms(cycles):
    return cycles / GHZ / 1e6


H, M, P = stage("huffman_scan"), stage("mtf_rle2"), stage("pass1")
print("== i9 stage counters, x1 (PRICED: measured, pin 3271d52f, 10t_direct)")
for nm, s in (("huffman_scan", H), ("mtf_rle2", M), ("pass1 (stale kernel)", P)):
    nm_cyc = s["cycles"] - s["miss"] * MISS_CYC
    print(f"  {nm:22s} {s['ms']:7.3f} ms  insns {s['insns']/1e6:7.1f}M  cycles {s['cycles']/1e6:6.1f}M  "
          f"IPC {s['ipc']:.2f}  misses {s['miss']/1e6:.3f}M = {s['miss']*MISS_NS/1e6:.2f} ms  "
          f"IPC outside mispredicts {s['insns']/nm_cyc:.2f}")
print(f"  per literal: Huffman {H['insns']/LIT:.1f} insns over {SYMS/LIT:.3f} symbols; "
      f"MTF front {M['insns']/LIT:.1f} insns, {M['cycles']/LIT:.2f} cycles; Pass 1 {P['insns']/LIT:.1f} insns")

# ---- #3940 front-ranks on the i9 (UNKNOWN: derived from VM stage ratios and the i9 CPU ratio) ----
vm_base = [(68.99, 1.67, 70.83), (69.74, 1.68, 70.25)]
vm_fr = [(96.19, 0.34, 0.51), (97.63, 0.34, 0.50)]
r_front = sum(f[0] for f in vm_fr) / sum(b[0] for b in vm_base)
r_joint = sum(sum(f) for f in vm_fr) / sum(sum(b) for b in vm_base)
fr_a = r_front * M["ms"]
fr_b = r_joint * (M["ms"] + P["ms"])
cpu_saving_x1 = (1 - 0.934) * 1444 / 4      # i9 whole-process CPU, x4 ms -> x1
print("== #3940 front-ranks on the i9 (UNKNOWN, derived)")
print(f"  VM front-ranks/front {r_front:.3f}; (front+gate+pass1) ratio {r_joint:.3f}")
print(f"  (a) {r_front:.3f} x MTF {M['ms']:.3f} = {fr_a:.1f} ms; (b) {r_joint:.3f} x (MTF+Pass 1) = {fr_b:.1f} ms; "
      f"i9 CPU saving of the whole feature {cpu_saving_x1:.1f} ms x1 (includes the node-build cut)")
FR = fr_a
FR_LO, FR_HI = 37.0, 48.0
fr_insn_per_lit = (28.3 - 4 + 11, 28.3 - 4 + 15)   # shipped front - record/counts + queue (hand count)
FR_INSNS = sum(fr_insn_per_lit) / 2 * LIT
fr_miss = 0.08 * LIT                                 # thick branch + word crossing (hand estimate)
print(f"  front-ranks used: {FR:.1f} ms [{FR_LO}, {FR_HI}]; insns {FR_INSNS/1e6:.0f}M "
      f"({fr_insn_per_lit[0]:.0f}-{fr_insn_per_lit[1]:.0f} a literal, hand count); misses {fr_miss/1e6:.2f}M")

J_MASTER = H["ms"] + M["ms"] + P["ms"]
J_3940 = H["ms"] + FR
print("== joint front, x1 ms (magic scan 5.98 excluded: block starts are needed before any decode)")
print(f"  master: Huffman {H['ms']:.2f} + MTF {M['ms']:.2f} + Pass 1 {P['ms']:.2f} = {J_MASTER:.2f}")
print(f"  #3940:  Huffman {H['ms']:.2f} + front-ranks {FR:.2f} = {J_3940:.2f}; bar {BAR}")

# ---- lever 1: one instruction stream (Huffman batches interleaved with front-ranks literals) ----
print("== lever 1: Huffman and the literal step in one instruction stream, one batch behind (co-issue)")
lookups = SYMS / 2.08
batches = 0.932 * lookups / 4
for ipc_max in (3.3, 3.5, 4.0):
    slack = 29 - 74 / ipc_max                     # cycles a batch the chain leaves to other uops
    print(f"  PRICED batch-chain slack at IPC {ipc_max}: {slack:.1f} cycles x {batches/1e6:.2f}M batches "
          f"= {ms(slack*batches):.2f} ms (the chain's idle issue slots alone)")
# overhead floor: loop-carried scalars beyond the 15 usable GPRs, one reload + one spill each per
# fused iteration (one batch + ~5 literals); plus one fixed-rate control uop a literal (ring mask,
# lag test, incremental MAX_LITERALS count)
carried_h, carried_f = 14, 8
excess = carried_h + carried_f - 15
ovh_uops = (2 * excess / 5.08 + 1.0) * LIT
print(f"  overhead floor: {excess} loop-carried GPRs over 15 -> {2*excess/5.08:.2f} uops/literal + 1 control "
      f"= {ovh_uops/1e6:.1f}M uops")


SF = 0.25   # Huffman cycles outside the batch (boundaries 14-19%, table builds 8.6%): kept serial


def fused(partner_insns, partner_cycles, partner_miss, ipc, extra_miss=0.0, l1_ms=0.0, sf=SF):
    """separate cycles - fused cycles, in x1 ms. The batch part of Huffman (1 - sf of its cycles,
    instructions and mispredicts) and the partner issue as one stream at `ipc` outside mispredicts;
    the boundary, slow and table-build part keeps its measured cycles; every mispredict is charged."""
    sep = H["cycles"] + partner_cycles
    miss = ((1 - sf) * H["miss"] + partner_miss) * (1 + extra_miss)
    fz = sf * H["cycles"] + ((1 - sf) * H["insns"] + partner_insns + ovh_uops) / ipc + miss * MISS_CYC
    return ms(sep - fz) - l1_ms


partners = {
    "#3940 front-ranks": (FR_INSNS, FR * GHZ * 1e6, fr_miss),
    "master MTF front (records; Pass 1 unchanged)": (M["insns"], M["cycles"], M["miss"]),
}
IPCS = (2.7, 2.9, 3.0, 3.2, 3.4, 3.6, 4.0)
for nm, (pi, pc, pm) in partners.items():
    tot = ((1 - SF) * H["insns"] + pi + ovh_uops) / LIT
    room = (H["cycles"] * (1 - SF) + pc - ((1 - SF) * H["miss"] + pm) * MISS_CYC) / LIT
    be = tot / room
    bar = tot / (room - BAR * GHZ * 1e6 / LIT)
    print(f"  {nm}: {tot:.1f} fused uops/literal into {room:.2f} cycles/literal of fusable time; "
          f"break-even IPC {be:.2f}, bar-clearing IPC {bar:.2f} (outside mispredicts)")
    print("    IPC          " + "  ".join(f"{x:5.2f}" for x in IPCS))
    print("    ms (sf 0.25) " + "  ".join(f"{fused(pi, pc, pm, x):5.1f}" for x in IPCS))
    print("    ms (sf 0)    " + "  ".join(f"{fused(pi, pc, pm, x, sf=0.0):5.1f}" for x in IPCS))
for fr_ms in (FR_LO, FR, FR_HI):
    tot = ((1 - SF) * H["insns"] + FR_INSNS + ovh_uops) / LIT
    room = (H["cycles"] * (1 - SF) + fr_ms * GHZ * 1e6 - ((1 - SF) * H["miss"] + fr_miss) * MISS_CYC) / LIT
    print(f"  front-ranks {fr_ms:4.1f} ms: break-even IPC {tot/room:.2f}, bar-clearing IPC "
          f"{tot/(room - BAR*GHZ*1e6/LIT):.2f}")
# ceiling: the 4-wide issue floor with every other cost at its floor (L1d and predictor charges 0),
# the literal step also placed in the boundary path (sf 0)
ceil_lo = fused(FR_INSNS, FR_LO * GHZ * 1e6, fr_miss, 4.0, sf=0.0)
ceil = fused(FR_INSNS, FR * GHZ * 1e6, fr_miss, 4.0, sf=0.0)
ceil_hi = fused(FR_INSNS, FR_HI * GHZ * 1e6, fr_miss, 4.0, sf=0.0)
ceil_b = fused(FR_INSNS, FR * GHZ * 1e6, fr_miss, 4.0)
print(f"  CEILING (#3940, 4-wide issue floor, sf 0): {ceil:.1f} ms [{ceil_lo:.1f}, {ceil_hi:.1f}] over front-ranks "
      f"[{FR_LO}, {FR_HI}] ms; batch-only body (sf 0.25): {ceil_b:.1f} ms")
# realistic: sustained IPC 2.9 [2.7, 3.2]; L1d overrun (24 KiB roots + ~16 KiB front set > 32 KiB)
# 0.5 [0, 1] ms; predictor sharing +5% [0, 10%] mispredicts; MAX_LITERALS abort waste on
# blocks above 16% literals (x1-b270 has 20.0%; ~2 of 233 blocks) 0.75 ms
WASTE = 0.45   # ~1 b270-sized block (Pass 1 residual 0.5 of 70.8 Mcycles) x 80% x 0.47 ms; 0.75 conservative
for lab, x, xm, l1 in (("low", 2.7, 0.10, 1.0), ("central", 2.9, 0.05, 0.5), ("high", 3.2, 0.0, 0.0)):
    v = fused(FR_INSNS, FR * GHZ * 1e6, fr_miss, x, xm, l1) - WASTE
    print(f"  realistic {lab:7s} IPC {x} +{xm:.0%} mispredicts, L1d {l1} ms, gate waste {WASTE} ms: {v:5.1f} ms")
# held-out regime: the joint front scales with literals and symbols a byte (dev captures)
print("  held-out (dev captures): literals a byte 0.1347 vs 0.0953 (x1 captures), symbols 0.2060 vs 0.1426:"
      " the joint front and this saving both scale ~1.41-1.44x a byte; break-even IPC unchanged")

# ---- lever 2: every mispredict in the joint front removed free ----
print("== lever 2: all mispredicts of the joint front free (PRICED: counts x 3.65 ns)")
print(f"  master: Huffman {H['miss']*MISS_NS/1e6:.2f} + MTF {M['miss']*MISS_NS/1e6:.2f} + Pass 1 "
      f"{P['miss']*MISS_NS/1e6:.2f} = {(H['miss']+M['miss']+P['miss'])*MISS_NS/1e6:.2f} ms")
fr_miss_hi = M["miss"] + 0.75e6     # shipped MTF misses + the thick branch that moved from Pass 1
print(f"  #3940: Huffman {H['miss']*MISS_NS/1e6:.2f} + front-ranks {fr_miss*MISS_NS/1e6:.2f}..{fr_miss_hi*MISS_NS/1e6:.2f} "
      f"(0.08 a literal .. MTF's {M['miss']/1e6:.2f}M + 0.75M thick-branch) = "
      f"{(H['miss']+fr_miss)*MISS_NS/1e6:.2f}..{(H['miss']+fr_miss_hi)*MISS_NS/1e6:.2f} ms; clearing the bar needs "
      f">= {BAR/((H['miss']+fr_miss_hi)*MISS_NS/1e6):.0%} of them removed at zero cost")
# the cheapest removal on record: branch-free strip dispatch (both the thin store and the strip
# append on every literal; flag-advanced cursors): +4 uops a literal at IPC 3.3 against the thick
# branch's misses
bf_cost = 4 * LIT / 3.3
bf_gain = 0.75e6 * MISS_CYC
print(f"  branch-free strip dispatch: +4 uops x {LIT/1e6:.2f}M literals / IPC 3.3 = {ms(bf_cost):.2f} ms against "
      f"0.75M misses x {MISS_NS} ns = {ms(bf_gain):.2f} ms -> net {ms(bf_gain-bf_cost):+.2f} ms")
print(f"  lever 1 sensitivity: front-ranks misses at the high end cost the co-issue body "
      f"{ms((fr_miss_hi-fr_miss)*MISS_CYC):.1f} ms of every row above")

# ---- lever 3: the recorded free-oracle ceilings, converted to x1 ms ----
print("== lever 3: recorded free oracles (VM ratios; each a ceiling, they overlap)")
rows = [
    ("every MTF list move free: 32% of the front on a one-shuffle-port core (L196, #3704 VM; 0.4% on Golden Cove)", 0.318 * M["ms"]),
    ("finished (rank, run) pairs or bitmaps handed over free (L252, i9 stage prices)", 2.3),
    ("symbols and bitmaps with no copy (L258 / #3978, on #3940's front)", 0.01 * (H["ms"] + FR) / 0.30),
    ("every selector-run boundary free, 14-19% of Huffman (#3976)", 0.19 * H["ms"]),
    ("every run's batch count and end state free, 11-15% of Huffman (#3976 OC)", 0.15 * H["ms"]),
    ("table construction, 8.6% of Huffman (L181: direct compile 4.64x = 40.1%)", 0.086 * H["ms"]),
    ("carried rank packet, MTF front only 0.926 / 0.917 (#3990)", 0.083 * FR),
    ("two-lane Huffman C2L_u32_hlp 0.9156x on Wikidata (L99)", 0.0844 * H["ms"]),
]
for what, v in rows:
    print(f"  {v:5.2f} ms  {what}")
print(f"  largest single ceiling {max(v for _, v in rows):.2f} ms against the bar {BAR}")
