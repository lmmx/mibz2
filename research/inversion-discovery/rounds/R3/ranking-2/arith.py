#!/usr/bin/env python3
"""R3 RANKING-2 calibrations (pure arithmetic; every input cited in RANKING-2.md).
Replay: python3 rounds/R3/ranking-2/arith.py > rounds/R3/ranking-2/arith.out"""
BAR = 8.05                       # ms x1 pf (prices.md s2)
STEPS = 2_668_970                # Open elimination steps x1 (BRIEF s2)
BANDS = 827_858; LIT = 458_991   # sealed bands, literal bands (census-tour)
NBLK = 233
# --- budgets: stale stage pins vs shipped V6 elimination (R2 RANKING-2 K2; prices.md:106 i9p:5012-5019)
rep_stale = 47.84                # arena 8.82 + elim 29.35 + seal 9.67 (holes-output.txt:196)
elim_v6 = 29.35 - STEPS * (6.19 - 4.50) * 1e-6
rep_v6 = rep_stale - (29.35 - elim_v6)
print(f"elim V6 {elim_v6:.2f}  replaced stale {rep_stale:.2f} V6 {rep_v6:.2f}  budget stale {rep_stale-BAR:.2f} V6 {rep_v6-BAR:.2f}")
print(f"V6 all-in elimination per step {elim_v6/STEPS*1e6:.2f} ns; stale {29.35/STEPS*1e6:.2f} ns")
# --- FT (R3 forward-band-sim) checked tiers at A-ev 6.19 ns; break-evens from the check's own stale break-evens
for name, cost, be_stale in (("Tier B", 39.34, 6.32), ("B-seq", 38.23, 6.66)):
    slope = (rep_stale - BAR - cost) / (be_stale - 6.19)       # ms per ns of event price
    be_v6 = 6.19 - (cost - (rep_v6 - BAR)) / slope
    print(f"FT {name}: cost {cost:.2f} slope {slope:.2f} ms/ns  saving stale {rep_stale-cost:.2f} V6 {rep_v6-cost:.2f} "
          f"({(rep_v6-cost)/BAR:.2f} bar)  V6 break-even event {be_v6:.2f} ns")
# --- FT VM projection from the forward family's MEASURED unit prices (principal P10, P10.2, P10.4; VM, reject-only)
C0 = 236 / 0.549                 # us/blk (P10: Open replaced share 0.549 C0 = ~236 us/blk)
open_rep = 0.549 * C0
kill = {"stale": (rep_stale - BAR) / rep_stale, "V6": (rep_v6 - BAR) / rep_v6}
ev_lo, ev_hi = 3_204_281 / NBLK, 3_372_000 / NBLK            # FT kernel events/blk (check exact; candidate)
lo = dict(events=ev_lo * 6.0e-3,            # prb serial own lookup ~6 ns (P10.2), FT event >= that
          tables=1_272_957 / NBLK * 5.0e-3, # pieces at ~5 ns/piece optimised (P10.4 lever b)
          band_ctl=BANDS / NBLK * 8.5e-3,   # one exit mispredict per band (FT check, VM)
          records=BANDS / NBLK * 5.0e-3,    # tape copy + records ~5 ns/band (P10.2)
          splits=283_246 / NBLK * 5.0e-3, rigid=579_899 / NBLK * 2.0e-3,
          roots=544_612 / NBLK * 3.0e-3, reorder=7.0)
hi = dict(lo, events=ev_hi * 8.0e-3,        # idx6 + window + rec: two dependent loads
          tables=39 + 30 + 5,               # pieces 39 (P9 measured) + Mv32-like record build 30 (P10.4) + idx6
          band_ctl=LIT / NBLK * 6e-3 + (BANDS - LIT) / NBLK * 15e-3,   # P10.4 measured band control
          reorder=10.0)
for tag, d in (("low", lo), ("high", hi)):
    tot = sum(d.values())
    print(f"FT VM {tag}: " + " ".join(f"{k} {v:.1f}" for k, v in d.items()) +
          f"  total {tot:.1f} us/blk = {tot/C0:.3f} C0 = {tot/open_rep:.3f}x Open replaced; "
          f"V6-equiv saving {rep_v6*(1-tot/open_rep):+.1f} ms")
print("kill lines (x Open replaced): " + ", ".join(f"{k} {v:.3f} ({v*0.549:.3f} C0, {v*open_rep:.0f} us/blk)" for k, v in kill.items()))
# --- prb3 all-in (P10.4): B 0.542-0.556 C0 + pieces 39 + balancing 15-35 us/blk
for b, bal in ((0.542, 15), (0.556, 35)):
    r = (b + (39 + bal) / C0) / 0.549
    print(f"prb3 all-in {b+(39+bal)/C0:.3f} C0 = {r:.3f}x Open replaced; V6 saving {rep_v6*(1-r):+.1f} ms")
# --- other Strips->Bands members against stale / V6
for name, lo_, mid, hi_ in (("P10-SIMD K-T M-realised (R5)", 34.7, 37.75, 40.8), ("word-dag FT (R4 check)", 34.0, 38.76, 43.9),
                            ("tower (R2 check)", 32.8, 38.59, 42.7), ("P8-SIMD K-T M (R5)", 40.17, 40.87, 41.56)):
    print(f"{name}: saving stale {rep_stale-mid:.2f} [{rep_stale-hi_:.2f},{rep_stale-lo_:.2f}]  "
          f"V6 {rep_v6-mid:.2f} [{rep_v6-hi_:.2f},{rep_v6-lo_:.2f}]  ({(rep_v6-mid)/BAR:.2f} bar)")
# --- construction count lever (R4 construction-lower-bound check): removable 1.73-1.80M steps
for p, lab in ((5.33, "floor"), (4.50, "V6 excl put"), (elim_v6 / STEPS * 1e6, "V6 all-in"), (11.0, "stale stage")):
    print(f"count lever at {lab} {p:.2f} ns: {1.73*p:.1f}-{1.80*p:.1f} ms ({1.73*p/BAR:.2f}-{1.80*p/BAR:.2f} bar); "
          f"junction half 0.92M: {0.92*p:.1f} ms")
# --- adaptive M2 (R3 check): removed visits x margin per removed visit
rem = 0.263 * 26_567_581
for m, lab in ((0.17, "fresh-8 base"), (0.38, "candidate base"), (0.75, "allowance F"), (0.93, "F + records 4.17"), (1.33, "F + rec + links 5.0")):
    print(f"M2 {lab}: saving {rem*m*1e-6:.2f} ms ({rem*m*1e-6/BAR:.2f} bar)")
# --- visit-side prize structure (census-tour 2.2; Open marginal visit 3.38 ns pf, prices.md)
m = 26_567_581; lit = 21_672_913; ident = 11_467_407
print(f"literal visits {lit/m:.3f} m; identifier {ident/m:.3f} m; non-identifier literal {(lit-ident)/1e6:.2f}M = "
      f"{(lit-ident)*3.38e-6:.1f} ms at 3.38 ns; identifier above P6 floor {(ident*(3.38-1.33))*1e-6:.1f} ms; "
      f"literal visits above P_1 floor {(lit-0.540*m)/1e6:.2f}M = {(lit-0.540*m)*3.38e-6:.1f} ms")
