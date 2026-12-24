#!/usr/bin/env python3
"""R6 completeness-audit: every charged number in completeness-audit.md (arithmetic; reads the two count files).

Prices (ns per unit; map/prices.md rows cited inline): s4 i9 primitives 1T/10T, s3 stage table (pf), i9f floors,
P9 realisation (17 cycles per interval-walk/composition event at 4.881 GHz, principal/notes.md P9), catalogue s5.
Counts x1 (233 blocks): BRIEF / R4 envelope.py constants; 8-block ratios from grammar_sizes.jsonl, rc_pieces.jsonl.
Usage: python3 price.py > price.txt
"""
import json
import math
import os

D = os.path.dirname(os.path.abspath(__file__))

# ---- x1 counts (R4 feasibility-envelope envelope.py; BRIEF)
n = 209_697_662
r = 15_141_602
m = 26_567_581
z = 5_824_154
thin = 14_386_587
CAP = 119.16          # Runs->Output 10 GB/s cap, pf
OPEN = 188.90         # Open Runs->Output pf (holes)
K = 34.09             # K_class consumer (OPL row 1), envelope.py:129
RV = 3.155            # ns per rule visit (OPL row 12), envelope.py:186
GHZ = 4.881           # i9 10T clock (i9f)
P9 = 17 / GHZ         # realised interval-walk / composition event floor (P9)
FRONT = 11.70         # pass1 hard floor 3.97 cyc per thin run (R4 envelope, floor-priced variant)
F2_A = 85.07          # F2 acquisition cap (R4 envelope)
D1 = 13.85            # universal floor: stores + CRC + reads (R4 envelope F0)

# ---- prices
radix4 = (2.1, 2.9)          # radix_pass_4b per item per pass, i9p:5111
mlp_l1 = (0.60, 0.67)        # rand_hop_mlp_open_l1, i9p:4954
mlp_l2 = (1.15, 1.33)        # rand_hop_mlp_open_l2, i9p:4961
mlp_l3 = (4.05, 4.45)        # rand_hop_mlp_open_l3, i9p:4968
conj = 6.1                   # conjugate_row_4b_l3 10T, i9p:5125
hist = 0.354                 # hist_tiled per byte, catalogue s5 (1 pinned core)
psum = 0.296                 # psum_avx2 per run, catalogue s5 (cheapest per-run vector op on the sheet)
wcopy16 = 0.52               # word_copy_le16 10T, i9p:4975
hash_intern = 75.0           # hash_intern_word 10T, i9p:5104
elim_floor = 5.326777299733661   # elimination floor 10T per step (i9f:162 via envelope.py)
chase_pf = 1.433             # chase stage pf per m (s3; 38.07 ms)
chase_floor = 0.9325514595615774  # chase floor 10T per m (i9f)
spell_pf = 2.275             # spell_settle pf per m (s3; 60.43 ms)
spell_floor = 1.184183568940791   # spell_settle floor 10T per m (i9f)


def ms(cnt, ns):
    return cnt * ns / 1e6


def load(fn):
    return [json.loads(x) for x in open(os.path.join(D, fn))]


gs = load("grammar_sizes.jsonl")
rp = load("rc_pieces.jsonl")
R8 = sum(d["r"] for d in gs)
Z8 = sum(d["z"] for d in gs)
N8 = sum(d["n"] for d in gs)
M8 = sum(d["m"] for d in gs)
G8 = sum(d["g_rc_min"] for d in gs)
G8mean = sum(sum(d["g_rc_seeds"]) / 3 for d in gs)
E8 = sum(d["e"] for d in gs)
MR8 = sum(d["mr_nodes"] for d in gs)
assert R8 == sum(d["r"] for d in rp)
comp_all = sum(d["sum_composed_all"] for d in rp) / R8
comp_m = sum(d["sum_composed_to_m"] for d in rp) / R8
touch_m = sum(d["sum_touched_to_m"] for d in rp) / R8
piece_all = sum(d["sum_pieces_all"] for d in rp) / R8
piece_m = sum(d["sum_pieces_to_m"] for d in rp) / R8
rules_m = sum(d["traj"][d["round_to_m"] - 1][4] for d in rp) / R8
len_m = sum(d["traj"][d["round_to_m"] - 1][1] for d in rp) / M8

print("## 8 fresh blocks (fit 19 83 147 192; held-out 239 275 329 401)")
print(f"sum n {N8:,}  r {R8:,}  m {M8:,} ({M8/R8:.3f} r)  z {Z8:,} ({Z8/R8:.3f} r; n/z {N8/Z8:.1f})")
for d in gs:
    print(f"  block {d['id']:3d}: r {d['r']:6,}  z {d['z']:6,}  g_rc {d['g_rc_min']:6,} = {d['g_rc_min']/d['r']:.3f} r"
          f" = {d['g_rc_min']/d['z']:.2f} z  | CDAWG e {d['e']:7,} = {d['e']/d['r']:.3f} r, maximal repeats "
          f"{d['mr_nodes']:6,} = {d['mr_nodes']/d['r']:.3f} r")

