"""R6 hybrid-regions: class x decoder cost table at cited prices and the exhaustive assignment search.
Positive numbers are SAVINGS against Open (x1 ms, pf 10T); the bar is 8.05 ms (map/prices.md s2).

Inputs (this directory): census8_agg.json (census.py + agg.py), excl8.jsonl (excl.py), compress8.jsonl.
Cited x1 totals: block-costs.tsv / BRIEF (m 26,567,581; steps 2,668,970; bands 827,858; literal bands 458,991;
strips 755,021; r 15,141,602; init nodes 1,802,974; gg steps 447,386 = 2,668,970 - 2,221,584 [open-prebuild-node-skip
R1 census, 233/233]); literal-streaks skipwire3/4 TOTAL lines (R1); identifier-core D2 nets (R2).
Prices (map/prices.md row cited at each use; i9p = atlas_primitives lines quoted there):
  s3 pf stage: chase 1.433/visit, wiring 0.338/row, band_ns 3.76 (provisional), elimination 11.00/step,
     elim_construct 11.69/strip, elim_seal 11.68/band, spell weights 0.24 out_byte + 0.267 long + 0.493 m,
     literal spell split 1.121 = 0.493 x 60.43 / m (stale); floors 10T elim 5.33, construct 7.79, seal 5.92.
  s4/s5: word_copy_le16 0.48 (i9p:4975, current lambda), pass1_thin_run 0.86 (i9p:5167), psum_avx2 0.296,
     segscan_ref 0.644 x 1.0846 = 0.70, cmp8_ssse3 0.175, rand_hop_mlp_open_l1/l2/l3 0.67/1.33/4.45 (i9p:4954-4968),
     put_inline_le16 5.55 (i9p:5033), branch_miss 3.65 (i9p:5146).
  principal P9: move-structure step realised floor 17 cycles = 3.48 ns at 4.881 GHz (floor2 7.9 ns VM).
  principal P10/P10.2/P10.4 (VM, reject-only): 6 ns per serial own lookup, 15-20 ns per band start, ~6 ns per
     literal band on the fast path, Mv32 build 6.2-7.7 ms x1, prb all-in 1.32-1.40x Open's replaced stages.
  cost-map VM stage table (reject-only): elimination 21.57 ns/step, construct 29.5/strip, seal 23.97/band.
  open-prebuild-node-skip R1G (measured, W=1 diag, Wikidata x4; reject-only, paired-ratio rule s6):
     elim 260.94 -> 240.55, seal 99.28 -> 92.29, release 7.86 -> 9.13, discover_build 95.23 -> 139.09 ms x4;
     whole call core-ms 1.0215 [1.0046, 1.0387] at W=4.
usage: price.py > price.out
"""
from __future__ import annotations

import itertools
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
A = json.load(open(os.path.join(HERE, "census8_agg.json")))
EX = [json.loads(l) for l in open(os.path.join(HERE, "excl8.jsonl"))]
BAR = 8.05
X1 = dict(m=26567581, steps=2668970, bands=827858, lit_bands=458991, strips=755021, r=15141602,
          init_nodes=1802974, gaps=1047953, gg=447386)
# ---- cited prices ----
CH, WR, BAND, ELIM, CONS, SEAL = 1.433, 0.338, 3.76, 11.00, 11.69, 11.68
WROW = 0.214                      # wire_row (i9p:5075), literal-streaks' price for the J-row select
LAM_STALE, LAM_CUR, OUTB = 1.121, 0.48, 0.24
P1RUN, PSUM, MERGE, CMP8 = 0.86, 0.296, 0.70, 0.175
L1, L2, L3, PUT, BMISS = 0.67, 1.33, 4.45, 5.55, 3.65
WALK = 3.48
VM_ELIM, VM_CONS, VM_SEAL = 21.57, 29.5, 23.97
I9 = dict(elim=29.35, seal=9.67, construct=8.82)
R1G = dict(elim=(260.94, 240.55), seal=(99.28, 92.29), release=(7.86, 9.13), discover=(95.23, 139.09))
# ---- 8-block totals and x1 scale factors ----
S8 = dict(steps=sum(o["steps"] for o in EX), bands=sum(o["bands"] for o in EX), strips=sum(o["strips"] for o in EX),
          gaps=sum(o["gaps"] for o in EX))
sc_m, sc_r = X1["m"] / A["m"], X1["r"] / A["r"]
sc_steps, sc_bands, sc_strips = X1["steps"] / S8["steps"], X1["bands"] / S8["bands"], X1["strips"] / S8["strips"]
sc_gaps = X1["gaps"] / S8["gaps"]
gg8 = A["gg_steps"]
CL = ["I", "N1", "N2"]
SUBS = ["".join(CL[c] for c in s) for k in range(1, 4) for s in itertools.combinations(range(3), k)]


