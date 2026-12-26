"""ag-reconcile/algebraic-reductions: re-derive the checkpoint's E1 conversion for BCSC and re-price it.

Inputs: the checkpoint's out/e1-bcsc-summary.json (copied to src/out-checkpoint/) and this reconciler's own
Cachegrind (exclusive, per symbol) and Callgrind (inclusive) totals for `v2 x1 dec bench 0 37 73 90` at the i9
geometry (I1=D1=32 KiB 8-way 64 B; LL 256 KiB 4-way and 2 MiB 16-way). Cloud wall time is not used.

Formulas:
  CK (the checkpoint's, reverse-engineered and confirmed against its JSON):
     issue = Ir/4 x 0.205 ns; misp = Bcm x 3.65; L2-miss/L3-hit reads (DLmr256 - DLmr2M) x 4.45 (lo 1.33);
     L3-miss reads DLmr2M x 15.0 (hi 87.8, lo 0); D1-miss/L2-hit reads and all write misses: 0.
  W2 (spi--check s2 'other loads' + write rule): issue Ir/4 x 0.2048; misp x 3.65; D1-miss/L2-hit reads x 1.33;
     L2-miss/L3-hit reads x 4.45; L3-miss reads x 27.9 (87.8 / 3.15 lanes); LL(2 MiB) write misses x 0.61 a line.
Scale: x1 runs 15.549 M (TRAIN x1 scale 2.0371 x 7,632,909 runs) over the sample's 306,914 runs.
"""
import json
import sys

D = sys.argv[1]
R4 = 306914
X1_RUNS = 15.549e6
SCALE = X1_RUNS / R4
OUT_PER_R = 1.5089  # BCSC psi dec outputs a run, TRAIN 117 (reproduced, out/bcsc-x1-train117.txt)


def ck(ir, bcm, l2rm, l3rm):
    s = SCALE * R4 * 1e-6  # per-run counts x runs x1 -> ms when multiplied by ns
    issue = ir * 0.205 / 4 * s
    misp = bcm * 3.65 * s
    l2c, l2lo = (l2rm - l3rm) * 4.45 * s, (l2rm - l3rm) * 1.33 * s
    l3c, l3hi = l3rm * 15.0 * s, l3rm * 87.8 * s
    return dict(issue=issue, misp=misp, l2c=l2c, l3c=l3c, lo=issue + misp + l2lo, central=issue + misp + l2c + l3c,
                hi=issue + misp + l2c + l3hi)


def w2(ir, bcm, d1mr, l2rm, l3rm, l3wm):
    s = SCALE * R4 * 1e-6
    t = dict(issue=ir * 0.2048 / 4 * s, misp=bcm * 3.65 * s, l1miss=(d1mr - l2rm) * 1.33 * s,
             l2miss=(l2rm - l3rm) * 4.45 * s, l3miss=l3rm * 27.9 * s, writes=l3wm * 0.61 * s)
    t["central"] = sum(t.values())
    return t


print("== 1. re-derivation of the checkpoint's conversion from its own JSON (per-run counts) ==")
for e in json.load(open(f"{D}/src/out-checkpoint/e1-bcsc-summary.json")):
    c = ck(e["Ir_per_r"], e["misp_per_r"], e["L2rm_per_r"], e["L3rm_per_r"])
    print(f"{e['tag']:22s} recomputed central {c['central']:8.1f} [lo {c['lo']:7.1f}, hi {c['hi']:7.1f}]  "
          f"checkpoint {e['total_central_ms_x1']:8.1f} [{e['total_lo_ms_x1']:7.1f}, {e['total_hi_ms_x1']:7.1f}]  "
          f"issue {c['issue']:.1f} vs {e['issue_ms_x1']:.1f}")

