"""R7 cycle-certificate: charged budget (arithmetic only; every price cited; no VM timing used).

Counts x1 (map/prices.md s1, census): r, n, m, z, strips, Open elimination steps, bands.
Ratios from this round's 8 fresh blocks (blocks8.jsonl, induce_curve.jsonl): Rauzy steps/r, batches/r,
odd-width runs/r, and the induce-then-walk curve.
Prices, ns per unit (10T unless marked; citation in brackets):
  CMP8        0.175  cmp8_ssse3 per run                         [prices.md s5 catalogue]
  PSUM        0.296  psum_avx2 per run                          [prices.md s5 catalogue]
  CHASE_K4    0.450  chase_k4 per row, small L1-hot working set [prices.md s5; cheapest cited dependent event]
  MLP_L1      0.67   rand_hop_mlp_open_l1                       [prices.md s4, i9p:4954]
  CHASE_FL    0.933  chase_or_walk 10T floor per m              [prices.md s3, i9f]
  CHASE_ST    1.433  chase_or_walk pf stage per m               [prices.md s3]
  WIRE_FL/ST  0.215 / 0.338 wiring per m                        [prices.md s3]
  EV_P93      2.85   realised SIMD interval-walk event          [principal notes P9.3, line 252]
  P9_STEP     3.48   best bookkeeping-free dependent step, 17 cyc @4.881 GHz [R4 feasibility-envelope D(ii)]
  ELIM_FL/ST  5.33 / 11.00 elimination per step                 [prices.md s3, i9f / stage_table]
  ELIM_L3     18.0   elim_step_l3_v4d, 24 B node, 1.56 MiB arena [prices.md s4, i9p:5026]
  CONS_FL/ST  7.79 / 11.69 elim_construct per strip             [prices.md s3]
  SEAL_FL/ST  5.92 / 11.68 elim_seal per band                   [prices.md s3]
Allowances: A_10 = 72.01 ms (4.76 ns/run), A_max = 133.70 ms (8.83 ns/run)  [R1 RANKING-2:83-84]
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
r, n, m, z = 15_141_602, 209_697_662, 26_567_581, 5_824_154
strips, esteps, bands = 755_021, 2_668_970, 827_858
P = dict(CMP8=0.175, PSUM=0.296, CHASE_K4=0.450, MLP_L1=0.67, CHASE_FL=0.933, CHASE_ST=1.433, WIRE_FL=0.215,
         WIRE_ST=0.338, EV_P93=2.85, P9_STEP=3.48, ELIM_FL=5.33, ELIM_ST=11.00, ELIM_L3=18.0, CONS_FL=7.79,
         CONS_ST=11.69, SEAL_FL=5.92, SEAL_ST=11.68)
A10, AMAX = 72.01, 133.70
ms = lambda cnt, ns: cnt * ns / 1e6
out = {}

rows = [json.loads(l) for l in open(HERE / "blocks8.jsonl")]
orig = [d for d in rows if d["label"] == "original"]
R8 = sum(d["r"] for d in orig)
steps_r = sum(d["rauzy_steps"] for d in orig) / R8
batch_r = sum(d["rauzy_batches"] for d in orig) / R8
odd_r = sum(d["odd_runs"] for d in orig) / R8
curve = [json.loads(l) for l in open(HERE / "induce_curve.jsonl")]
RC = sum(d["r"] for d in curve)
K = len(curve[0]["curve"])
cs = [(sum(d["curve"][k]["steps"] for d in curve) / RC, sum(d["curve"][k]["W"] for d in curve) / RC) for k in range(K)]
print(f"ratios (8 fresh blocks, r = {R8:,}): steps/r {steps_r:.4f}  batches/r {batch_r:.4f}  odd/r {odd_r:.4f}")

print("\n[H] induce-then-walk class (any induction order, any residual domain D, residual toured or induced):")
print("    events >= (r - P_D) + P_D - 1 = r - 1   (each induction op removes <= 1 piece; a residual tour visits")
print("    |D| >= P_D points; a residual induction needs >= P_D - 1 ops)")
for k in ("CHASE_K4", "MLP_L1", "CHASE_FL", "EV_P93", "P9_STEP"):
    v = ms(r - 1, P[k])
    out[f"H_floor_{k}"] = v
    print(f"    every event at {k:9s} {P[k]:6.3f} ns: >= {v:7.2f} ms  ({v / 3:.1f}x the 3 ms target)")
print("    interval domains D = [0, W) (right-end order), cost = steps*ind + W*walk, minimised over W = n 2^-k:")
for ind, walk in (("P9_STEP", "CHASE_K4"), ("ELIM_FL", "CHASE_FL"), ("ELIM_L3", "CHASE_FL")):
    best = min((s * P[ind] + W * P[walk], kk) for kk, (s, W) in enumerate(cs))
    v = best[0] * r / 1e6
    out[f"H_interval_min_{ind}_{walk}"] = v
    print(f"      ind {ind:8s} walk {walk:8s}: min {v:7.1f} ms at W = n/2^{best[1]}")
cons_fl = ms(strips, P["CONS_FL"]); el_fl = ms(esteps, P["ELIM_FL"]); seal_fl = ms(bands, P["SEAL_FL"])
wire_fl = ms(m, P["WIRE_FL"]); ch_fl = ms(m, P["CHASE_FL"])
split_fl = cons_fl + el_fl + seal_fl + wire_fl + ch_fl
split_st = ms(strips, P["CONS_ST"]) + ms(esteps, P["ELIM_ST"]) + ms(bands, P["SEAL_ST"]) + ms(m, P["WIRE_ST"]) + ms(m, P["CHASE_ST"])
out["open_split_floor"], out["open_split_stage"] = split_fl, split_st
print(f"    Open's thin/thick split (D = R, the m thin rows; construct + elimination + seal + wiring + chase, no spelling):")
print(f"      floors {cons_fl:.2f} + {el_fl:.2f} + {seal_fl:.2f} + {wire_fl:.2f} + {ch_fl:.2f} = {split_fl:.2f} ms;"
      f" pf stage {split_st:.2f} ms")
print(f"      elimination alone ({el_fl:.2f} floor / {ms(esteps, P['ELIM_ST']):.2f} stage) is NOT a certificate (elim_alone.json)")

print("\n[R] pure Rauzy/Zorich on psi (r pieces, 24 B/node arena = 1.21-2.07 MB per block: L3 on the i9):")
lb = ms(r - 1, P["P9_STEP"])
out["rauzy_lb_P9"] = lb
print(f"    proved count r - 1 ops at P9 3.48: {lb:.1f} ms")
for k in ("P9_STEP", "ELIM_FL", "ELIM_L3"):
    v = ms(steps_r * r, P[k])
    out[f"rauzy_meas_{k}"] = v
    print(f"    measured {steps_r:.3f} r right-end steps at {k} {P[k]}: {v:.1f} ms")
zs = ms(batch_r * r, P["P9_STEP"]) + ms((steps_r - batch_r) * r, P["MLP_L1"])
out["rauzy_zorich_splice"] = zs
print(f"    Zorich splice (one P9 step per batch, MLP_L1 per extra loser): {zs:.1f} ms")

print("\n[N] necessary-only filters (NOT certificates):")
out["parity_cmp8"], out["parity_psum"] = ms(odd_r * r, P["CMP8"]), ms(odd_r * r, P["PSUM"])
print(f"    parity (fused Pass-1 kernel, per odd-width run, stand-in rows cmp8/psum): {out['parity_cmp8']:.2f}-{out['parity_psum']:.2f} ms")
print("    Q1 gcd early exit: <= 2 runs read on 8/8 blocks (blocks8.jsonl): ~0 ms")

print("\n[C] closure contract (orbit-local record facts + chained or stitch-checked delivery): exact by construction;")
out["contract_stitch_upper"] = ms(z, P["CMP8"])
print(f"    0 extra ops when fused; explicit stitch compare per record upper stand-in z x cmp8 = {out['contract_stitch_upper']:.2f} ms")

print("\n[F2] allowance left for a NON-orbit-local constructor after a standalone certificate:")
for name, cost in (("H floor, every event at chase_k4", out["H_floor_CHASE_K4"]),
                   ("H floor, every event at chase floor", out["H_floor_CHASE_FL"]),
                   ("Open split at floors (cheapest found)", split_fl),
                   ("Rauzy proved count at P9", lb),
                   ("Open split at pf stage", split_st)):
    a10, am = A10 - cost, AMAX - cost
    out[f"F2_left_A10_{name}"] = a10
    print(f"    {name:38s} {cost:6.2f} ms | A_10 left {a10:7.2f} ({a10 * 1e6 / r:5.2f} ns/run) |"
          f" A_max left {am:7.2f} ({am * 1e6 / r:5.2f} ns/run)")
json.dump(dict(ratios=dict(steps_r=steps_r, batch_r=batch_r, odd_r=odd_r), ms=out), open(HERE / "price.json", "w"), indent=1)