print("\n## H1. F3 'BWT-derived RLSLP' (envelope: 0.274 n = 57.46M rules, 215.4 ms with free acquisition)")
bound = r * math.log2(n / r)
print(f"r log2(n/r) = {bound/1e6:.2f}M = {bound/r:.3f} r = {bound/n:.4f} n  (an O() UPPER bound, constant 1)")
g_ratio = G8 / R8
gx1 = g_ratio * r
print(f"counted recompression RLSLP (Jez, best-of-4 partitions, min of 3 seeds): {G8:,} = {g_ratio:.4f} r = "
      f"{G8/Z8:.3f} z = {G8/N8:.4f} n (seed mean {G8mean/R8:.4f} r); {g_ratio/(bound/r):.3f} of r log2(n/r)")
cons = K + ms(gx1, RV)
A = CAP - cons
print(f"x1 by r-ratio: g = {gx1/1e6:.2f}M (by z-ratio {G8/Z8*z/1e6:.2f}M); consumer K + RV g = {K} + {ms(gx1, RV):.2f}"
      f" = {cons:.2f} ms; acquisition allowance A = {A:.2f} ms = {A/r*1e6:.3f} ns/run = {A/r*1e6*GHZ:.1f} cyc/run"
      f" = {A/gx1*1e6:.2f} ns/rule (free acquisition: {cons:.2f} < cap)")
print(f"F3 general cap (envelope) g <= {(CAP-K)/RV:.2f}M = {(CAP-K)/RV*1e6/r:.3f} r; counted g is "
      f"{gx1/((CAP-K)/RV*1e6):.3f} of it")

print("\n## H1'. Recompression on runs as the RLSLP constructor (counts rc_pieces.jsonl)")
print(f"composed pieces, all rounds {comp_all:.3f} r; pieces scanned, all rounds {piece_all:.3f} r")
c_p9, c_el, c_l2 = ms(comp_all * r, P9), ms(comp_all * r, elim_floor), ms(comp_all * r, mlp_l2[1])
scan = ms(piece_all * r, psum)
print(f"compositions x P9 {P9:.3f} = {c_p9:.2f}; x elim floor 5.33 = {c_el:.2f}; x one L2 MLP hop 1.33 "
      f"(allowance, P9 says not realisable) = {c_l2:.2f}")
print(f"per-round piece scan x psum_avx2 0.296 = {scan:.2f}")
print(f"constructor >= {c_p9 + scan:.2f} (realised) / {c_l2 + scan:.2f} (one-hop allowance) vs A = {A:.2f} -> "
      f"{'STOP' if c_l2 + scan > A else 'open'}; scan-free one-hop sliver {c_l2:.2f}")
print(f"truncated at length <= m: rounds to m composed {comp_m:.3f} r, touched {touch_m:.3f} r, scanned {piece_m:.3f} r, "
      f"rules {rules_m:.3f} r, length {len_m:.3f} m")
t_comp, t_scan = ms(comp_m * r, P9), ms(piece_m * r, psum)
t_rules = ms(rules_m * r, wcopy16)
t_tour = ms(len_m * m, chase_floor + spell_floor)
tot = t_comp + t_scan + t_rules + t_tour + FRONT
print(f"  compositions {t_comp:.2f} + scans {t_scan:.2f} + rule words x word_copy_le16 {t_rules:.2f} + tour/spell of "
      f"{len_m:.3f} m at floors (0.933 + 1.184) {t_tour:.2f} + front {FRONT} = {tot:.2f} vs cap {CAP} -> "
      f"{'STOP' if tot > CAP else 'open'}")
print(f"  Open's construction for comparison: 2,668,970 steps + 755,021 strips + 827,858 bands = "
      f"{(2668970+755021+827858)/r:.3f} r events; model M bound d_2 = 1,831,217 = {1831217/r:.3f} r")

print("\n## CDAWG grammars (one rule per CDAWG edge, labelled)")
e_ratio = E8 / R8
ex1 = e_ratio * r
cons_e = K + ms(ex1, RV)
print(f"e = {E8:,} = {e_ratio:.4f} r = {E8/Z8:.3f} z (maximal repeats {MR8/R8:.4f} r); x1 e = {ex1/1e6:.2f}M; consumer "
      f"{cons_e:.2f}; A = {CAP-cons_e:.2f} ms vs front floor {FRONT} -> {'STOP' if CAP-cons_e < FRONT else 'open'};"
      f" with one rule per edge and per node: g = {(E8+MR8)/R8:.3f} r -> consumer {K + ms((E8+MR8)/R8*r, RV):.2f}")

