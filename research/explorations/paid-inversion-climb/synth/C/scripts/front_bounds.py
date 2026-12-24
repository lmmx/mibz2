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
print("== lever 1: Huffman and front-ranks in one instruction stream (fusion)")
lookups = SYMS / 2.08
batches = 0.932 * lookups / 4
for ipc_max in (3.3, 3.5, 4.0):
    slack = 29 - 74 / ipc_max                     # cycles a batch the chain leaves to other uops
    print(f"  PRICED batch-chain slack at IPC {ipc_max}: {slack:.1f} cycles x {batches/1e6:.2f}M batches "
          f"= {ms(slack*batches):.2f} ms")
# overhead floor: loop-carried scalars beyond the 15 usable GPRs, one reload + one spill each per
# fused iteration (one batch + ~5 literals); plus one fixed-rate control uop a literal
carried_h, carried_f = 14, 8
excess = carried_h + carried_f - 15
ovh_uops = (2 * excess / 5.08 + 1.0) * LIT
print(f"  overhead floor: {excess} loop-carried GPRs over 15 -> {2*excess/5.08:.2f} uops/literal + 1 control "
      f"= {ovh_uops/1e6:.1f}M uops")
miss_all = H["miss"] + fr_miss
for ipc_max in (3.3, 3.5, 4.0):
    for fr_ms in (FR_LO, FR, FR_HI):
        sep = H["cycles"] + fr_ms * GHZ * 1e6
        fused = (H["insns"] + FR_INSNS + ovh_uops) / ipc_max + miss_all * MISS_CYC
        print(f"  ceiling (all non-mispredict stalls overlap) IPC {ipc_max} front-ranks {fr_ms:4.1f}: "
              f"separate {ms(sep):5.1f} fused >= {ms(fused):5.1f} -> {ms(sep - fused):5.1f} ms")
# realistic: the batch slack at IPC 3.3 plus half the front's own stall, less the overhead at 3.3
fr_stall = FR * GHZ * 1e6 - FR_INSNS / 3.3 - fr_miss * MISS_CYC
real = ms((29 - 74 / 3.3) * batches) + 0.5 * ms(max(fr_stall, 0)) * 0.5 - ms(ovh_uops / 3.3)
print(f"  front-ranks stall outside mispredicts at IPC 3.3: {ms(fr_stall):.1f} ms (UNKNOWN type)")
print(f"  realistic: batch slack {ms((29-74/3.3)*batches):.2f} + 1/4 of the front stall {0.25*ms(fr_stall):.2f} "
      f"- overhead {ms(ovh_uops/3.3):.2f} = {real:.2f} ms")

# ---- lever 2: every mispredict in the joint front removed free ----
print("== lever 2: all mispredicts of the joint front free (PRICED: counts x 3.65 ns)")
print(f"  master: Huffman {H['miss']*MISS_NS/1e6:.2f} + MTF {M['miss']*MISS_NS/1e6:.2f} + Pass 1 "
      f"{P['miss']*MISS_NS/1e6:.2f} = {(H['miss']+M['miss']+P['miss'])*MISS_NS/1e6:.2f} ms")
print(f"  #3940: Huffman {H['miss']*MISS_NS/1e6:.2f} + front-ranks ~{fr_miss*MISS_NS/1e6:.2f} = "
      f"{(H['miss']+fr_miss)*MISS_NS/1e6:.2f} ms (below the bar even free)")

# ---- lever 3: the recorded free-oracle ceilings, converted to x1 ms ----
print("== lever 3: recorded free oracles (VM ratios; each a ceiling, they overlap)")
rows = [
    ("every MTF list move free (L196, #3704 VM; 0.4% on a two-shuffle-port VM)", 0.318 * M["ms"]),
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
