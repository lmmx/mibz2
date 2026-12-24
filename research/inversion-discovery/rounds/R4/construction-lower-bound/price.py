#!/usr/bin/env python3
"""R4 construction-lower-bound: charged budget of the best possible construction in model M (x1, par_fused, 10T).

Counts x1: census r2E (= d_2, identity verified here on 12 blocks), block-costs.tsv sums, R2 cut-orbit-bands totals.
Prices: map/prices.md s2-s4 (row cited per line), principal P9 (realisation factor 5-15x on one-hop allowances).
x1 ms = count x ns / 1e6."""
import json

HERE = "/home/user/mibz2/research/inversion-discovery/rounds/R4/construction-lower-bound/"

# ---- counts (x1, 233 Open blocks) ----
d2 = 1_831_217            # junction bound = r2E (rauzy-census results README:84); R2-atom variant 1,843,064
d2_r2 = 1_843_064
steps = 2_668_970         # Open right-end steps (block-costs.tsv)
strips = 755_021
init_nodes = 1_802_974
gaps = init_nodes - strips  # R-blocks 544,612 + I-gaps 503,341
bands = 827_858
short_b, long_b = 262_001, 106_866
long_bytes = 10_244_526
p8 = 11_244_755           # P8 dependent steps = sum over bands of strips crossed (R2, principal P9)
floors = 9_249_406        # backward tower floors (R2)
# 8-block ratios from this round (private8.jsonl, simtrie8.jsonl); simulation trie x1 from principal P10 (native)
priv = [json.loads(l) for l in open(HERE + "private8.jsonl")]
sim8 = [json.loads(l) for l in open(HERE + "simtrie8.jsonl")]
fresh = {json.loads(l)["id"]: json.loads(l) for l in open(HERE + "fresh8.jsonl")}
priv_ratio = sum(r["LB_private"] for r in priv) / sum(r["d2"] for r in priv)
lb_priv = round(priv_ratio * d2)
trie8 = sum(r["trie_strip_nodes"] for r in sim8)
p8_8 = sum(fresh[r["id"]]["P8_steps"] for r in sim8)
tpsi = 4_186_735          # P10 own non-terminal steps x1 (= strip-trie nodes; trie == row-order LCP on 8 blocks here)
p10_lookups = 4_961_365   # P10 own lookups incl. terminal

# ---- prices (ns, 10T / pf) ----
P = dict(
    construct_stage=11.69,   # prices.md s3 elim_construct pf, per strip
    step_stage=11.00,        # s3 elimination pf, per step (incl. puts)
    seal_stage=11.68,        # s3 elim_seal pf, per band
    construct_floor=7.79,    # s3 floor 10T
    step_floor=5.33,         # s3 floor 10T
    seal_floor=5.92,         # s3 floor 10T
    step_v6=4.50,            # s4 elim_step_l2_v6 10T (i9p:5019), excl. put: cheapest measured realised composition
    hop_l2=1.33,             # s4 rand_hop_mlp_open_l2 10T (i9p:4961): one-hop allowance (NOT realised, P9)
    radix8=4.1,              # s4 radix_pass_8b 10T (i9p:5111-5118), per item per pass
    rec16=0.52,              # s4 word_copy_le16 10T (i9p:4975), sequential record / <=16 B word
    byte=0.017,              # s4 word_copy_chunk32_byte 10T (i9p:4989)
    hashB=0.0624,            # s5 crc_pclmul per byte (1T only; hash proxy, as R2 A6)
    l1hop=0.67,              # s4 rand_hop_mlp_open_l1 10T (i9p:4954)
)
BUDGET, REPLACED, BAR = 39.79, 47.84, 8.05      # prices.md s2 Strips->Bands pf; bar pf
NEED_10G = 69.74                                 # prices.md s0


def ms(c, ns):
    return c * ns / 1e6


def tier(name, rows):
    tot = sum(v for _, v in rows)
    print(f"\n{name}")
    for k, v in rows:
        print(f"  {k:62s} {v:8.3f}")
    print(f"  {'TOTAL':62s} {tot:8.3f}")
    return tot


