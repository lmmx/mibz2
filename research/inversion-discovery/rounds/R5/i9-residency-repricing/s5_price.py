#!/usr/bin/env python3
"""s5: i9-residency re-pricing of the live CONDITIONAL mechanisms (x1 ms, 233 Open blocks, pf = 10t_par_fused
unless marked). Every price is a cited row (map/prices.md s4/s5 = i9p lines; i9f; principal P9/P10; round files).
Inputs from s1/s3/s4 outputs are restated here as constants (see the md file)."""
# ---- cited prices (10T unless noted) ----
MLP_L1, MLP_L2, MLP_L3 = 0.67, 1.33, 4.45          # rand_hop_mlp_open_l1/l2/l3 i9p:4954-4968 (decomposition of Open's chase)
HOP_L2, HOP_L3 = 3.91, 21.27                        # rand_hop_l2_128k i9p:4912, rand_hop_l3_1m i9p:4919 (10T)
BMISS = 3.65                                        # branch_miss i9p:5146
CP16, CP64, CHUNK = 0.52, 1.02, 0.017               # word_copy_le16 i9p:4975, le64_avx2 i9p:4996-5004, chunk32 i9p:4989
RADIX4 = 2.9                                        # radix_pass_4b i9p:5111-5118
STRIP_FLOOR, ELIM_CONSTRUCT = 7.79, 11.69           # elim_construct floor 10T (i9f) / stage pf (prices.md s3)
GATHER_ROW_1T = 0.951                               # chase_k8_gather (vpgatherdd) per row, physical i9, GDS-mitigated (s5)
CLK10 = 1.0846                                      # 1T->10T clock factor (i9p:5244)
CHASE_PF, CHASE_DI = 1.433, 1.605                   # chase_or_walk stage per visit (prices.md s3)
# ---- counts x1 ----
LOOKUPS_P8 = 12_072_613; LOOKUPS_P10 = 4_961_365; BANDS = 827_858; STRIPS = 755_021; PIECES_BAL = 1_355_411
EVENTS_TOWER = 6_040_140
BUDGET_SB = 39.79; BUDGET_LO = 90.61; BAR = 8.05
OPEN_SB = 47.84                                     # arena + elimination + seal pf (stale)
out = []
def row(*a):
    out.append(a); print(' | '.join(str(x) for x in a))

print('## M1 P8-SIMD (Strips->Bands, budget 39.79 pf)')
fixed_lo = STRIPS * STRIP_FLOOR / 1e6 + PIECES_BAL * RADIX4 / 1e6 + BANDS * (1 * BMISS + 5 * CP16 + CP16) / 1e6 + LOOKUPS_P8 * CHUNK / 1e6
fixed_hi = STRIPS * ELIM_CONSTRUCT / 1e6 + PIECES_BAL * RADIX4 / 1e6 + BANDS * (2 * BMISS + 5 * CP16 + CP64) / 1e6 + LOOKUPS_P8 * CHUNK / 1e6
print(f'fixed parts (pieces table + balance + per-band + word stores): {fixed_lo:.2f} .. {fixed_hi:.2f}')
walks = {
    'A one MLP L2 hop/lookup (P8 allowance)': (MLP_L2, MLP_L2),
    'B VM-realised AVX2 2.82-2.88 (P9.3; no GDS on VM)': (2.82, 2.88),
    'C i9 GDS gathers, 6-7 elem/lookup, 2 in flight': (6 * GATHER_ROW_1T / 2, 7 * GATHER_ROW_1T * CLK10 / 2),
    'D i9 GDS gathers, 6-7 elem/lookup, serial': (6 * GATHER_ROW_1T, 7 * GATHER_ROW_1T * CLK10),
    'E scalar, P9 floor2 16.6-20.6 VM cycles at 4.881 GHz': (16.6 / 4.881, 20.6 / 4.881),
}
for k, (lo, hi) in walks.items():
    w_lo, w_hi = LOOKUPS_P8 * lo / 1e6, LOOKUPS_P8 * hi / 1e6
    t_lo, t_hi = fixed_lo + w_lo, fixed_hi + w_hi
    print(f'  walk {k}: {lo:.2f}-{hi:.2f} ns -> walk {w_lo:.1f}-{w_hi:.1f}, total {t_lo:.1f}-{t_hi:.1f}, margin {BUDGET_SB - t_lo:+.1f} .. {BUDGET_SB - t_hi:+.1f}')
