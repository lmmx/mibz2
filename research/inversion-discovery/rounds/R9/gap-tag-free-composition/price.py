#!/usr/bin/env python3
"""R9 gap-tag-free-composition: charged budget of the attained constructions (x1 ms, negative = saving vs Open).
Reads gtf8.jsonl, presplit8.jsonl, tags8.jsonl (8 fresh blocks); scales pooled ratios to x1 with the prices.md s1
anchors; prices every operation from cited rows. Usage: python3 -B price.py [gtf presplit tags]
(price_v1.py / price_v1.txt: first pass, superseded: it charged a static literal merge on top of the fold and
put the gap-node construct credit into the net.)

Cited prices (map/prices.md):
  STEP_F   5.327 ns  elimination step, i9 10T floor (s3 row 'elimination' 4.91/5.33; frontier F1 26 cyc @ 4.881 GHz)
  CTL_M    4.50  ns  elim_step_l2_v6, excl. put, 10T (s4 row 'elimination', i9p:5012-5019)
  STEP_PF  11.00 ns  elimination stage per step incl. puts, par_fused (s3; 29.35 ms x1)
  PUT      5.55  ns  put_inline_le16 10T (s4, i9p:5033-5047);  PUTB 0.095 ns put_byte 10T (same row)
  CONS     7.79 floor 10T / 11.54 kernel 10T / 11.69 pf ns per strip: elim_construct (s3) / elim_construct_strip (s4)
           -> per arena node / (init_nodes / strips) = / 2.388 (s1 anchors, block-costs.tsv)
  CMP      0.282 ns  cmp32_avx2 per run (s5 catalogue): one branchless compare/merge element
  MISS     3.65  ns  branch_miss 10T, one data-dependent exit (s4, i9p:5146)
  REAL     15    ns  realised data-dependent control per band-like unit (P10.2/P11.1 evidence 10-20 ns), applied
                     per emitted cut in the 'realised' column
  SEAL     band count unchanged in every variant -> elim_seal cancels; the literal stream merge is charged CMP/band
  BAR      8.05 ms (s2, pf); Strips->Bands bar budget 39.79 ms (s2)
"""
import json
import sys

X1 = dict(steps=2668970, puts=1647746, put_bytes=32908218, strips=755021, bands=827858, init_nodes=1802974, d2=1831217)
STEP_F, CTL_M, STEP_PF, PUT, PUTB, CMP, MISS, REAL = 5.327, 4.50, 11.00, 5.55, 0.095, 0.282, 3.65, 15.0
NPS = X1["init_nodes"] / X1["strips"]
NODE = dict(F=7.79 / NPS, M=11.54 / NPS, PF=11.69 / NPS)
BAR = 8.05
fg, fp, ft = (sys.argv[1:4] if len(sys.argv) >= 4 else ("gtf8.jsonl", "presplit8.jsonl", "tags8.jsonl"))
G = [json.loads(l) for l in open(fg)]
P = [json.loads(l) for l in open(fp)]
T = [json.loads(l) for l in open(ft)]
S = {k: sum(g[k] for g in G) for k in ("open_steps", "open_puts", "open_put_bytes", "strips", "open_SS", "open_SS_new",
                                       "open_ST", "open_EN", "open_LIT", "d2")}
k_steps = X1["steps"] / S["open_steps"]
k_strip = X1["strips"] / S["strips"]
jb_x1 = sum(t["j_bounds"] for t in T) * k_strip
rb_x1 = sum(t["r_bounds"] for t in T) * k_strip
merge_J = X1["strips"] + jb_x1     # strip domains (row order) vs J-run boundaries
merge_R = X1["strips"] + rb_x1     # strip images (F order) vs R-block boundaries
dss_x1 = S["open_SS_new"] / S["open_steps"] * X1["steps"]
modes = ["N", "W", "J", "Jw", "R", "Rw", "JR"]
need = {"N": (0, 0), "W": (1, 1), "J": (1, 0), "Jw": (1, 1), "R": (0, 1), "Rw": (1, 1), "JR": (1, 1)}
V = {}
for m in modes:
    it = sum(p[m]["iters"] for p in P); ss = sum(p[m]["SS"] for p in P); pb = sum(p[m]["put_bytes"] for p in P)
    cuts = sum(p[m]["cuts"] for p in P); pcs = sum(p[m]["pieces"] for p in P)
    rat = [p[m]["iters"] / p["open_steps"] for p in P]
    V[m] = dict(iters=it * k_steps, ratio=it / S["open_steps"], rmin=min(rat), rmax=max(rat),
                dputs=(ss / S["open_puts"] - 1) * X1["puts"], dbytes=(pb / S["open_put_bytes"] - 1) * X1["put_bytes"],
                SS_over_dSS=ss / S["open_SS_new"], cuts=cuts * k_strip, pieces=pcs * k_strip,
                merge=need[m][0] * merge_J + need[m][1] * merge_R)


