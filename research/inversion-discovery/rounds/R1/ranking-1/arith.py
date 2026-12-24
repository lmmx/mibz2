"""R1 RANKING-1 decisive arithmetic (build-free; reads candidate outputs + my recount6.jsonl).
Every price is cited from map/prices.md (pf = 10t_par_fused, x1 ms over the 233 Open blocks)."""
import json
R1 = "/home/user/mibz2/research/inversion-discovery/rounds/R1"
M1, N1, LONG1 = 26_567_581, 209_697_662, 1_707_792
BAR = 8.05
CHASE, SPELL, LONGP = 1.433, 0.493 * 60.427 / M1 * 1e6, 0.267 * 60.427 / LONG1 * 1e6   # prices.md s3 weights
print(f"prices: chase {CHASE} spell/visit {SPELL:.4f} long spell {LONGP:.4f} ns (prices.md s3)")

# ---------------- 1. orbit-ruling-sets lazy claims (L = 8) ----------------
CLAIM = 2 * 3.91 + 4 * 4.45 + 3 * 3.65 + 1.0      # price.py honest lazy: 2 L2 offset hops, 4 L3 MLP, 3 mispredicts, 1 ns push/pop
BYTES_HOT, BYTES_DRAM = N1 * 0.017 / 1e6, N1 * 0.0307 / 1e6     # i9p:4989 / i9p:4897
rows13 = [json.loads(l) for l in open(f"{R1}/orbit-ruling-sets/r12.jsonl")]
m13 = sum(r["m"] for r in rows13)
U13 = sum(r["select"]["lazy"]["8"]["U"] for r in rows13) / m13
C13 = sum(r["select"]["lazy"]["8"]["claims"] for r in rows13) / m13
mine = [json.loads(l) for l in open(f"{R1}/ranking-1/recount233.jsonl")]   # whole corpus, 233 blocks
m8 = sum(r["m"] for r in mine)
g = lambda k: sum(r["lazy"]["8"][k] for r in mine)
U8, C8 = g("U") / m8, g("claims") / m8
longsh8 = g("U_long") / g("U")
mis8 = g("U_mis") / g("U")
mislong8 = g("U_mis_long") / g("U_mis")
nest8 = g("U_nested") / g("U")
print(f"\nlazy L=8: candidate 13-block U/m {U13:.4f} claims/m {C13:.5f}; mine 233-block U/m {U8:.4f} claims/m {C8:.5f}")
print(f"  measured long share of lazily skipped visits {longsh8:.4f} (price.py ASSUMED 0.10); nested share {nest8:.3f}; "
      f"pairwise-claim (random greedy MIS) realisation {mis8:.3f}")

def lazy_saving(Uf, Cf, longf, ct, bytes_ms):
    U, S = Uf * M1, Cf * M1
    walked = M1 - U
    return (U * (CHASE + SPELL) + U * longf * LONGP - S * CLAIM - ct * walked) / 1e6 - bytes_ms, walked

cases = [("S0 candidate (13 blk, long 10% assumed)", U13, C13, 0.10),
         ("S1 = S0 with measured long share", U13, C13, longsh8),
         ("S2 whole 233, measured long share", U8, C8, longsh8),
         ("S3 = S2 with pairwise claims (MIS 0.63)", U8 * mis8, C8 * mis8, mislong8)]
print(f"  {'case':44s} {'c_t=0':>7s} {'0.179':>7s} {'0.359':>7s}  (hot scratch; DRAM scratch -{BYTES_DRAM-BYTES_HOT:.2f})  saving ms x1, bar {BAR}")
lazy_out = {}
for name, Uf, Cf, lf in cases:
    vals = []
    for ct in (0.0, 0.179, 0.359):
        s, walked = lazy_saving(Uf, Cf, lf, ct, BYTES_HOT)
        vals.append(s)
    lazy_out[name] = vals
    print(f"  {name:44s} " + " ".join(f"{v:7.2f}" for v in vals) + f"   walked {walked/1e6:.2f}M, claims cost {Cf*M1*CLAIM/1e6:.2f} ms")

for L in ("4", "16"):
    gl = lambda k: sum(r["lazy"][L][k] for r in mine)
    s0, _ = lazy_saving(gl("U") / m8, gl("claims") / m8, gl("U_long") / gl("U"), 0.0, BYTES_HOT)
    print(f"  whole 233, L={L}: U/m {gl('U')/m8:.4f} claims/m {gl('claims')/m8:.5f} long {gl('U_long')/gl('U'):.4f}: saving at c_t=0 hot {s0:.2f}")
s2, w2 = lazy_saving(U8, C8, longsh8, 0.0, BYTES_HOT)
print(f"  S2 break-even c_t (hot) = {(s2 - BAR) / w2 * 1e6:.3f} ns/walked visit; DRAM scratch at c_t=0: {s2 - (BYTES_DRAM - BYTES_HOT):.2f}")

# ---------------- 1b. composition with skip-wiring (overlap8.jsonl, 8 blocks) ----------------
ov = [json.loads(l) for l in open(f"{R1}/ranking-1/overlap8.jsonl")]
mo = sum(r["m"] for r in ov); A_ = sum(r["A"] for r in ov) / mo; B_ = sum(r["B"] for r in ov) / mo; AB_ = sum(r["AB"] for r in ov) / mo
union = 0.2252 + U8 - AB_ / B_ * U8          # whole-corpus A/m and B/m, 8-block overlap share of B
gross = union * M1 * (CHASE + SPELL) / 1e6 + (U8 - AB_ / B_ * U8) * M1 * longsh8 * LONGP / 1e6
costs = 10.36 + C8 * M1 * CLAIM / 1e6 + BYTES_HOT + 0.179 * (1 - union) * M1 / 1e6
print(f"\ncomposition skip-wiring + lazy (strand-sum, additive costs): 8-blk A {A_:.4f} B {B_:.4f} AB {AB_:.4f}; corpus union ~{union:.4f} m;"
      f" gross {gross:.2f} - costs {costs:.2f} (cited-opt 10.36 + claims + hot bytes + c_t 0.179) = net {gross - costs:+.2f} ms (bar {BAR})")

