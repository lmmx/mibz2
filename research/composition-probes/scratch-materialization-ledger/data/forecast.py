"""Calibrated whole-call forecast (wikidata-x4, 10T, fresh output, 932 Open blocks)
and distinct-c00 sensitivity (per-block scaled to 932 Open blocks).

Anchors (verbatim from #4114 / 54b17ed5 TRAFFIC.md, model/price.py, arena-replay.txt):
  - i9 v0.5.38 fresh x4 10T wall: 125.77 ms (125.77-127.09 ms)
  - 1 ms wall at 10T (4.89 GHz) = 48.9M core cycles = 52,468 cycles/Open-block (932 Open)
  - DRAM line saved net of L3 hit (A2 #4114): 22 [12, 32] cycles/line (TRAFFIC.md range: 10-33)
  - 1,000 DRAM lines/blk = 0.420 ms [0.229, 0.610] (10-33 range: [0.191, 0.629])
  - First-touch + serial free (model/price.py): ~0.130 ms [0.110, 0.160] per 1,000 pages
  - Instruction cost: 1 / IPC cycles per Ir, IPC in [2.5, 3.5] (centre 3.0), overlap discount 0.5-1.0
  - Branch mispred cost (Raptor Cove P-core): 12 [8, 18] cycles per Callgrind Bcm delta
  - Random-victim L3 DRAM lines/blk (arena-replay.txt):
      ship   = 19,774 lines/blk
      v2     = 16,449 lines/blk (-3,325)
      arena  = 12,088 lines/blk (-7,686 vs ship; -4,361 vs v2; unit 6 tape=1,945, rem=2,884)
      arenaS = 10,318 lines/blk (-9,456 vs ship; unit 6 tape=1,755, unit 7 dict=771)

Note: Callgrind counts are deterministic 1T on wikidata (233 Open) and distinct-c00 (342 Open).
We NEVER sum overlapping DRAM savings linearly with frame-pool/arenaS savings; instead we report
standalone vs stacked-with-2KiB-arena ranges explicitly.
"""

N_OPEN = 932
CYC_PER_MS_BLK = 48.9e6 / N_OPEN  # 52,467.8 cycles/block per 1 ms wall

# Empirical prices: (lo, mid, hi)
P_LINE = (12.0, 22.0, 32.0)       # cycles / DRAM line saved (net of L3 hit)
P_FAULT_MS_PER_1K = (0.11, 0.13, 0.16)  # ms / 1,000 pages saved (touch + serial free)
P_CYC_PER_IR = (0.20, 0.33, 0.45) # cycles / Ir (IPC ~2.2-3.5 with stall overlap)
P_CYC_PER_BCM = (8.0, 12.0, 18.0) # cycles / Callgrind Bcm delta

def wall_ms_components(dram_lines_saved, faults_saved_x4, dir_per_blk, dbcm_per_blk):
    # Negative = faster (saved wall ms), Positive = slower (added wall ms)
    dram = tuple(-dram_lines_saved * p / CYC_PER_MS_BLK for p in P_LINE)          # (best, mid, worst) -> sort!
    flt  = tuple(-faults_saved_x4 / 1000.0 * p for p in P_FAULT_MS_PER_1K)
    ir   = tuple(dir_per_blk * p / CYC_PER_MS_BLK for p in P_CYC_PER_IR)
    bcm  = tuple(dbcm_per_blk * p / CYC_PER_MS_BLK for p in P_CYC_PER_BCM)
    # Conservative interval: sum of lo (most favourable) and hi (most adversarial)
    lo = min(dram) + min(flt) + min(ir) + min(bcm)
    mid = dram[1] + flt[1] + ir[1] + bcm[1]
    hi = max(dram) + max(flt) + max(ir) + max(bcm)
    return dram, flt, ir, bcm, (lo, mid, hi)

def fmt_rng(t):
    return f"{t[1]:+6.2f} [{min(t):+6.2f}, {max(t):+6.2f}] ms"

