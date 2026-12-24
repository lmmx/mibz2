# RANKING-1 arithmetic (build-free; numbers copied from cited files; no captures read).
# Every input is quoted from a candidate/check/principal file; see the comment on each line.
GHZ = 4.881  # i9 clock used by the R2 files (settle-algebra, streaming-induction)

print("== cut-orbit-bands (Strips->Bands; replaced 47.84 pf, budget 39.79, bar 8.05)")
rep, bud = 47.84, 39.79
for name, cost in [("candidate Tier B", 33.86), ("check C1+C2+C3 lo", 32.81), ("check C1+C2+C3 hi", 34.31),
                   ("check central C4 mid", 38.59), ("check C4 lo", 37.84), ("check C4 hi", 39.34),
                   ("check elim_step_l2 per event lo", 41.24), ("check elim_step_l2 hi", 42.74)]:
    print(f"  {name:34s} cost {cost:6.2f}  saving {rep-cost:6.2f}  margin vs pf {bud-cost:+6.2f}")
ev = 6_040_140; rs = 3_774_053
p93 = 2.85  # P9.3 realised AVX2 interval-walk price per event (VM; reject-side risk only)
add = ev*(p93-1.33)/1e6
print(f"  P9.3 risk: 6.04M compressed events at 2.85 instead of 1.33 ns: +{add:.2f} ms -> Tier B {33.86+add:.2f}")
add_rs = rs*p93/1e6
print(f"  P9.3 risk on root/search events only: {add_rs:.2f} ms for 3.77M events")
# Pass-1 per-byte emission (streaming-induction proxy 0.67 ns/strip; R3 pass1-without-arena M3 derived 0.73 ms total)
strips = 755_021
radix = 3.10
for nm, newc in [("SI proxy 0.67 ns/strip", strips*0.67/1e6), ("R3 M3 derived", 0.73)]:
    cr = radix - newc
    print(f"  Pass-1 emission credit ({nm}): {cr:.2f} ms -> central {38.59-cr:.2f}, saving {rep-38.59+cr:.2f}")
bands = 827_858
print(f"  per-band charge in Tier B: records 0.52 + band-end miss 3.65 = {0.52+3.65:.2f} ns/band (+ LONG, inline16)")
print(f"  P10 realised per-band handling 25-40 ns VM x 827,858 = {bands*25/1e6:.1f}-{bands*40/1e6:.1f} ms-equivalent (reject-side only)")

print("== streaming-induction offline-fused arena (replaced arena 8.823 + strips_raw 0.054)")
gross = 8.823 + 0.054
for nm, ms in [("store floor, implicit links (check) 3.4 stores ~1.7 cyc", strips*1.7/GHZ/1e6),
               ("candidate store floor 7.48 stores 3.74 cyc", strips*3.74/GHZ/1e6),
               ("M3-like 12 uops + 28 B (R3 derived 0.73 ms)", 0.73),
               ("~15 cyc/strip (assumed central)", strips*15/GHZ/1e6),
               ("plausible 33 cyc (candidate CONDITIONAL)", strips*33/GHZ/1e6)]:
    print(f"  {nm:52s} node creation {ms:5.2f} -> saving {gross-ms:5.2f}")
be = (gross-8.05)/strips*1e6
print(f"  bar break-even: node creation <= {gross-8.05:.3f} ms = {be:.3f} ns/strip = {be*GHZ:.2f} cyc")

print("== literal-visit price sensitivity (VM band 0.466-0.667 reject-only; stale split 1.121; le16 0.48/0.52)")
# identifier-core D2 rA_id: opt -6.43 at 0.48, break-even 0.563 ; meas -2.18 at 0.52, break-even 0.82
so = (8.05-6.43)/(0.563-0.48); sm = (8.05-2.18)/(0.82-0.52)
print(f"  D2 slopes: opt {so:.2f} ms/ns, meas {sm:.2f} ms/ns (~ number of literal visits affected, M)")
for x in (0.466, 0.563, 0.667, 1.121):
    print(f"  literal visit {x:.3f}: D2 opt saving {6.43+so*(x-0.48):6.2f}  D2 meas saving {2.18+sm*(x-0.52):6.2f}")
# D0 pack8: 0.84 opt at 0.48 / 0.28 meas at 0.52 ; 10.62 at 1.121
s0o = (10.62-0.84)/(1.121-0.48); s0m = (10.62-0.28)/(1.121-0.52)
for x in (0.466, 0.667):
    print(f"  literal visit {x:.3f}: D0 opt {0.84+s0o*(x-0.48):5.2f}  D0 meas {0.28+s0m*(x-0.52):5.2f}")
print(f"  D0 clears 8.05 only at >= {0.48+(8.05-0.84)/s0o:.3f} (opt) / {0.52+(8.05-0.28)/s0m:.3f} (meas) ns per literal visit")
# literal-streaks: 5,980,130 removed rows x (1.433 chase + spell share)
dead = 5_980_130
for s in (0.466, 0.667, 1.121):
    g = dead*(1.433+s)/1e6
    print(f"  literal-streaks spell share {s:.3f}: gross {g:5.2f}; net at cited 10.36 {g-10.36:+5.2f}; at CA4 ~4.0 {g-4.0:+5.2f}; construction allowed {g-8.05:5.2f}")

print("== orbit-ruling-sets lazy claims (HONEST-hot L=8: body 85.20 vs replaced 98.66; margin 5.41; c_t b/e 0.276)")
sav0 = 98.66-85.20; W = 5.41/0.276
print(f"  saving at c_t=0 {sav0:.2f}; implied walked steps W = {W/1e0:.2f} M")
for ct in (0.1, 0.2, 0.3, 0.5, 0.687, 3.2):
    print(f"  c_t {ct:5.3f} ns: saving {sav0-W*ct:7.2f}")

print("== lex-phrase-starts route I at the 10 GB/s cap (R4 feasibility-envelope F2: A_10 85.07 optimistic)")
rI = 63.40; front = 11.70; arena_law = 20.93
print(f"  route I + pass1 front floor = {rI+front:.2f}; + arena law strips = {rI+front+arena_law:.2f}; room for R=H+Tails band construction beyond seal: {85.07-rI-front:.2f}")
print(f"  lower-bound form 60.47 + front = {60.47+front:.2f} -> room {85.07-60.47-front:.2f}")

print("== composition ceiling of every non-oracle R1/R2 survivor (optimistic, additive, stale split)")
ceil = {"cut-orbit-bands Tier B": 13.98, "Pass-1 credit on tower": 2.59, "literal-streaks CA4 stale": 11.27,
        "lazy claims c_t=0 hot": 13.46, "identifier D2 opt stale": 18.94, "settle-algebra atlas corrected": 7.08}
tot = sum(ceil.values())
for k, v in ceil.items(): print(f"  {k:32s} {v:6.2f}")
print(f"  sum {tot:.2f} vs 69.74 needed -> short by {69.74-tot:.2f}")