out = {}
print(f"x1 counts: d2 {d2:,} (R2 atoms {d2_r2:,}); Open steps {steps:,} = {steps/d2:.4f} d2; duplicates {steps-d2:,}"
      f" ({(steps-d2)/steps:.1%} of steps)")
print(f"refined LB (private junctions, 8-block ratio {priv_ratio:.4f}) ~ {lb_priv:,} -> Open/LB {steps/lb_priv:.4f}")
print(f"forward strip-trie (prefix-sharing simulation): 8 fresh blocks {trie8:,} = {trie8/p8_8:.4f} P8 steps; x1 (P10"
      f" native) {tpsi:,} = {tpsi/steps:.3f}x Open steps = {tpsi/d2:.3f}x d2; own lookups {p10_lookups:,} ="
      f" {p10_lookups/steps:.3f}x; tower floors {floors:,} = {floors/steps:.2f}x; P8 steps {p8:,} = {p8/steps:.2f}x")

# Like-for-like tiers: same unit prices for Open and for a bound-achieving construction (only the event count moves)
openS = tier("Open, stage prices (s3)", [("strips x elim_construct 11.69", ms(strips, P["construct_stage"])),
                                          ("steps x elimination 11.00", ms(steps, P["step_stage"])),
                                          ("bands x elim_seal 11.68", ms(bands, P["seal_stage"]))])
lbS = tier("Bound-achieving order, stage prices", [("strips x 11.69", ms(strips, P["construct_stage"])),
                                                    ("d2 compositions x 11.00", ms(d2, P["step_stage"])),
                                                    ("bands x 11.68", ms(bands, P["seal_stage"]))])
openF = tier("Open, i9 floors (s3)", [("strips x 7.79", ms(strips, P["construct_floor"])),
                                       ("steps x 5.33", ms(steps, P["step_floor"])),
                                       ("bands x 5.92", ms(bands, P["seal_floor"]))])
lbF = tier("Bound-achieving order, i9 floors", [("strips x 7.79", ms(strips, P["construct_floor"])),
                                                 ("d2 compositions x 5.33", ms(d2, P["step_floor"])),
                                                 ("bands x 5.92", ms(bands, P["seal_floor"]))])


def bstar(events, label, ev_price, ev_name):
    return tier(label, [
        ("strip images to F order: strips x radix_pass_8b 4.1 [A-radix]", ms(strips, P["radix8"])),
        ("gap atoms (R-blocks, I-gaps): records x word_copy_le16 0.52 [A5]", ms(gaps, P["rec16"])),
        (f"compositions x {ev_name}", ms(events, ev_price)),
        ("word refs: 12 B rule per composition x 0.017/B", ms(events * 12, P["byte"])),
        ("band records x word_copy_le16 0.52 [A5]", ms(bands, P["rec16"])),
        ("inline words <=16 B x 0.52 [A-words]", ms(short_b, P["rec16"])),
        ("LONG bytes copy 0.017 + hash 0.0624; probes x 0.67 [A-words, A6]",
         ms(long_bytes, P["byte"] + P["hashB"]) + ms(long_b, P["l1hop"])),
    ])


bS = bstar(d2, "B* best possible in M: d2 compositions at the cheapest measured realised step (v6 4.50)",
           P["step_v6"], "elim_step_l2_v6 4.50 (realised)")
oS = bstar(steps, "Open's counts at the same B* primitives", P["step_v6"], "elim_step_l2_v6 4.50")
bH = bstar(d2, "Rejected: d2 compositions at ONE MLP HOP (allowance, not realised: P9)", P["hop_l2"], "hop 1.33")
bP9a = bstar(d2, "P9 realisation x5 on the hop (6.65 ns/event)", 5 * P["hop_l2"], "hop x5 = 6.65")
bP9b = bstar(d2, "P9 realisation x15 on the hop (19.95 ns/event)", 15 * P["hop_l2"], "hop x15 = 19.95")
bSeal = tier("B* with band emission at the realised seal floor 5.92/band (P10: per-band work is not a record copy)", [
    ("strip images to F order x radix_pass_8b 4.1 [A-radix]", ms(strips, P["radix8"])),
    ("gap atoms x 0.52 [A5]", ms(gaps, P["rec16"])),
    ("d2 compositions x elim_step_l2_v6 4.50", ms(d2, P["step_v6"])),
    ("word refs 12 B x 0.017", ms(d2 * 12, P["byte"])),
    ("bands x elim_seal floor 5.92", ms(bands, P["seal_floor"])),
    ("LONG bytes copy+hash, probes [A-words, A6]", ms(long_bytes, P["byte"] + P["hashB"]) + ms(long_b, P["l1hop"]))])
