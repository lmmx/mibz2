"""identifier-core R2: charged budget of every design, from the count files in this directory (x1 ms, 233 blocks).

Prices: map/prices.md (row cited per entry). 'meas' = 10T / pf stage prices; 'opt' = optimistic floor for the NEW
body (added operations at 1T/floor prices) while the REMOVED Open work keeps its pf price (most generous saving).
Hole budgets (prices.md s2, holes.json pf): ThinQ+Bands->Output replaced 107.65 / budget 99.60 / 10 GB/s cap 37.91;
Links->Output 98.66 / 90.61 / 28.92; Runs->Output budget 180.85, cap 119.16; 10 GB/s needs 69.74 ms net (s0).
A design clears the 3% bar iff its net delta <= -8.05 ms (pf bar).
usage: price.py  (reads out_all233.jsonl, spell_all233.jsonl, d2counts_all233.json, irs_all233.json,
                  cachesim_all233_p1AA_id.jsonl, cachesim2_all233_k4_ix.jsonl, cachesim2_all233_k4_ix_rA.jsonl,
                  footprint-233-chase.tsv)
"""
import json, csv

M, NB, R_ = 26_567_581, 209_697_662, 15_141_602
THIN_RUNS, BANDS, OUTB = 14_386_587, 827_858, 209_691_304
P = {  # name: (opt/1T, meas/10T-or-pf, citation)
    "hop_l1": (0.60, 0.67, "rand_hop_mlp_open_l1, prices.md s4 i9p:4954"),
    "hop_l2": (1.15, 1.33, "rand_hop_mlp_open_l2, s4 i9p:4961"),
    "hop_l3": (4.05, 4.45, "rand_hop_mlp_open_l3, s4 i9p:4968"),
    "chase_pf": (1.433, 1.433, "chase_or_walk pf stage per m, s3 (i9f:56-58)"),
    "s_lit_model": (0.493 * 60.43e6 / M, 0.493 * 60.43e6 / M, "spell_settle pf m-share 0.493 x 60.43 ms / m, s3 row spell_settle + count weights (plan.py:264-334; model split, stale)"),
    "s_lit_prim": (0.48, 0.52, "word_copy_le16 (<=16 B inline + slot lookup, per word), s4 i9p:4975"),
    "le32": (0.66, 0.72, "word_copy_le32_avx2, s4 i9p:4996"),
    "le64": (0.90, 1.02, "word_copy_le64_avx2, s4 i9p:5004"),
    "long_visit": (8.685, 9.43, "long visit (>16 B word), s4 release-prices:43"),
    "branch_miss": (3.36, 3.65, "branch_miss, s4 i9p:5146"),
    "wire_row": (0.185, 0.214, "wire_row, s4 i9p:5075"),
    "wiring_pf_per_m": (8.99e6 / M, 8.99e6 / M, "wiring pf stage 8.99 ms / m, s3"),
    "store_byte": (0.017, 0.017, "byte-store floor 3.56 ms / n, s0"),
    "cmp_run": (0.175, 0.282, "cmp8_ssse3 / cmp32_avx2 per run, s5 primitive catalogue"),
    "rank": (2 * 0.60, 5.07, "two L1 loads (opt) / rank512 per query (s5)"),
    "pass1_thin": (0.80, 0.86, "pass1_thin_run, s4 i9p:5167"),
    "pass1_rec_pf": (2.046, 2.046, "pass1 pf per mtf_run, s3"),
    "pass1_thick": (11.2, 12.1, "pass1_thick_strip, s4 i9p:5174"),
    "outbyte_pf": (0.24 * 60.43e6 / OUTB, 0.24 * 60.43e6 / OUTB, "spell_settle out_bytes share 0.24 x 60.43 / out_bytes, s3"),
    "crc_byte": (0.0481, 0.0481, "crc floor, s0 / i9p:5234"),
    "est_select": (0.10, 0.15, "ESTIMATE (no catalogue price): branch-free select/conditional advance, per affected op"),
}
def pr(k, mode): return P[k][0] if mode == "opt" else P[k][1]
BAR, NEED = 8.05, 69.74

