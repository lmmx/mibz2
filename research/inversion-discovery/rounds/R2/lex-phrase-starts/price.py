"""Charged budget for the lex-phrase-start copy constructors (x1 ms, 233 blocks).
Inputs: all233.*.jsonl (census.py), routeI233.*.jsonl (routeI.py), certify233.jsonl (certify.py).
Prices (map/prices.md; R1 visit-lower-bound conventions):
  i9-floors.json headroom floors (10t): chase 0.9326 ns/row, wiring 0.2151 ns/row, seal 5.9209 ns/band,
      strip construction 7.7853 ns/strip (Open arena law, CONDITIONAL), elimination kernel floor 4.91 ns/step (i9f:162)
  stage prices: pf chase 1.433 ns/row (i9f:56-58), pf wire 8.99 ms / m, pf seal 9.673 ms / 827,858 bands;
      direct chase+wire (42.644 + 13.312) ms / m, direct piece (11.5415 + 8.65 + 11.5421) ns (R1 PAIRS price_direct)
  rand_hop_mlp_open_l2 1.33 ns (10T, i9p:4961); rand_hop_mlp_open_l3 4.45 (i9p:4968); seq_read_l1l2_byte 0.006 ns/B
      (i9p:4874); word_copy_chunk32_byte 0.017 ns/B (i9p:4989); plain walk 0.35 ns/row + full table 2.15 ns/row (prices.md s0)
Budgets: R1 copy budget C2: constructor <= 57.67 ms pf / 82.87 ms direct."""
import glob
import json

m = 26_567_581
n, r = 209_697_662, 15_141_602
CH, WI, SE, STRIP, ELIM = 0.9326, 0.2151, 5.9209, 7.7853, 4.91
G2, G3, SEQ, CP32 = 1.33, 4.45, 0.006, 0.017
PF_CV, PF_CP = 1.433 + 8.99e6 / m, 9.673e6 / 827_858
DI_CV, DI_CP = (42.644 + 13.312) * 1e6 / m, 11.5415 + 8.65 + 11.5421
BUD_PF, BUD_DI = 57.67, 82.87

A = [json.loads(l) for f in sorted(glob.glob("all233.*.jsonl")) for l in open(f)]
R = [json.loads(l) for f in sorted(glob.glob("routeI233.*.jsonl")) for l in open(f)]
C = [json.loads(l) for l in open("certify233.jsonl")]
assert len(A) == len(R) == len(C) == 233
v = sum(a["v"] for a in A)
tot = lambda rows, f: sum(f(x) for x in rows)
VHT, PHT, kHT = tot(R, lambda x: x["HT"]["V"]), tot(R, lambda x: x["HT"]["P_rl_unl"]), tot(R, lambda x: x["HT"]["k"])
VH, PH = tot(R, lambda x: x["H"]["V"]), tot(R, lambda x: x["H"]["P_rl_unl"])
B2 = {key: (tot(A, lambda x: x[key]["S"]), tot(A, lambda x: x[key]["floor_seal"]), tot(A, lambda x: x[key]["price_direct"]))
      for key in ("B2_S", "B2_Ssrc", "B2_SuSsrc", "B2_H", "B2_HuSsrc", "B2_HuTails", "B2_HuTailsuS")}
clos, inter = tot(C, lambda x: x["closure"]), tot(C, lambda x: x["interior_obligations"])
lam = (clos + inter) * G2 / 1e6
orbit = r * 8 * SEQ / 1e6
sched = v * 12 * CP32 / 1e6
prep = 2 * r * 8 * SEQ / 1e6
nav = (VHT * (CH + WI) + PHT * SE) / 1e6
book = VHT * WI / 1e6
rest = lam + orbit + sched + prep
print(f"v {v:,}  closure {clos:,}  interior {inter:,}")
print("B2 (|R|, floor ms, direct-price ms):", {k: (s, round(a, 2), round(b, 2)) for k, (s, a, b) in B2.items()})
print(f"\nROUTE I (tour R = H u Tails u {{p}} + L3 lambda with certification + text-order orbit merge):")
print(f"  tour nav floor     V {VHT:,} x {CH + WI:.4f} + P_rl_unl {PHT:,} x {SE}     = {nav:8.3f}")
print(f"  time bookkeeping   V x {WI}                                      = {book:8.3f}")
print(f"  lambda gathers     (closure {clos:,} + interior {inter:,}) x {G2}  = {lam:8.3f}")
print(f"  orbit merge        r x 8 B x {SEQ}                                 = {orbit:8.3f}")
print(f"  schedule write     v x 12 B x {CP32}                               = {sched:8.3f}")
print(f"  run-level prep     2 r x 8 B x {SEQ}                               = {prep:8.3f}")
tI = nav + book + rest
print(f"  TOTAL floors {tI:.2f} ms  ({tI * 1e6 / v:.2f} ns/phrase)  pf budget {BUD_PF}: {'EXCLUDED' if tI > BUD_PF else 'fits'} by {abs(tI - BUD_PF):.2f};"
      f"  direct {BUD_DI}: {'EXCLUDED' if tI > BUD_DI else 'fits'} by {abs(tI - BUD_DI):.2f}")
