"""Frozen held-out predictions of waves/W1/alternate-factorizations.md s6, tested on HELD, and the inventor's
price.py re-run (text unchanged except its two input file names) on HELD and on all 233 x1 blocks.

Frozen bands: x1 HELD 32 KiB crossing floor [0.78, 0.86]; 16 B-cap contraction [0.06, 0.10] of m at 3.0-3.7 rows an
event; distinct HELD floor [0.86, 0.92], contraction [0.04, 0.07] of m.
usage: python3 agg_af.py   (reads out/*_held.tsv and the W1 TRAIN tsv; writes out/af-verify.txt)"""
import os

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
O = os.path.abspath(os.path.join(HERE, "..", "out"))
W1 = "/home/user/mibz2/research/uc-intermediate/waves/W1/alternate-factorizations"


def tsv(p):
    return np.genfromtxt(p, names=True, delimiter="\t")


lines = []
P = lines.append
splits = {"x1-train (W1)": (f"{W1}/out/phase_cross_train.tsv", f"{W1}/out/band_edges_train.tsv"),
          "x1-held": (f"{O}/phase_cross_x1_held.tsv", f"{O}/band_edges_x1_held.tsv"),
          "distinct-dev (W1)": (f"{W1}/out/phase_cross_dev.tsv", f"{W1}/out/band_edges_dev.tsv"),
          "distinct-held": (f"{O}/phase_cross_distinct_held.tsv", f"{O}/band_edges_distinct_held.tsv")}
bands = {"x1-held": dict(floor=(0.78, 0.86), contr=(0.06, 0.10), rpe=(3.0, 3.7)),
         "distinct-held": dict(floor=(0.86, 0.92), contr=(0.04, 0.07), rpe=None)}
res = {}
for lab, (pc, be) in splits.items():
    d, e = tsv(pc), tsv(be)
    m, me = d["m"].sum(), e["m"].sum()
    r = dict(blocks=len(np.atleast_1d(d["m"])), floor32=d["dp8192"].sum() / m, floor256=d["dp65536"].sum() / m,
             floor16=d["dp4096"].sum() / m, bk32=d["bk8192"].sum() / m, hop4k=(d["hop_le4k"] * d["m"]).sum() / m,
             hop32k=(d["hop_le32k"] * d["m"]).sum() / m, min_block_floor32=float((d["dp8192"] / d["m"]).min()),
             contr16=e["fix_c16_removed"].sum() / me, rpe16=e["fix_c16_removed"].sum() / e["fix_c16_events"].sum(),
             contr64=e["fix_c64_removed"].sum() / me, contr256=e["fix_c256_removed"].sum() / me,
             single=e["removed"].sum() / me, single_rpe=e["removed"].sum() / e["ctr"].sum(),
             wholerun=e["wholerun_rows"].sum() / e["removed"].sum(),
             splits16=e["fix_c16_splits"].sum() / e["fix_c16_events"].sum(), consec=e["consec"].sum() / e["bands"].sum())
    res[lab] = r
    P(f"[{lab}] blocks {r['blocks']}: 32 KiB floor {r['floor32']:.4f} (min block {r['min_block_floor32']:.4f}), "
      f"256 KiB {r['floor256']:.4f}, 16 KiB {r['floor16']:.4f}, bucket-cut 32 KiB {r['bk32']:.4f}; hops<=4k {r['hop4k']:.4f} <=32k {r['hop32k']:.4f}")
    P(f"      contraction c16 {r['contr16']:.4f} of m at {r['rpe16']:.3f} rows/event (splits/event {r['splits16']:.3f}); "
      f"c64 {r['contr64']:.4f}; c256 {r['contr256']:.4f}; single-level {r['single']:.4f} at {r['single_rpe']:.3f}, "
      f"whole-thin-run share {r['wholerun']:.4f}; consecutive-target bands {r['consec']:.4f}")
    if lab in bands:
        b = bands[lab]
        ok = lambda v, rg: "confirmed" if rg[0] <= v <= rg[1] else "OUT-OF-BAND"
        P(f"   FROZEN: floor {r['floor32']:.4f} in {b['floor']} -> {ok(r['floor32'], b['floor'])}; "
          f"contraction {r['contr16']:.4f} in {b['contr']} -> {ok(r['contr16'], b['contr'])}"
          + (f"; rows/event {r['rpe16']:.3f} in {b['rpe']} -> {ok(r['rpe16'], b['rpe'])}" if b["rpe"] else ""))

# inventor's price.py on HELD and on all 233 x1 blocks (TRAIN + HELD concatenated)
def cat(a, b, out):
    A = open(a).read().splitlines(); B = open(b).read().splitlines()
    assert A[0] == B[0]
    open(out, "w").write("\n".join(A + B[1:]) + "\n")


cat(f"{W1}/out/phase_cross_train.tsv", f"{O}/phase_cross_x1_held.tsv", f"{O}/phase_cross_x1_all.tsv")
cat(f"{W1}/out/band_edges_train.tsv", f"{O}/band_edges_x1_held.tsv", f"{O}/band_edges_x1_all.tsv")
src = open(f"{W1}/price.py").read()
src = src.replace('tsv("phase_cross_train.tsv")', "tsv(__PC__)").replace('tsv("band_edges_train.tsv")', "tsv(__BE__)")
src = src.replace('OUT = "/home/user/mibz2/research/uc-intermediate/waves/W1/alternate-factorizations/out"', f'OUT = "{O}"')
assert "__PC__" in src and "__BE__" in src and f'OUT = "{O}"' in src
for lab, pc, be in [("x1-held", "phase_cross_x1_held.tsv", "band_edges_x1_held.tsv"),
                    ("x1-all", "phase_cross_x1_all.tsv", "band_edges_x1_all.tsv")]:
    g = {"__PC__": pc, "__BE__": be, "__name__": "af_price"}
    exec(compile(src, "price.py(W1, substituted inputs)", "exec"), g)
    P(f"\n== inventor price.py on {lab} (x1 ms) ==")
    for cap, c, rr, free, free_hi in g["b1"]():
        P(f"  B1 parts <= {cap}: floor {c:.4f}; net {rr['c']:+.1f} [{rr['lo']:+.1f}, {rr['hi']:+.1f}]; free {free:.1f} ({free_hi:.1f})")
    for tag, removed, events, splits, cb, cbytes, dlong, rr, free, free_hi, terms in g["b2"]():
        P(f"  B2 cap {tag}: removed {removed/1e6:.3f} M ({removed/26_567_581:.4f} of m), {removed/events:.2f} rows/event; "
          f"net {rr['c']:+.1f} [{rr['lo']:+.1f}, {rr['hi']:+.1f}]; free {free:.1f} ({free_hi:.1f})")
txt = "\n".join(lines)
print(txt)
open(f"{O}/af-verify.txt", "w").write(txt + "\n")