def load_jsonl(f): return [json.loads(l) for l in open(f) if l.startswith("{")]
cen = load_jsonl("out_all233.jsonl"); sp = load_jsonl("spell_all233.jsonl")
d2c = json.load(open("d2counts_all233.json")); irs = json.load(open("irs_all233.json"))
fp = {int(r["block"]): r for r in csv.DictReader(open("footprint-233-chase.tsv"), delimiter="\t")}
ACC = sum(float(r["line_acc"]) for r in fp.values()) / sum(int(r["m"]) for r in fp.values())

def hopns(v, h1, h2, mode):
    a32, a256 = (v - h1) / v / ACC, (v - h2) / v / ACC
    return (1 - a32) * pr("hop_l1", mode) + (a32 - a256) * pr("hop_l2", mode) + a256 * pr("hop_l3", mode)
def hopwork_open(mode):
    rows = load_jsonl("cachesim_all233_p1AA_id.jsonl")
    v = sum(r["open_K"]["v"] + r["open_N"]["v"] for r in rows)
    h1 = sum(r["open_K"]["h32k"] + r["open_N"]["h32k"] for r in rows); h2 = sum(r["open_K"]["h256k"] + r["open_N"]["h256k"] for r in rows)
    return v * hopns(v, h1, h2, mode) / 1e6
def hopwork_layout(lay, mode):
    rows = load_jsonl("cachesim_all233_p1AA_id.jsonl"); t = 0
    for cls in ("K", "N"):
        v = sum(r[f"{lay}_{cls}"]["v"] for r in rows); h1 = sum(r[f"{lay}_{cls}"]["h32k"] for r in rows); h2 = sum(r[f"{lay}_{cls}"]["h256k"] for r in rows)
        t += v * hopns(v, h1, h2, mode)
    return t / 1e6
def hopwork_d2(f, mode):
    rows = load_jsonl(f); t = 0
    for key in ("p1K", "p1patch", "p2N"):
        v = sum(r[key]["v"] for r in rows); h1 = sum(r[key]["h32k"] for r in rows); h2 = sum(r[key]["h256k"] for r in rows)
        t += v * hopns(v, h1, h2, mode)
    return t / 1e6

def show(title, items, hole_replaced=107.65, budget=99.60, cap=37.91, hole="ThinQ+Bands->Output"):
    print(f"\n### {title}")
    print("| item | count | price ns (opt / meas) | ms opt | ms meas |"); print("|---|---:|---|---:|---:|")
    tot = [0.0, 0.0]
    for name, count, kopt, kmeas, note in items:
        mo = count * kopt / 1e6 if kopt is not None else None
        mm = count * kmeas / 1e6 if kmeas is not None else None
        tot[0] += mo or 0; tot[1] += mm or 0
        print(f"| {name} | {count:,.0f} | {kopt if kopt is None else round(kopt, 4)} / {kmeas if kmeas is None else round(kmeas, 4)} ({note}) | {mo if mo is None else round(mo, 2)} | {mm if mm is None else round(mm, 2)} |")
    for lab, t in (("opt", tot[0]), ("meas", tot[1])):
        body = hole_replaced + t
        print(f"- **net {lab}: {t:+.2f} ms** -> {hole} body {body:.2f} vs budget {budget} ({'CLEARS' if body <= budget else 'fails'} the bar), "
              f"10 GB/s cap {cap} ({'meets' if body <= cap else 'misses'}); share of the 69.74 ms 10 GB/s need: {max(0, -t) / NEED:.1%}")
    return tot

ho, hm = hopwork_open("opt"), hopwork_open("meas")
print(f"Open hop work (cache model, C233): opt {ho:.2f} ms, meas {hm:.2f} ms (pf chase stage {M * 1.433 / 1e6:.2f}); line accesses/row {ACC:.3f}")