simd_lo, simd_hi = 3.5 * P["hop_l2"], 6.0 * P["hop_l2"]
bSimd = tier("d2 compositions at the P9.3 SIMD realisation (3.5-6x hop -> 4.66-7.98 ns), composition term only", [
    ("d2 x 4.66 (lo)", ms(d2, simd_lo)), ("d2 x (7.98 - 4.66) (hi - lo)", ms(d2, simd_hi - simd_lo))])
simF = tier("Simulation subclass, forward strip-trie (P10 x1 own lookups), P9.3 SIMD lo 4.66/event", [
    ("strip images to F order x 4.1", ms(strips, P["radix8"])),
    ("own lookups x 4.66", ms(p10_lookups, simd_lo)),
    ("band records x 0.52", ms(bands, P["rec16"]))])
simV6 = tier("Simulation subclass, forward strip-trie, at the v6 step 4.50 (optimistic)", [
    ("strip images to F order x 4.1", ms(strips, P["radix8"])),
    ("own lookups x 4.50", ms(p10_lookups, P["step_v6"])),
    ("band records x 0.52", ms(bands, P["rec16"]))])

print("\n== decision numbers (x1 ms, pf) ==")
lev = dict(stage=openS - lbS, floor=openF - lbF, bstar=oS - bS)
for k, v in lev.items():
    print(f"  order/structure lever at {k:5s} prices: {v:6.2f} ms = {v/BAR:.2f} bars")
print(f"  best possible construction in M (B*, CONDITIONAL): {bS:.2f} ms; vs Strips->Bands budget {BUDGET}: margin "
      f"{BUDGET-bS:.2f}; vs replaced {REPLACED}: ceiling of ANY construction saving {REPLACED-bS:.2f} ms "
      f"({(REPLACED-bS)/BAR:.2f} bars), of which order/structure <= {lev['stage']:.2f} at stage prices; "
      f"10 GB/s needs {NEED_10G} -> unreachable from this hole")
print(f"  share of Open's own per-unit price gap (Open stage {openS:.2f} -> Open at B* {oS:.2f}): {openS-oS:.2f} ms")
print(f"  B* with realised seal floor per band: {bSeal:.2f} ms; composition term at P9.3 SIMD realisation"
      f" {ms(d2, simd_lo):.2f}-{ms(d2, simd_hi):.2f} ms (vs v6 {ms(d2, P['step_v6']):.2f}, floor {ms(d2, P['step_floor']):.2f})")
print(f"  simulation subclass (forward strip-trie, P10 count) at SIMD lo: {simF:.2f} ms; at v6 4.50: {simV6:.2f};"
      f" its composition term {ms(p10_lookups, P['step_v6']):.2f} vs Open steps at v6 {ms(steps, P['step_v6']):.2f}")
print(f"  VM reject check (P9): d2/block {d2/233:,.0f} x 7.9 ns = {d2/233*7.9/1000:.1f} us/block vs Open replaced share"
      f" 205-300 us/block -> the bound does not reject a d2-event construction at the floor-step price")
json.dump(dict(d2=d2, steps=steps, lb_priv=lb_priv, tpsi=tpsi, openS=openS, lbS=lbS, openF=openF, lbF=lbF,
               bstar=bS, bstar_seal=bSeal, open_bstar=oS, hop=bH, p9x5=bP9a, p9x15=bP9b, sim_simd=simF, sim_v6=simV6,
               lever=lev),
          open(HERE + "price.json", "w"), indent=1)
