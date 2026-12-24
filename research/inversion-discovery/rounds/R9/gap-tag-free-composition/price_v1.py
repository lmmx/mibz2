#!/usr/bin/env python3
"""R9 gap-tag-free-composition: charged budget of the attained constructions (x1, ms). Reads gtf8.jsonl and
presplit8.jsonl (8 fresh blocks), scales pooled ratios to x1 with the prices.md s1 anchors, prices every operation
from cited rows. Prints a table per pricing frame and the decision lines.

Cited prices (map/prices.md):
  STEP_F   5.327 ns  elimination step at the i9 10T floor (s3 'elimination' 4.91/5.33; frontier F1 26 cyc @ 4.881)
  STEP_PF  11.00 ns  elimination stage per step incl. puts, par_fused (s3)
  CTL_M    4.50 ns   elim_step_l2_v6, excl. put, 10T (s4, i9p:5019)
  PUT      5.55 ns   put_inline_le16, 10T (s4, i9p:5033)
  PUTB     0.095 ns  put_byte, 10T (s4, i9p:5047)
  CMP      0.282 ns  cmp32_avx2 per element (s5 catalogue)
  MISS     3.65 ns   branch_miss, one data-dependent exit, 10T (s4, i9p:5146)
  CONS_F/PF 7.79/11.69 ns per strip  elim_construct floor 10T / pf (s3); per arena node = / (init_nodes/strips)
  SEAL     5.92/11.68 ns per band (s3; band count unchanged in every variant, so it cancels)
  REAL     10-20 ns  realised data-dependent control per band-like unit (P10.2 / P11.1 realisation evidence)
"""
import json

X1 = dict(steps=2668970, puts=1647746, put_bytes=32908218, strips=755021, bands=827858, init_nodes=1802974)
STEP_F, STEP_PF, CTL_M, PUT, PUTB, CMP, MISS = 5.327, 11.00, 4.50, 5.55, 0.095, 0.282, 3.65
CONS_F, CONS_PF = 7.79, 11.69
NODE_F = CONS_F * X1["strips"] / X1["init_nodes"]
NODE_PF = CONS_PF * X1["strips"] / X1["init_nodes"]
BAR = 8.05

G = [json.loads(l) for l in open("gtf8.jsonl")]
P = [json.loads(l) for l in open("presplit8.jsonl")]
S = {k: sum(g[k] for g in G) for k in ("open_steps", "open_puts", "open_put_bytes", "strips", "igaps", "rblocks",
                                       "open_LIT", "open_init_nodes", "oracle_bands")}
k_steps = X1["steps"] / S["open_steps"]
k_strip = X1["strips"] / S["strips"]
igaps_x1 = S["igaps"] * k_strip
rblocks_x1 = S["rblocks"] * k_strip
lit_x1 = S["open_LIT"] * k_steps
merge_J = X1["strips"] + 2 * igaps_x1          # strips (row order) vs J-run ends (F order)
merge_R = X1["strips"] + 2 * rblocks_x1        # strip images (F order) vs R-block ends (row order)
merge_L = 2 * (igaps_x1 + rblocks_x1)          # J runs vs R-blocks -> literal cells

modes = ["N", "W", "J", "Jw", "R", "Rw", "JR"]
V = {}
for m in modes:
    it = sum(p[m]["iters"] for p in P); ss = sum(p[m]["SS"] for p in P); pb = sum(p[m]["put_bytes"] for p in P)
    cuts = sum(p[m]["cuts"] for p in P); pcs = sum(p[m]["pieces"] for p in P)
    rat = [p[m]["iters"] / p["open_steps"] for p in P]
    V[m] = dict(iters=it * k_steps, SS=ss / S["open_puts"] * X1["puts"], put_bytes=pb / S["open_put_bytes"] * X1["put_bytes"],
                cuts=cuts * k_strip, pieces=pcs * k_strip, ratio=it / S["open_steps"], rmin=min(rat), rmax=max(rat))
    V[m]["mJ"] = merge_J if "J" in m else 0.0
    V[m]["mR"] = merge_R if ("R" in m or "w" in m or m == "W") else 0.0
    V[m]["mL"] = merge_L if m != "N" else 0.0
    V[m]["mJ"] += merge_J if (m == "W" or m == "Rw") else 0.0   # whole-source test needs the J merge


def static_cost(v, m, real=False):
    """tag work outside the loop (ms): merges at CMP per element, one exit per emitted cut (MISS, or REAL when
    realised), whole-piece flags inside the merges, literal cells branchless inside the merge."""
    per_cut = 15.0 if real else MISS
    return (CMP * (v["mJ"] + v["mR"] + v["mL"]) + per_cut * v["cuts"]) / 1e6


def construct_cost(v, m, node, credit=True):
    """arena pieces; credit=True: construct scales with nodes (pieces vs Open's strips + gap nodes);
    credit=False: Open's construct kept and every extra piece charged one node build."""
    if credit:
        return node * v["pieces"] / 1e6 - node * X1["init_nodes"] / 1e6
    return node * (v["pieces"] - X1["strips"]) / 1e6


