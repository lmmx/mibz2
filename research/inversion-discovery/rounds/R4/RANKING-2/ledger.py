"""RANKING-2 (R4 skeptical ranker): arithmetic ledger for the cross-round corrections cited in RANKING-2.md.
No captures, no oracles: every input is a checked figure from a named file (cited inline).  python3 -B ledger.py
"""
BAR, BAR_DI = 8.052, 10.58                     # holes-output.txt par_fused / direct bar_ms_x1
ALPHA = 0.1641                                 # research/cost-map/plan.py:51 (map/prices.md s1 line 40)
HAIR = BAR / (1 - ALPHA)                       # composed-change bar (R1 RANKING-2 conventions)
M1 = 26_567_581
LAM = {"stale": 1.121, "vm_top": 0.67, "le16_10T": 0.52, "le16_1T": 0.48}   # R2 RANKING-2 K3
SB_REPL_STALE, SB_REPL_V6 = 47.84, 43.33       # Strips->Bands replaced (holes-output; R2 RANKING-2 K2)
SB_BUD_STALE, SB_BUD_V6 = SB_REPL_STALE - BAR, SB_REPL_V6 - BAR
print(f"bars: pf {BAR}  haircut {HAIR:.2f}  direct {BAR_DI}  direct-haircut {BAR_DI / (1 - ALPHA):.2f}")
print(f"Strips->Bands budget stale {SB_BUD_STALE:.2f}  V6 {SB_BUD_V6:.2f}")

print("\n[1] orbit-ruling-sets lazy claim L=8 (R1 RANKING-2 sum_lazy.out: U/m 0.2622, net at c_t=0 hot 10.21, "
      "DRAM 7.34, favourable 12.50; price.py credits every skipped visit 1.121 per-visit spell)")
U = 0.2622 * M1
for lab, net0 in (("favourable", 12.50), ("honest hot", 10.21), ("honest DRAM", 7.34)):
    row = []
    for k, lam in LAM.items():
        n = net0 - (1.121 - lam) * U / 1e6
        row.append(f"{k} {n:5.2f}")
    lam_bar = 1.121 - (net0 - BAR) / (U / 1e6)
    lam_hair = 1.121 - (net0 - HAIR) / (U / 1e6)
    print(f"  {lab:12s} net@c_t=0: " + " | ".join(row)
          + f" | lambda needed at c_t=0: bar {lam_bar:.3f}, haircut {lam_hair:.3f}")
print(f"  per ns of lambda: {U / 1e6:.3f} ms; c_t of one uop (~0.05 ns) over 19.60M walked steps = {19.60 * 0.05:.2f} ms")

print("\n[2] forward family at V6 (word-dag check: central 38.76 at C1 2.85 ns, break-even 3.21 ns at 39.79)")
slope = (39.79 - 38.76) / (3.21 - 2.85)       # ms per ns of event price (event count x drain factor)
for lab, cost in (("word-dag FT central", 38.76), ("word-dag FT low", 34.00), ("word-dag FT high", 43.92),
                  ("R3 FT Tier B (A-ev 6.19, unbuilt)", 39.34), ("R3 FT B-seq", 38.23),
                  ("R3 FT B-seq + M3 (R3 RANKING-1 projection, composed)", 35.19),
                  ("R2 tower checked central", 38.59), ("R2 tower AVX2 events 2.85", 43.0),
                  ("P8-SIMD K-T checked central", 55.30)):
    print(f"  {lab:54s} {cost:6.2f}: saving vs V6 replaced {SB_REPL_V6 - cost:+6.2f} "
          f"({(SB_REPL_V6 - cost) / BAR:+.2f} bar); margin V6 {SB_BUD_V6 - cost:+6.2f}; "
          f"stale margin {SB_BUD_STALE - cost:+6.2f}")
ev_v6 = 2.85 - (38.76 - SB_BUD_V6) / slope
print(f"  FT event-equivalent count x drain = {slope:.2f}M; V6 break-even event price {ev_v6:.2f} ns "
      f"(P9.3 measured 2.82-2.88; L2 MLP hop 1.33)")
m3_hair = SB_REPL_V6 - HAIR
print(f"  FT + M3 is composed (Pass 1 + construction): needs <= {m3_hair:.2f} at V6 under the haircut; "
      f"35.19 misses by {35.19 - m3_hair:.2f}")
print(f"  VM kill line: stale 0.549 x {SB_BUD_STALE / SB_REPL_STALE:.4f} = {0.549 * SB_BUD_STALE / SB_REPL_STALE:.3f} C0;"
      f" V6 0.549 x {SB_BUD_V6 / SB_REPL_V6:.4f} = {0.549 * SB_BUD_V6 / SB_REPL_V6:.3f} C0 (if the VM C0 runs shipped V6b)")

print("\n[3] S_B bookkeeping-free stepping at the 10 GB/s cap (envelope check s5: 119.02, range margins -1.56..+1.84,"
      " free sources) + Lemma T source charge (RIF check s5: 4.50M copy phrases x1, >= 1 walk event each)")
CAP = 119.16
for lab, lb in (("central", 119.02), ("best of range", CAP - 1.84), ("worst of range", CAP + 1.56)):
    for plab, p in (("L1 hop 0.67 (n/a: tables >= L2)", 0.67), ("L2 hop 1.33", 1.33), ("P9.3 2.85", 2.85)):
        t = lb + 4.50 * p
        print(f"  {lab:15s} {lb:7.2f} + 4.50M x {plab:32s} = {t:7.2f}  margin {CAP - t:+6.2f}")

print("\n[4] streaming-induction offline arena-into-Pass-1 fusion (R2 check: ceiling 8.6 = 1.07x bar; "
      "needs <= 5.3 cyc/strip vs plausible 33)")
print(f"  fusion changes Pass 1 + arena (2 top-level stages, plan.py:895-930) -> haircut bar {HAIR:.2f} > ceiling 8.6:"
      f" closed at any cost under the haircut convention; plain-bar margin at zero cost {8.6 - BAR:+.2f}")

print("\n[5] adaptive-retained-set M2 (R3 check fresh-8: margin 0.17 ns per removed visit at credit 2.777 = "
      "1.433 + 1.121 + 0.22; 7.06M removed x1)")
for k, lam in LAM.items():
    mg = 0.17 - (1.121 - lam)
    print(f"  lambda {k:9s}: net {7.06 * mg:+6.2f} ms")

print("\n[6] skeptical composition of compatible levers (each fails alone); values from family_sweep.txt")
for lab, parts in (("lambda 0.90 (i9-counter central)", {"forward family: word-dag FT central at V6": 4.57,
                                                          "V-wide max: C-thin realistic, after build": 5.46,
                                                          "V-lit: identifier-core meas branch-free, no A1": 0.63,
                                                          "settle-algebra skeptical central": 1.28}),
                   ("lambda 1.121 (stale)", {"forward family: word-dag FT central at V6": 4.57,
                                             "V-wide max: C-thin realistic, after build": 6.65,
                                             "V-lit: identifier-core meas branch-free, no A1": 4.96,
                                             "settle-algebra skeptical central": 1.28})):
    tot = sum(parts.values())
    print(f"  {lab}: " + " + ".join(f"{v:.2f}" for v in parts.values())
          + f" = {tot:.2f}; x{1 - ALPHA:.4f} = {tot * (1 - ALPHA):.2f}; share of 69.74 {tot / 69.74:.1%}")
