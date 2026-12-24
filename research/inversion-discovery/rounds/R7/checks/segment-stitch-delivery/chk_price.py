"""Check repricing of R7 segment-stitch-delivery (arithmetic only; x1 ms pf, 233 blocks, i9 10T prices).

Prices: map/prices.md rows (cited), principal P9.3 / P10.2, R4 feasibility-envelope check s5 (S_B window),
R1 visit-lower-bound gaps2.jsonl (S_B visits V and z_B, read-only), census-text per-block z (read-only).
usage: python3 chk_price.py > chk_price.out
"""
import glob
import json

z, literals = 5_824_154, 20_533        # census-text / OPL
copies = z - literals
r = 15_141_602
blocks = 233
A10 = 119.16 - 47.15                    # cap - K_check (R1 RANKING-2 correction 3)

zb = []
for f in sorted(glob.glob("/home/user/mibz2/research/inversion-discovery/map/census-text/results/lz_corpus.[0-3].tsv")):
    rows = open(f).read().splitlines()
    h = rows[0].split("\t")
    for x in rows[1:]:
        c = x.split("\t")
        zb.append(int(c[h.index("z")]))
assert len(zb) == blocks and sum(zb) == z

# S_B visits and records (R1 VLB gaps2.jsonl, scaled to x1 by m as VLB does)
R = [json.loads(l) for l in open("/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound/gaps2.jsonl")]
s = 26567581 / sum(x["m"] for x in R)
V128 = sum(x["B128"][0] for x in R) * s
V255 = sum(x["B255"][0] for x in R) * s
zB = sum(x["zB"] for x in R) * s

ms = lambda count, ns: count * ns / 1e6
# prices
store_B = 0.017        # stores floor per byte (prices.md s0)
cmp8 = 0.175           # cmp8_ssse3 per element (prices.md s5)
uop = 0.0513           # A-uop (R4 M0, as the candidate)
p93 = 1.6              # P9.3 realisation factor on uop floors (as the candidate)
bmiss = 3.65           # branch_miss 10T (i9p:5146)
chase_pf = 1.433       # Open chase stage pf (i9f:56-58)
mlp_l1, mlp_l2, mlp_l3 = 0.67, 1.33, 4.45   # i9p:4954/4961/4968
rank512 = 5.07         # prices.md s5
radix = 2.9            # radix_pass_4b 10T (i9p:5111)
psum = 0.296           # psum_avx2 (s5)
seq_rw = 0.006         # seq_read_l1l2_byte 10T (i9p:4874), used for an extra pass over 24 B/record
start_ctl = 20.0       # P10.2 band-start control (VM, realised), upper


def residency(Bper, cap_kib, items=zb, k=None):
    tot = 0.0
    for x in items:
        f = max(0.0, 1.0 - cap_kib * 1024 / (Bper * x))
        tot += x * ((1 - f) * mlp_l2 + f * mlp_l3)
    return tot / 1e6


out = []
P = lambda *a: out.append(" ".join(str(x) for x in a))

P("# 1. Recomputed candidate components (sanity)")
E_lo, E_hi = ms(z, 8 * store_B + cmp8), ms(z, 16 * store_B + 8 * uop * p93)
C96 = (ms(96 * blocks, bmiss), ms(96 * blocks, start_ctl))
P96 = ms(96 * blocks, psum)
res12_256, res12_192 = residency(12, 256), residency(12, 192)
eff_c, eff_chk = 0.875, 0.847          # candidate 8-block mean; this check's 5 fresh blocks (chk_counts.jsonl)
CH_c = (ms(z, 0.9326), max(ms(z, chase_pf), res12_256 / eff_c))
G_c = (res12_256 * copies / z * 0.9326 / mlp_l2, res12_256 * copies / z)
P(f"E {E_lo:.2f}-{E_hi:.2f}  C96 {C96[0]:.2f}-{C96[1]:.2f}  P96 {P96:.2f}  CH {CH_c[0]:.2f}-{CH_c[1]:.2f}  G {G_c[0]:.2f}-{G_c[1]:.2f}")
P(f"radix 2z x 2.9 = {ms(2 * z, radix):.2f}; scatter z x 4.45 + n/8 x 0.006 = {ms(z, mlp_l3) + ms(209697662 / 8, 0.006):.2f}")