print("\n== 2. this reconciler's measurements of v2 dec bench, blocks 0 37 73 90 ==")
ex256 = json.load(open(f"{D}/out/cg-v2dec.262144.json"))["bcsc_v2"]
ex2m = json.load(open(f"{D}/out/cg-v2dec.2097152.json"))["bcsc_v2"]
# Callgrind inclusive totals for v2::bcsc_v2 (out/callgrind-v2dec-inclusive.txt):
inc = dict(Ir=238462683, Bcm=614696, D1mr=2028863, DLmr256=931777, DLmr2M=381907, DLmw2M=586109)
rows = {
    "cachegrind exclusive (symbol bcsc_v2)": dict(Ir=ex256["Ir"], Bcm=ex256["Bcm"], D1mr=ex256["D1mr"],
                                                 DLmr256=ex256["DLmr"], DLmr2M=ex2m["DLmr"], DLmw2M=ex2m["DLmw"]),
    "callgrind inclusive (bcsc_v2 + callees)": inc,
}
for name, v in rows.items():
    pr = {k: v[k] / R4 for k in v}
    c = ck(pr["Ir"], pr["Bcm"], pr["DLmr256"], pr["DLmr2M"])
    w = w2(pr["Ir"], pr["Bcm"], pr["D1mr"], pr["DLmr256"], pr["DLmr2M"], pr["DLmw2M"])
    print(f"{name}: Ir/r {pr['Ir']:.2f} Bcm/r {pr['Bcm']:.4f} D1mr/r {pr['D1mr']:.4f} L2rm/r {pr['DLmr256']:.4f} "
          f"L3rm/r {pr['DLmr2M']:.4f} L3wm/r {pr['DLmw2M']:.4f}")
    print(f"   CK formula: central {c['central']:.1f} [lo {c['lo']:.1f}, hi {c['hi']:.1f}] ms x1 "
          f"(issue {c['issue']:.1f}, misp {c['misp']:.1f}, L2 {c['l2c']:.1f}, L3 {c['l3c']:.1f})")
    print(f"   W2 formula: central {w['central']:.1f} ms x1 = " + ", ".join(f"{k} {w[k]:.1f}" for k in w if k != 'central'))
    print(f"   per run {w['central'] / X1_RUNS * 1e6:.2f} ns; per BCSC output {w['central'] / (X1_RUNS * OUT_PER_R) * 1e6:.2f} ns")

print("\n== 3. budgets ==")
adm, one = (110.42 - 9.80) / 1.3 - 23.57, 110.42 - 23.57 - 9.80
outs = X1_RUNS * OUT_PER_R
print(f"admission line {adm:.2f} ms x1 (1.0x {one:.2f}); BCSC outputs x1 {outs / 1e6:.2f} M")
for fixed, lab in ((17.51, "init at the 22-Ir merge floor"), (17.51 + 6.0, "+ the checkpoint's cheapest flat term")):
    print(f"  after {lab} ({fixed:.2f}): {(adm - fixed) / outs * 1e6:.3f} ns an output checked, "
          f"{(one - fixed) / outs * 1e6:.3f} at 1.0x")
print("\n== 4. the checkpoint's BCSC-floor, re-added ==")
init = 15.549e6 * 22 / 4 * 0.2048 * 1e-6
sort = 1.1139 * 15.549e6 * 2.0 * 1e-6
merge = outs * 20 * 0.05125 * 1e-6
print(f"init {init:.2f} + sort {sort:.2f} + merge {merge:.2f} = {init + sort + merge:.2f}; + flat 6.0-15.0 = "
      f"{init + sort + merge + 6:.1f}-{init + sort + merge + 15:.1f} ms x1")
print("  without the sort term (if arrivals could be ordered for free): "
      f"{init + merge + 6:.1f}-{init + merge + 15:.1f} ms x1 against {adm:.2f} checked / {one:.2f} at 1.0x")
# v1's own measured flatten+dedup increment (psi inc, bench vs bench-noflat), at the checkpoint's formula
e = {x["tag"]: x for x in json.load(open(f"{D}/src/out-checkpoint/e1-bcsc-summary.json"))}
a, b = e["psi_inc_bench"], e["psi_inc_bench-noflat"]
print(f"v1 measured flatten+dedup(+V-expansion, guards) increment: {a['Ir_per_r'] - b['Ir_per_r']:.1f} Ir/r, "
      f"{a['misp_per_r'] - b['misp_per_r']:.3f} misp/r -> {a['total_central_ms_x1'] - b['total_central_ms_x1']:.1f} ms x1 "
      f"central (issue alone {a['issue_ms_x1'] - b['issue_ms_x1']:.1f}) against the floor's 6.0-15.0")