# Per-block Callgrind deltas (wikidata, 233 Open)
arms = [
    # (name, dram_lines_saved_solo, dram_lines_saved_on_arena, faults_x4_saved, dIr/blk, dBcm/blk, notes)
    (
        "P1_b2 (dm1k dedup, INLINE=16)",
        # emit dict lines saved = 166.1 (17.6% of 944.2). On random-victim, dict DRAM=771-1,000 lines/blk
        # (arenaS unit 7=771, ship slightly higher ~900-1,100) + tiny eviction-relief (not double-counted).
        # Direct dict DRAM lines saved: ~17.6% * 950 = 167 solo (plus 2nd-order eviction ~150-300 from -583 KiB live
        # across 53 copies & -1.51 MiB RSS); conservative direct+modest = 300 solo, 160 on arena.
        300, 160,
        351,           # measured zero-overlap median minflt saved on wikidata-x4 (220778 -> 220427)
        (3061705584 - 3043697217) / 233,   # +77,289 Ir/blk
        (11641274 - 11517237) / 233,       # +532 Bcm/blk
        "STOP (CPU ceiling vs dict share; -1.51 MiB RSS)",
    ),
    (
        "P1_b2 + b3_strip (8B, no lits)",
        # emit dict lines saved = 250.4 (26.5% of 944.2); direct+modest = 450 solo, 250 on arena
        450, 250,
        683,           # measured zero-overlap median minflt saved on wikidata-x4 (220778 -> 220095)
        (3059485344 - 3043697217) / 233,   # +67,760 Ir/blk
        (17369696 - 11517237) / 233,       # +25,118 Bcm/blk
        "STOP (if c<256 Bcm ceiling)",
    ),
    (
        "P1_b2 + b3_lit8 (8B, keep lits)",
        # emit dict lines saved ~222 (~23.5% of 944.2); direct+modest = 400 solo, 220 on arena
        400, 220,
        574,           # single-run wikidata-x4 delta (220778 - 220204)
        (3109152467 - 3043697217) / 233,   # +280,924 Ir/blk
        (13169620 - 11517237) / 233,       # +7,092 Bcm/blk
        "STOP (9..16B spill -> bl64 Bcm/Ir ceiling)",
    ),
    (
        "P2_t1_fast_v2 (T1_mask16, 16-code)",
        # tape active bytes -30.8% (253.5->175.4 KiB); 2KiB frames -21.1% (166.5->131.4).
        # On random-victim, unit 6 tape DRAM = 1,945 (arena) to ~2,500 (ship); -21..31% -> ~410-750 lines/blk
        600, 410,
        111,           # measured median minflt saved (220778 -> 220667; resize still max_pages*512!)
        (3047228237 - 3043697217) / 233,   # +15,155 Ir/blk
        (13802558 - 11517237) / 233,       # +9,808 Bcm/blk
        "STOP (while mask!=0 Bcm ceiling; needs mask64/i9 TAGE)",
    ),
    (
        "P3_clean (D1 rank.map + D2 cuts + D3 mtf)",
        180, 120,
        24,
        (3050921399 - 3043697217) / 233,   # +31,005 Ir/blk (down from +42,710 in P3_red)
        (11349140 - 11517237) / 233,       # -721 Bcm/blk
        "SURVIVOR #1 (0 unsafe, 0 b2v9 conflict)",
    ),
    (
        "P3_red (D1 ext_strips + D2 cuts + D3 mtf)",
        # Eliminates 38.9 KiB r.strips->o.edges copy (608 lines copied per blk -> ~150-300 DRAM lines/blk)
        # + stops zeroing ~12.8 KiB unused cuts (~0-50 DRAM lines); conservative 180 solo, 120 on arena.
        180, 120,
        24,            # measured median minflt saved on wikidata-x4 (220778 -> 220754; within scatter)
        (3053648712 - 3043697217) / 233,   # +42,710 Ir/blk (-38.7k memcpy, +81.4k construct_ranks layout)
        (11336787 - 11517237) / 233,       # -774 Bcm/blk
        "SUPERSEDED by P3_clean",
    ),
]