# ---------------- 2. literal-streaks skip-wiring K=2 W0=2 sequential ----------------
DEAD = 5_980_130
cost = dict(cited_opt=10.36, CA4=4.0, cited_pess=26.89)     # literal-streaks price_out.txt
credits = {"stale split 1.121": CHASE + SPELL, "le16 0.52 (i9p:4975)": CHASE + 0.52,
           "VM band lo 0.466": CHASE + 0.466, "VM band hi 0.667": CHASE + 0.667,
           "stale split, reuse 0.887": CHASE * 0.887 + SPELL}
print(f"\nliteral-streaks: dead {DEAD:,} (my recount on 8 blocks: ratio 1.0007 to the candidate, anchors ignored)")
print(f"  {'credit per removed row':30s} {'ns':>6s} {'saving':>7s} | net @cost " + " ".join(f"{k}={v}" for k, v in cost.items()) + " | construction allowed")
for k, c in credits.items():
    sav = DEAD * c / 1e6
    print(f"  {k:30s} {c:6.3f} {sav:7.2f} | " + " ".join(f"{sav - v:+7.2f}" for v in cost.values()) + f" | {sav - BAR:5.2f}")

# ---------------- 3. lyndon C-thin (check greedy4, s = 0) ----------------
# check greedy4.txt: V=3.38 -> 12.02; V=1.65 -> 3.45 (K=9.4, PC 1.43). Credit without long-spell share
# (chase 1.433 + spell 1.121 + wire 0.214 = 2.768) interpolated linearly (selection changes with V: estimate).
v_hi, n_hi, v_lo, n_lo = 3.38, 12.02, 1.65, 3.45
v_mid = CHASE + SPELL + 0.214
est = n_lo + (v_mid - v_lo) / (v_hi - v_lo) * (n_hi - n_lo)
print(f"\nC-thin: oracle-selected net at PC 1.43: V 3.38 -> {n_hi}, V 1.65 -> {n_lo}; V {v_mid:.3f} (no long share) ~ {est:.2f} ms (linear est.)")
print("  R4 lyndon-thin-predictor interim (cited): oracle 15.20/11.26/7.13/4.17 at PC 1.43/2.85/5.4/7.9; any run-only policy <= 9.96 (PC 1.43), 5.03 (PC 2.85)")

# ---------------- 4. kempa-lz narrow point: entropy-coded Psi^tau must also hold labels ----------------
n_blk = 209_697_662 / 233
K = {2: 0.0881, 3: 0.0991, 4: 0.1088}      # kempa-lz K233 (K_tau / n)
ws = {2: 191, 3: 215, 4: 236}              # kempa-lz entropy-optimal cuts + destinations (KiB)
print("\nkempa-lz L2-gated Psi^tau with labels (i9 L2 = 256 KiB per core):")
for tau in (2, 3, 4):
    pieces = K[tau] * n_blk
    for bits in (12, 16):
        lab = pieces * bits / 8 / 1024
        print(f"  tau {tau}: pieces/block {pieces:,.0f}; cuts+dest {ws[tau]} KiB + labels @{bits} bit {lab:.0f} KiB = {ws[tau]+lab:.0f} KiB")
    walk = N1 / tau * 1.33 / 1e6; disc = K[tau] * N1 * 1.33 / 1e6
    print(f"    even at L2-MLP 1.33 for every walk step and cut: walk {walk:.1f} + discovery {disc:.1f} + floors 18.06 = {walk+disc+18.06:.1f} ms (bar budget 180.85)")

# ---------------- 5. oracle-price-list allowance (check corrections) ----------------
K_pf = 47.15
print(f"\noracle-price-list: V = 188.90 - {K_pf} = {188.90-K_pf:.2f}; A_max = 180.85 - {K_pf} = {180.85-K_pf:.2f} "
      f"= {(180.85-K_pf)*1e6/15_141_602:.2f} ns/run = {(180.85-K_pf)*1e6/5_824_154:.2f} ns/phrase; A_10 = 119.16 - {K_pf} = {119.16-K_pf:.2f} "
      f"= {(119.16-K_pf)*1e6/15_141_602:.2f} ns/run")

# ---------------- 6. bounds re-derived ----------------
print("\nbounds: phrase-end 10 GB/s: 13.07M x 1.33 = %.2f vs 28.92-17.85 = %.2f" % (13.07e6 * 1.33 / 1e6, 28.92 - 17.85))
print("        VLB per-run local tour: 121.56M x 1.1477 = %.1f vs 82.87" % (121.56e6 * 1.1477 / 1e6))
print("        orbit translation ceiling: 0.4635 m x 2.554 + 0.667 L x 9.45 = %.2f vs 69.74" % (0.4635 * M1 * 2.554 / 1e6 + 0.667 * LONG1 * 9.45 / 1e6))
print("        periodicity Q2: 0.5391%% m x 6.807 = %.3f vs %.2f" % (0.005391 * M1 * 6.807 / 1e6, BAR))
json.dump(dict(lazy=lazy_out, U13=U13, C13=C13, U8=U8, C8=C8, longshare8=longsh8, mis8=mis8, nested8=nest8,
               cthin_est=est), open(f"{R1}/ranking-1/arith.json", "w"), indent=1)