P("\n# 2. Realised D-stitch (successor INDEX links, (record, offset) sources)")
E_real = (E_hi, ms(z, 1.0))            # P10.2: ~5 ns per band = ~5 record pushes + word copy -> ~1 ns per push
CH_real = (max(ms(z, chase_pf), res12_256 / eff_chk), res12_192 / eff_chk)
G_sep = (res12_256 * copies / z + ms(z, 24 * seq_rw), res12_192 * copies / z + ms(z, 24 * seq_rw))
G_l3 = ms(copies, mlp_l3)
CHK = ms(copies, 2 * uop * p93)        # consumer source check: 0 <= src < t and src segment on the root chain
P(f"E realised {E_real[0]:.2f}-{E_real[1]:.2f} (P10.2 per push ~1 ns; the candidate's 29.12 'pessimistic' is 5 pushes per record)")
P(f"CH realised {CH_real[0]:.2f}-{CH_real[1]:.2f} (Open chase stage / residency 12 B at 256 or 192 KiB L2 share, lane eff {eff_chk})")
P(f"G as own pass (L2 share 256/192 KiB + 24 B/record sequential) {G_sep[0]:.2f}-{G_sep[1]:.2f}; G inside the consumer "
  f"(rec table evicted by the 900 KB output window) up to copies x L3 MLP = {G_l3:.2f}")
P(f"source bound check (memory safety; unstated) {CHK:.2f}")
DS_idx = (E_real[0] + CH_real[0] + C96[1] + P96 + G_sep[0] + CHK,
          E_real[1] + CH_real[1] + C96[1] + P96 + G_sep[1] + CHK)
DS_idx_noG = (DS_idx[0] - G_sep[0], DS_idx[1] - G_sep[1])
P(f"D-stitch(96) index links realised: {DS_idx[0]:.2f}-{DS_idx[1]:.2f}  (without G: {DS_idx_noG[0]:.2f}-{DS_idx_noG[1]:.2f})"
  f"  candidate 14.62-32.06 (7.33-17.78)")

P("\n# 3. The form a non-walk constructor holds: successor ROWS (M1/M3, P11.2) -> D-rows")
CV_real = (ms(z, mlp_l2 + 6 * uop * p93), ms(z, rank512))
DR = (DS_idx[0] + CV_real[0], DS_idx[1] + CV_real[1])
P(f"CV row->index rank realised {CV_real[0]:.2f}-{CV_real[1]:.2f} (1 L2 gather + ~6 uops x 1.6 .. rank512)")
P(f"D-rows(96) realised: {DR[0]:.2f}-{DR[1]:.2f} ; central {(DR[0] + DR[1]) / 2:.2f}")
RXG = (ms(2 * z, radix) + G_sep[0] + CHK, ms(2 * z, radix) + G_sep[1] + CHK)
SCG = (ms(z, mlp_l3) + ms(209697662 / 8, 0.006) + G_sep[0] + CHK,
       ms(z, mlp_l3) + ms(209697662 / 8, 0.006) + G_sep[1] + E_real[1] + CHK)
P(f"comparators with the same G and check: radix {RXG[0]:.2f}-{RXG[1]:.2f}; scatter {SCG[0]:.2f}-{SCG[1]:.2f}")
P(f"relief of D-stitch(index) over radix: {RXG[0] - DS_idx[1]:.2f} .. {RXG[1] - DS_idx[0]:.2f}; over scatter: "
  f"{SCG[0] - DS_idx[1]:.2f} .. {SCG[1] - DS_idx[0]:.2f}")