LIT_X1 = S["open_LIT"] / S["open_steps"] * X1["steps"]


def net(m, fr, cut_price, lit_exit=0.0):
    v = V[m]
    d_ev = v["iters"] - X1["steps"]
    if fr == "F":      # frontier convention: every loop event at the uniform step floor (as T1/T2a/T2 are defined)
        loop = d_ev * STEP_F + v["dbytes"] * PUTB
    elif fr == "M":    # measured kernel decomposition: control excl. put, + put, + bytes
        loop = d_ev * CTL_M + v["dputs"] * PUT + v["dbytes"] * PUTB
    else:              # stage: pf control share c_pf + put + bytes (reproduces Open's 29.35 ms)
        c_pf = (X1["steps"] * STEP_PF - X1["puts"] * PUT - X1["put_bytes"] * PUTB) / X1["steps"]
        loop = d_ev * c_pf + v["dputs"] * PUT + v["dbytes"] * PUTB
    # hole fold: one compare/max per loop iteration (selection overhead); 'hi' adds one exit per literal emission
    fold = CMP * v["iters"] + lit_exit * LIT_X1
    tags = CMP * v["merge"] + cut_price * v["cuts"]
    pieces = NODE[fr] * (v["pieces"] - X1["strips"])
    seal = CMP * X1["bands"]                      # literal records merged into the band stream (conservative)
    parts = dict(loop=loop / 1e6, fold=fold / 1e6, tags=tags / 1e6, pieces=pieces / 1e6, seal=seal / 1e6)
    parts["net"] = sum(parts.values())
    return parts


print("x1 anchors:", json.dumps(X1))
print(f"scale: steps x{k_steps:.3f}, strips x{k_strip:.3f}; J bounds x1 {jb_x1:,.0f}; R bounds x1 {rb_x1:,.0f};"
      f" merge J {merge_J:,.0f} / R {merge_R:,.0f} elements; dSS x1 (sample share) {dss_x1:,.0f}")
print("node build per arena node: " + ", ".join(f"{k} {v:.3f} ns" for k, v in NODE.items()))
sh = {k: S[k] / S["open_steps"] for k in ("open_SS", "open_SS_new", "open_ST", "open_EN", "open_LIT")}
print("Open's steps x1 by class (sample shares): " + ", ".join(f"{k[5:]} {v:.4f} = {v * X1['steps']:,.0f}" for k, v in sh.items()))
print()
print("mode\tloop events x1\t/steps (min..max)\t/d2\tSS/dSS\tdelta puts x1\tdelta put_bytes x1\tstatic cuts x1\tpieces x1\tmerge elems x1")
for m in modes:
    v = V[m]
    print(f'{m}\t{v["iters"]:,.0f}\t{v["ratio"]:.4f} ({v["rmin"]:.4f}..{v["rmax"]:.4f})\t{v["iters"] / X1["d2"]:.4f}\t'
          f'{v["SS_over_dSS"]:.4f}\t{v["dputs"]:+,.0f}\t{v["dbytes"]:+,.0f}\t{v["cuts"]:,.0f}\t{v["pieces"]:,.0f}\t{v["merge"]:,.0f}')
