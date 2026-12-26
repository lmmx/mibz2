"""ag-reconcile/algebraic-reductions: full-constructor ledger for BCSC (byte-class Schur complement) against the
frozen W2 bar. Inputs: the checkpoint's e1-bcsc-summary.json (per-run counts), this reader's Cachegrind/Callgrind
totals for `v2 x1 dec bench 0 37 73 90` (out/cg-v2dec.*.json, out/callgrind-v2dec-inclusive.txt), the checkpoint's
own schur_deep sort volumes (out/bcsc-sort-volume.txt), frozen MODEL prices (s2) and W2 constants (spi--check s3.3).
No wall time is used. usage: python3 bcsc_full_ledger.py DIR
"""
import json
import sys

D = sys.argv[1]
R4 = 306914
X1_RUNS = 15.549e6
REMOVED, CONSUMER, BAR, MARGIN = 110.42, 23.57, 9.80, 1.3
OUT_PER_R = 1.5089          # BCSC psi dec outputs a run, TRAIN 117/117 (reproduced)
SORTED_PER_R = 2.4104       # items radix/insertion-sorted per run, psi dec (checkpoint's schur_deep, blocks 0 37 90)
WORDS_X1, PIECES_X1 = 0.863e6, 762356 * 2.0371  # distinct words; label pieces (= BCSC final pieces) at x1 scale
OUTPUT_MB = 214.5           # x1 output bytes (spi--check s7)


def net(ctor):
    return REMOVED - CONSUMER - ctor, REMOVED - MARGIN * (CONSUMER + ctor)


def w2(ir, bcm, d1mr, l2rm, l3rm, l3wm):
    s = X1_RUNS * 1e-6
    t = dict(issue=ir * 0.2048 / 4 * s, misp=bcm * 3.65 * s, l1miss=(d1mr - l2rm) * 1.33 * s,
             l2miss=(l2rm - l3rm) * 4.45 * s, l3miss=l3rm * 27.9 * s, writes=l3wm * 0.61 * s)
    return sum(t.values()), t


rows = []
e = {x["tag"]: x for x in json.load(open(f"{D}/src/out-checkpoint/e1-bcsc-summary.json"))}
rows.append(("checkpoint headline: v2 dec, exclusive symbol, checkpoint formula", e["v2_dec_bench"]["total_central_ms_x1"]))
ex256 = json.load(open(f"{D}/out/cg-v2dec.262144.json"))["bcsc_v2"]
ex2m = json.load(open(f"{D}/out/cg-v2dec.2097152.json"))["bcsc_v2"]
ex = dict(Ir=ex256["Ir"], Bcm=ex256["Bcm"], D1mr=ex256["D1mr"], L2=ex256["DLmr"], L3=ex2m["DLmr"], L3w=ex2m["DLmw"])
inc = dict(Ir=238462683, Bcm=614696, D1mr=2028863, L2=931777, L3=381907, L3w=586109)
for lab, v in (("reproduced v2 dec, exclusive, W2 formula", ex), ("reproduced v2 dec, inclusive of callees (alloc, memcpy), W2 formula", inc)):
    p = {k: v[k] / R4 for k in v}
    tot, _ = w2(p["Ir"], p["Bcm"], p["D1mr"], p["L2"], p["L3"], p["L3w"])
    rows.append((lab, tot))
    traffic = (p["L3"] + 2 * p["L3w"]) * 64 * X1_RUNS / 1e6
    print(f"{lab}: L3 read {p['L3']:.4f} + write {p['L3w']:.4f} lines a run -> >= {traffic:.0f} MB x1 DRAM "
          f"(reads + 2 x writes, W2 s7 convention) = +{traffic / OUTPUT_MB:.2f} B/B")
incl = rows[-1][1]
flat = e["psi_inc_bench"]["total_central_ms_x1"] - e["psi_inc_bench-noflat"]["total_central_ms_x1"]
rows.append(("+ word flattening, 64-bit-hash word count, raw_n + cycle guards (v1 measured increment, checkpoint formula)", incl + flat))
dict_lo = WORDS_X1 * 65e-6
dict_pc = PIECES_X1 * 65e-6
rows.append(("+ exact dictionary at MODEL hash intern 65 ns, one per distinct word (lower bound of that route)", incl + flat + dict_lo))
print()
print(f"{'constructor (x1 ms, central)':104s} {'ctor':>8s} {'net 1.0x':>9s} {'checked':>9s}")
for lab, c in rows:
    a, b = net(c)
    print(f"{lab:104s} {c:8.1f} {a:9.1f} {b:9.1f}")
adm = (REMOVED - BAR) / MARGIN - CONSUMER
print(f"\nadmission line {adm:.2f} ms x1 (1.0x {REMOVED - CONSUMER - BAR:.2f})")
print(f"dictionary alone at MODEL hash intern 65-75 ns: {dict_lo:.1f}-{WORDS_X1 * 75e-6:.1f} (per distinct word), "
      f"{dict_pc:.1f}-{PIECES_X1 * 75e-6:.1f} (one lookup per final piece, {PIECES_X1 / 1e6:.3f} M x1)")
init, merge = X1_RUNS * 22 / 4 * 0.2048 * 1e-6, X1_RUNS * OUT_PER_R * 20 * 0.05125 * 1e-6
for sp, lab in ((2.0, "checkpoint's 2.0 ns"), (2.85, "MODEL radix 2.85 ns")):
    srt = SORTED_PER_R * X1_RUNS * sp * 1e-6
    print(f"floor, full sort volume {SORTED_PER_R} r at {lab}: init {init:.2f} + sort {srt:.1f} + merge {merge:.2f} "
          f"+ dictionary {dict_lo:.1f} = {init + srt + merge + dict_lo:.1f} ms x1")
print(f"floor with sorting free and the MODEL dictionary: {init + merge + dict_lo:.1f} ms x1 (vs {adm:.2f} checked, "
      f"{REMOVED - CONSUMER - BAR:.2f} at 1.0x)")
print(f"per-output budget after the 22-Ir init floor: {(adm - init) / (X1_RUNS * OUT_PER_R) * 1e6:.3f} ns checked, "
      f"{(REMOVED - CONSUMER - BAR - init) / (X1_RUNS * OUT_PER_R) * 1e6:.3f} ns at 1.0x; measured (W2 formula, exclusive) "
      f"{rows[1][1] / (X1_RUNS * OUT_PER_R) * 1e6:.2f} ns")
