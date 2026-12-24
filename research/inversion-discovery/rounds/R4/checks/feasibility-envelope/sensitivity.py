"""Checker's sensitivity re-derivation of the R4 feasibility-envelope (pure arithmetic over cited rows).

Sources: i9-floors.json `headroom` (hard_floor_cyc AND plausible_floor_cyc, price_10t_ns), map/prices.md s0-s4,
holes-output.txt, OPL (K_class 34.09 = copies 19.43 + settle 14.66; K_di 77.15 = 19.43 + rle1 3.628 + crc 12.752 +
first touch 41.34; rule visit 3.155 = L2 gather 1.33 + 0.5 x 3.65), VLB (stepping V/G counts, nav at chase+wiring
floors, rank op 5.2), principal P9.3 (AVX2 walk16 2.82-2.88 ns/lookup VM; "use ~2.85 ns per event").
Run: python3 sensitivity.py > sensitivity.out
"""
import json

F = json.load(open("/home/user/mibz2/research/cost-map/results/i9-floors.json"))
G10 = F["machine"]["ghz_10t"]
H = {h["stage"]: h for h in F["headroom"]}

n, out, r, rec, m = 209_697_662, 209_691_304, 15_141_602, 16_320_934, 26_567_581
strips, bands, steps, thin, z = 755_021, 827_858, 2_668_970, 14_386_587, 5_824_154
CAP, CAP_DI, RLE1CRC = 119.16, 90.72, 0.159
D1_crc, D1_st, D1_rd, FT = out * 0.0481 / 1e6, out * 0.017 / 1e6, rec * 2 * 0.006 / 1e6, 41.34

ST = [  # name, i9f key, count, pf ns (prices.md s3)
    ("pass1", "pass1", rec, 2.046), ("arena", "elim_construct", strips, 11.69), ("elimination", "elimination", steps, 11.00),
    ("seal", "elim_seal", bands, 11.68), ("wiring", "wiring", m, 0.338), ("chase", "chase_or_walk", m, 1.433),
    ("spell_settle", "spell_settle_bundle", m, 2.275)]


def ms(c, ns):
    return c * ns / 1e6


def floors(kind):
    o = {}
    for nm, key, c, pf in ST:
        h = H[key]
        if kind == "plausible":
            ns = h["floor_10t_ns"]
        else:  # hard: port/llvm-mca hard floor cycles at 4.881 GHz; the 10T chase keeps its memory floor (0.9326)
            ns = h["hard_floor_cyc"] / G10
            if key == "chase_or_walk":
                ns = max(ns, h["floor_10t_ns"])
        o[nm] = ms(c, ns)
    return o


pf = {nm: ms(c, p) for nm, _, c, p in ST}
p10 = {nm: ms(c, H[k]["price_10t_ns"]) for nm, k, c, _ in ST}
print("## F1 floor sums")
for kind in ("plausible", "hard"):
    f = floors(kind)
    S = sum(f.values()) + RLE1CRC
    rho = (CAP - RLE1CRC) / (S - RLE1CRC)
    print(f"{kind:9s}: LB_F1 = {S:.2f} ms; rho = {rho:.4f}; share of headroom needed {(188.90 - CAP)/(188.90 - S):.3f}; "
          f"per stage " + ", ".join(f"{k} {v:.2f}" for k, v in f.items()))
    print("   keep ONE stage at pf (rest at these floors):",
          "; ".join(f"{k} {S - f[k] + pf[k]:.2f} ({'BLOCKS' if S - f[k] + pf[k] > CAP else 'ok'}, margin {CAP - (S - f[k] + pf[k]):+.2f})" for k in f))
    print("   keep ONE stage at the i9f 10T price instead:",
          "; ".join(f"{k} {S - f[k] + p10[k]:.2f} ({'BLOCKS' if S - f[k] + p10[k] > CAP else 'ok'})" for k in f))
    sub = [("ThinQ+Strips->Output (pass1 kept)", 85.76, ["arena", "elimination", "seal", "wiring", "chase", "spell_settle"], True),
           ("ThinQ+Bands->Output (pass1..seal kept)", 37.91, ["wiring", "chase", "spell_settle"], True),
           ("Links->Output (pass1..wire kept)", 28.92, ["chase", "spell_settle"], True),
           ("Runs->Tour (spell kept)", 58.58, ["pass1", "arena", "elimination", "seal", "wiring", "chase"], False),
           ("Runs->Links (chase+spell kept)", 20.51, ["pass1", "arena", "elimination", "seal", "wiring"], False)]
    for nm, cap, parts, rows in sub:
        body = sum(f[q] for q in parts) + (RLE1CRC if rows else 0)
        print(f"   sub-hole {nm}: cap {cap}, body {body:.2f} -> {'EXCLUDED' if body > cap else 'FEASIBLE'} ({cap - body:+.2f})")
    print(f"   F1 on direct: {S + FT:.2f} vs {CAP_DI} -> {'EXCLUDED' if S + FT > CAP_DI else 'feasible'}")