print("\n## H2. F3 induction-derived grammar: rule sharing (envelope assumes one rule per loser, g = S)")
for lab, S in (("r-1 (Cost.lean bound)", r - 1), ("1.2203 r (A-IND floor)", 1.2203 * r), ("1.812 r (measured right-end)", 1.812 * r)):
    base = K + ms(z, RV) + ms(S, P9)
    allow = (CAP - base) / S * 1e6
    print(f"  S = {lab}: g_d = z (maximal sharing, z <= g) -> {base:.2f} ms; sharing detection allowance "
          f"{allow:.3f} ns/step; with an L2 hop 1.33/step {base + ms(S, 1.33):.2f}; L1 hop 0.67 {base + ms(S, 0.67):.2f}"
          f" (table > L1); hash_intern_word 75 {base + ms(S, hash_intern):.1f}")
print(f"  envelope's form (g = r-1, P9): {K + ms(r-1, RV) + ms(r-1, P9):.2f}")

print("\n## (a) order-free / sort / scan traversal (outside F4's random-load model)")
print(f"n-item distribution pass: radix_pass_4b {ms(n, radix4[0]):.1f} (1T) / {ms(n, radix4[1]):.1f} (10T); "
      f"counting-only hist_tiled {ms(n, hist):.1f}; L1 MLP 0.67 {ms(n, mlp_l1[1]):.1f}; conjugate_row_4b_l3 "
      f"{ms(n, conj):.1f}")
print(f"m-item pass (sort-based ranking of Open's tour): {ms(m, radix4[1]):.2f} (10T) / {ms(m, radix4[0]):.2f} (1T) vs "
      f"chase pf {ms(m, chase_pf):.2f}, floor {ms(m, chase_floor):.2f}; 2-3 passes {2*ms(m, radix4[1]):.1f}-"
      f"{3*ms(m, radix4[1]):.1f}")
print(f"r-item ranking needs psi_H: R1 E3 head-tour construction >= 141.3 (thin heads) / 149.1 (all heads) at floors")
print(f"KKP Precopy 0.28 n misses x L3 MLP 4.45 = {ms(0.28*n, mlp_l3[1]):.1f}")

print("\n## (b) late permutation")
byband = ms(m, chase_pf) + ms(m, radix4[1]) + ms(m, mlp_l2[1])
print(f"by band: chase {ms(m, chase_pf):.2f} + distribute visits by band {ms(m, radix4[1]):.2f} + word scatter at "
      f"L2 MLP {ms(m, mlp_l2[1]):.2f} = {byband:.2f} vs Open chase + spell_settle {ms(m, chase_pf)+ms(m, spell_pf):.2f}")
print(f"by F bucket (row-level scatter): n x conjugate_row_4b_l3 = {ms(n, conj):.1f}")
print(f"coarse (lane) late permutation: Open already does it (12 lanes, 96 anchors); in-cache memcpy of all bytes "
      f"x word_copy_chunk32_byte 0.017 = {ms(n, 0.017):.2f}")

print("\n## (c)/(F2) route F lockstep walk as a pure constructor (R1 counts: 1.000 m interval ops, stitch 1.284 r)")
ev = 1.000 * m / r
rf_hop = ms(m, chase_pf) + ms(1.284 * r, chase_pf) + 13.65
rf_p9 = ms(m, P9) + ms(1.284 * r, chase_pf) + 13.65
print(f"events per run {ev:.3f} vs envelope realised budget 1.61 (17-cycle floor); at chase-hop allowance {rf_hop:.2f}; "
      f"realised {rf_p9:.2f}; vs F2 acquisition cap {F2_A}")

print("\n## G3b reach object as a retained set (53,739,628 eventual ranks = trajectory rows, 526,331 intervals)")
g3 = ms(53_739_628, chase_floor + spell_floor) + FRONT
print(f"visits {53739628/m:.3f} m; tour+spell at floors + front = {g3:.2f} vs cap {CAP}; intervals {526331/r:.4f} r")

print("\n## (d) hybrid routing among already-priced decoders (envelope table B, floors)")
print(f"identifier: Open floor 29.33 vs IC 26.00 -> <= {29.33-26.00:.2f} ms; no cited cheaper per-class decoder for other "
      f"classes; bar 8.05")

print("\n## Universal floor")
print(f"D1 = {D1} ms pf (stores + CRC + reads) is the only bound that holds for every exact decoder; cap {CAP}; "
      f"Open {OPEN}; needed cut {OPEN-CAP:.2f}")
