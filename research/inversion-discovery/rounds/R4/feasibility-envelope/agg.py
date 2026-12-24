"""Aggregate counts.jsonl (8 fresh blocks) and build the F1 per-visit-class floor ledger at x1.
Usage: python3 agg.py counts.jsonl > agg.out
x1 class counts are EXACT C233 (census-tour 2.1/2.2); only the thin-run record split per class and the
identifier share of LZ77 phrases come from the 8 fresh blocks (shares, normalised to x1 totals)."""
import json
import sys

R = [json.loads(l) for l in open(sys.argv[1])]
S = lambda k: sum(d[k] for d in R)
SV = lambda k, i: sum(d[k][i] for d in R)
print("blocks", [d["id"] for d in R], "(fit 9 59 106 171; held-out 252 309 371 407)")
print("checks: r=manifest", all(d["r"] == d["r_manifest"] for d in R), "records", all(d["records_est"] == d["records_manifest"] for d in R),
      "m=cost map", all(d["m"] == d["m_costs"] for d in R), "strips=cost map", all(d["strips"] == d["strips_costs"] for d in R),
      "long-cost map", [d["visits_by_class"][3] - d["long_spells_costs"] for d in R])
n, r, m, z = S("n"), S("r"), S("m"), S("z")
print(f"n {n:,} r {r:,} m {m:,} (x1 share {m/26_567_581:.4f}) z {z:,}; n/r {n/r:.2f} m/r {m/r:.3f} z/r {z/r:.3f} n/z {n/z:.1f}")
vis = [SV("visits_by_class", i) for i in range(4)]
byt = [SV("bytes_by_class", i) for i in range(4)]
th = [SV("thin_share_by_class", i) for i in range(4)]
names = ["ident-lit", "other-lit", "inline", "long"]
print("visits by class", dict(zip(names, vis)), "shares", [round(v / m, 4) for v in vis])
print("thin-run records per visit by class", [round(t / v, 4) for t, v in zip(th, vis)], "sum thin", round(sum(th)), "thin_runs", S("thin_runs"))

# ---- copy consumer mix vs corpus (OPL: lengths 82.3/3.2/4.2/10.0 %, sources L1/L2/L3 54.1/34.6/11.3 %)
zl = [SV("z_by_len", i) for i in range(4)]
zd = [SV("z_copy_by_dist", i) for i in range(3)]
print("LZ77 length classes <=16/17-32/33-64/>64 %:", [round(100 * x / z, 1) for x in zl], "(corpus 82.3/3.2/4.2/10.0)")
print("LZ77 source distance <=32K/<=256K/beyond %:", [round(100 * x / sum(zd), 1) for x in zd], "(corpus 54.1/34.6/11.3)")
# ---- identifier core of the copy family
zi, zib, idb = S("z_start_in_ident"), S("z_start_in_ident_bytes"), S("ident_bytes")
zil = [SV("z_start_in_ident_by_len", i) for i in range(4)]
print(f"identifier-streak bytes {idb:,} ({idb/n:.4f} n); LZ77 phrases starting there {zi:,} = {zi/z:.3f} z "
      f"(per block {min(d['z_start_in_ident']/d['z'] for d in R):.3f}-{max(d['z_start_in_ident']/d['z'] for d in R):.3f}); "
      f"identifier bytes per such phrase {idb/zi:.2f}; their length classes {[round(x/zi,3) for x in zil]}")
print(f"phrases meeting identifier bytes {S('z_meet_ident'):,} = {S('z_meet_ident')/z:.3f} z; identifier bytes inside phrases >= 8 B {S('ident_bytes_in_ge8')/idb:.3f} (census-tour S12: 0.215)")
z1 = 5_824_154
print(f"x1 (share x exact z): identifier phrases ~{zi/z*z1/1e6:.2f}M, non-identifier phrases ~{(1-zi/z)*z1/1e6:.2f}M")

# ---- F1 per-visit-class ledger at x1: exact C233 class counts, fresh-block thin-run split
VIS1 = [11_467_407, 21_672_913 - 11_467_407, 3_186_535, 1_708_133]
BYT1 = [11_467_407, 21_672_913 - 11_467_407, 17_563_701, 170_461_048]
THIN1 = 14_386_587
REC1 = 16_320_934
tshare = [t / sum(th) for t in th]
thin1 = [THIN1 * s for s in tshare]
F = dict(pass1=1.0653554599467323, wire=0.215119852489244, chase=0.9325514595615774)
PF = dict(pass1=2.046, wire=0.338, chase=1.433)
k_floor = 1.184183568940791 / 2.275       # spell_settle bundle floor / pf price (uniform scaling: labelled estimate)
SP = dict(visit=0.49345 * 60.427 / 26_567_581 * 1e6, long=0.2665 * 60.427 / 1_707_792 * 1e6, byte=0.24 * 60.427 / 209_691_304 * 1e6)
ratio = 1.1406
print("\nF1 consumption by visit class, x1 ms (pass1 thin share + wiring + chase + spell_settle model split):")
print("| class | visits | bytes | thin recs | floor ms | floor ns/visit | stage ms | stage ns/visit | budget @1.1406 ms | cut needed ms |")
tot = [0, 0, 0]
for i, nm in enumerate(names):
    v, b_, t = VIS1[i], BYT1[i], thin1[i]
    lv = v if nm == "long" else 0
    sp_pf = (v * SP["visit"] + lv * SP["long"] + b_ * SP["byte"]) / 1e6
    fl = (t * F["pass1"] + v * (F["wire"] + F["chase"])) / 1e6 + sp_pf * k_floor
    stg = (t * PF["pass1"] + v * (PF["wire"] + PF["chase"])) / 1e6 + sp_pf
    tot[0] += fl; tot[1] += stg; tot[2] += stg - fl * ratio
    print(f"| {nm} | {v:,} | {b_:,} | {t:,.0f} | {fl:.2f} | {fl/v*1e6:.3f} | {stg:.2f} | {stg/v*1e6:.3f} | {fl*ratio:.2f} | {stg-fl*ratio:.2f} |")
thick_rec = REC1 - THIN1
cons_f = (thick_rec * F["pass1"] + 755_021 * 7.785289899610735 + 2_668_970 * 5.326777299733661 + 827_858 * 5.920917844703953) / 1e6
cons_s = (thick_rec * PF["pass1"] + 755_021 * 11.69 + 2_668_970 * 11.00 + 827_858 * 11.68) / 1e6
print(f"| thick records + construction (arena, elimination, seal) | - | - | {thick_rec:,} thick recs | {cons_f:.2f} | - | {cons_s:.2f} | - | {cons_f*ratio:.2f} | {cons_s-cons_f*ratio:.2f} |")
print(f"| total (+0.16 rle1/crc rows) | | | | {tot[0]+cons_f+0.159:.2f} | | {tot[1]+cons_s+0.159:.2f} | | {(tot[0]+cons_f)*ratio+0.159:.2f} | {tot[2]+cons_s-cons_f*ratio:.2f} |")
print("identifier class own floor (IC, one L2 hop/byte + store + CRC + wire_row + pass1_thin_run): 26.00 ms (Runs->Output)")
