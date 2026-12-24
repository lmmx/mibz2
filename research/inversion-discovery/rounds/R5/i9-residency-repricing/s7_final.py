#!/usr/bin/env python3
"""s7: final i9 re-pricing ledger (x1 ms, pf/10T rows).  Starts from each mechanism's latest frozen ledger
(R4 simd-realisation FINAL tiers for P8-SIMD / R2 tower / R1 lazy claim; R1 check FINAL for V5-D; R4
lyndon-thin-predictor FINAL for C-thin; R1 literal-streaks for skip-wiring; R1 oracle-price-list check) and adds
only the i9-residency corrections derived in s1-s6.  Prices: i9p rows as cited in map/prices.md s4."""
MLP1, MLP2, MLP3 = 0.67, 1.33, 4.45         # i9p:4954-4968
HOP2, HOP3 = 3.91, 21.27                    # i9p:4912, 4919 (10T)
BM = 3.65                                   # i9p:5146
CH_PF, CH_DI = 1.433, 1.605                 # chase per visit pf / direct (prices.md s7 copies())
m = 26_567_581; n = 209_697_662; BAR, BAR_D = 8.05, 10.58
# s4 tier factors (pooled 8 blocks): twin 0.936, rep64 0.900, lit 0.940, rest 1.071
F_TWIN, F_REP, F_LIT = 0.936, 0.900, 0.940
# s6 residency: K-T W2 L2-miss share 0.0006-0.0056 (C_eff 256/224 KiB); worst pairing 0.0096
L = []
def put(name, budget, base, corr, note):
    lo, hi = base[0] + corr[0], base[1] + corr[1]
    L.append((name, budget, base, corr, (lo, hi), (budget - lo, budget - hi), note))

# 1. P8-SIMD K-T (R4 F/M/R 29.85 / 40.15 / 57.41), residency W2 + optional compulsory table misses
comp = 16 * 1_355_411 / 64 * (MLP3 - MLP2) / 1e6          # every table line missed once, MLP L3 instead of L2
w2 = (11_613_622 * 0.0006 * (MLP3 - MLP2) / 1e6, 11_613_622 * 0.0096 * (MLP3 - MLP2) / 1e6)
print(f'P8 residency: W2 {w2[0]:.2f}..{w2[1]:.2f}, compulsory table lines {comp:.2f}')
for t, v in (('F', 29.85), ('M', 40.15), ('R', 57.41)):
    put(f'P8-SIMD K-T {t}', 39.79, (v, v), (w2[0], w2[1] + comp), 'R4 tier + W2/compulsory')
# 2a. P10 scalar prb: VM paired 1.32-1.40 x 47.84 + exposed dependent table misses (s3: 1,030,811 x1)
rm = 1_030_811
for lab, d in (('MLP', MLP3 - MLP2), ('1T dep', 10.32 - 2.27), ('10T dep', HOP3 - HOP2)):
    print(f'prb exposed-miss surcharge {lab}: {rm * d / 1e6:.2f}')
put('P10 prb scalar', 39.79, (1.32 * 47.84, 1.40 * 47.84), (rm * (MLP3 - MLP2) / 1e6, rm * (HOP3 - HOP2) / 1e6), 'paired x Open + exposed misses')
# 2b. P10-SIMD on K-T lanes (s6 composition) + drain fix (M x1.052) + seeds for serial component starts
OWN, BANDS = 4_961_365, 827_858
per_band_p8, per_band_p10 = 12_072_613 / BANDS, OWN / BANDS
seeds = {'F': (34_000, 1.33 * 1.016, 0.13), 'M': (99_000, (1.33 + 0.436) * 1.052, 0.37), 'R': (272_000, 1.99 * 1.177, 4.18)}
s6 = {'F': 22.06, 'M': 29.88 + OWN * (1.766 * 0.052) / 1e6, 'R': 42.67}
for t in 'FMR':
    k, s, srch = seeds[t]
    sd = k * (per_band_p8 - per_band_p10) * s / 1e6 + srch
    base = s6[t] + sd
    put(f'P10-SIMD K-T {t}', 39.79, (base, base), (w2[0] * OWN / 11_613_622, w2[1] * OWN / 11_613_622 + comp), f'seeds +{sd:.2f}')
# P10-SIMD with P10.2-realised per-band control (15-20 ns VM x 0.734..0.854 container Open ratio)
for t in 'MR':
    k, s, srch = seeds[t]
    sd = k * (per_band_p8 - per_band_p10) * s / 1e6 + srch
    tier_band = {'M': 8.06, 'R': 10.475}[t]
    lo = s6[t] + sd + BANDS * (15 * 0.734 - tier_band) / 1e6
    hi = s6[t] + sd + BANDS * (20 * 0.854 - tier_band) / 1e6
    put(f'P10-SIMD K-T {t} realised band ctl', 39.79, (lo, hi), (0, comp), 'P10.2 band control 11.0-17.1 ns')
# 3. R2 tower (R4: F 33.86 / M 40.07 / R 46.27), residency +0..0.83 (61 blocks, s5)
for t, v in (('F', 33.86), ('M', 40.07), ('R', 46.27)):
    put(f'R2 tower {t}', 39.79, (v, v), (0.0, 0.83), 'R4 tier + stream residency')