# ---------------- D1: the task's single-phase identifier path (class p1AA_id, separate dense K table, fused bytes)
c = {k: sum(r["p1AA_id"][k] for r in cen) for k in ("K", "stretches", "nonlit", "bytes")}
s = sp_tot = {k: sum(r[k] for r in sp) for k in ("K_lit_visits", "K_lit_stretches", "lit_visits", "pack16", "streaks_ge16", "pack8", "streaks_ge8")}
Kh = [sum(r["K_hist_c"][j] for r in sp) for j in range(10)]          # K&lit stretch counts by visit class
Kv = [sum(r["K_hist_v"][j] for r in sp) for j in range(10)]
# fused stretches: >= 16 visits (shorter stretches stay ordinary codes); classes [16,24) [24,32) [32,64) [64,128) [128,..)
fz_c, fz_v = sum(Kh[5:]), sum(Kv[5:])
d1 = [
    ("Pass-1 class test, per thin run", THIN_RUNS, pr("cmp_run", "opt"), pr("cmp_run", "meas"), "cmp8_ssse3 / cmp32_avx2"),
    ("wiring: per-row class select into split tables", M, pr("wire_row", "opt"), pr("wire_row", "meas"), "+1 wire_row"),
    ("wiring: rank at each band start", BANDS, pr("rank", "opt"), pr("rank", "meas"), "rank"),
    ("chase: split4 layout vs Open (cache model)", 1, (hopwork_layout("split4", "opt") - ho) * 1e6, (hopwork_layout("split4", "meas") - hm) * 1e6, "model delta"),
    ("chase: class flips K<->N are data-dependent (2 per K&lit stretch)", 2 * s["K_lit_stretches"], pr("branch_miss", "opt"), pr("branch_miss", "meas"), "branch_miss"),
    ("fused byte stores (K&lit visits in stretches >= 16)", fz_v, pr("store_byte", "opt"), pr("store_byte", "meas"), "store floor"),
    ("spelling saved: fused K&lit visits", -fz_v, pr("s_lit_model", "opt"), pr("s_lit_model", "meas"), "Open literal spell, model split"),
    ("spelling: one stretch copy + dispatch per fused stretch (<= 64 B)", fz_c, pr("le64", "opt") + pr("branch_miss", "opt"), pr("le64", "meas") + pr("branch_miss", "meas"), "le64 + branch_miss"),
]
T_D1 = show("D1: single-phase identifier path (task premise), K = p1AA_id; fuse stretches >= 16 visits", d1)
d1b = [x for x in d1 if not x[0].startswith("chase: class flips")] + [
    ("chase: branch-free class/fuse select on every hop (replaces the flip mispredicts)", M, pr("est_select", "opt"), pr("est_select", "meas"), "ESTIMATE")]
T_D1b = show("D1b: as D1 but branch-free flip handling", d1b)

# ---------------- D0: class-free packed literal spelling (Open otherwise unchanged)
T_D0 = {}
for pack, ge, lab in ((s["pack16"], s["streaks_ge16"], "16"), (s["pack8"], s["streaks_ge8"], "8")):
    blocks = pack // int(lab)
    for sl in ("s_lit_model", "s_lit_prim"):
        d0 = [
            (f"spelling saved: packed literal visits ({lab}-code blocks)", -pack, pr(sl, "opt"), pr(sl, "meas"), sl),
            (f"pack: one {2 * int(lab)} B load+compare+pack+store per block", blocks, 2 * int(lab) * P["chunk32"][0] if "chunk32" in P else 2 * int(lab) * 0.015, 2 * int(lab) * 0.017, "word_copy_chunk32_byte x bytes, s4 i9p:4989"),
            ("fast-path entry+exit mispredicts per streak >= block", 2 * ge, pr("branch_miss", "opt"), pr("branch_miss", "meas"), "branch_miss"),
            ("window check at each unpacked literal visit", s["lit_visits"] - pack, pr("cmp_run", "opt"), pr("cmp_run", "meas"), "cmp8/cmp32 per check"),
        ]
        T_D0[(lab, sl)] = show(f"D0: class-free packed literal spelling, {lab}-code blocks, Open literal spell priced as {sl}", d0)

