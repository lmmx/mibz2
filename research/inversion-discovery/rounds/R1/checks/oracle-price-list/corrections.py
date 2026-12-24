#!/usr/bin/env python3
"""Corrected price of row 1 (LZ77 oracle, Runs -> Output) from the checker's independent counts.
Reads out/compare_all.json, out/windows.json, out/branch_sim_totals.json. -> out/corrections.json
Prices: i9-prices.json atlas_primitives 10T (map/prices.md s4); budgets/caps: map/prices (holes.json,
price_body.out). Items without a measured primitive are labelled ESTIMATE with a range."""
import json, os
HERE = os.path.dirname(os.path.abspath(__file__))
A = json.load(open(os.path.join(HERE, 'out', 'compare_all.json')))
Wd = json.load(open(os.path.join(HERE, 'out', 'windows.json')))
S = json.load(open(os.path.join(HERE, 'out', 'branch_sim_totals.json')))
G = json.load(open(os.path.join(HERE, 'out', 'branch_sim_guard_overlap.json')))  # guard = d < l (exact)
n, r, rec, z = 209_697_662, 15_141_602, 16_320_934, A['z']
OUT_B = 209_691_304
K_copies = Wd['windows']['L1=32K,L2=256K']['K_copies_ms']           # 19.422 = candidate's K_class copies
K_lit = A['literals'] * 0.52 / 1e6
settle_pf_split = 0.24 * 60.427 + 0.134 + 0.025                    # candidate (model split of spell_settle)
settle_pf_prim = 0.095 * n / 1e6 + 0.134 + 0.025                   # settle_l1_byte 10T, i9p:5220 (measured)
ft = 41.34                                                          # direct first touch floor
settle_di_cand = 3.628 + 12.752 + ft                                # candidate: direct rle1 + crc stage prices
settle_di_sep = 0.25 * n / 1e6 + 0.0608 * n / 1e6 + ft              # truly separate passes: rle1_unfused 0.25, crc 0.0608
settle_di_fused = settle_pf_prim + ft                               # L1-tile fused settle on direct
charged_miss = S['n17_64'] + S['n_gt64']
corr = {
    'settle_primitive (settle_l1_byte 0.095 ns/B vs 0.24 x spell_settle split 0.069)': (settle_pf_prim - settle_pf_split, 0.0, settle_pf_prim - settle_pf_split),
    'cache windows (T window in L1 16 KiB / L2 128 KiB; range 24K/192K .. 8K/64K)': (Wd['windows']['L1=16K,L2=128K']['delta_ms'], Wd['windows']['L1=24K,L2=192K']['delta_ms'], Wd['windows']['L1=8K,L2=64K']['delta_ms']),
    'branch mispredicts beyond the charged 1 per >16 B phrase (proxy: D1 gshare, guard d<l; low D3 net of le64 price; high D1 bimodal, guard d<width)': (G['D1g_excess_ms'], G['D3g_excess_ms'] + (S['n_le16'] * 0.5 + S['n17_32'] * 0.3) / 1e6, (S['D1_bimodal'] - charged_miss) * 3.65 / 1e6),
    'store-forwarding stalls (ESTIMATE ~3 ns: d<64 central, d<16 low, d<1024 high)': (A['d_lt64'] * 3.0 / 1e6, A['d_lt16'] * 3.0 / 1e6, A['d_lt1024'] * 3.0 / 1e6),
    'T block-buffer writeback L1->L2->L3, n bytes (ESTIMATE 0.01 ns/B; 0.005 .. chunk32 0.017)': (n * 0.01 / 1e6, n * 0.005 / 1e6, n * 0.017 / 1e6),
    'overlap pattern fills d<l (repeat_ssse3 0.0251/B + 1 mispredict)': ((A['bytes_overlap'] * 0.0251 + A['overlap_d_lt_l'] * 3.65) / 1e6,) * 3,
}
tot = [sum(v[k] for v in corr.values()) for k in range(3)]
base_pf = K_copies + K_lit + settle_pf_split
base_di = K_copies + K_lit + settle_di_cand
res = dict(counts=dict(n=n, r=r, mtf_records=rec, z=z), base=dict(K_pf=round(base_pf, 3), K_di=round(base_di, 3)),
           corrections_ms_central_low_high={k: [round(x, 3) for x in v] for k, v in corr.items()},
           total_correction_pf=[round(x, 2) for x in tot])
for lab, dk in (('central', 0), ('low', 1), ('high', 2)):
    Kp = base_pf + tot[dk]
    nonsettle = tot[dk] - corr['settle_primitive (settle_l1_byte 0.095 ns/B vs 0.24 x spell_settle split 0.069)'][dk]
    Kd_fused = K_copies + K_lit + (settle_di_fused if dk != 1 else settle_pf_split + ft) + nonsettle
    Kd_sep = K_copies + K_lit + settle_di_sep + nonsettle
    o = dict(K_pf=round(Kp, 2), V_pf=round(188.90 - Kp, 2), A_max_pf=round(180.85 - Kp, 2),
             A_max_pf_ns_per_run=round((180.85 - Kp) * 1e6 / r, 3), A_max_pf_ns_per_record=round((180.85 - Kp) * 1e6 / rec, 3),
             A_max_pf_ns_per_phrase=round((180.85 - Kp) * 1e6 / z, 2), A_10_pf=round(119.16 - Kp, 2),
             A_10_pf_ns_per_run=round((119.16 - Kp) * 1e6 / r, 3),
             A_max_pf_with_overlap_haircut=round(188.90 - 8.05 / (1 - 0.1641) - Kp, 2),
             K_di_fused_settle=round(Kd_fused, 2), A_max_di_fused=round(260.99 - Kd_fused, 2), A_10_di_fused=round(90.72 - Kd_fused, 2),
             K_di_separate_passes=round(Kd_sep, 2), A_max_di_separate=round(260.99 - Kd_sep, 2), A_10_di_separate=round(90.72 - Kd_sep, 2))
    res[lab] = o
res['direct_settle'] = dict(candidate=round(settle_di_cand, 2), separate_rle1_crc_passes=round(settle_di_sep, 2),
                            fused_l1_tiles_primitive=round(settle_di_fused, 2), fused_l1_tiles_split=round(settle_pf_split + ft, 2))
# LZSS-lambda as an F1 representation: copies >= lambda + literal runs; one extra type-branch mispredict per literal run
lz = {}
for lam, v in Wd['lzss'].items():
    Kc = v['K_total_ms'] + v['lit_runs'] * 3.65 / 1e6
    lz[lam] = dict(records=v['records'], copies=v['copies'], lit_runs=v['lit_runs'], lit_bytes=v['lit_bytes'],
                   K_copies_incl_type_miss=round(Kc, 2), delta_vs_lz77_copies=round(Kc - K_copies, 2),
                   A_max_pf_cand_prices=round(180.85 - (Kc + K_lit * 0 + settle_pf_split), 2),
                   A_max_ns_per_record=round((180.85 - (Kc + settle_pf_split)) * 1e6 / v['records'], 1))
res['lzss'] = lz
json.dump(res, open(os.path.join(HERE, 'out', 'corrections.json'), 'w'), indent=1)
print(json.dumps(res, indent=1))
