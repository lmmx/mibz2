#!/usr/bin/env python3
"""Runs->Output ledger for the intra-block multi-chain copy route against the 10 GB/s acquisition allowance
A_10 = 72.01 ms x1 pf (R1 OPL check: cap 119.16 - consumer K 47.15). x1 = 233 Open blocks.
Inputs: chains_*.jsonl, layout.jsonl (8-block sample), manifest r_b (all 233 blocks; metadata only).
Every price row is cited; CA = conditional allowance.  usage: python3 price.py > price.out
"""
import glob
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

D = "/home/user/mibz2/research/inversion-discovery/rounds/R8/intra-block-chains/"
rows = [json.loads(l) for f in sorted(glob.glob(D + "chains_*.jsonl")) for l in open(f)]
rows = [d for d in rows if "config" in d]
lay = {d["block"]: d for d in (json.loads(l) for l in open(D + "layout.jsonl"))}
CFG = "M2C16K1024"
sel = sorted([d for d in rows if d["config"] == CFG], key=lambda d: d["table_KiB"])

A10 = 72.01
R_X1 = 15_141_602
Z_X1 = 5_824_154
N_X1 = 209_697_662
man = B.manifest()
rb = np.array([m["runs"] for m in man], float)
assert int(rb.sum()) == R_X1 and len(rb) == 233

# ---- table bytes per block (F4), interpolated in r_b from the sample (4.13-4.39 B/run)
lr = np.array([lay[d["block"]]["r"] for d in sel], float)
lbpr = np.array([lay[d["block"]]["F4"]["B_per_run"] for d in sel])
o = np.argsort(lr)
bpr = np.interp(rb, lr[o], lbpr[o])
kib = rb * bpr / 1024
print("## table residency over all 233 blocks (F4 lines, B/run interpolated from the sample)")
for q in (50, 90, 100):
    print(f"p{q} r_b {np.percentile(rb, q):.0f}: {np.interp(np.percentile(rb, q), lr[o], lbpr[o]):.3f} B/run, "
          f"{np.percentile(kib, q):.1f} KiB")
print(f"blocks with table <= 256 KiB: {(kib <= 256).sum()}/233 holding {rb[kib <= 256].sum()/R_X1:.3f} of runs")
print(f"blocks with table <= 192 KiB: {(kib <= 192).sum()}/233 holding {rb[kib <= 192].sum()/R_X1:.3f} of runs")

# ---- miss share vs table KiB (interp-predictor stream, 64 B 4-way LRU, table traffic only = favourable)
def miss_curve(key):
    xs = np.array([d["table_KiB"] for d in sel]); ys = np.array([d[key] for d in sel])
    oo = np.argsort(xs)
    return lambda k: np.interp(k, xs[oo], ys[oo])

m256 = miss_curve("miss_interp_256k"); m192 = miss_curve("miss_interp_192k"); m128 = miss_curve("miss_interp_128k")
w = rb - 1
agg = {nm: float((w * f(kib)).sum() / w.sum()) for nm, f in (("256", m256), ("192", m192), ("128", m128))}
print(f"run-weighted miss share over 233 blocks: 256 KiB {agg['256']:.4f}, 192 KiB {agg['192']:.4f}, 128 KiB {agg['128']:.4f}")
smp = {nm: float(np.average([d[f'miss_interp_{nm}k'] for d in sel], weights=[d['events'] for d in sel])) for nm in ("256", "192", "128")}
print(f"(sample of {len(sel)} blocks, event-weighted: {smp})")

# ---- loads per select (pooled over the sample, event-weighted) and lane efficiency
def pooled(key, cfg=CFG):
    s = [d for d in rows if d["config"] == cfg]
    return float(np.average([d[key] for d in s], weights=[d["events"] for d in s]))

L_floor = pooled("loads_interp_minside"); L_blind = pooled("loads_interp_blind"); L_max = pooled("loads_interp_maxside")
eff = pooled("event_eff")
zr = sum(d["z_i"] for d in sel) / sum(d["z_i"] for d in rows if d["config"] == "seq")
print(f"loads/select ({CFG}): floor (better side) {L_floor:.4f}, side-blind {L_blind:.4f}, worse side {L_max:.4f}; "
      f"event efficiency {eff:.4f}; z ratio (i) {zr:.4f}")

LS = (2.07, 2.115, 2.16)      # P11.1 addendum: gather-free K-T16 ns/lane-step (VM, adopted as realised, P9.3 convention)
FA = (0.05, 0.075, 0.10)      # CA: F4 field decode vs K-T record, 1-2 uops/lane-step x A-uop 0.0513 (R4)
MP = 4.45 - 1.33              # miss surcharge: rand_hop_mlp_open_l3 - _l2 (i9p:4968, i9p:4961), as R5 N1
NSEL = R_X1 - 233             # B2: r - 1 per block (anchor arrivals are selects too)

def sel_ns(L, ls, fa, miss, e):
    return (L * ls + fa + miss * MP) / e

ns = {
    "floor": sel_ns(L_floor, LS[0], FA[0], agg["256"], 1.0),
    "central": sel_ns(L_blind, LS[1], FA[1], agg["256"], eff),
    "pess": sel_ns(L_max, LS[2], FA[2], agg["192"], eff),
}
print("realised select excl. misses (kill line 2.5 ns): floor %.3f, central %.3f, pess %.3f" % (
    L_floor * LS[0] + FA[0], L_blind * LS[1] + FA[1], L_max * LS[2] + FA[2]))
print("per select all-in: " + ", ".join(f"{k} {v:.3f} ns" for k, v in ns.items()))