P(f"relief of D-rows over radix: {RXG[0] - DR[1]:.2f} .. {RXG[1] - DR[0]:.2f}; over scatter: {SCG[0] - DR[1]:.2f} .. {SCG[1] - DR[0]:.2f}")
P(f"shares of A_10 {A10:.2f}: D-stitch(index) {DS_idx[0] / A10 * 100:.1f}-{DS_idx[1] / A10 * 100:.1f}%; D-rows "
  f"{DR[0] / A10 * 100:.1f}-{DR[1] / A10 * 100:.1f}% ({DR[0] * 1e6 / r:.2f}-{DR[1] * 1e6 / r:.2f} ns/run of 4.76)")

P("\n# 3b. D0 realised where every lane step is a record (tour lanes over records); lanes cannot know absolute times,")
P("#     so re-basing is never 0 for K > 1; consumer source check included")
RB_real = (ms(copies, 2 * uop * p93), ms(copies, mlp_l1))
D0_real = (E_real[0] + C96[1] + P96 + RB_real[0] + CHK, E_real[1] + C96[1] + P96 + RB_real[1] + CHK)
P(f"D0 realised: {D0_real[0]:.2f}-{D0_real[1]:.2f} (candidate 1.90-9.75; its 'P10.2 pessimistic' 29.21-33.46 over-applies 5 ns/band)")
P("\n# 3c. Non-orbit-local links (R7 cycle-certificate): the D-stitch test is not a certificate; cheapest certificate")
cert = (72.01 - 65.20, 72.01 - 16.50)
P(f"certificate {cert[0]:.2f} (class-H floor at chase_k4) .. {cert[1]:.2f} (Open's split at floors, cheapest found)")
P(f"D-rows + certificate: {DR[0] + cert[0]:.2f}-{DR[1] + cert[1]:.2f} vs A_10 {A10:.2f}")

P("\n# 4. D0 inside S_B bookkeeping-free stepping (R4 check s5 window: central +0.14, range -1.56..+1.84, hard floors)")
P(f"S_B: V = {V128 / 1e6:.2f}M visits (L=128) / {V255 / 1e6:.2f}M (L=255), z_B = {zB / 1e6:.3f}M records: "
  f"{V128 / zB:.1f} / {V255 / zB:.1f} visits per record")
D0_c_floor = ms(z, 8 * store_B + cmp8) + C96[0] + ms(96 * blocks, psum)
D0_zB_floor = ms(zB, 8 * store_B + cmp8) + C96[0] + ms(96 * blocks, psum)
P(f"candidate D0 floor (z records) {D0_c_floor:.2f} -> best corner {1.84 - D0_c_floor:+.2f}; with z_B records "
  f"{D0_zB_floor:.2f} -> best corner {1.84 - D0_zB_floor:+.2f} (wiring credit refused: the wiring store builds the "
  f"link table before the walk; it cannot also be the walk's record store)")
RB_floor = ms(zB, 2 * uop)             # base[seg] L1 load + add per copy, uop floor (lanes cannot know absolute times)
for nmV, V in (("L=128", V128), ("L=255", V255)):
    for nm, ctl in (("1 uop/visit (ptr += flag)", ms(V, uop)), ("2 uops/visit (store + ptr add)", ms(V, 2 * uop)),
                    ("branchy: 1 mispredict/record", ms(zB, bmiss))):
        d0 = ms(zB, 8 * store_B) + ctl + C96[0] + ms(96 * blocks, psum) + RB_floor
        P(f"  {nmV} {nm}: D0 = {d0:.2f} -> S_B range {-1.56 - d0:+.2f}..{1.84 - d0:+.2f}, central {0.14 - d0:+.2f}")

P("\n# 5. Record-table residency (233 blocks, census-text z)")
for Bp in (8, 12, 16):
    fit = [x for x in zb if x * Bp <= 262144]
    P(f"{Bp} B: {len(fit)}/233 blocks fit 256 KiB; {sum(fit) / z:.3f} of records")
zs = sorted(zb)
P(f"z_b min {zs[0]} median {zs[116]} max {zs[-1]}")
print("\n".join(out))
