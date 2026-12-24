"""R7 segment-stitch-delivery: delivery price list (x1 ms pf, 233 Open blocks, i9 10T prices) and F2 fit.

Every constant is a cited row: map/prices.md (section, i9-prices line), principal P9.3/P10.2, R1 oracle-price-list
(OPL) and its check, R4 feasibility-envelope check, R5 band-record-floor (record-emission method), census-text
per-block z/r (read-only). Arithmetic only.   usage: python3 ssd_price.py > price.out
"""
import glob

# ---- exact counts (x1) -----------------------------------------------------------------------------------
z = 5_824_154            # greedy LZ77 phrases (OPL / census-text s0)
literals = 20_533        # LZ77 literals (OPL check)
copies = z - literals
r = 15_141_602           # maximal L runs (prices.md s1)
n = 209_697_662          # BWT rows (prices.md s1)
blocks = 233

zb, rb = [], []
for f in sorted(glob.glob("/home/user/mibz2/research/inversion-discovery/map/census-text/results/lz_corpus.[0-3].tsv")):
    lines = open(f).read().splitlines()
    head = lines[0].split("\t")
    iz, il, ir = head.index("z"), head.index("literals"), head.index("r")
    for ln_ in lines[1:]:
        c = ln_.split("\t")
        zb.append((int(c[iz]), int(c[il])))
        rb.append(int(c[ir]))
assert len(zb) == blocks and sum(a for a, _ in zb) == z and sum(b for _, b in zb) == literals and sum(rb) == r

# ---- prices (ns, 10T) ---------------------------------------------------------------------------------------
chase_pf = 1.433         # Open chase stage per visit, pf (prices.md s4 row "Open chase stage", i9f:56-58)
chase_floor = 0.9326     # chase 10T headroom floor (prices.md s3 floor column; VLB c_v)
mlp_l1, mlp_l2, mlp_l3 = 0.67, 1.33, 4.45   # rand_hop_mlp_open_l1/l2/l3 (i9p:4954/4961/4968)
dep_l2, dep_l3 = 3.91, 21.27                # rand_hop_l2_128k (i9p:4912), rand_hop_l3_1m (i9p:4919)
radix = 2.9              # radix_pass_4b per item per pass (i9p:5111)
store_B = 0.017          # output stores floor per byte (prices.md s0 "stores 3.56 (0.017 ns/B)")
ctl_lo = 0.175           # cheapest catalogue per-element streaming kernel cmp8_ssse3 (prices.md s5)
ctl_hi = 8 * 0.0513 * 1.6  # >= 8 uops/record (pack 4, store 1, pointer 1, class 2) x A-uop 0.0513 (R4 M0) x P9.3 1.6
emit_pess = 5.0          # P10.2 measured emission per band record (VM; word copy + 5 stores): pessimistic only
rank512 = 5.07           # rank512 per query (prices.md s5, 1T)
psum = 0.296             # psum_avx2 per element (prices.md s5)
bmiss = 3.65             # branch_miss 10T (i9p:5146)
start_ctl = 20.0         # P10.2 band-start control 15-20 ns (VM, realised): segment-start analog, upper
p93 = 2.85               # P9.3 realised interval-walk event (sensitivity only; a chase hop is not one)

def ms(count, ns):
    return count * ns / 1e6

cap, K_chk, K_cand = 119.16, 47.15, 34.09
A10, A10c = cap - K_chk, cap - K_cand
Amax, Amax_hc = 180.85 - K_chk, 132.12

print(f"# Delivery price list (x1 ms pf; z = {z:,} records, {copies:,} copies; r = {r:,})\n")
E_lo, E_hi = ms(z, 8 * store_B + ctl_lo), ms(z, 16 * store_B + ctl_hi)
E_p = ms(z, emit_pess)
def C(K):
    return ms(K * blocks, bmiss), ms(K * blocks, start_ctl)
P96 = ms(96 * blocks, psum)
RB = ms(copies, mlp_l1)
def residency(items, Bper, cap_kib=256):
    tot, fz = 0.0, 0.0
    for x in items:
        f = max(0.0, 1.0 - cap_kib * 1024 / (Bper * x))
        tot += x * ((1 - f) * mlp_l2 + f * mlp_l3)
        fz += f * x
    return tot / 1e6, fz / sum(items)
ch_res, fz12 = residency([a for a, _ in zb], 12)
ch_res192, fz12_192 = residency([a for a, _ in zb], 12, 192)
g_res = sum((a - b) * ((1 - max(0.0, 1 - 262144 / (12 * a))) * mlp_l2 + max(0.0, 1 - 262144 / (12 * a)) * mlp_l3)
            for a, b in zb) / 1e6