def parse(S):
    out, i = [], 0
    while i < len(S):
        if S[i] == "N":
            out.append(S[i:i + 2]); i += 2
        else:
            out.append(S[i]); i += 1
    return out


def tot(key, S):
    return sum(o[key][S] for o in EX)


def dsum(S, k):
    return sum(o["direct"][S][k] for o in EX)


print("== per-class counts (8 blocks: %s), x1 by m-scale %.3f" % (A["ids"], sc_m))
vis = {c: A["visits"][i] for i, c in enumerate(CL)}
for i, c in enumerate(CL):
    print(f"  {c:3s} visits {A['visits'][i]:9,d} (x1 {A['visits'][i]*sc_m/1e6:6.2f}M)  literal {A['lit'][i]:9,d}  "
          f"runs {A['runs'][i]:8,d}  bytes {A['bytes'][i]:10,d}  long {A['long'][i]:7,d}")
seam_I = A["seam_visits"][0][1] + A["seam_visits"][0][2] + A["seam_visits"][1][0] + A["seam_visits"][2][0]
seam_N = A["seam_visits"][1][2] + A["seam_visits"][2][1]
print(f"  tour seams I<->N: {seam_I:,} (x1 {seam_I*sc_m/1e6:.2f}M), N1<->N2: {seam_N:,} (x1 {seam_N*sc_m/1e6:.2f}M)")

# ------------------------------------------------------------------------------------------------------
# Exclusive construction attribution: the most that routing class set S away from Open can remove
print("\n== exclusive construction attribution (Open work feeding only bands of S's rows), x1 counts and stale ms")
EXCL = {}
for S in SUBS:
    st, bd, sp, gp = tot("excl_steps", S), tot("excl_bands", S), tot("excl_strips", S), tot("excl_gaps", S)
    stl, bdl = tot("excl_steps_lit", S), tot("excl_bands_lit", S)
    x = dict(steps=st * sc_steps, bands=bd * sc_bands, strips=sp * sc_strips, gaps=gp * sc_gaps,
             steps_lit=stl * sc_steps, bands_lit=bdl * sc_bands)
    x["ms_stale"] = (x["steps"] * ELIM + x["bands"] * SEAL + x["strips"] * CONS) / 1e6
    x["ms_floor"] = (x["steps"] * 5.33 + x["bands"] * 5.92 + x["strips"] * 7.79) / 1e6
    # realised: literal-only steps and literal bands at R1G's measured relative cost (removal ratios / count shares)
    r_step = ((R1G["elim"][0] - R1G["elim"][1]) / R1G["elim"][0]) / (X1["gg"] / X1["steps"])
    r_band = ((R1G["seal"][0] - R1G["seal"][1]) / R1G["seal"][0]) / (X1["lit_bands"] / X1["bands"])
    eq_steps = x["steps_lit"] * r_step + (x["steps"] - x["steps_lit"])
    eq_bands = x["bands_lit"] * r_band + (x["bands"] - x["bands_lit"])
    x["ms_realised"] = eq_steps / X1["steps"] * I9["elim"] + eq_bands / X1["bands"] * I9["seal"] + x["strips"] / X1["strips"] * I9["construct"]
    EXCL[S] = x
    print(f"  {S:6s} steps {st/S8['steps']:6.1%} bands {bd/S8['bands']:6.1%} strips {sp/S8['strips']:6.1%} gaps {gp/S8['gaps']:6.1%} "
          f"| lit-only steps {stl/S8['steps']:6.1%} lit bands {bdl/S8['bands']:6.1%} | stale {x['ms_stale']:6.2f}  floor {x['ms_floor']:6.2f}  "
          f"realised(R1G ratios) {x['ms_realised']:6.2f} ms")
print(f"  R1G relative cost of a literal-only step {r_step:.3f} x average, of a literal band seal {r_band:.3f} x average")