req_lo, req_hi = (BUDGET_SB - fixed_hi) * 1e6 / LOOKUPS_P8, (BUDGET_SB - fixed_lo) * 1e6 / LOOKUPS_P8
print(f'  required all-in walk price for a gather-free kernel: {req_lo:.2f} .. {req_hi:.2f} ns/lookup '
      f'({req_lo*4.881:.1f}-{req_hi*4.881:.1f} cycles at 4.881 GHz)')

print('## M2 P10 prefix reuse (prb scalar; SIMD estimate)')
rnd_reads = (37_547 + 15_542) / 12 * 233            # s3: table lines + capacity excess per block, x233
s_dep, s_mlp = rnd_reads * (HOP_L3 - HOP_L2) / 1e6, rnd_reads * (MLP_L3 - MLP_L2) / 1e6
print(f'random table L2-miss reads x1 {rnd_reads:,.0f}; i9 surcharge MLP {s_mlp:.1f} .. dependent {s_dep:.1f} ms')
pair_lo, pair_hi = 1.32 * OPEN_SB, 1.40 * OPEN_SB    # P10 all-in 1.32-1.40x Open replaced (VM paired; reject-only)
print(f'paired projection {pair_lo:.1f}-{pair_hi:.1f}; + surcharge -> {pair_lo + s_mlp:.1f} .. {pair_hi + s_dep:.1f}; '
      f'margin {BUDGET_SB - pair_lo - s_mlp:+.1f} .. {BUDGET_SB - pair_hi - s_dep:+.1f}')
# SIMD estimate: P10 ~50-55 VM-ms vs Open ~55 VM-ms; replace lookups 2.84 by GDS price
g_lo, g_hi = 6 * GATHER_ROW_1T / 2, 7 * GATHER_ROW_1T * CLK10
d_lo, d_hi = LOOKUPS_P10 * (g_lo - 2.84) / 1e6, LOOKUPS_P10 * (g_hi - 2.84) / 1e6
s_lo, s_hi = (50 + d_lo) / 55 * OPEN_SB, (55 + d_hi) / 55 * OPEN_SB
print(f'SIMD est. on i9 (GDS lookups {g_lo:.2f}-{g_hi:.2f} ns): {s_lo:.1f} .. {s_hi:.1f}; margin {BUDGET_SB - s_lo:+.1f} .. {BUDGET_SB - s_hi:+.1f}')

print('## M3 R2 tower (Strips->Bands)')
risk = 0.293 * EVENTS_TOWER * 0.15 * (MLP_L3 - MLP_L2) / 1e6
print(f'residency risk (61 blocks, 29.3% of events, ~15% L3 if output streams are not bounded): +{risk:.2f} ms')
for name, (lo, hi) in {'candidate Tier B (A1-A4)': (33.86, 33.86), 'check central (C1 fused+C2+C3+C4)': (37.84, 39.34),
                       'check IPC 3.0': (35.8, 37.3), 'check IPC 2.4': (39.1, 40.6), 'check IPC 2.0': (42.3, 43.8)}.items():
    print(f'  {name}: {lo:.2f}-{hi:.2f} (+risk {lo + risk:.2f}-{hi + risk:.2f}); margin {BUDGET_SB - lo - risk:+.2f} .. {BUDGET_SB - hi - risk:+.2f}')
ev_p93 = EVENTS_TOWER * (2.85 - MLP_L2) / 1e6
print(f'  events at the P9.3 VM AVX2 price 2.85 instead of 1.33: +{ev_p93:.2f} -> {33.86 + ev_p93:.2f} / {38.59 + ev_p93:.2f}')

print('## M4 R1 lazy claims (Links->Output, budget 90.61 pf)')
m = 26_567_581; U = 0.262 * m; claims = 0.0074 * m; walked = m - U
twin_f = 0.936
d_tier = U * CHASE_PF * (1 - twin_f) / 1e6
print(f'skipped {U:,.0f}, claims {claims:,.0f}, walked {walked:,.0f}; twin-tier correction -{d_tier:.2f} ms')
for name, mg in {'hot scratch': 5.41, 'DRAM scratch (candidate, 0.0307 wall price)': 2.54}.items():
    print(f'  {name}: margin {mg:.2f} -> {mg - d_tier:.2f}; break-even c_t {(mg - d_tier) * 1e6 / walked:.3f} ns '
          f'({(mg - d_tier) * 1e6 / walked * 4.881:.2f} cycles)')
