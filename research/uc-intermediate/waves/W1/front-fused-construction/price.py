"""Frozen forecast arithmetic for W1 front-fused-construction (model/MODEL.md prices; x1 ms).

Every input is named with its source. Counts x1 come from the census (census/out/base-x1-all.tsv,
map/open-route.md s11) or are scaled from the TRAIN measurements in this directory (ratios per
strip / per thin run / per row, which are block-size independent).
Run: python3 price.py > price.txt
"""
GHZ = 4.9                      # i9 10T clock used by the prior campaigns (verify-accounting)
NS_CYC = 1 / GHZ
# --- x1 counts ----------------------------------------------------------------------------------
STRIPS = 755_021               # map s10 (cost map); census 755,015 + 6 primary splits
LITERALS = 15_141_602          # = maximal runs r (MODEL s1; one MTF literal starts each run)
THIN_RUNS = 14_386_587         # census/out/base-x1-all.tsv sum(thin_runs)
M = 26_567_581                 # retained rows (census)
BANDS = 827_858                # shipped bands (map s10)
SLOT_LIT = 0.771               # ms x1 per fused slot a literal at the 4-wide bound (prior mtf cell, MODEL s1 31.6 slots)
SLOT_STRIP = SLOT_LIT * STRIPS / LITERALS      # ms x1 per slot a strip
SLOT_THIN = SLOT_LIT * THIN_RUNS / LITERALS    # ms x1 per slot a thin run
MISP_NS = 3.65                 # MODEL s2 branch mispredict
# --- E1 (Callgrind, this directory, TRAIN 117 blocks, 375,526 strip fragments) -----------------------
E1 = dict(arena_ir=48_847_938, arena_bcm=237_420, front_ship_ir=202_714_196, front_ship_bcm=397_244,
          front_fused_ir=250_024_420, front_fused_bcm=639_251, stitch_ir=855_434, stitch_bcm=6_467,
          starts_ir=5_745_203, starts_bcm=13_281, strips=375_526)
s = E1["strips"]
arena_ir_s = E1["arena_ir"] / s
arena_bcm_s = E1["arena_bcm"] / s
fused_add_ir_s = (E1["front_fused_ir"] - E1["front_ship_ir"]) / s
fused_add_bcm_s = (E1["front_fused_bcm"] - E1["front_ship_bcm"]) / s
stitch_ir_s, stitch_bcm_s = E1["stitch_ir"] / s, E1["stitch_bcm"] / s
starts_ir_s, starts_bcm_s = E1["starts_ir"] / s, E1["starts_bcm"] / s


def ms(cyc_per_unit, units):
    return cyc_per_unit * units * NS_CYC / 1e6


def line(name, c, lo, hi):
    print(f"  {name:58s} {c:7.2f}  [{lo:6.2f}, {hi:6.2f}]")


print("E1 per strip (safe code both sides, equal quality):")
print(f"  arena_shipped {arena_ir_s:.1f} Ir, {arena_bcm_s:.3f} Bcm; fused strip-path increment {fused_add_ir_s:.1f} Ir, "
      f"{fused_add_bcm_s:.3f} Bcm; stitch {stitch_ir_s:.2f} Ir {stitch_bcm_s:.4f} Bcm; starts_post {starts_ir_s:.2f} Ir "
      f"{starts_bcm_s:.4f} Bcm")
eq_fused = fused_add_ir_s + stitch_ir_s + starts_ir_s
eq_bcm = fused_add_bcm_s + stitch_bcm_s + starts_bcm_s
print(f"  equal-quality fused total {eq_fused:.1f} Ir / {eq_bcm:.3f} Bcm a strip vs separate {arena_ir_s:.1f} / {arena_bcm_s:.3f}"
      f" -> {eq_fused / arena_ir_s - 1:+.1%} instructions, {eq_bcm / arena_bcm_s - 1:+.1%} mispredicts")
eq_loss = ms((eq_fused - arena_ir_s) / 3.0, STRIPS) + (eq_bcm - arena_bcm_s) * STRIPS * MISP_NS / 1e6
print(f"  equal-quality fusion-specific delta (IPC 3, {MISP_NS} ns a mispredict): {-eq_loss:+.2f} ms x1")

