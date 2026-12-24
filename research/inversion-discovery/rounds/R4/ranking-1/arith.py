"""R4 RANKING-1 arithmetic (build-free, no captures): every live mechanism re-priced on ONE basis.

Basis (sources):
  bar 8.052 pf (holes-output.txt par_fused bar_ms_x1); haircut bar 8.052/(1-0.1641) = 9.63 when >= 2 top-level
  stages change (plan.py COMPOSITION_OVERLAP_ALPHA); Strips->Bands replaced 47.84 stale / 43.33 V6
  (R2 RANKING-2 K2, elim_step_l2_v6 4.5 i9p:5012-5019) -> budgets 39.79 / 35.28; 10 GB/s needs 69.74 net
  (map/prices.md s0, s2).  Realised interval-walk event 2.85 ns (P9.3), scalar 7.9 ns (P9).
Inputs are the checks' own ledgers (cited per line); this script only recombines them.
"""
BAR, HC = 8.052, 8.052 / (1 - 0.1641)
SB_STALE, SB_V6 = 47.84, 43.33


def sb(label, cost):
    print(f"{label:62s} cost {cost:6.2f} | saving stale {SB_STALE - cost:+6.2f} ({(SB_STALE - cost) / BAR:+.2f} bar)"
          f" | V6 {SB_V6 - cost:+6.2f} ({(SB_V6 - cost) / BAR:+.2f} bar)")


print("== Strips->Bands (forward family and towers)")
# P10-SIMD K-T, R5 i9-residency table rows (F/M/R) + R5 check F2 (+2.7 ms band records at P10.2's ~5 ns/band)
own = 4_961_365
rows = dict(F=[6.70, 4.68, 0.50, 8.14, 1.45, 0.59, 0.52], M=[9.22, 6.67, 1.24, 11.16, 1.45, 0.59, 1.95])
for t, r in rows.items():
    sb(f"P10-SIMD K-T tier {t} (R5 table)", sum(r))
    sb(f"P10-SIMD K-T tier {t} + F2 band records (+2.7)", sum(r) + 2.7)
for bc in (9.11, 14.14):
    base = sum(rows['M']) - 6.67 + bc + 2.7
    sb(f"P10-SIMD K-T M, band control realised {bc}, + F2", base)
    sb(f"   same, own lookups at P9.3 2.85 ns (+{(2.85 - 1.858) * own / 1e6:.2f})", base + (2.85 - 1.858) * own / 1e6)
    be = (SB_V6 - BAR - (base - 9.22)) / own * 1e6
    print(f"   break-even own-lookup price at V6 bar: {be:.2f} ns (M fixed, band control {bc})")
# P8-SIMD K-T, R4 simd-realisation check: fixed sets F 14.16 / M 18.52; lane-steps at 1.33 / 2.85
for lab, c in (("P8-SIMD K-T F fixed, lane-step 1.33", 30.68), ("P8-SIMD K-T M fixed, lane-step 1.33", 35.69),
               ("P8-SIMD K-T M fixed, P9.3 2.85 + fresh drain (check central)", 55.30)):
    sb(lab, c)
# FT (R4 word-dag check): central 38.76 (34.00-43.92); A2 fails 47.05; scalar events 49.84
for lab, c in (("FT central (word-dag check)", 38.76), ("FT low", 34.00), ("FT high", 43.92), ("FT if A2 fails", 47.05)):
    sb(lab, c)
ft_searches = 2_443_378 * 26.567581 / 26.567581  # pooled x1 walk searches (word-dag check), 0.915x Open steps
print(f"   FT break-even event at V6: 3.21 - {(39.79 - 35.28):.2f} ms / {ft_searches / 1e6:.2f}M = "
      f"{3.21 - (39.79 - 35.28) / (ft_searches / 1e6):.2f} ns")
sb("cut-orbit-bands Tier B (R2 check)", 38.59)
sb("cut-orbit-bands at P9.3 events", 43.0)
sb("R2 tower AVX2 at 2.85 (R4 simd check)", 43.0)

print("\n== Links->Output visit levers (pf); credit bases: stale 1.121/visit, floor 0.830, class lambda")
# RIF (R4 offset-rule-visits check, price_check_all20.txt, 20 blocks): save stale / floor; fixed; events x1
rif = {"as specified (code6)": (23.09, 17.69, 15.72, 1.54e6), "+A1": (23.09, 17.69, 9.57, 1.54e6),
       "+A1 + moved anchors": (23.19, 17.76, 9.12, 1.26e6)}
for k, (s, sf, fx, ev) in rif.items():
    for e in (2.85, 4.45, 7.9):
        print(f"RIF {k:22s} ev {e:4.2f}: net stale {s - fx - ev * e / 1e6:+6.2f}  floor-credit {sf - fx - ev * e / 1e6:+6.2f}")
    print(f"   ev* at bar: stale {(s - fx - BAR) / ev * 1e6:5.2f} ns, floor-credit {(sf - fx - BAR) / ev * 1e6:5.2f} ns")
# C-thin forest DP (this ranking, cthin_retune_A/B): s=0 / 5.5 nets at catalogue selection, minus ~1 ms build
ct = {"avg 3.38": (8.19, 8.53, 7.20, 7.62), "stale class split": (6.76, 7.00, 5.70, 6.05),
      "lambda 0.667": (4.10, 4.42, 3.23, 3.63), "lambda 0.52": (3.32, 3.65, 2.49, 2.90)}
for k, (a0, b0, a5, b5) in ct.items():
    print(f"C-thin forest DP credit {k:18s}: s=0 {a0 - 1:5.2f} / {b0 - 1:5.2f}; s=5.5 {a5 - 1:5.2f} / {b5 - 1:5.2f}"
          f"  (after 1 ms table build; sets A / B)")

print("\n== composition (optimistic, overlap ignored except where named)")
best = dict(forward=5.9, visit_union=8.0, fusion_pass1=6.0)
tot = best['forward'] + best['visit_union']
print(f"forward (P10-SIMD K-T M-realised low + F2) {best['forward']} + visit-lever union (upper, overlapping) "
      f"{best['visit_union']} = {tot:.1f} ms; haircut bar {HC:.2f}; vs 10 GB/s 69.74 -> gap {69.74 - tot:.1f}")
print(f"(streaming-induction fusion {best['fusion_pass1']} conflicts with the forward family on the arena 8.82)")

print("\n== forward-family kill lines and fixed-cost sensitivity")
print(f"VM paired kill line (P11.4: 0.549 C0 replaced share x budget/replaced): stale {0.549 * 39.79 / 47.84:.4f} C0,"
      f" V6 {0.549 * 35.28 / 43.33:.4f} C0")
fF = 0.50 + 8.14 + 1.45 + 0.59 + 0.52          # R5 table F tier without own lookups and band control
for bc in (9.11, 14.14):
    print(f"P10-SIMD K-T F-tier fixed {fF:.2f} + band control {bc} + F2 2.7: break-even own lookup at V6 "
          f"{(SB_V6 - BAR - fF - bc - 2.7) / own * 1e6:.2f} ns; at stale {(SB_STALE - BAR - fF - bc - 2.7) / own * 1e6:.2f} ns")