sHS, b2HS, b2HSp = B2["B2_HuSsrc"]
tIlb = b2HS + sHS * WI / 1e6 + rest
print(f"  lower-bound form: B2(H u S') {b2HS:.2f} + bookkeeping |H u S'| {sHS * WI / 1e6:.2f} + rest {rest:.2f} = {tIlb:.2f}"
      f"  (pf {'EXCLUDED' if tIlb > BUD_PF else 'fits'} by {abs(tIlb - BUD_PF):.2f})")
ar = (kHT - 233) * STRIP / 1e6
print(f"  + Open arena law (k-1 strips, CONDITIONAL) {ar:.2f} -> {tI + ar:.2f} (direct {'EXCLUDED' if tI + ar > BUD_DI else 'fits'} by {abs(tI + ar - BUD_DI):.2f})")
tpf = (VHT * PF_CV + PHT * PF_CP) / 1e6
tdi = (VHT * DI_CV + PHT * DI_CP) / 1e6
print(f"  tour at pf stage prices {tpf:.2f} (+rest {tpf + rest:.2f}); at direct stage prices {tdi:.2f} (+rest {tdi + rest:.2f});"
      f" B2(H u Tails) at direct prices {B2['B2_HuTails'][2]:.2f}")
print(f"  lambda at L3 gathers instead: +{(clos + inter) * (G3 - G2) / 1e6:.2f}")
print(f"  per-sample view: tour+bookkeeping {(nav + book) * 1e6 / VHT:.3f} ns/boundary sample; pf room for the samples"
      f" {(BUD_PF - rest) * 1e6 / VHT:.3f} ns (H u Tails), {(BUD_PF - rest) * 1e6 / sHS:.3f} ns (H u S'); direct room {(BUD_DI - rest) * 1e6 / VHT:.3f}")
print(f"  tour of H alone: nav {(VH * (CH + WI) + PH * SE) / 1e6:.2f} + bookkeeping {VH * WI / 1e6:.2f}")
print("\nWINDOW (no tour, no walk): acquisition of the same positions")
ind = 1.2203 * r * ELIM / 1e6
print(f"  IET induction, floor order 1.2203 r steps x {ELIM} = {ind:.2f} (+rest {ind + rest:.2f}); right end 1.812 r: {1.812 * r * ELIM / 1e6:.2f}")
print(f"  Kempa Thm 5.1 sampling 22.8 n ops at >= 1 ns: {22.8 * n / 1e6:.0f}")
print(f"  ROUTE II / walk: n moves x chase floor {n * CH / 1e6:.2f}; at the plain-walk price {n * 0.35 / 1e6:.2f} + table {n * 2.15 / 1e6:.0f}")
print(f"  pair walks over needed heads: >= sum lcp at start-stretch heads {sum(a['sum_lcp_stretch_heads'] for a in A):,} moves"
      f" = {sum(a['sum_lcp_stretch_heads'] for a in A) * CH / 1e6:.1f} ms")
print(f"  L8 fixed point: >= n row values x {G2} = {n * G2 / 1e6:.1f}; Jacobi rounds = max lcp + 1")
print(f"\noracle-R reference (R presupposes the parse): B2(S) {B2['B2_S'][1]:.2f}, B2(S u S') {B2['B2_SuSsrc'][1]:.2f}")