G_lo, G_hi = g_res * chase_floor / mlp_l2, g_res
CH = {96: (ms(z, chase_floor), max(ms(z, chase_pf), ch_res / 0.875)),
      256: (ms(z, chase_floor), max(ms(z, chase_pf), ch_res / 0.949))}
CV = (ms(z, mlp_l2), ms(z, rank512))
RX = ms(2 * z, radix)
SC = ms(z, mlp_l3) + ms(n / 8, 0.006)

print("| component | low | high | basis |")
print("|---|---:|---:|---|")
rows = [
    ("E record emission (8-16 B, text order per segment)", E_lo, E_hi,
     "z x (B x 0.017 stores floor + control 0.175 cmp8_ssse3 .. 8 uops x 0.0513 x 1.6); R5 band-record-floor F0 method"),
    ("E pessimistic (P10.2 VM emission 5 ns/record)", E_p, E_p, "rejection-only"),
    ("C segment control, 96 anchors/block", *C(96), "22,368 starts x branch_miss 3.65 (i9p:5146) .. 20 ns (P10.2 band start, VM)"),
    ("C segment control, 256 anchors/block", *C(256), "59,648 starts, same"),
    ("P prefix sums over segment lengths (96)", P96, P96, "22,368 x psum_avx2 0.296 (s5)"),
    ("RB re-basing base[seg] + offset (if sources segment-relative)", 0.0, RB, "0 .. copies x L1 MLP 0.67 (i9p:4954)"),
    ("CH successor chase, 96 anchors", *CH[96],
     f"floor 0.9326 .. max(Open stage 1.433 pf, residency L2 1.33/L3 4.45 at 12 B, L3 share {fz12:.3f}, /lane eff 0.875)"),
    ("CH successor chase, 256 anchors", *CH[256], "same, /lane eff 0.949"),
    ("CH sensitivity: L2 share 192 KiB (96 anchors)", ch_res192 / 0.875, ch_res192 / 0.875, f"L3 share {fz12_192:.3f}"),
    ("CH sensitivity: hop at P9.3 2.85 (not an interval-walk event)", ms(z, p93), ms(z, p93), "P9.3"),
    ("G source-time gathers (sources as (record, offset))", G_lo, G_hi, "copies x residency price; low scaled to the chase floor"),
    ("CV successor row -> record index", *CV, "z x L2 MLP 1.33 .. rank512 5.07"),
    ("RX radix reorder by time, 2 passes", RX, RX, "2 z x 2.9 (i9p:5111; OPL check)"),
    ("SC scatter by time into n slots + bitmap scan", SC, SC, "z x 4.45 (i9p:4968; OPL check) + n/8 x 0.006"),
    ("single dependent chain (no anchors)", ms(z, dep_l2), ms(z, dep_l3), "z x 3.91 (i9p:4912) .. 21.27 (i9p:4919)"),
]
for nm, lo, hi, basis in rows:
    print(f"| {nm} | {lo:.2f} | {hi:.2f} | {basis} |")

c96, c256 = C(96), C(256)
P256 = ms(256 * blocks, psum)
variants = [
    ("D0 walk-shaped, absolute sources", E_lo + c96[0] + P96, E_hi + c96[1] + P96),
    ("D0 walk-shaped, segment-relative sources", E_lo + c96[0] + P96, E_hi + c96[1] + P96 + RB),
    ("D0 at P10.2 pessimistic emission", E_p + c96[0] + P96, E_p + c96[1] + P96 + RB),
    ("D-stitch(96), successor indices, (record, offset) sources", CH[96][0] + G_lo + E_lo + c96[0] + P96,
     CH[96][1] + G_hi + E_hi + c96[1] + P96 + RB),
    ("D-stitch(256)", CH[256][0] + G_lo + E_lo + c256[0] + P256, CH[256][1] + G_hi + E_hi + c256[1] + P256 + RB),
    ("D-stitch(96), absolute-time sources (no G)", CH[96][0] + E_lo + c96[0] + P96, CH[96][1] + E_hi + c96[1] + P96),
    ("D-rows(96) (successor rows)", CH[96][0] + G_lo + E_lo + c96[0] + P96 + CV[0],
     CH[96][1] + G_hi + E_hi + c96[1] + P96 + RB + CV[1]),
    ("D-time radix ((record, offset) sources)", RX + G_lo, RX + G_hi),
    ("D-time radix (absolute sources)", RX, RX),
    ("D-time scatter (absolute sources)", SC, SC + E_hi),
]
print("\n# Delivery variants against the F2 allowances\n")
print("| variant | x1 ms | ns/run | share of A_10 72.01 | left of A_10, ns/run | left of A_10(K 34.09) 85.07, ns/run | share of the 8.73 ns/run bar |")
print("|---|---:|---:|---:|---:|---:|---:|")
for nm, lo, hi in variants:
    print(f"| {nm} | {lo:.2f}-{hi:.2f} | {lo*1e6/r:.2f}-{hi*1e6/r:.2f} | {lo/A10*100:.1f}-{hi/A10*100:.1f}% | "
          f"{(A10-hi)*1e6/r:.2f}-{(A10-lo)*1e6/r:.2f} | {(A10c-hi)*1e6/r:.2f}-{(A10c-lo)*1e6/r:.2f} | "
          f"{lo*1e6/r/8.73*100:.1f}-{hi*1e6/r/8.73*100:.1f}% |")