# ---------------------------------------------------------------- FWA ---------------------------------
print("\nBODY FWA (front-written Narrow arena), ms x1: central [lo = pessimistic, hi = optimistic]")
ARENA_MS = 9.8                                  # MODEL s1 stage (STALE before V6b); 11.54 ns/strip x 755,021 = 8.71
arena_cyc = ARENA_MS * 1e6 / STRIPS * GHZ
print(f"  arena stage {ARENA_MS} ms = {arena_cyc:.1f} cycles a strip; E1 arena {arena_ir_s:.1f} Ir/strip -> native IPC ~{arena_ir_s / arena_cyc:.2f}")
# Equal-quality rule: the fused strip path is priced with the SAME code quality as the shipped arena (the harness
# copies rank_nodes_from_edges line for line, both safe Rust, same compiler). Fusion-specific changes only:
# (a) the per-strip uops move into the issue-bound front at the slot price, (b) mispredicts move with them,
# (c) the arena's memory/dependency stall can be hidden by the front's window, (d) residency/stitch/post are new.
nat_ir = fused_add_ir_s - 2 * 3.2982 + stitch_ir_s + starts_ir_s   # native u16 patch stores instead of RMW
CYC_UOP = {"c": 0.25, "lo": 1 / (4 * 0.749), "hi": 0.25}           # frozen slot price; lo at the front's 74.9% retiring
uops = {"c": nat_ir, "lo": nat_ir, "hi": 64.0}                      # hi: hand-scheduled branchless strip path
bcm = {"c": eq_bcm, "lo": eq_bcm, "hi": 0.10}
res = {"c": 1.0, "lo": 2.5, "hi": 0.3}                              # arena read from L3 at elimination (front evicts L2)
rem_ms = {"c": ARENA_MS, "lo": 8.71, "hi": ARENA_MS}
tot = {}
for k in ("c", "lo", "hi"):
    add_issue = ms(uops[k] * CYC_UOP[k], STRIPS)
    add_mis = bcm[k] * STRIPS * MISP_NS / 1e6
    tot[k] = (rem_ms[k], add_issue, add_mis, res[k])
line("removed: arena stage (incl. strips memcpy and read-back)", tot["c"][0], tot["lo"][0], tot["hi"][0])
line(f"added: fused strip path + stitch + ret_start post ({nat_ir:.0f} [{nat_ir:.0f}, 64] uops/strip)", tot["c"][1], tot["lo"][1], tot["hi"][1])
line(f"added: mispredicts that move with it ({eq_bcm:.3f} [{eq_bcm:.3f}, 0.10] a strip)", tot["c"][2], tot["lo"][2], tot["hi"][2])
line("added: arena residency at elimination (front's queue stores evict L2)", tot["c"][3], tot["lo"][3], tot["hi"][3])
FWA = {k: v[0] - v[1] - v[2] - v[3] for k, v in tot.items()}
line("NET FWA vs shipped", FWA["c"], FWA["lo"], FWA["hi"])
# fusion-attributable hi: the 64-uop branchless path is constructor tuning a separate arena can take too; what only
# fusion gives is the hidden memory/dependency stall of the separate pass (arena cycles - issue floor - mispredicts)
hidden = ms(arena_cyc - nat_ir * 0.25 - eq_bcm * MISP_NS * GHZ, STRIPS)
line("  fusion-attributable (hidden stall of the separate pass - residency)", FWA["c"], FWA["lo"], hidden - res["hi"])
need = (ARENA_MS - 9.80) * 1e6 / STRIPS * GHZ
print(f"  fused node creation the prior R2 check needed: <= 5.3 cycles/strip; equal-quality measured here: "
      f"{nat_ir:.0f} uops = {nat_ir * 0.25:.1f} cycles/strip at the 4-wide floor")

# ---------------------------------------------------------------- DQ8 ---------------------------------
print("\nBODY DQ8 (u8-delta byte queues written by the front), ms x1")
ESC_RUN = 0.0373                                # escapes per Q-run start (thinq_train: 268,984 / 7,211,278)
ESC_THIN = 268_984 / 7_257_386                 # escapes per thin run (thinq_train / early_links_train)
front_branchless = 7 * SLOT_THIN                # packed per-byte (cursor, last rank) u64: extract, sub, cmp, insert x2, pack; escape record x2
front_branchy = 5 * SLOT_THIN + ESC_THIN * THIN_RUNS * MISP_NS / 1e6
front = (min(front_branchless, front_branchy), 8 * SLOT_THIN / (4 * 0.749) * 4, 4 * SLOT_THIN)
print(f"  front: branchless +7 uops/thin run {front_branchless:.2f}; branchy +5 uops + escape mispredicts {front_branchy:.2f}")
k_terms = {
    "front d8 emission (min of branchless/branchy) [+6 uops]": front,
    "wiring decode: +1 uop a row (prefix sum) at IPC 3 [1.8], partly hidden in backend stall [0.5]": (1.2, ms(1 / 3.0, M), 0.5),
    "wiring escape correction (2.06% of entries)": (0.9, 1.9, 0.45),
}
k_rem = {"OutQ16 partial cliff credit (CPU ~3 cycles a line)": (0.30, 0.10, 0.50), "half the chunk-end events": (0.08, 0.05, 0.10)}
tot = {"c": 0.0, "lo": 0.0, "hi": 0.0}
for name, (c, lo, hi) in k_rem.items():
    line("removed: " + name, c, lo, hi)
    tot["c"] += c; tot["lo"] += lo; tot["hi"] += hi
for name, (c, lo, hi) in k_terms.items():
    line("added: " + name, c, lo, hi)
    tot["c"] -= c; tot["lo"] -= lo; tot["hi"] -= hi