# ---------------- D2: two-phase contracted design
def d2(rule, f, pass1_test, wiring_items):
    q = d2c[rule]
    hop_o, hop_m = hopwork_d2(f, "opt") - ho, hopwork_d2(f, "meas") - hm
    klit = q["K"] - q["nonlit"]
    uc = q["unit_c"]
    nonz = q["stretches"] - q["zlit"]
    items = [
        ("hop work: phase 1 + patches + phase 2 vs Open (cache model)", 1, hop_o * 1e6, hop_m * 1e6, "model delta, calibrated"),
        ("spelling saved: K&lit visits (bytes written in phase 1)", -klit, pr("s_lit_model", "opt"), pr("s_lit_model", "meas"), "Open literal spell, model split"),
        ("spelling saved: literal entry z folded into its unit", -q["zlit"], pr("s_lit_model", "opt"), pr("s_lit_model", "meas"), "model split"),
        ("unit copy <= 16 B (branch-free, inline-like)", uc[0], pr("s_lit_prim", "opt"), pr("s_lit_prim", "meas"), "word_copy_le16"),
        ("unit copy 17-32 B (+ dispatch)", uc[1], pr("le32", "opt") + pr("branch_miss", "opt"), pr("le32", "meas") + pr("branch_miss", "meas"), "le32 + branch_miss"),
        ("unit copy 33-64 B (+ dispatch)", uc[2], pr("le64", "opt") + pr("branch_miss", "opt"), pr("le64", "meas") + pr("branch_miss", "meas"), "le64 + branch_miss"),
        ("unit copy > 64 B", uc[3], pr("long_visit", "opt"), pr("long_visit", "meas"), "long visit"),
        ("non-literal entry z: second code (opt: branch-free +select per phase-2 hop; meas: mispredict)", nonz, None, pr("branch_miss", "meas"), "branch_miss"),
        ("  opt variant of the line above: +select on every phase-2 hop", q["N"], pr("est_select", "opt"), None, "ESTIMATE"),
        ("non-literal K word inside a stretch (dispatch; copy cost unchanged)", q["nonlit"], pr("branch_miss", "opt"), pr("branch_miss", "meas"), "branch_miss"),
        ("phase-1 lane refill (meas: mispredict per stretch)", q["stretches"], None, pr("branch_miss", "meas"), "branch_miss"),
        ("  opt variant: branch-free refill, +select per K hop", q["K"], pr("est_select", "opt"), None, "ESTIMATE"),
        ("stretch-buffer byte stores", q["K_bytes"], pr("store_byte", "opt"), pr("store_byte", "meas"), "store floor"),
        ("spelling: fetch unit descriptor+bytes from the stretch buffer (random in tour order), per unit", q["stretches"], pr("hop_l1", "opt"), pr("hop_l2", "meas"), "hop_l1 / hop_l2"),
        ("stretch descriptor (8 B) per stretch", q["stretches"], 8 * pr("store_byte", "opt"), 8 * pr("store_byte", "meas"), "store floor x 8"),
        ("stretch id beyond the link code field: side-array load per stretch (meas)", q["stretches"], 0.0, pr("hop_l1", "meas"), "hop_l1"),
        ("stitch list: branch-free append while wiring non-K rows", q["N"], pr("est_select", "opt"), pr("est_select", "meas"), "ESTIMATE"),
    ] + wiring_items
    if pass1_test:
        items.append(("Pass-1 class test per thin run (outside the hole, charged)", THIN_RUNS, pr("cmp_run", "opt"), pr("cmp_run", "meas"), "cmp8/cmp32"))
    return items
w_p1 = [("wiring: per-row class select into split tables", M, pr("wire_row", "opt"), pr("wire_row", "meas"), "+1 wire_row"),
        ("wiring: rank at each band start", BANDS, pr("rank", "opt"), pr("rank", "meas"), "rank")]
w_rA = [("wiring: per-band F-bucket offset (bands never cross an F bucket)", BANDS, pr("hop_l1", "opt"), pr("hop_l1", "meas"), "one L1 load")]
t_p1 = show("D2: two-phase contraction, K = p1AA_id (Pass-1 class), 4 B entries, wiring order", d2("p1AA_id", "cachesim2_all233_k4_ix.jsonl", True, w_p1))
t_rA = show("D2: two-phase contraction, K = rA_id (F-bucket class), 4 B entries, wiring order", d2("rA_id", "cachesim2_all233_k4_ix_rA.jsonl", False, w_rA))