res = {}
for fr, label in (("F", "frontier convention at floors (uniform step 5.327)"),
                  ("M", "measured kernels (ctl 4.50 + put 5.55 + byte 0.095), 10T"),
                  ("PF", "stage prices pf (ctl share + put + byte; Open = 29.35 ms)")):
    print(f"\n-- frame {fr}: {label}; ms x1 --")
    print("mode\tloop\tfold\ttags(lo)\tpieces\tseal\tNET lo (branchless merge)\tNET hi (MISS per cut and per literal emission)\tNET realised (15 ns per cut, MISS per literal)")
    for m in modes:
        lo, hi, rl = net(m, fr, 0.0), net(m, fr, MISS, MISS), net(m, fr, REAL, MISS)
        res[(m, fr)] = dict(lo=lo, hi=hi["net"], real=rl["net"])
        print(f'{m}\t{lo["loop"]:+.2f}\t{lo["fold"]:+.2f}\t{lo["tags"]:+.2f}\t{lo["pieces"]:+.2f}\t{lo["seal"]:+.2f}\t'
              f'{lo["net"]:+.2f}\t{hi["net"]:+.2f}\t{rl["net"]:+.2f}')
print()
for fr in ("F", "M", "PF"):
    m = min(modes, key=lambda q: res[(q, fr)]["lo"]["net"])
    r = res[(m, fr)]
    print(f"best in frame {fr}: {m}: net {r['lo']['net']:+.2f} ms (lo) / {r['hi']:+.2f} (hi) / {r['real']:+.2f} (realised);"
          f" = {-r['lo']['net'] / BAR:.2f} bar")
# conditional allowance C1: gap atoms are never materialised in the arena (modes N, W).
c1_node_lin = {fr: NODE[fr] * (X1["init_nodes"] - X1["strips"]) / 1e6 for fr in NODE}
c1_vm_cap = {"F": 7.79 * X1["strips"] * (2.38 + 3.62) / 30.6 / 1e6, "PF": 11.69 * X1["strips"] * (2.38 + 3.62) / 30.6 / 1e6}
# bar-crossing condition at stage prices for N: LIT steps priced p_lit each, gap-atom credit C needed
for p_lit, lab in ((11.00, "LIT step at the full pf stage step 11.00 (incl. average put share; generous)"),
                   ((X1["steps"] * STEP_PF - X1["puts"] * PUT - X1["put_bytes"] * PUTB) / X1["steps"], "LIT step at c_pf (no put)")):
    gross = LIT_X1 * p_lit / 1e6
    over = (CMP * V["N"]["iters"] + CMP * X1["bands"]) / 1e6
    print(f"N at stage, {lab}: gross {gross:.2f} ms, fold+seal {over:.2f} ms; arena credit needed to reach the bar "
          f"{BAR - gross + over:.2f} ms ({(BAR - gross + over) / 8.82:.0%} of elim_construct 8.82 ms pf)")
print("\nC1 (conditional, not in NET): gap atoms not built. Node-linear reading -" +
      ", ".join(f"{k} {v:.2f}" for k, v in c1_node_lin.items()) +
      " ms; VM bulk-op share of gap scans in a classic arena (2.38+3.62 of 30.6 per strip; reject-only) caps it near -" +
      ", ".join(f"{k} {v:.2f}" for k, v in c1_vm_cap.items()) + " ms")
print(f"\nfrontier: T1->T2a lever (steps -> d2) at floors {(X1['steps'] - X1['d2']) * STEP_F / 1e6:.2f} ms; "
      f"T2a->T2 (d2 -> dSS, the seed's 4.91 ms) at sample dSS {(X1['d2'] - dss_x1) * STEP_F / 1e6:.2f} ms")
for m in modes:
    v = V[m]
    below_d2 = max(0.0, X1["d2"] - v["iters"])
    print(f"  {m}: count lever (steps - events) x 5.327 = {(X1['steps'] - v['iters']) * STEP_F / 1e6:.2f} ms; "
          f"share of T1->T2a {(X1['steps'] - v['iters']) / (X1['steps'] - X1['d2']):.3f}; attained below d2: {below_d2:,.0f} events")
json.dump({f"{m}|{fr}": r for (m, fr), r in res.items()}, open("price.json", "w"), indent=1)
json.dump(V, open("price-counts.json", "w"), indent=1)