# ------------------------------------------------------------------------------------------------------
print("\n== D1 plain move-structure walk on class S (replaces chase + wiring + exclusive construction for S)")
D1 = {}
for S in SUBS:
    cls = parse(S)
    v = sum(A["visits"][CL.index(c)] for c in cls) * sc_m
    runs = sum(A["runs"][CL.index(c)] for c in cls) * sc_r
    steps_walk = sum(A["bytes"][CL.index(c)] for c in cls) * sc_m          # one walk step per spelled byte
    # seams: transitions between S and non-S thin classes in tour order
    sv = A["seam_visits"]
    ins = [CL.index(c) for c in cls]
    seams = sum(sv[a][b] for a in range(3) for b in range(3) if (a in ins) != (b in ins)) * sc_m
    save = v * (CH + WR) / 1e6 + EXCL[S]["ms_stale"]
    cost = (steps_walk * WALK + runs * P1RUN + seams * L1) / 1e6
    D1[S] = save - cost
    print(f"  {S:6s} visits {v/1e6:6.2f}M walk steps {steps_walk/1e6:7.2f}M seams {seams/1e6:5.2f}M | saving {save:6.2f} "
          f"(chase+wire stale + excl construction stale) cost {cost:8.2f} (walk 3.48/step, pass1_thin_run, L1 hop per seam) net {D1[S]:+8.2f}")

# ------------------------------------------------------------------------------------------------------
print("\n== D4 forward band simulation (P8/P10 family) on class S: one-VM screen from P10/P10.4 (reject-only)")
# P10/P10.4 decomposition on the principal's VM (us/blk x 233 blocks = ms x1): Open's replaced arena+elim+seal 236;
# Mv32 ~30, pieces ~39, balancing 15-35 (fixed, built over ALL runs: a forward path from any band start walks thick
# runs); literal path 6.1 ns/band; non-literal own lookups ~6 ns; non-literal band control ~15 ns.
OPEN_VM = 236e-3 * 233
FIX_LO, FIX_HI = (30 + 39 + 15) * 233e-3, (30 + 39 + 35) * 233e-3
LOOK_X1 = 4.55e6
SPLIT = dict(elim=57.58, construct=22.29, seal=19.84)    # cost-map VM stage split, used only as weights (labelled)
wsum = sum(SPLIT.values())
D4 = {}
for S in SUBS:
    cls = parse(S)
    x = EXCL[S]
    init_share = (tot("excl_strips", S) + tot("excl_gaps", S)) / (S8["strips"] + S8["gaps"])
    upper = OPEN_VM * (SPLIT["elim"] * x["steps"] / X1["steps"] + SPLIT["construct"] * init_share + SPLIT["seal"] * x["bands"] / X1["bands"]) / wsum
    sm = sum(1 << CL.index(c) for c in cls)
    inside = [k for k in range(1, 8) if k & ~sm == 0]                  # bands whose rows all lie in S: a lower bound
    nonlit_pure = sum(A["nonlit_bands_by_mask"][k] for k in inside) * sc_bands      # on what S's simulation must do
    lit_pure = sum(A["lit_bands_by_mask"][k] for k in inside) * sc_bands
    share = sum(A["sim_steps_by_mask"][k] for k in inside) / sum(A["sim_steps_by_mask"])
    cost = FIX_LO + (lit_pure * 6.1 + nonlit_pure * 15 + share * LOOK_X1 * 6) / 1e6
    D4[S] = upper - cost
    print(f"  {S:6s} Open removable <= {upper:6.2f} ms VM | sim >= fixed {FIX_LO:5.1f} + literal {lit_pure/1e3:6.1f}K x6.1 + starts "
          f"{nonlit_pure/1e3:6.1f}K x15 + lookups {share*LOOK_X1/1e6:5.2f}M x6 = {cost:6.2f} ms VM | net <= {D4[S]:+6.2f} ms VM")
print(f"  (Open's replaced stages {OPEN_VM:.1f} ms VM; the all-class row is P10.4's ~1-bar break-even; any subset keeps the "
      f"fixed {FIX_LO:.1f}-{FIX_HI:.1f} ms and loses removable work, so routing only lowers it)")

# ------------------------------------------------------------------------------------------------------
print("\n== D2 direct literal rows of class S (no elimination/seal; overlay emission), counts x1")
gg_x1, lb_x1 = X1["gg"], X1["lit_bands"]
rem_elim = (R1G["elim"][0] - R1G["elim"][1]) / R1G["elim"][0] * I9["elim"]
rem_seal = (R1G["seal"][0] - R1G["seal"][1]) / R1G["seal"][0] * I9["seal"]
rem_rel = (R1G["release"][1] - R1G["release"][0]) / R1G["elim"][0] * I9["elim"]
disc_proj = (R1G["discover"][1] - R1G["discover"][0]) / R1G["discover"][0] * I9["construct"]
items_all = dsum("IN1N2", "Rs_blocks") + dsum("IN1N2", "J_total")      # class-free: every R block and every J interval
c_real = disc_proj * 1e6 / (items_all * sc_m)
print(f"  R1G paired-ratio projection onto i9 pf stages: removal elim {rem_elim:.2f} + seal {rem_seal:.2f} - release {rem_rel:.2f} = "
      f"{rem_elim + rem_seal - rem_rel:.2f} ms; discovery {disc_proj:.2f} ms = {c_real:.2f} ns per merge item ({items_all*sc_m/1e6:.2f}M items)")
