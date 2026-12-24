#!/usr/bin/env python3
"""R4 simd-realisation: charged budgets (x1, pf/10T prices) for P8-SIMD, R2 tower, R1 lazy claim.
Prices: map/prices.md rows (cited), principal P9/P9.3/P10, R1/R2 ledgers. Throughput assumptions explicit:
i9-10900K Skylake core, 4 fused uops/cycle, 10T clock 4.88 GHz (branch_miss row: 17.8 cyc = 3.65 ns),
AVX2 only, GDS-mitigated gathers. Counts: P9/P9.3 native x1 and this round's 8-block screens (scaled 233/8)."""
GHZ = 17.8 / 3.65                      # 10T clock implied by branch_miss (i9p:5146)
NS_PER_UOP = 1 / (4 * GHZ)             # 4 fused uops/cycle
P = dict(l2mlp=1.33, l1mlp=0.67, l1hop=1.024, miss=3.65, r4=2.9, r8=4.1, cp16=0.52, construct=7.79,
         seal=5.92, gather_row=0.951, scalar_row=0.450)
SC = 233 / 8
X1 = dict(lookups=12_072_613, literal=458_991, bands=827_858, pieces=1_355_411, newp=82_454, frags=755_021,
          rblocks=round(19_869 * SC))
X1["lanesteps"] = X1["lookups"] - X1["literal"]
# split2.py (8 fresh blocks): (waste incl. dup, seeds per 8 blocks)
DRAIN = {"F": (0.016, 1_169, "K-T8 G1 W2 X=256"), "M": (0.052, 3_413, "K-T16 G2 W2 X=128"),
         "R": (0.177, 9_350, "K-T8 G1 W1 X=64")}

def ms(cnt, ns):
    return cnt * ns / 1e6

out = []
def row(name, val, basis):
    out.append(f"  {name:<44} {val:7.2f}  {basis}")
    return val

# ---------------- P8-SIMD kernel uops (per 8-lane group-step) ----------------
uops = dict(index_extract=10, record_loads=12, transpose=8, field_unpack=7, compute=23, byte_log=5, loop=3)
U = sum(uops.values())
out.append(f"K-T16/K-T8 uops per 8 lane-steps: {uops} = {U} ({U/8:.2f}/lane-step); issue {U/8/4:.2f} cyc"
           f" = {U/8*NS_PER_UOP:.3f} ns/lane-step at {GHZ:.2f} GHz")
core_static = U / 8 * NS_PER_UOP
chain = 30                              # cycles per group-step: vpslld 1 + STLF 6 + L2 14 + insert/unpack 5 + cmp/sum 4
out.append(f"latency chain ~{chain} cyc/group-step: 16 lanes {chain/16:.2f} cyc, 8 lanes {chain/8:.2f} cyc/lane-step")
row_mem_chain = P["l2mlp"] * GHZ * 8    # cycles per 8-lane round implied by the L2 MLP row
s_tier = {"F": P["l2mlp"],
          "M": P["l2mlp"] + core_static,
          "R": (row_mem_chain + 1.6 * 16) / 8 / GHZ}   # row memory chain + P9-calibrated non-memory chain (16 cyc x 1.6)
gath = {"lat_bound_2grp": (2 * 37 + 10) / 16 / GHZ, "catalogue_serial": 6 * P["gather_row"]}
out.append(f"K-G (walk16 port, 6 vpgatherdd/8 lane-steps, GDS): {gath['lat_bound_2grp']:.2f} (2-group latency"
           f" bound, needs <=7.5-cyc gather throughput) .. {gath['catalogue_serial']:.2f} ns/lane-step (catalogue)")
out.append(f"lane-step price tiers: " + ", ".join(f"{k} {v:.2f}" for k, v in s_tier.items()) + " ns")