print("=== Whole-Call Forecast: wikidata-x4, 10T, fresh (base = 125.77 ms, 932 Open blocks) ===")
print("Sign convention: NEGATIVE ms = FASTER (saved), POSITIVE ms = SLOWER.\n")
for name, d_solo, d_arena, flt, dir_b, dbcm_b, status in arms:
    dram, flt_c, ir_c, bcm_c, tot = wall_ms_components(d_solo, flt, dir_b, dbcm_b)
    dram_a, _, _, _, tot_a = wall_ms_components(d_arena, flt, dir_b, dbcm_b)
    print(f"{name}  [{status}]")
    print(f"  dIr/blk={dir_b:+9,.0f}  dBcm/blk={dbcm_b:+7,.0f}  minflt_saved={flt}")
    print(f"  solo  : dram={fmt_rng(dram)}  flt={fmt_rng(flt_c)}  ir={fmt_rng(ir_c)}  bcm={fmt_rng(bcm_c)}")
    print(f"          TOTAL solo  = {fmt_rng(tot)}")
    print(f"  +arena: dram={fmt_rng(dram_a)}  TOTAL +arena = {fmt_rng(tot_a)}\n")

# Sensitivity: distinct-c00 (scaled to 932 Open blocks for comparability)
print("=== Sensitivity: distinct-c00 per-block deltas scaled to 932 Open blocks ===")
c00_arms = [
    ("P1_b2 (dm1k dedup, INLINE=16)", 750, 420, 677, (7163737419-7114329835)/342, (23815570-23550957)/342),
    ("P1_b2 + b3_strip",              1100, 600, 535, (7228257406-7114329835)/342, (44292694-23550957)/342),
    ("P2_t1_fast_v2 (T1_mask16)",     900, 600, 173, (7224561787-7114329835)/342, (30369737-23550957)/342),
    ("P3_red (D1+D2+D3)",             180, 120, 1640, (7136011743-7114329835)/342, (23295234-23550957)/342),
]
for name, d_solo, d_arena, flt, dir_b, dbcm_b in c00_arms:
    _, _, _, _, tot = wall_ms_components(d_solo, flt, dir_b, dbcm_b)
    _, _, _, _, tot_a = wall_ms_components(d_arena, flt, dir_b, dbcm_b)
    print(f"  {name:32s} dIr/blk={dir_b:+8,.0f} dBcm/blk={dbcm_b:+7,.0f}  solo={fmt_rng(tot)}  +arena={fmt_rng(tot_a)}")

# Zero-layout-overhead check for P3_red (memcpy alone saved -9.02M Ir = -38.7k Ir/blk!)
print("\n=== P3_red if +81.4k/blk construct_ranks Option<&[u32]> overhead is monomorphized away ===")
_, _, _, _, tot_p3_clean = wall_ms_components(180, 24, -9020605/233, (11336787-11517237)/233)
print(f"  P3_red (monomorphized ext_strips) solo = {fmt_rng(tot_p3_clean)}")

# P1_b2 zero-sum-check: what DRAM lines/blk does P1_b2 need to break even?
be_lo = ((77289 * 0.20) + (532 * 8.0)) / 32.0
be_mid = ((77289 * 0.33) + (532 * 12.0)) / 22.0
be_hi = ((77289 * 0.45) + (532 * 18.0)) / 12.0
print(f"\n=== Constructor-first break-even DRAM lines/blk (wikidata) ===")
for nm, dir_b, dbcm_b in [
    ("P1_b2", 77289, 532),
    ("P1_b2+b3_strip", 67760, 25118),
    ("P1_b2+b3_lit8", 280924, 7092),
    ("P2_t1_fast_v2", 15155, 9808),
    ("P3_red (as built)", 42710, -774),
    ("P3_clean (as built)", 31005, -721),
    ("P3_red (memcpy only, clean)", -38715, -774),
]:
    bl = max(0, ((dir_b * P_CYC_PER_IR[0]) + (dbcm_b * P_CYC_PER_BCM[0])) / P_LINE[2])
    bm = ((dir_b * P_CYC_PER_IR[1]) + (dbcm_b * P_CYC_PER_BCM[1])) / P_LINE[1]
    bh = ((dir_b * P_CYC_PER_IR[2]) + (dbcm_b * P_CYC_PER_BCM[2])) / P_LINE[0]
    print(f"  {nm:28s} break-even = {bm:+7.0f} [{bl:+6.0f}, {bh:+7.0f}] DRAM lines/blk")
