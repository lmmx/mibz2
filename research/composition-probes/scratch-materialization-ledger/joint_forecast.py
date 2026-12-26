#!/usr/bin/env python3
"""Compute calibrated ten-worker L3-cliff & physical-traffic forecasts,
uncertainty intervals, and overlap with b2v9 (PR #4106) and stage-pools-v2 / 2 KiB frame pool.
All anchors cite #4114 (PR #4104 readback) and fresh-output-pay-once/TRAFFIC.md.
"""
import json, sys

# Anchors (observed on i9-10900K, v0.5.38 / a60552ac, #4114)
WALL_X4_MS = 127.09          # master a60552ac, 10T, fresh output, 96 paired rounds
WALL_X1_MS = 36.46           # 48 paired rounds
WALL_DISTINCT_MS = 631.2     # 3,532 distinct blocks, 24 paired rounds
DRAM_R_X4_GB = 1.414         # 24 rounds
DRAM_W_X4_GB = 1.840         # 24 rounds
DRAM_TOT_X4_GB = 3.254
GHZ = 4.89                   # replay/README.md effective all-core clock
CORE_CYC_PER_WALL_MS = 10 * GHZ * 1e6  # 48.9M core-cycles across 10 workers per 1 ms wall

# Measured line & fill prices (TRAFFIC.md, #4104 A2 less base)
CYC_READ_LOW, CYC_READ_MID, CYC_READ_HIGH = 10.0, 22.0, 33.0
CYC_FILL_LOW, CYC_FILL_MID, CYC_FILL_HIGH = 6.0, 13.0, 21.0
# Exchange rate from replay/README.md: 64 KiB less live scratch/worker ~ 630 lines/blk (~0.2-0.4 ms x4)
LINES_PER_64K_PER_WORKER = 630.0
# Live Program count from stage-pools-v2.txt (real file incl. short blocks at 10T):
#   file order: 14.2 mean (21 max); shuffled s1/s2: 17.5-19.1 mean (38-41 max)
LIVE_PROG_LOW, LIVE_PROG_MID, LIVE_PROG_HIGH = 1.05, 1.42, 1.91  # per worker

rows = [json.loads(l) for l in open(sys.argv[1])]
wk = [r for r in rows if r["corpus"] == "wikidata" and r["route"] == "program"]
c00 = [r for r in rows if r["corpus"] == "c00" and r["route"] == "program"]
assert len(wk) == 233 and len(c00) == 342

def mean(xs, k):
    return sum(r[k] for r in xs) / len(xs)

print("=== CENSUS MEANS (per Open block) ===")
for name, rs in [("wikidata(233)", wk), ("c00(342)", c00)]:
    print(f"{name}:")
    print(f"  tape: alloc={mean(rs,'scratch_len')/1024:.1f}KB used={mean(rs,'num_pages')*0.5:.1f}KB u16={mean(rs,'tape_u16')/1024:.1f}KB m32h8={mean(rs,'tape_mask32_hi8')/1024:.1f}KB m32n4={mean(rs,'tape_mask32_nib4_eff')/1024:.1f}KB uleb={mean(rs,'tape_uleb128')/1024:.1f}KB")
    print(f"  dict: D0={mean(rs,'d0_bytes')/1024:.2f}KB (L0={mean(rs,'d0_live_lines'):.0f})  D1={mean(rs,'d1_bytes')/1024:.2f}KB (L1={mean(rs,'d1_live_lines'):.0f})  D2={mean(rs,'d2_bytes')/1024:.2f}KB (L2={mean(rs,'d2_live_lines'):.0f})  D5={mean(rs,'d5_bytes')/1024:.2f}KB (L5={mean(rs,'d5_live_lines'):.0f})")
    print(f"  strips: S0={mean(rs,'ns')*12/1024:.2f}KB  S1(8B)={mean(rs,'ns')*8/1024:.2f}KB (fit 100.00%)")
    print(f"  outq: used={mean(rs,'outq_chunks')*2:.1f}KB  tail_waste={mean(rs,'outq_tail_waste')/1024:.1f}KB")

# Forecast D5_16 on Wikidata x4 (932 Open blocks)
d5_saved_kb_wk = (mean(wk, "d0_bytes") - mean(wk, "d5_bytes")) / 1024.0
d5_saved_lines_wk = mean(wk, "d0_live_lines") - mean(wk, "d5_live_lines")
d5_saved_kb_c00 = (mean(c00, "d0_bytes") - mean(c00, "d5_bytes")) / 1024.0
d5_saved_lines_c00 = mean(c00, "d0_live_lines") - mean(c00, "d5_live_lines")

# Direct DRAM traffic delta if D5_16 dict stays colder / smaller (read lines saved on 932 Open blocks)
x4_blks = 932
dist_blks = 3532 * (342 / 436)  # est Open blocks in 3,532 distinct