tot = {}
for T in ("F", "M", "R"):
    out.append(f"P8-SIMD tier {T}:")
    d, seeds8, cfg = DRAIN[T]
    seeds = seeds8 * SC
    v = 0
    v += row("piece table", {"F": ms(X1['frags'], P['construct']),
                             "M": (ms(X1['frags'], P['construct']) + 7.75) / 2,
                             "R": ms(X1['frags'], P['r8']) + ms(X1['pieces'], P['r4']) + ms(X1['pieces'], P['cp16'])}[T],
             {"F": "0.755M frags x 7.79 (P8 convention, i9f strip floor)", "M": "mean of F and R",
              "R": "bucket 755k x radix_pass_8b 4.1 + target merge 1.36M x radix_pass_4b 2.9 + 16-B records x 0.52"}[T])
    v += row("balancing K=3", {"F": ms(X1['newp'], 2 * P['r4'] + 13 * P['l1hop'] + P['cp16']) + ms(X1['newp'], P['construct']),
                               "M": 3.5, "R": 5.0}[T],
             {"F": "82,454 new x (2 radix 2.9 + 13 binary 1.024 + 0.52) + new records x 7.79", "M": "P9.3 3-8 est.",
              "R": "P9.3 3-8 est. midpoint"}[T])
    v += row("component-start pieces", {"F": 0.0, "M": ms(X1['rblocks'], P['r4']) / 2, "R": ms(X1['rblocks'], P['r4'])}[T],
             f"{X1['rblocks']:,} R-blocks x merge 2.9 (F: inside table merge)")
    v += row("lane-steps", ms(X1['lanesteps'], s_tier[T] * (1 + d)),
             f"{X1['lanesteps']:,} x {s_tier[T]:.2f} ns x (1+{d}) drain+dup [{cfg}]")
    v += row("seeds (piece of seed row)", ms(seeds, {"F": 4 * P['l1mlp'] + 1, "M": 4 * P['l1mlp'] + 1, "R": 14 * P['l1hop'] + 1}[T]),
             f"{seeds:,.0f} seeds x ({'16-ary 4 x 0.67 +1' if T != 'R' else 'binary 14 x 1.024 +1'})")
    v += row("left margin + published-start checks", ms(X1['lanesteps'] / 8, 2 * NS_PER_UOP) + ms(X1['bands'], 3 * NS_PER_UOP),
             "2 uops/group-step + 3 uops/band")
    v += row("byte log de-interleave", ms(X1['lookups'], 0.5 * NS_PER_UOP), "0.5 uop/byte")
    v += row("band records/words", {"F": 1.45, "M": 1.45, "R": ms(X1['bands'], P['seal'])}[T],
             {"F": "R2 rows: records+inline16 0.57 + LONG 0.88", "M": "R2 rows", "R": "seal floor 5.92/band (P8 convention)"}[T])
    rf = {"F": 1.0, "M": 1.5, "R": 2.0}[T]; mp = {"F": 1.0, "M": 1.25, "R": 1.5}[T]
    v += row("refill logic", ms(X1['bands'], rf), f"{rf} ns/band (~{rf*4*GHZ:.0f} uops)")
    v += row("refill mispredicts", ms(X1['bands'], mp * P['miss']), f"{mp}/band x branch_miss 3.65")
    tot[T] = v
    out.append(f"  {'TOTAL':<44} {v:7.2f}  vs 39.79: margin {39.79 - v:+.2f} ms; saving vs 47.84 {47.84 - v:+.2f} ms"
               f" = {(47.84 - v)/8.05:.2f} bars")
fixedF = tot["F"] - ms(X1['lanesteps'], s_tier['F'] * (1 + DRAIN['F'][0]))
out.append(f"P8 break-even lane-step price with tier-F fixed costs: {(39.79 - fixedF) / (X1['lanesteps'] * (1 + DRAIN['F'][0]) / 1e6):.2f} ns")
fixedR = tot["R"] - ms(X1['lanesteps'], s_tier['R'] * (1 + DRAIN['R'][0]))
out.append(f"P8 break-even lane-step price with tier-R fixed costs: {(39.79 - fixedR) / (X1['lanesteps'] * (1 + DRAIN['R'][0]) / 1e6):.2f} ns")

# ---------------- R2 tower ----------------
ev = 6_040_140; fixed2 = 12.21 + 1.45; a4 = 2_146_750 * P['miss'] / 1e6; gt16 = 1_114_871 * P['miss'] / 1e6
out.append("R2 tower (setup 12.21 + bands 1.45 from R2 Tier B):")
r2 = {}
r2["F (R2 Tier B, ~30 instr/event at IPC 3)"] = 33.86
out.append(f"  {'F R2 Tier B (A1-A4; events+pushes+search = 2.05 ns/event)':<52}  2.05 ns/event ->  33.86 ms; margin +5.93; saving 1.74 bars")
for name, ns_ev, mis in [("M scalar, 45 compiled instr/event at IPC 3", 45 / 3 / GHZ, a4),
                         ("R scalar, P9-calibrated 55 instr at IPC 2.75", 55 / 2.75 / GHZ, a4),
                         ("SIMD lockstep K-R2 static (62 uops/event)", 62 * NS_PER_UOP, gt16),
                         ("SIMD lockstep K-R2 x1.6 (P9.3 realised/static)", 62 * NS_PER_UOP * 1.6, gt16)]:
    r2[name] = fixed2 + ev * ns_ev / 1e6 + mis
    out.append(f"  {name:<52} {ns_ev:5.2f} ns/event -> {r2[name]:6.2f} ms; margin {39.79 - r2[name]:+.2f};"
               f" saving {(47.84 - r2[name])/8.05:.2f} bars")
out.append(f"  walk allowance inside budget 26.13 ms = {26.13e6/ev:.2f} ns/event all-in")

# ---------------- R1 lazy claim ----------------
walked = 26_567_581 * (1 - 0.262)
cexp = 7 * NS_PER_UOP
out.append(f"R1 lazy claim: walked steps {walked:,.0f}; added 7 uops/step exposed = {cexp:.3f} ns (6-10 uops:"
           f" {6*NS_PER_UOP:.2f}-{10*NS_PER_UOP:.2f})")
for name, ct in [("F hidden", 0.0), ("M 50% hidden", cexp / 2), ("R exposed", cexp)]:
    for sc, m0 in (("hot", 5.41), ("DRAM", 2.54)):
        mg = m0 - walked * ct / 1e6
        out.append(f"  {name:<14} c_t {ct:.3f} {sc:<4}: margin {mg:+.2f} ms vs 90.61; saving {(8.05 + mg)/8.05:.2f} bars")
out.append(f"  hiding needed: hot {(cexp-0.276)/cexp:.0%}, DRAM {(cexp-0.130)/cexp:.0%} of the added uops")
print("\n".join(out))