D2 = {}
for S in SUBS:
    sr, br = dsum(S, "steps_removed"), dsum(S, "bands_removed")
    pieces, splits = dsum(S, "direct_pieces"), dsum(S, "back_splits")
    items = dsum(S, "Rs_blocks") + dsum(S, "J_total")       # a merge reads every J interval
    extra = (pieces + splits - br) * sc_bands          # extra band records emitted because of class seams
    paper_rm = (sr * sc_steps * ELIM + br * sc_bands * SEAL) / 1e6
    real_rm = (rem_elim - rem_rel) * sr / gg8 + rem_seal * br / sum(A["bands_by_kind_class"][0])
    cost_paper = (items * sc_m * MERGE + extra * BAND) / 1e6
    cost_real = (items * sc_m * c_real + extra * BAND) / 1e6
    D2[S] = dict(paper=paper_rm - cost_paper, opt=real_rm - (items * sc_m * MERGE + extra * BAND) / 1e6,
                 real=real_rm - cost_real, free=real_rm, items=items * sc_m, extra=extra)
    print(f"  {S:6s} steps removed {sr/gg8:6.1%} of gg, lit bands removed {br/sum(A['bands_by_kind_class'][0]):6.1%}, "
          f"merge items {items*sc_m/1e6:5.2f}M, seam pieces +{extra/1e3:6.1f}K | paper(stale, segscan) {D2[S]['paper']:+6.2f} "
          f"| R1G-ratio removal {real_rm:5.2f}: with segscan merge {D2[S]['opt']:+6.2f}, with realised merge {D2[S]['real']:+6.2f}")

# ------------------------------------------------------------------------------------------------------
print("\n== D3 skip-wiring K=2 W0=2 (literal-streaks Q2 items), candidates restricted to class set S")
LS = dict(dead=5980130, j_rows=9986118, pre_runs=2823618, pre_rows=12099848, cand_runs=3534847, comp=293014, lit_rows=21672913)
sk = A["skip"]
D3 = {}
for S in SUBS:
    key = S
    rat = {k: (sk[key][k] / sk["IN1N2"][k] if sk["IN1N2"][k] else 0) for k in ("dead", "j_rows", "pre_runs", "pre_rows", "cand_runs")}
    rat["comp"] = sk[key]["comp2"] / sk["IN1N2"]["comp2"]
    cls = parse(S)
    litshare = sum(A["lit"][CL.index(c)] for c in cls) / sum(A["lit"])
    cand = rat["cand_runs"] * LS["cand_runs"]
    restricted = S != "IN1N2"

    def cost(c_merge):
        return (cand * PSUM + (cand + X1["strips"]) * c_merge + rat["pre_runs"] * LS["pre_runs"] * (PSUM + L1)
                + rat["pre_rows"] * LS["pre_rows"] * 0.036 + litshare * LS["lit_rows"] * 0.02 + rat["j_rows"] * LS["j_rows"] * WROW / 2
                + rat["comp"] * LS["comp"] * PUT + rat["pre_rows"] * LS["pre_rows"] * 0.006 / 8 + X1["m"] / 8 * 0.006
                + (cand * CMP8 if restricted else 0)) / 1e6
    dead = rat["dead"] * LS["dead"]
    for lam in (LAM_STALE, LAM_CUR):
        D3[(S, lam)] = dict(opt=dead * (CH + lam) / 1e6 - cost(MERGE), real=dead * (CH + lam) / 1e6 - cost(c_real))
    print(f"  {S:6s} dead {dead/1e6:5.2f}M cand {cand/1e6:5.2f}M | net lambda 1.121: {D3[(S, LAM_STALE)]['opt']:+6.2f} (segscan) "
          f"{D3[(S, LAM_STALE)]['real']:+7.2f} (realised merge) | lambda 0.48: {D3[(S, LAM_CUR)]['opt']:+6.2f} / {D3[(S, LAM_CUR)]['real']:+7.2f}")
print("  (IN1N2 at lambda 1.121 with segscan reproduces literal-streaks Q2 +4.91 up to the 8-block ratio scaling)")