x4 = 4 * 209_697_662
dram_wall = x4 * (0.062 + 0.0303 + 0.062) / 1e6
print(f'  DRAM scratch wall check x4: scratch write {x4*0.062/1e6:.1f} + read {x4*0.0303/1e6:.1f} + output {x4*0.062/1e6:.1f} '
      f'= {dram_wall:.1f} ms x4 vs Open wall 107.15 and target 83.88 -> bandwidth-bound at {4*209.69/dram_wall*1000/1000:.2f} GB/s-equivalent')
print(f'  as CPU at the 10T column (seq_memcpy_dram_byte 0.3069): {209_697_662*0.3069/1e6:.1f} ms vs the 6.44 charged')
code_net = U * CHASE_PF * twin_f / 1e6 - claims * 37.57 / 1e6
print(f'  code-scratch variant (no spell saving): gross {code_net:.2f} ms, margin {code_net - BAR:+.2f}')

print('## M6 V5-D (direct; A1 free)')
rep_f = 0.900
dv = 4_437_080 * CHASE_DI * (1 - rep_f) / 1e6
dv_pf = 4_437_080 * CHASE_PF * (1 - rep_f) / 1e6
pre = 1_451_034 * ((0.5 * MLP_L2 + 0.5 * MLP_L3 + MLP_L1) - (CHASE_DI + MLP_L1)) / 1e6
print(f'saved-visit tier correction direct -{dv:.2f} (pf -{dv_pf:.2f}); group-order pre-pass surcharge +{pre:.2f}')
for name, mg in {'all-located direct': 1.81, 'UB direct': 2.14, 'all-located pf': -0.46, 'UB pf': -0.03}.items():
    d = dv if 'direct' in name else dv_pf
    print(f'  {name}: {mg:+.2f} -> leader-order {mg - d:+.2f}, group-order {mg - d - pre:+.2f}')

print('## M5 Lyndon C-thin (oracle ceiling, R4 interim curve)')
pts = [(1.43, 15.20), (2.85, 11.26), (5.4, 7.13), (7.9, 4.17)]
def ceil(pc):
    for (a, ca), (b, cb) in zip(pts, pts[1:]):
        if a <= pc <= b:
            return ca + (pc - a) * (cb - ca) / (b - a)
for pc in (MLP_L3, 5.4, 7.9):
    print(f'  PC {pc:.2f}: oracle-selection ceiling {ceil(pc):.2f} ms vs bar {BAR}')

print('## M7 skip-wiring (ThinQ+Bands->Output)')
pre_mid = (0.44 + 4.36) / 2
jside = 9_986_118 * 4 * 0.06 / 1e6 + 21_672_913 * 0.02 / 1e6
tier = [5_980_130 * CHASE_PF * (1 - f) / 1e6 for f in (0.910, 0.887)]
best = 4.91 - (pre_mid - 0.44) - (jside - 0.43)
print(f'pre-pass rows mid {pre_mid:.2f} (vs 0.44); J_side valid reads at L3 stream {jside:.2f} (vs 0.43); tier -{tier[0]:.2f}..-{tier[1]:.2f}')
print(f'  best net +4.91 -> {best:.2f} .. {best - tier[1]:.2f}; margin vs bar {best - BAR:+.2f} .. {best - tier[1] - BAR:+.2f}')

print('## M8 oracle-price-list allowance (Runs->Output)')
r = 15_141_602
for name, A in {'A_max pf 133.70': 133.70, 'A_10 pf 72.01': 72.01}.items():
    per = A * 1e6 / r
    print(f'  {name}: {per:.2f} ns/run = {per/MLP_L3:.2f} L3-MLP accesses, {per/HOP_L3:.2f} dependent L3 hops, '
          f'{per/46.55:.3f} 4-lane DRAM line chases per run')
open_l3 = 0.151 * m * MLP_L3 / 1e6; cons_l3 = 0.113 * 5_824_154 * MLP_L3 / 1e6
print(f'  Open chase L3 tier on the i9: {open_l3:.1f} ms; copy consumer L3 sources: {cons_l3:.1f} ms')