def frames(v, m):
    extra_puts = v["SS"] - X1["puts"]
    extra_bytes = v["put_bytes"] - X1["put_bytes"]
    fold = CMP * v["iters"] / 1e6                    # one max/compare per iteration (hole fold)
    seal_merge = CMP * X1["bands"] / 1e6             # literal stream merged into I order at seal
    # F: frontier floors, every loop event at the step floor; extra puts and bytes charged on top
    loopF = (v["iters"] - X1["steps"]) * STEP_F / 1e6 + extra_puts * PUT / 1e6 + extra_bytes * PUTB / 1e6
    # M: measured-kernel decomposition (control excl. put + puts + bytes)
    loopM = (v["iters"] - X1["steps"]) * CTL_M / 1e6 + extra_puts * PUT / 1e6 + extra_bytes * PUTB / 1e6
    # PF: stage price split into control c_pf + puts + bytes (Open's 29.35 ms reproduced)
    c_pf = (X1["steps"] * STEP_PF - X1["puts"] * PUT - X1["put_bytes"] * PUTB) / X1["steps"]
    loopP = (v["iters"] - X1["steps"]) * c_pf / 1e6 + extra_puts * PUT / 1e6 + extra_bytes * PUTB / 1e6
    out = {}
    for name, loop, node in (("F", loopF, NODE_F), ("M", loopM, NODE_F), ("PF", loopP, NODE_PF)):
        st = static_cost(v, m)
        cc = construct_cost(v, m, node, True)
        cn = construct_cost(v, m, node, False)
        out[name] = dict(loop=loop, fold=fold, static=st, construct_credit=cc, construct_nocredit=cn,
                         seal_merge=seal_merge,
                         net_credit=loop + fold + st + cc + seal_merge,
                         net_nocredit=loop + fold + st + cn + seal_merge,
                         net_real=loop + fold + static_cost(v, m, True) + cc + seal_merge)
    out["c_pf"] = c_pf
    return out


print("x1 anchors:", json.dumps(X1))
print(f"scale: steps x{k_steps:.3f}, strips x{k_strip:.3f}; I-gaps x1 {igaps_x1:,.0f}; R-blocks x1 {rblocks_x1:,.0f};"
      f" literal cells x1 {lit_x1:,.0f}; merges J {merge_J:,.0f} R {merge_R:,.0f} L {merge_L:,.0f} elements")
print(f"node build: floor {NODE_F:.3f} ns, pf {NODE_PF:.3f} ns per arena node (elim_construct per strip / 2.388 nodes)")
print()
print("x1 counts per variant (pooled 8-block ratios):")
print("mode\titers\titers/steps (min..max)\tSS(puts)\tput_bytes\tstatic cuts\tpieces")
for m in modes:
    v = V[m]
    print(f'{m}\t{v["iters"]:,.0f}\t{v["ratio"]:.4f} ({v["rmin"]:.4f}..{v["rmax"]:.4f})\t{v["SS"]:,.0f}\t'
          f'{v["put_bytes"]:,.0f}\t{v["cuts"]:,.0f}\t{v["pieces"]:,.0f}')
print()
res = {}
for m in modes:
    res[m] = frames(V[m], m)
c_pf = res["N"]["c_pf"]
print(f"pf control share per event c_pf = {c_pf:.3f} ns (11.00 incl. puts, minus put_inline 5.55 x puts and put_byte)")
for fr, label in (("F", "F1 floors (step 5.327)"), ("M", "measured kernel (ctl 4.50 + put 5.55 + byte 0.095)"),
                  ("PF", "stage pf (ctl c_pf + put + byte)")):
    print(f"\n-- frame {fr}: {label}; ms x1, negative = saving vs Open --")
    print("mode\tloop\tfold\tstatic tags\tconstruct(credit)\tconstruct(no credit)\tseal merge\tNET credit\tNET no-credit\tNET realised(15 ns/cut)")
    for m in modes:
        r = res[m][fr]
        print(f'{m}\t{r["loop"]:+.2f}\t{r["fold"]:+.2f}\t{r["static"]:+.2f}\t{r["construct_credit"]:+.2f}\t'
              f'{r["construct_nocredit"]:+.2f}\t{r["seal_merge"]:+.2f}\t{r["net_credit"]:+.2f}\t{r["net_nocredit"]:+.2f}\t'
              f'{r["net_real"]:+.2f}')
print()
best = {fr: min(modes, key=lambda m: res[m][fr]["net_credit"]) for fr in ("F", "M", "PF")}
for fr in ("F", "M", "PF"):
    m = best[fr]
    r = res[m][fr]
    print(f"best in frame {fr}: {m}: net {r['net_credit']:+.2f} ms (credit) / {r['net_nocredit']:+.2f} (no credit) "
          f"/ {r['net_real']:+.2f} (realised cuts); bar {BAR} -> {(-r['net_credit']) / BAR:.2f} bars at best")
# frontier comparison: T2 - T1 = steps lever to dSS at floors; T2a = to d2
dss_x1 = 0.3566 * X1["steps"]
print(f"\nfrontier: T1->T2 lever (steps -> dSS ~{dss_x1:,.0f}) at floors = {(X1['steps'] - dss_x1) * STEP_F / 1e6:.2f} ms; "
      f"T1->T2a (d2 1,831,217) = {(X1['steps'] - 1831217) * STEP_F / 1e6:.2f} ms; tag half T2a->T2 = "
      f"{(1831217 - dss_x1) * STEP_F / 1e6:.2f} ms")
for m in ("N", "Jw", "JR"):
    r = res[m]["F"]
    print(f"attained {m}: count-only lever (iters x 5.327) {(X1['steps'] - V[m]['iters']) * STEP_F / 1e6:.2f} ms; "
          f"all-in at floors {r['net_credit']:+.2f} / {r['net_nocredit']:+.2f} ms")
json.dump(dict(V=V, res=res), open("price.json", "w"), indent=1)