print("\n## F2 hybrid in Open's frame (pass1..wire kept) + copy consumer")
K, K_floor = 34.09, 19.43 + D1_crc + D1_rd
cons = sum(pf[k] for k in ["pass1", "arena", "elimination", "seal", "wiring"])
for lab, P1 in [("pf 2.046 (stale)", pf["pass1"]), ("i9f 10T price 1.8725", p10["pass1"]), ("R3 bottom-up 21.86", 21.86)]:
    c = cons - pf["pass1"] + P1
    print(f"pass1 {lab}: construction {c:.2f}; A_10 cited K {CAP - c - K:+.2f}; floor-priced K {K_floor:.2f}: {CAP - c - K_floor:+.2f}")
print(f"flip thresholds: pass1 <= {CAP - K - (cons - pf['pass1']):.2f} ms (cited K) / <= {CAP - K_floor - (cons - pf['pass1']):.2f} ms (floor K)")

print("\n## F3 on direct (z <= g argument)")
RV, RV0 = 3.155, 1.33
K_di = 77.15
K_di_floor = 19.43 + D1_crc + D1_rd + FT
K_di_floor10 = 19.43 + out * 0.0608 / 1e6 + D1_rd + FT
for lab, Kd in [("cited K_di (rle1 3.628 + crc 12.752 separate passes)", K_di), ("D1-direct floor (CRC 0.0481/B, RLE1 fused)", K_di_floor),
                ("CRC at its 10T price 0.0608/B, RLE1 fused", K_di_floor10)]:
    for rl, rv in [("3.155/rule", RV), ("1.33/rule (no mispredict)", RV0)]:
        g = (CAP_DI - Kd) / rv * 1e6
        print(f"{lab}; {rl}: consumer {Kd:.2f}; g cap {g/1e6:.2f}M vs z {z/1e6:.2f}M -> {'EXCLUDED' if g < z else 'NOT excluded'}"
              f" (at g = z: {Kd + z*rv/1e6:.2f} vs {CAP_DI})")
print(f"F2 on direct, A_10 at the D1-direct floor consumer: {CAP_DI - K_di_floor:.2f} ms = {(CAP_DI - K_di_floor)/r*1e6:.3f} ns/run")

print("\n## F3 general and BWT-derived RLSLP")
for rl, rv in [("3.155/rule", RV), ("1.33/rule", RV0)]:
    for kl, kk in [("cited K", K), ("floor K", K_floor)]:
        g = (CAP - kk) / rv * 1e6
        print(f"{rl}, {kl}: g cap {g/1e6:.2f}M = {g/r:.2f} r = {g/n:.4f} n; BWT RLSLP at r*log2(n/r) = 0.274 n -> "
              f"{'EXCLUDED' if 0.274 * n > g else 'NOT excluded'}")

print("\n## F3 induction-derived (steps >= r-1 proved; rules = steps in SG's construction)")
gi = r - 1
for sl, s in [("elim plausible floor 26 cyc", 26 / G10), ("elim hard floor 13 cyc (no mispredicts)", 13 / G10), ("l3_v4d 18.0 (arena > L2)", 18.0)]:
    for rl, rv, g in [("rules = r-1 at 3.155", RV, gi), ("rules = r-1 at 1.33", RV0, gi), ("rules = (r-1)/1.56 at 1.33", RV0, gi / 1.56), ("rules = z at 1.33", RV0, z)]:
        tot = K_floor + g * rv / 1e6 + gi * s / 1e6
        print(f"{sl}; {rl}: {tot:.2f} -> {'EXCLUDED' if tot > CAP else 'NOT excluded'} ({CAP - tot:+.2f})")

print("\n## F2 stepping without bookkeeping, S_B (VLB: V 50.00M at L=128, G_B ~ 0.7 x 6.54M, rank op 5.2)")
for wl, wire in [("wiring plausible 0.2151", H["wiring"]["floor_10t_ns"]), ("wiring hard 0.7 cyc", 0.7 / G10)]:
    for L, V, GA in [(128, 50.00e6, 6.54e6), (255, 60.25e6, 3.62e6)]:
        for gl, gf in [("0.7", 0.7), ("0.65", 0.65), ("0.75", 0.75)]:
            nav = V * (H["chase_or_walk"]["floor_10t_ns"] + wire) / 1e6 + gf * GA * 5.2 / 1e6
            for cl, kk, fr in [("cited K + front 0.86", K, thin * 0.86 / 1e6), ("floor K + hard front", K_floor, thin * 3.97 / G10 / 1e6)]:
                tot = nav + kk + fr
                print(f"{wl}; L={L}; G_B={gl}xG_A; {cl}: nav {nav:.2f} total {tot:.2f} -> {'EXCLUDED' if tot > CAP else 'NOT excluded'} ({CAP - tot:+.2f})")