# ------------------------------------------------------------------------------------------------------
D5 = {LAM_STALE: dict(opt=18.96, meas=2.17), LAM_CUR: dict(opt=6.42, meas=-9.59)}   # identifier-core R2, class rA_id
print("\n== D5 identifier-core two-phase (R2, rA_id): net saving opt / meas: lambda 1.121 %.2f / %.2f; lambda 0.48 %.2f / %.2f"
      % (D5[LAM_STALE]["opt"], D5[LAM_STALE]["meas"], D5[LAM_CUR]["opt"], D5[LAM_CUR]["meas"]))

HOPS_A2 = 19.25e6 + 7.32e6      # identifier-core opt column: phase-1 refill + second-code select, ESTIMATE 0.10 ns/hop (A2)
A2_UOP = 5 / 4 / 4.881           # A2's own note: ~5 uops per hop; at 4 uops/cycle and 4.881 GHz
d5_uop = D5[LAM_CUR]["opt"] - HOPS_A2 * (A2_UOP - 0.10) / 1e6
print(f"   D5 opt with A2 at its own 5-uop count ({A2_UOP:.3f} ns/hop instead of 0.10): {d5_uop:+.2f} ms (lambda 0.48)")

# ------------------------------------------------------------------------------------------------------
# Exhaustive assignment: each thin class picks a tour decoder in {Open, D3, D5 (I only), D1}; D2 picks a literal
# subset (or none) among classes whose tour decoder is not D1. D4 is screened out (VM), T stays Open (F4, P10).
print("\n== exhaustive assignment (thick class T: Open; D4 rejected by the VM screen)")
SCEN = {
    "paper-current (lambda 0.48, D5 opt, D2 R1G-ratio removal + segscan merge, D3 segscan)": (LAM_CUR, "opt", "opt", "opt"),
    "realisation on D2 only (D5 opt, D2/D3 realised merge)": (LAM_CUR, "opt", "real", "real"),
    "realisation on D5 only (D5 meas, D2/D3 segscan)": (LAM_CUR, "meas", "opt", "opt"),
    "realised (lambda 0.48, D5 meas, D2 + D3 realised merge)": (LAM_CUR, "meas", "real", "real"),
    "stale split (lambda 1.121, D5 opt, D2 paper stale prices, D3 segscan) [rejected sizing]": (LAM_STALE, "opt", "paper", "opt"),
}
results = {}
for name, (lam, d5k, d2k, d3k) in SCEN.items():
    best = (0.0, "all Open")
    for tour in itertools.product(*[["Open", "D3", "D1"] + (["D5"] if c == "I" else []) for c in CL]):
        d3set = "".join(c for c, t in zip(CL, tour) if t == "D3")
        d1set = "".join(c for c, t in zip(CL, tour) if t == "D1")
        val = 0.0
        if d3set:
            val += D3[(d3set, lam)][d3k]
        if d1set:
            val += D1[d1set]
        if tour[0] == "D5":
            val += D5[lam][d5k]
        free = [c for c, t in zip(CL, tour) if t != "D1"]
        options = [""] + ["".join(s) for k in range(1, len(free) + 1) for s in itertools.combinations(free, k)]
        for d2set in options:
            v2 = val + (D2[d2set][d2k] if d2set else 0.0)
            if v2 > best[0]:
                best = (v2, f"tour {dict(zip(CL, tour))}, D2 on {d2set or 'none'}")
    results[name] = best
    print(f"  {name}\n      best {best[0]:+6.2f} ms  ({best[1]})  {'CLEARS' if best[0] >= BAR else 'below'} the {BAR} bar")
# break-even merge price for the paper corner D5 opt + D2 class-free
need = BAR - D5[LAM_CUR]["opt"]
c_be = (D2["IN1N2"]["free"] - need) * 1e6 / D2["IN1N2"]["items"]
print(f"\n  paper corner D5(opt) + D2(class-free): clears only if the overlay merge costs <= {c_be:.2f} ns/item "
      f"(R1G realised, projected {c_real:.2f}; segscan 0.70)")
a_be = 0.10 + (D5[LAM_CUR]["opt"] + D2["IN1N2"]["opt"] - BAR) * 1e6 / HOPS_A2
print(f"  ... and, with the merge at segscan 0.70, only if D5's branch-free refill/select costs <= {a_be:.3f} ns/hop "
      f"(A2 assumes 0.10; its own 5-uop count gives {A2_UOP:.3f}; then the corner is {d5_uop + D2['IN1N2']['opt']:+.2f})")
json.dump(dict(EXCL=EXCL, D1=D1, D2=D2, D3={f"{k[0]}@{k[1]}": v for k, v in D3.items()}, best={k: v[0] for k, v in results.items()},
               c_real=c_real, c_break_even=c_be), open(os.path.join(HERE, "price_out.json"), "w"), indent=1)