# ---- ledger
ext = {"floor": 0.0, "central": 0.097, "pess": 0.362}     # actual crossings+steps beyond r-1 (R5 pvr: dpc0 1.097 r, lz77 1.362 r)
items = []
def add(name, vals, src):
    items.append((name, vals, src))

add("B2 first-visit selects (r - 1)", {k: NSEL * ns[k] / 1e6 for k in ns},
    "census loads x K-T16 lane-step 2.07-2.16 (P11.1) + F4 decode CA 0.05-0.10 + miss x 3.12 (i9p:4968-4961) / lane eff")
add("parse crossings beyond B2", {k: ext[k] * R_X1 * ns[k] / 1e6 for k in ns},
    "0 / dpc0 +0.097 r / lz77 +0.362 r (R5 parse-vs-ranks sweep), same select price")
add("table build from runs", {"floor": 13.02, "central": 13.02 + 0.296 * R_X1 / 1e6, "pess": 21.86 + 0.296 * R_X1 / 1e6},
    "r x pass1_thin_run 0.86 (i9p:5167, R5 CA) [+ psum_avx2 0.296/run s5] / Pass-1 bottom-up 21.86 (R3) + psum")
add("anchors (K=1024 width-1 rows/block, slot flags)", {"floor": 0.0, "central": 0.0513 * R_X1 / 1e6, "pess": 0.175 * R_X1 / 1e6},
    "fused in build (0) / 1 uop per run x 0.0513 (R4 A-uop) / separate cmp8_ssse3 0.175 per run (s5)")
K = 1024 * 233
add("D0 stitch, segment-relative sources (R7)", {"floor": 1.81 + K * 3.65e-6 + 0.07, "central": 3.61 + K * 11.8e-6 + 0.07 + 1.95,
    "pess": 5.41 + K * 20e-6 + 0.07 + 3.89},
    "R7 segment-stitch-delivery E 1.81-5.41, C per start 3.65-20 ns at 238.6K starts, P psum, RB 0-3.89")
seqr = {d["block"]: d for d in rows if d["config"] == "seq"}
base = sum(seqr[d["block"]]["Kcopy_ms_i"] + seqr[d["block"]]["Ksrc_ms_i"] for d in sel)
dcopy = sum(d["Kcopy_ms_i"] - seqr[d["block"]]["Kcopy_ms_i"] for d in sel) / base
dsrc = sum(d["Ksrc_ms_i"] - seqr[d["block"]]["Ksrc_ms_i"] for d in sel) / base
print(f"consumer delta {CFG} vs seq (sample): copy classes {dcopy:+.4f}, source-distance classes {dsrc:+.4f}")
add("source-restriction penalty (i), consumer side", {"floor": dcopy * 19.43, "central": (dcopy + dsrc) * 19.43,
    "pess": 2 * (dcopy + dsrc) * 19.43},
    "consumer delta (copy length class; + source written-distance class) x K copies 19.43 (OPL); pess 2x (CA)")
add("tau-order consumer: settle as a separate text-order pass", {"floor": 0.006 * N_X1 / 1e6, "central": 0.018 * N_X1 / 1e6, "pess": 0.0303 * N_X1 / 1e6},
    "n x re-read 0.006 (seq_read_l1l2_byte i9p:4874) .. 0.0303 (seq_read_dram_byte 10T wall i9p:4881); settle itself in K")
add("closure / malformed-input checks", {"floor": 0.0, "central": 0.51, "pess": 1.02},
    "R7 cycle-certificate closure contract: fused 0 .. z x cmp8 0.175 = 1.02; Q1 gcd ~0.001 (R1)")
print()
print("## ledger vs A_10 = 72.01 ms x1 pf (consumer K 47.15 already inside the 119.16 cap)")
print("| item | floor | central | pess | basis |")
print("|---|---:|---:|---:|---|")
tot = {"floor": 0.0, "central": 0.0, "pess": 0.0}
for nm, v, src in items:
    print(f"| {nm} | {v['floor']:.2f} | {v['central']:.2f} | {v['pess']:.2f} | {src} |")
    for k in tot:
        tot[k] += v[k]
print(f"| **subtotal** | **{tot['floor']:.2f}** | **{tot['central']:.2f}** | **{tot['pess']:.2f}** | |")
zz = Z_X1 * zr
for k in tot:
    res = A10 - tot[k]
    print(f"{k}: residual for parse acquisition + per-phrase handling = {res:.2f} ms = {res*1e6/zz:.2f} ns per phrase "
          f"(z' = {zz/1e6:.3f}M) = {res*1e6/R_X1:.3f} ns per run")
print(f"one mispredict per phrase (3.65 ns, i9p:5146) = {zz*3.65/1e6:.2f} ms")

# ---- R5 N1 / task formula reproduction and the changed premise
print()
print("## reproduction of the task's premise line (R5 N1 miss 0.169, 4 B/run, one block owns L2)")
for ls in (2.07, 2.16):
    print(f"15.14M x ({ls} + 0.169 x 3.12) + 13.02 = {15.14*(ls+0.169*3.12)+13.02:.2f} ms")
print(f"same with this census (floor loads {L_floor:.3f}, run-weighted miss {agg['256']:.3f}): "
      f"{NSEL*(L_floor*2.07+agg['256']*MP)/1e6+13.02:.2f} .. {NSEL*(L_floor*2.16+agg['256']*MP)/1e6+13.02:.2f} ms")
# small-block-only scope: blocks whose F4 table <= 256 KiB
sm = kib <= 256
print(f"scope 'table owns L2' ({sm.sum()} blocks, {rb[sm].sum()/R_X1:.3f} of runs): miss {float((w[sm]*m256(kib[sm])).sum()/w[sm].sum()):.4f}")