print("\n## P9.3 realisation (2.85 ns per interval-walk event) vs the envelope's 3.48 / 6.65 / 19.95")
A10, A10p = CAP - K, CAP - 70.00
for lab, e in [("P9.3 SIMD 2.85", 2.85), ("envelope 17-cyc 3.48", 17 / G10), ("5x 6.65", 6.65), ("15x 19.95", 19.95)]:
    print(f"{lab}: {A10/e:.2f}M events = {A10/e*1e6/r:.3f}/run, {A10/e*1e6/z:.2f}/phrase (pessimistic consumer {A10p/e*1e6/r:.3f}/run)")
for lab, tb in [("candidate Tier B 33.86", 33.86), ("R2 check central 38.6", 38.6)]:
    base = tb - 6_040_140 * 1.33 / 1e6
    print(f"cut-orbit Tier B from {lab}: at P9.3 {base + 6_040_140*2.85/1e6:.2f}, at 3.48 {base + 6_040_140*17/G10/1e6:.2f}, at 5x {base + 6_040_140*6.65/1e6:.2f} (Open stage 47.84, floors 25.00)")
print(f"P8-SIMD (P9.3 full estimate 50-65 ms VM vs Open 48-70 VM): lever <= ~1 bar, not 13")
print(f"F4 at P9.3 realised walk: n x 2.85 + D1 = {n*2.85/1e6 + D1_st + D1_crc + D1_rd:.1f} ms")

print("\n## P6 identifier floor at 10T price")
I = 11_467_407
for lab, pr in [("1T 1.15 (envelope)", 1.15), ("10T 1.33", 1.33)]:
    left = A10 - I * pr / 1e6
    for zl, zs in [("envelope 2.77M structured", 2.77e6), ("ratio est. 2.62M (z - 11.47M/3.57)", z - I / 3.57)]:
        print(f"{lab}: identifier floor {I*pr/1e6:.2f} ms; left {left:.2f} ms; {zl}: {left/zs*1e6:.1f} ns/structured phrase")

print("\n## F1 under a mixed basis (mispredict-free where i9f's basis string names mispredicts as the gap: elimination 13,")
print("## wiring 0.7, spell 3.78; pass1 keeps plausible 5.2 for its thick runs, arena 38, seal 28.9 register chain)")
mixed_cyc = {"pass1": 5.2, "arena": 38.0, "elimination": 13.0, "seal": 28.9, "wiring": 0.7, "spell_settle": 3.78}
fm = {}
for nm, key, c, _ in ST:
    fm[nm] = ms(c, H[key]["floor_10t_ns"]) if nm == "chase" else ms(c, mixed_cyc[nm] / G10)
S = sum(fm.values()) + RLE1CRC
print(f"LB_F1 mixed = {S:.2f}; rho {(CAP - RLE1CRC)/(S - RLE1CRC):.4f}; keep one at pf: " +
      "; ".join(f"{k} {S - fm[k] + pf[k]:.2f} ({'BLOCKS' if S - fm[k] + pf[k] > CAP else 'ok'})" for k in fm))
for nm, cap, parts, rows in sub:
    body = sum(fm[q] for q in parts) + (RLE1CRC if rows else 0)
    print(f"   sub-hole {nm}: cap {cap}, body {body:.2f} -> {'EXCLUDED' if body > cap else 'FEASIBLE'} ({cap - body:+.2f})")

print("\n## Fused-overlap variant: the 10T chase floor is memory-level (6 LFB lanes); in a fused chase+spell walk it can")
print("## overlap port-bound spell_settle, so the per-visit floor is max(chase, spell_settle) instead of the sum")
for kind in ("plausible", "hard"):
    f = floors(kind)
    fused = f["pass1"] + f["arena"] + f["elimination"] + f["seal"] + f["wiring"] + max(f["chase"], f["spell_settle"]) + RLE1CRC
    print(f"{kind}: LB_F1 fused {fused:.2f} (additive {sum(f.values()) + RLE1CRC:.2f}); "
          f"ThinQ+Bands->Output body {f['wiring'] + max(f['chase'], f['spell_settle']) + RLE1CRC:.2f} vs 37.91; "
          f"Links->Output body {max(f['chase'], f['spell_settle']) + RLE1CRC:.2f} vs 28.92; "
          f"F1 direct {fused + FT:.2f} vs 90.72")
