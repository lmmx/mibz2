"""R5 parse-vs-ranks: x1 counts and charged budget from out/pvr.jsonl (build-free arithmetic only).

usage: python3 price.py [out/pvr.jsonl ...] > out/priced.md   (default out/pvr.jsonl; writes out/priced[_N].json)

x1 scaling (map/prices.md s1): crossing/select/flag counts by r, phrase counts by z, byte/walk counts by n; the
first-visit floor r - [primary singleton] is exact per block (x1: r_x1 - #singleton primaries, >= r_x1 - 233).
Prices (10T ns, map/prices.md s3/s4 rows):
  SEL_L1 0.67  rand_hop_mlp_open_l1 (i9p:4954)  -- needs a <= 32 KiB select structure: contradicted (>= 160 KB/block)
  SEL_L2 1.33  rand_hop_mlp_open_l2 (i9p:4961)  -- R1's allowance; structure > 256 KiB and one dependent chain/block
  SEL_RL 2.85  principal P9.3 realised exact AVX2 interval-walk event (L1/L2 tables, 16 independent lanes)
  SEL_L3 4.45  rand_hop_mlp_open_l3 (i9p:4968)  -- >= 3 interleaved blocks per thread
  DEP_L2 3.91  rand_hop_l2_128k 10T (i9p:4912);  DEP_L3 21.27 rand_hop_l3_1m 10T (i9p:4919)
  HOP 1.433 chase stage pf (i9f:56-58) + LE64 1.02 word_copy_le64_avx2 (i9p:5004) per copy (R1 copy body);
  CHUNK 0.017 /B word_copy_chunk32_byte (i9p:4989);  NAV_SCREEN 0.736 (R1 STOP price);  NAV_FLOOR 0.933 (i9f)
  TABLE 0.86 /run pass1_thin_run 10T (i9p:5167-5174), labelled analog for a per-run select table
  DRAM read 0.3035 / write 0.6196 per B 10T core (i9p:4881/4889)
Budgets: Links->Output 10 GB/s cap 28.92 pf, bar budget 90.61; R1 constructor ceiling 58.10 = 75.95 - LZ77 copy body
17.85 (net 66.15 - bar 8.05; settle 14.66 inside); Runs->Output acquisition allowance (oracle-price-list check)
72.0 ms = 4.76 ns/run (10 GB/s) and 133.7 ms = 8.83 ns/run (break-even).
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FILES = sys.argv[1:] or [os.path.join(HERE, "out", "pvr.jsonl")]
X1 = dict(n=209_697_662, r=15_141_602, z=5_824_154, m=26_567_581, W1=10_851_740)
rows = [json.loads(l) for f in FILES for l in open(f)]
S = lambda f: sum(f(d) for d in rows)
n8, r8, z8, m8 = S(lambda d: d["n"]), S(lambda d: d["r"]), S(lambda d: d["z"]), S(lambda d: d["m"])
kn, kr, kz = X1["n"] / n8, X1["r"] / r8, X1["z"] / z8
SEL = dict(L1=0.67, L2=1.33, RL=2.85, L3=4.45)
HOP, LE64, CHUNK = 1.433, 1.02, 0.017
BODY_COPY = HOP + LE64
NS, NF, TABLE = 0.736, 0.933, 0.86
CAP_L, CEIL_L = 28.92, 75.95  # Links->Output 10 GB/s cap; bar ceiling before copy body (58.10 + 17.85)
A10, ABAR = 72.0, 133.7
ms = lambda cnt, ns: cnt * ns / 1e6
out = dict(blocks=[d["id"] for d in rows], n8=n8, r8=r8, z8=z8, m8=m8, kn=kn, kr=kr, kz=kz)
L = []
L.append(f"{len(rows)} blocks {out['blocks']}: n {n8:,} r {r8:,} z {z8:,} m {m8:,}; scale kn {kn:.3f} kr {kr:.3f} kz {kz:.3f}")
w1 = S(lambda d: d["W1_pos"])
cmin = S(lambda d: d["c_min_sum"])
sing = S(lambda d: d["r"] - d["c_min_sum"])
L.append(f"W1 positions {w1:,} = {w1 / r8:.4f} r (x1 exact W1 runs 10,851,740 = {X1['W1'] / X1['r']:.4f} r)")
L.append(f"first-visit floor sum_q min c = {cmin:,} = r - {sing} (primary row a width-1 run in {sing}/{len(rows)} blocks); "
         f"x1 >= {X1['r'] - 233:,}")
L.append(f"R1 lower_HT reproduced (R1 convention): {S(lambda d: d['r1_lower_HT']):,} = {S(lambda d: d['r1_lower_HT']) / r8:.4f} r; "
         f"LZ77 boundaries, unconstrained per-phrase min(H, T): {S(lambda d: d['lz77_min_HT_unconstrained']):,}")
L.append("")
L.append("| parse | copies (x z) | stepped (% n) | copied bytes (% n) | forced+stepped (x r) [x1 M] | actual crossings+steps (x r) [x1 M] | "
         "LB value (DP) | walk W_f (x n) | walk 2-sided (x n) | Lemma X |")
L.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---|")
names = list(rows[0]["parses"])
agg = {}
for nm in names:
    T = lambda k: S(lambda d: d["parses"][nm][k])
    a = dict(copies=T("copies"), stepped=T("stepped"), copied=T("copied"), forced=T("forced"), slb=T("selects_lb"),
             cross=T("cross_actual"), walk=T("walk_union"), walk2=T("walk_2sided"),
             lawX=all(d["parses"][nm]["lawX"] for d in rows),
             dpv=S(lambda d: d["parses"][nm].get("dp_value", 0.0)))
    agg[nm] = a
    dps = f"{a['dpv']:,.0f}" if a["dpv"] else "-"
    L.append(f"| {nm} | {a['copies']:,} ({a['copies'] / z8:.3f}) | {a['stepped']:,} ({100 * a['stepped'] / n8:.2f}) | "
             f"{a['copied']:,} ({100 * a['copied'] / n8:.2f}) | {a['slb']:,} ({a['slb'] / r8:.4f}) [{a['slb'] * kr / 1e6:.2f}] | "
             f"{a['cross']:,} ({a['cross'] / r8:.4f}) [{a['cross'] * kr / 1e6:.2f}] | {dps} | {a['walk']:,} ({a['walk'] / n8:.3f}) | "
             f"{a['walk2']:,} ({a['walk2'] / n8:.3f}) | {a['lawX']} |")
out["agg"] = agg
L.append("")
bytes_ms = ms(X1["n"], CHUNK)


def body(a):
    """R1 copy body for a parse: copies x (hop + le64) + every byte x chunk (stepped bytes: one store)"""
    return ms(a["copies"] * kz, BODY_COPY) + bytes_ms


# ---- Frame L: Links->Output, 10 GB/s cap 28.92 pf
L.append("## Frame L (Links->Output, pf): 10 GB/s cap 28.92; selects priced per row; walks, detection, (S, Len), tables FREE unless listed")
L.append("")
L.append("| parse | copy body | forced+stepped x L2 1.33 | total (forced) | actual x L2 | total (actual) | total (actual) x RL 2.85 | total (actual) x L3 4.45 |")
L.append("|---|---:|---:|---:|---:|---:|---:|---:|")
fl = {}
for nm, a in agg.items():
    b = body(a)
    f2 = ms(a["slb"] * kr, SEL["L2"])
    c2 = ms(a["cross"] * kr, SEL["L2"])
    fl[nm] = dict(body=b, forced_L2=f2, total_forced_L2=b + f2, actual_L2=c2, total_actual_L2=b + c2,
                  total_actual_RL=b + ms(a["cross"] * kr, SEL["RL"]), total_actual_L3=b + ms(a["cross"] * kr, SEL["L3"]))
    x = fl[nm]
    L.append(f"| {nm} | {x['body']:.2f} | {x['forced_L2']:.2f} | {x['total_forced_L2']:.2f} | {x['actual_L2']:.2f} | "
             f"{x['total_actual_L2']:.2f} | {x['total_actual_RL']:.2f} | {x['total_actual_L3']:.2f} |")
out["frameL"] = fl
L.append("")
# exact all-parse lower bounds
fv = X1["r"] - 233
lbA = {k: ms(fv, v) + bytes_ms for k, v in SEL.items()}
L.append("All-parse lower bounds (first-visit law; the c-DP values are exact minima of the cost model per block):")
for k, v in lbA.items():
    L.append(f"  floor A, (r - 233) x SEL_{k} {SEL[k]} + bytes {bytes_ms:.2f} = {v:.2f} ms vs cap {CAP_L}: "
             f"{'EXCLUDED' if v > CAP_L else 'not excluded by the floor alone'}")
# c-DP with LAM (copy body) and LAM_SL (copy body + 1 L2 access per phrase): LB at L2 price.
for nm, extra in (("dpcL", 0.0), ("dpcSL", SEL["L2"])):
    a = agg[nm]
    lam = (BODY_COPY + extra) / SEL["L2"]
    cpart = a["dpv"] - lam * a["copies"]  # c-cost (crossing LB + steps) of the DP parse
    lb = ms(cpart * kr, SEL["L2"]) + ms(a["copies"] * kz, BODY_COPY + extra) + bytes_ms
    out[f"LB_{nm}"] = lb
    L.append(f"  floor B ({nm}: exact min over ALL parses of crossings_LB x 1.33 + copies x {BODY_COPY + extra:.3f} + bytes): "
             f"{lb:.2f} ms vs cap {CAP_L}: {'EXCLUDED' if lb > CAP_L else 'not excluded'}  [c-part {cpart * kr / 1e6:.2f}M, copies {a['copies'] * kz / 1e6:.3f}M]")
# per-block spread of floor B' (dpcSL) in ns per maximal run vs the cap's 1.910 ns/run; bytes at the x1 rate per run
BPR = bytes_ms * 1e6 / X1["r"]  # 0.2354 ns/run
L.append("  per-block floor B' (dpcSL) in ns/run incl. bytes %.4f/run [cap 28.92 ms = %.3f ns/run x1]: " % (BPR, CAP_L * 1e6 / X1["r"]) + ", ".join(
    f"{d['id']}:{d['parses']['dpcSL']['dp_value'] * SEL['L2'] / d['r'] + BPR:.3f}" for d in rows))
L.append(f"  R1's exclusion as stated (LZ77 copy body 17.85 + forced 13.07M x 1.33 = 17.4): 35.2 vs 28.92; "
         f"its weakest-parse form here: dpL forced-LB total {fl['dpL']['total_forced_L2']:.2f} ms")
L.append("")
# necessary extras in frame L for the best parse (dpcSL actual and LB)
best = "dpcSL"
a = agg[best]
cop = a["copies"] * kz
L.append(f"Necessary extras for the best parse ({best}), x1 ms: (S, Len) 1 L2 access/phrase {ms(cop, SEL['L2']):.2f} (inside floor B dpcSL); "
         f"select/psi table r x 0.86 {ms(X1['r'], TABLE):.2f} (labelled analog; may be a pass-1 by-product in frame L); "
         f"source rows by forward walk W_f x screen 0.736 {ms(a['walk'] * kn, NS):.1f} / x RL 2.85 {ms(a['walk'] * kn, SEL['RL']):.1f}; "
         f"two-sided cover x screen {ms(a['walk2'] * kn, NS):.1f} / x RL {ms(a['walk2'] * kn, SEL['RL']):.1f}; "
         f"IPC state 6 B/position hot 0.017 {ms(6 * X1['n'], CHUNK):.1f} / DRAM {ms(X1['n'] * 3, 0.3035) + ms(X1['n'] * 3, 0.6196):.1f}")
L.append(f"Row-space source index (needed to find a rank-near earlier source; R1 F1b charged it): >= 1 scattered insert per "
         f"indexed row: phrase starts only {ms(cop, SEL['L2']):.2f}; phrase starts + stepped rows "
         f"{ms(cop + a['stepped'] * kn, SEL['L2']):.1f}; every position (nearest-earlier sources, frame R) {ms(X1['n'], SEL['L2']):.1f} ms at L2 MLP")
L.append("")
# Frame L at the bar: constructor ceiling for a parse = 75.95 - copy body(parse)
L.append("## Frame L at the bar (pf): ceiling(parse) = 75.95 - copy body(parse) for selects + walks + detection + (S, Len) + tables")
L.append("")
L.append("| parse | ceiling | actual x L2 + 2-sided walk x screen 0.736 (R1's thinnest variant) | + tables 26.0 (psi+LF, analog) + (S,Len) | same at chase floor 0.933 | same at RL 2.85 (walk + selects) |")
L.append("|---|---:|---:|---:|---:|---:|")
bar = {}
for nm, a in agg.items():
    ceil = CEIL_L - body(a)
    sel = ms(a["cross"] * kr, SEL["L2"])
    w2s = ms(a["walk2"] * kn, NS)
    thin = sel + w2s
    full = thin + 2 * ms(X1["r"], TABLE) + ms(a["copies"] * kz, SEL["L2"])
    full_f = sel + ms(a["walk2"] * kn, NF) + 2 * ms(X1["r"], TABLE) + ms(a["copies"] * kz, SEL["L2"])
    full_rl = ms(a["cross"] * kr, SEL["RL"]) + ms(a["walk2"] * kn, SEL["RL"]) + 2 * ms(X1["r"], TABLE) + ms(a["copies"] * kz, SEL["RL"])
    bar[nm] = dict(ceiling=ceil, thin=thin, full=full, full_floor=full_f, full_RL=full_rl)
    L.append(f"| {nm} | {ceil:.2f} | {thin:.1f} ({'under' if thin < ceil else 'over'}) | {full:.1f} ({'under' if full < ceil else 'over'}) | "
             f"{full_f:.1f} ({'under' if full_f < ceil else 'over'}) | {full_rl:.1f} ({'under' if full_rl < ceil else 'over'}) |")
out["bar"] = bar
L.append("")
# ---- Frame R: acquisition of a full left-to-right parse from runs (rank-arithmetic route)
L.append("## Frame R (Runs->Output): rank-arithmetic acquisition of the parse; allowance 72.0 ms (4.76 ns/run) / 133.7 ms (8.83 ns/run)")
L.append("")
L.append("| parse | price | selects (actual) | source search 1/phrase | table r x 0.86 | floor sum | ns/run | + state hot (contra.) | + state DRAM | + walk W_f at same price |")
L.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|")
fr = {}
state_hot = ms(6 * X1["n"], CHUNK)
state_dram = ms(X1["n"] * 3, 0.3035) + ms(X1["n"] * 3, 0.6196)
for nm in ("lz77_r1", "dp0", "dpcL", "dpcSL"):
    a = agg[nm]
    for pk in ("L2", "RL", "L3"):
        p = SEL[pk]
        sel = ms(a["cross"] * kr, p)
        srch = ms(a["copies"] * kz, p)
        tab = ms(X1["r"], TABLE)
        fl_ = sel + srch + tab
        fr[f"{nm}/{pk}"] = dict(sel=sel, search=srch, table=tab, floor=fl_, per_run=fl_ * 1e6 / X1["r"])
        L.append(f"| {nm} | {pk} {p} | {sel:.1f} | {srch:.1f} | {tab:.1f} | {fl_:.1f} | {fl_ * 1e6 / X1['r']:.2f} | "
                 f"{fl_ + state_hot:.1f} | {fl_ + state_dram:.1f} | {fl_ + ms(a['walk'] * kn, p):.1f} |")
    # dependent chain, k = 1 (Claim D), L3 dependent hop
    sel = ms(a["cross"] * kr, 21.27)
    L.append(f"| {nm} | dependent L3 21.27 (k=1) | {sel:.1f} | {ms(a['copies'] * kz, 21.27):.1f} | {ms(X1['r'], TABLE):.1f} | "
             f"{sel + ms(a['copies'] * kz, 21.27) + ms(X1['r'], TABLE):.1f} | {(sel + ms(a['copies'] * kz, 21.27) + ms(X1['r'], TABLE)) * 1e6 / X1['r']:.2f} | | | |")
out["frameR"] = fr
L.append("")
L.append(f"First-visit floor alone per run: L2 {SEL['L2']:.2f}, RL {SEL['RL']:.2f}, L3 {SEL['L3']:.2f}, dependent L2 3.91, dependent L3 21.27 ns/run "
         f"(vs 4.76 / 8.83 ns/run); SA-sample text order for heads+tails (1.2833 r) by L3 scatter + scan "
         f"{ms(1.2833 * X1['r'], 4.45) + ms(X1['n'] * 4, 0.006):.1f} ms (oracle-price-list row 8 method)")
print("\n".join(L))
json.dump(out, open(os.path.join(HERE, "out", "priced.json" if len(rows) == 8 else f"priced_{len(rows)}.json"), "w"), indent=1)