# 4. R1 lazy claims (hot margin 5.41 at c_t=0; R4 c_t tiers 0 / 0.179 / 0.359 over 19,606,875 walked steps)
walked = 19_606_875; tw = 6_960_706 * CH_PF * (1 - F_TWIN) / 1e6
l3x = (0.0, n * (0.0282 - 0.017) / 1e6)                     # L3-resident scratch memcpy: chunk32 .. seq_memcpy_dram 1T
print(f'lazy: twin tier -{tw:.2f}; L3 scratch extra {l3x[0]:.2f}..{l3x[1]:.2f}; derived latency-bound 0.06 ns/B extra {n*(0.06-0.017)/1e6:.2f}')
for t, ct in (('F', 0.0), ('M', 0.179), ('R', 0.359)):
    # express as cost relative to budget: margin = 5.41 - tw - l3x - ct*walked
    c = walked * ct / 1e6
    L.append((f'R1 lazy claims {t} (L3 scratch)', 'margin', (5.41, 5.41), (-(tw + l3x[0] + c), -(tw + l3x[1] + c)),
              None, (5.41 - tw - l3x[0] - c, 5.41 - tw - l3x[1] - c), 'DRAM scratch void (wall)'))
# 5. C-thin: R4 forest-DP realised 6.06 pooled (selection 4.91 held at 0.282+2.85+2.85 per gated group)
sel_groups = 4.91e6 / (0.282 + 2.85 + 2.85)
for lab, lk, dp in (('most favourable i9 (K-T M lookup 1.77, MLP DP 2.42)', 1.77, 0.65 * MLP2 + 0.35 * MLP3),
                    ('16-ary lookup 3.68, MLP DP', 3.68, 0.65 * MLP2 + 0.35 * MLP3),
                    ('rank row 5.2, dependent DP 10.0', 5.2, 0.65 * HOP2 + 0.35 * HOP3)):
    net = 6.06 + sel_groups * ((0.282 + 2.85 + 2.85) - (0.282 + lk + dp)) / 1e6
    print(f'C-thin forest DP, {lab}: net {net:.2f} vs bar 8.05 (margin {net - BAR:+.2f})')
# 6. V5-D (check FINAL: direct +11.21 net, pf +6.83; pre-pass link steps 3,481,155 priced at h)
tierv = 4_437_080 * (1 - F_REP)
pre_mlp = lambda h, ms: 3_481_155 * ((1 - ms) * MLP2 + ms * MLP3 - h) / 1e6
for route, net, h, bar in (('direct', 11.21, CH_DI, BAR_D), ('pf', 6.83, CH_PF, BAR)):
    a = net - tierv * h / 1e6
    b = a - pre_mlp(h, 0.425); c = a - pre_mlp(h, 0.497)
    print(f'V5-D {route}: {net:.2f} -> chase-order pre-pass {a:.2f} (margin {a - bar:+.2f}); group-order MLP {b:.2f}..{c:.2f} '
          f'(margin {b - bar:+.2f}..{c - bar:+.2f}); group-order dependent {a - 3_481_155 * (0.5 * HOP2 + 0.5 * HOP3 - h) / 1e6:.2f}')
# 7. skip-wiring (R1: cost 10.36, saving 15.27 at F=1; net +4.91)
sav = 5_980_130 * (1.121 + CH_PF * F_LIT) / 1e6
pre = 12_099_848 * 6 * (0.03 - 0.006) / 1e6        # Q read + J_side write streamed via L3 (0.03 central) instead of 0.006
js = 9_986_118 * 4 * 0.03 / 1e6                    # valid J_side reads in wiring from L3
print(f'skip-wiring: saving {sav:.2f} (was 15.27); L3 streams +{pre:.2f} +{js:.2f}; best net {sav - 10.36:.2f} (L2-tiled) .. '
      f'{sav - 10.36 - pre - js:.2f} (L3 streams); margin {sav - 10.36 - BAR:+.2f} .. {sav - 10.36 - pre - js - BAR:+.2f}; '
      f'added cost floor {10.36 + pre + js:.2f} vs reopen 7.22')
# 8. oracle-price-list (A_max 133.70, A_10 72.01 over r)
r = 15_141_602
for nm, A in (('A_max', 133.70), ('A_10', 72.01)):
    per = A * 1e6 / r
    print(f'{nm}: {per:.2f} ns/run; one per-run MLP-L3 access uses {MLP3/per:.0%}; a dependent L3 hop {HOP3/per:.0%}; '
          f'a 4-lane DRAM line chase (per-row table) {46.55/per:.0%}')
prem = 0.151 * m * (MLP3 - MLP2) / 1e6
print(f'Open chase residency premium (L3 tier at L2 price): {prem:.2f} ms x1 = {prem/BAR:.2f} bars; L3 tier total {0.151*m*MLP3/1e6:.2f}')
print()
print(f"{'mechanism':42s} {'budget':>7s} {'base':>13s} {'i9 corr':>13s} {'corrected':>13s} {'margin':>15s}  note")
for name, bud, base, corr, tot, mg, note in L:
    bs = f'{base[0]:.2f}' if base[0] == base[1] else f'{base[0]:.2f}-{base[1]:.2f}'
    cs = f'{corr[0]:+.2f}..{corr[1]:+.2f}'
    ts = '' if tot is None else (f'{tot[0]:.2f}' if abs(tot[0] - tot[1]) < 1e-9 else f'{tot[0]:.2f}-{tot[1]:.2f}')
    print(f'{name:42s} {str(bud):>7s} {bs:>13s} {cs:>13s} {ts:>13s} {mg[0]:+7.2f}..{mg[1]:+6.2f}  {note}')