line("NET DQ8 (k-order wiring, shipped order)", tot["c"], tot["lo"], tot["hi"])
DQ8K = dict(tot)
# dst-order variant (prior W1 DBands, rescued only by the queue size)
d_rem = {"wiring backend excess removed (prior W1: 3.81 realistic [1.91, 7.63 ceiling])": (0.5 * 7.63, 0.25 * 7.63, 7.63),
         "OutQ16 partial cliff credit": (0.30, 0.10, 0.50)}
d_add = {"W1 non-queue terms (top pass, byte lookup a node, seek, AA bucket)": ((1.71 + 4.37) / 2, 4.37, 1.71),
         "random queue window access, L2 (1.5-2 lines x 1.33 ns a band)": (BANDS * 1.75 * 1.33 / 1e6, BANDS * 2 * 1.33 / 1e6, BANDS * 1.5 * 1.33 / 1e6),
         "prefix decode from the window start + escape probes a band": (2.5, BANDS * (1 + 1.3 * 3) / 1e6, 1.0),
         "front: window bases (W=128)": (0.73, 2 * SLOT_THIN, 0.5),
         "front d8 emission": front,
         "in-band sequential decode +1 uop a row": (1.2, ms(1 / 3.0, M), 0.5)}
tot = {"c": 0.0, "lo": 0.0, "hi": 0.0}
for name, (c, lo, hi) in d_rem.items():
    line("removed: " + name, c, lo, hi)
    tot["c"] += c; tot["lo"] += lo; tot["hi"] += hi
for name, (c, lo, hi) in d_add.items():
    line("added: " + name, c, lo, hi)
    tot["c"] -= c; tot["lo"] -= lo; tot["hi"] -= hi
line("NET DQ8-D (dst-order DBands on the compact queue)", tot["c"], tot["lo"], tot["hi"])
DQ8D = dict(tot)

# ---------------------------------------------------------------- bounds -------------------------------
print("\nKILLED SKETCH EL (early literal links; needs C before the front)")
prepass = (20 * SLOT_LIT, 25.62 * SLOT_LIT, 20 * SLOT_LIT)
push = (11 * SLOT_THIN, 13 * SLOT_THIN, 9 * SLOT_THIN)
gain_hi = 0.3893 * (20.42 + 12.0)
gain_c = 0.3893 * (20.42 + 10.0) * 0.7
line("gain <= 38.93% of links out of queue+wiring (20.42 + 8-12 queue)", gain_c, 0.3893 * (20.42 + 8) * 0.5, gain_hi)
line("cost: count pre-pass (MTF re-decode, >= 20 [25.62] slots a literal)", *prepass)
line("cost: push test per thin run (retained bitvector + rank, 11 uops)", *push)
line("NET EL", gain_c - prepass[0] - push[0], 0.3893 * 28.42 * 0.5 - prepass[1] - push[1], gain_hi - prepass[2] - push[2])

print("\nKILLED SKETCH CIE (elimination of block i-1 co-issued into the front of block i)")
TF, TE = (42, 40, 44), (21.4, 18.2, 24.6)       # MODEL s1 front (~40-44), eliminate 18.2-24.6
idle_f, idle_e = 0.111 + 0.030, 0.189 + 0.032   # v0.5.33 10t_direct TMA: mtf_rle2 BE+FE, induction BE+FE
fill = (0.5, 0.25, 1.0)
cie = []
for i in range(3):
    ceil_ = idle_f * TF[i if i != 1 else 1] + idle_e * TE[i]
    swaps = (2.45, 2.7, 2.2)[i]                 # 16-20 uops a step re-homing 8-10 registers (FJ1-check basis)
    guard = (1.15, 1.54, 0.77)[i]               # 1-2 uops a literal step dispatch
    scratch = (2.2, 2.2, 2.2)[i]                # +0.5 MiB/worker live: second tape + previous arena
    cie.append(ceil_ * fill[i] - swaps - guard - scratch)
    print(f"  [{('c', 'lo', 'hi')[i]}] idle-slot ceiling {ceil_:.2f} x fill {fill[i]} - swaps {swaps} - guard {guard} - scratch {scratch} = {cie[-1]:.2f}")
print("  traffic: +0.5 MiB per block refetched and written back: +%.2f B/B" % (0.5 * 2**20 * 932 * 2 / 838_800_784))

print("\nSUMMARY (central [lo, hi]) ms x1; bar 9.80; gap 108.8-130.1")
for name, t in (("FWA", FWA), ("DQ8 k-order", DQ8K), ("DQ8-D dst-order", DQ8D)):
    print(f"  {name:18s} {t['c']:6.2f} [{t['lo']:6.2f}, {t['hi']:6.2f}]  gap share {t['c'] / 130.1:.1%}-{t['c'] / 108.8:.1%}")
print(f"  {'CIE (bound)':18s} {cie[0]:6.2f} [{cie[1]:6.2f}, {cie[2]:6.2f}]")