# ---------------- spelling price sensitivity (the decisive unknown): what one Open literal visit's spelling costs
VM_RATIO = 79.22 / (60.43 * (1 - 0.24))   # VM spelling stage sum (regress.out) / pf spell part of spell_settle (s3, 0.24 settle share)
SLIT = [("model split 0.493 m-share (s3)", P["s_lit_model"][1], P["s_lit_model"][1]),
        ("VM regression + intercept, pf-scaled (REJECT-ONLY)", 1.1506 / VM_RATIO, 1.1506 / VM_RATIO),
        ("word_copy_le16 (s4 i9p:4975)", P["s_lit_prim"][0], P["s_lit_prim"][1]),
        ("VM regression no intercept, pf-scaled (REJECT-ONLY)", 0.8033 / VM_RATIO, 0.8033 / VM_RATIO)]
print("\n### Sensitivity to the per-literal-visit spelling price (net ms; bar = -8.05)")
print("| design | " + " | ".join(f"{lab} = {mo:.3f}/{me:.3f} ns (opt/meas)" for lab, mo, me in SLIT) + " |")
print("|---|" + "---:|" * len(SLIT))
def sens(name, tot, saved_visits):
    cells = []
    for lab, mo, me in SLIT:
        o = tot[0] + saved_visits * (P["s_lit_model"][0] - mo) / 1e6
        e = tot[1] + saved_visits * (P["s_lit_model"][1] - me) / 1e6
        cells.append(f"{o:+.2f} / {e:+.2f}")
    print(f"| {name} | " + " | ".join(cells) + " |")
for rule, t in (("p1AA_id", t_p1), ("rA_id", t_rA)):
    q = d2c[rule]
    sens(f"D2 {rule}", t, q["K"] - q["nonlit"] + q["zlit"])
sens("D1 (branchy)", T_D1, fz_v); sens("D1b (branch-free)", T_D1b, fz_v)
sens("D0 pack8", T_D0[("8", "s_lit_model")], s["pack8"]); sens("D0 pack16", T_D0[("16", "s_lit_model")], s["pack16"])

# ---------------- ceilings
I, Iruns = irs["I"], irs["I_runs"]
thin_pf = (33.41e6 - 755_021 * 12.1) / THIN_RUNS
import sys as _s
SL_CEIL = float(_s.argv[1]) if len(_s.argv) > 1 else P["s_lit_model"][1]
open_I_links = I * (pr("chase_pf", "meas") + SL_CEIL + pr("outbyte_pf", "meas"))
open_I_tbo = open_I_links + I * pr("wiring_pf_per_m", "meas")
open_I_runs = open_I_tbo + Iruns * thin_pf
floor_I_links = I * (pr("hop_l2", "meas") + pr("store_byte", "meas") + pr("crc_byte", "meas"))
floor_I_tbo = floor_I_links + I * pr("wire_row", "meas")
floor_I_runs = floor_I_tbo + Iruns * pr("pass1_thin", "meas")
print(f"\n### Ceilings for the identifier set I (11,467,407 visits; one random access per byte is the floor, P6); Open literal spell = {SL_CEIL:.4f} ns")
print(f"Open pass1 per thin run (derived: (33.41 - thick strips x 12.1) / thin runs) = {thin_pf:.3f} ns")
print("| scope | Open charges I | floor for I (L2-resident hop granted) | ceiling saving | share of 69.74 ms need |")
print("|---|---:|---:|---:|---:|")
for lab, o, f_ in (("Links->Output (chase+spell+settle)", open_I_links, floor_I_links), ("ThinQ+Bands->Output (+wiring)", open_I_tbo, floor_I_tbo),
                   ("Runs->Output (+Pass 1 of I's runs)", open_I_runs, floor_I_runs)):
    print(f"| {lab} | {o / 1e6:.2f} | {f_ / 1e6:.2f} | {(o - f_) / 1e6:.2f} | {(o - f_) / 1e6 / NEED:.1%} |")
print(f"Zero cost for everything else: the decoder would be I's floor alone = {floor_I_runs / 1e6:.2f} ms (Runs->Output cap 119.16).")