print(f"\nA_10 = {cap} - {K_chk} = {A10:.2f} ms = {A10*1e6/r:.2f} ns/run; A_10(K {K_cand}) = {A10c:.2f}; "
      f"A_max = {Amax:.2f} ({Amax*1e6/r:.2f} ns/run), haircut {Amax_hc} ({Amax_hc*1e6/r:.2f} ns/run)")
ds_core = (CH[96][0] + E_lo + c96[0], CH[96][1] + E_hi + c96[1])
print(f"like-for-like relief of the stitch over the radix (both carry G; the radix's last pass writes the stream): "
      f"{RX - ds_core[1]:.2f} .. {RX - ds_core[0]:.2f} ms (radix {RX:.2f} vs chase+emission+control "
      f"{ds_core[0]:.2f}-{ds_core[1]:.2f})")

print("\n# Cheapest known acquisition: S_B bookkeeping-free stepping (VLB C4, free sources labelled; R4 check s5)")
SB_body_cap = 127.9
print(f"cap basis: acquisition >= {SB_body_cap - K_cand:.2f} ms; with K {K_chk}: {SB_body_cap - K_cand + K_chk:.2f} vs {cap} "
      f"(over by {SB_body_cap - K_cand + K_chk - cap:.2f}); + D0 -> over by "
      f"{SB_body_cap - K_cand + K_chk - cap + variants[0][1]:.2f}-{SB_body_cap - K_cand + K_chk - cap + variants[1][2]:.2f}")
lo_m, cen, hi_m = -1.56, 0.14, 1.84
d0lo, d0hi, d0rb = variants[0][1], variants[0][2], variants[1][2]
print(f"hard floors (R4 check: central +{cen}, range {lo_m}..+{hi_m}): with D0 {d0lo:.2f}-{d0hi:.2f}: central "
      f"{cen-d0hi:+.2f}..{cen-d0lo:+.2f}, range {lo_m-d0hi:+.2f}..{hi_m-d0lo:+.2f}; with segment-relative sources "
      f"(D0 high {d0rb:.2f}) range low {lo_m-d0rb:+.2f}; at P10.2 pessimistic emission range "
      f"{lo_m-variants[2][2]:+.2f}..{hi_m-variants[2][1]:+.2f}")

print("\n# Segment-independent parsing (sources restricted to the own segment; 8-block exact z_seg/z)")
for K, f in ((16, 1.887), (96, 3.524), (256, 5.184)):
    print(f"K={K}: records x{f:.3f}: K_class copies 19.43 ms (OPL) -> >= {19.43*f:.1f} ms (+{19.43*(f-1):.1f}); "
          f"emission x{f:.3f}; extra records {z*(f-1):,.0f}")

print("\n# Overlap R6 a-ind-census: the same stitch over pi_H (successor on run heads, r items, 8 B entries)")
hH, fH = residency(rb, 8)
print(f"chase floor {ms(r, chase_floor):.2f}, Open stage {ms(r, chase_pf):.2f}, residency {hH:.2f} (L3 share {fH:.3f}), "
      f"/0.875 {hH/0.875:.2f}; emission {ms(r, 8*store_B+ctl_lo):.2f}-{ms(r, 16*store_B+ctl_hi):.2f}; radix of r items "
      f"{ms(2*r, radix):.2f}; R5's SA-sample text order of heads+tails (1.2833 r) by L3 scatter + scan: 91.5")