print("\n=== D5_16 FORECAST (Wikidata x4 = 932 Open blocks, 10T, i9-10900K) ===")
# 1. Direct live read-line saving (upper bound if every saved line misses L3, lower if most stay in L3!)
#    Note: replay/README.md exchange rate = 630 refetched lines/blk per 64 KiB/worker saved.
for label, lp in [("1.05 prog/worker (steady)", LIVE_PROG_LOW), ("1.42 prog/worker (real file)", LIVE_PROG_MID), ("1.91 prog/worker (shuffled)", LIVE_PROG_HIGH)]:
    kb_w = d5_saved_kb_wk * lp
    refetch_saved_blk = (kb_w / 64.0) * LINES_PER_64K_PER_WORKER
    tot_lines = refetch_saved_blk * x4_blks
    ms_lo = tot_lines * CYC_READ_LOW / CORE_CYC_PER_WALL_MS
    ms_md = tot_lines * CYC_READ_MID / CORE_CYC_PER_WALL_MS
    ms_hi = tot_lines * CYC_READ_HIGH / CORE_CYC_PER_WALL_MS
    print(f"  L3-cliff [{label}]: -{kb_w:.1f} KiB/worker -> -{refetch_saved_blk:.0f} lines/blk ({tot_lines*64/1e6:.1f} MB x4) -> +{ms_lo:.2f} / +{ms_md:.2f} / +{ms_hi:.2f} ms")

# 2. Direct per-block dict line reduction (all 932 Open blocks, if read+written from DRAM):
d5_mb_x4_r = d5_saved_lines_wk * x4_blks * 64 / 1e6
d5_mb_dist_r = d5_saved_lines_c00 * dist_blks * 64 / 1e6
print(f"  Direct live-read delta (if 100% cold): x4 -{d5_mb_x4_r:.1f} MB ({d5_saved_lines_wk*x4_blks/1e3:.0f}k lines), distinct -{d5_mb_dist_r:.1f} MB ({d5_saved_lines_c00*dist_blks/1e3:.0f}k lines)")

# 3. Callgrind CPU delta from cg_screen3 (pure-ptr d5p vs d0p, 233 blks -> x4 = *4):
#    wk: Ir -10.74M, D1mr -512k, DLmr -52.6k, Bcm +200k
#    c00: Ir -6.16M, D1mr -1,199k, DLmr -138.9k, Bcm +281k
wk_ir_x4 = -10.74e6 * 4
wk_bcm_x4 = +200e3 * 4
wk_d1_x4 = -512e3 * 4
wk_dl_x4 = -52.6e3 * 4
# Proxy net cycles at 10-33 cyc/DLm, 3 cyc/D1m, 14 cyc/Bcm, Ir/4:
for dl_c in [10, 22, 33]:
    cyc = wk_ir_x4 / 4 + wk_d1_x4 * 3 + wk_dl_x4 * dl_c + wk_bcm_x4 * 14
    print(f"  D5_16 spell CPU+cache proxy (x4, {dl_c} cyc/DLm): {cyc/1e6:+.1f}M core-cycles = {-cyc/CORE_CYC_PER_WALL_MS:+.2f} ms wall saved")
print(f"  Note: at zero-copy seal_d5, Plan also avoids writing 17 B/word (63.4 -> 46.6 KB = -16.8 KB/blk = -{16.8*1024*x4_blks/1e6:.1f} MB writes x4!).")

# 4. Also print T1_16 / T1_32 / T2 / S1 ceilings (showing why T1/T2 STOP on current CPU cost!)
print("\n=== T1_16 / T2 / S1 CEILINGS (Wikidata x4 = 932 Open blocks) ===")
for name, saved_kb, w_lines, r_lines, added_ir_233, added_bcm_233 in [
    ("T1_32 (m32h8, LUT)", (mean(wk,"tape_u16")-mean(wk,"tape_mask32_hi8"))/1024, 281e3, 291e3, 32.9e6+36.3e6, 127e3+169e3),
    ("T1_16 (m16h8, LUT)", (mean(wk,"tape_u16")-mean(wk,"tape_mask16_hi8"))/1024, 282e3, 291e3, 42.6e6+36.3e6, 35e3+169e3),
    ("T2_32 (m32n4, LUT)", (mean(wk,"tape_u16")-mean(wk,"tape_mask32_nib4_eff"))/1024, 324e3, 330e3, 68.1e6+40e6, 1255e3+200e3),
    ("S1 (Strip8, 12->8B)", mean(wk,"ns")*4/1024, 197*233, 197*233, 2.0e6, 0),
]:
    saved_cyc_mid = (r_lines * 22 + w_lines * 12)
    saved_cyc_hi = (r_lines + w_lines) * 33
    cost_cyc = added_ir_233 / 4 + added_bcm_233 * 14
    print(f"  {name:20s}: -{saved_kb:5.1f}KB/blk | saved={saved_cyc_mid/1e6:5.1f}M (hi {saved_cyc_hi/1e6:5.1f}M) cyc/233 | cost={cost_cyc/1e6:5.1f}M cyc/233 | NET={(saved_cyc_mid-cost_cyc)/1e6:+5.1f}M ({'VIABLE' if saved_cyc_mid > cost_cyc else 'STOP'})")
