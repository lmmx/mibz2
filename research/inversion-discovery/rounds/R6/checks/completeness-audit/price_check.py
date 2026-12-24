#!/usr/bin/env python3
"""R6 check of completeness-audit: re-price H1 (the 'reopened' RLSLP window) with the decoder the consumer model names
(OPL row 12: memoised first-expansion decoder = copy loop + g rule visits), counted exactly on fresh blocks.

OPL prices (rounds/R1/oracle-price-list/price.py copy_ms, NS; 10T, map/prices.md s4 i9p rows):
  copy by length class x source-distance class (word_copy_le16 0.52 / le32 0.72+miss / le64 1.02+miss / long visit
  9.4305 (+0.017/B over 99.8, +3.12 beyond L2); source gather L1 0.67 / L2 1.33 / L3 4.45), record read 8 B x 0.006,
  literal = le16 0.52, settle 14.66 (pf); rule visit 3.155 = L2 gather 1.33 + 0.5 x branch_miss 3.65 (OPL row 12).
Scale to x1 by n (OPL convention); rules by r (inventor's convention) and by n for comparison.
Usage: python3 price_check.py > price_check.txt
"""
import json
import os
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list")
import price as OPL  # noqa: E402

D = os.path.dirname(os.path.abspath(__file__))
X1n, X1r, X1z = 209_697_662, 15_141_602, 5_824_154
CAP, K_OPL, SETTLE, RV = 119.16, 34.09, 0.24 * 60.427 + 0.134 + 0.025, 3.155
RV_L3 = 4.45 + 0.5 * 3.65
P9 = 17 / 4.881
rows = [json.loads(x) for x in open(os.path.join(D, "recount.jsonl"))]
N = sum(d["n"] for d in rows); R = sum(d["r"] for d in rows); Z = sum(d["z"] for d in rows)
sn = X1n / N
print(f"blocks {[d['id'] for d in rows]}  n {N:,} r {R:,} z {Z:,} (z/r {Z/R:.4f}); x1 scale by n {sn:.2f}, by r {X1r/R:.2f}")


def addh(key, sub=None):
    h = [[0] * 3 for _ in range(4)]
    ex = 0.0
    for d in rows:
        src = d[key] if sub is None else d["rc"]["best8_0"]["memo"][sub]
        for i in range(4):
            for j in range(3):
                h[i][j] += src[0][i][j]
        ex += src[1]
    return h, ex


# ---- reference: LZ77 K_class on the same blocks (must reproduce OPL's 34.09 within sampling)
hz, exz = addh("lz_hist")
litz = sum(d["lz_lits"] for d in rows)
Kz = OPL.copy_ms(hz, exz, sn) + litz * 0.52 * sn / 1e6 + SETTLE
print(f"\nLZ77 K_class on these blocks: copies+lits {Kz-SETTLE:.2f} + settle {SETTLE:.2f} = {Kz:.2f} (OPL 233-block 34.09)")

# ---- grammar sizes
g_best = sum(min(d["rc"]["best8_0"]["g"], d["rc"]["best8_1"]["g"]) for d in rows)
g0 = sum(d["rc"]["best8_0"]["g"] for d in rows)
g_r1 = sum(d["rc"]["rand1_0"]["g"] for d in rows)
e = sum(d["cdawg"]["e"] for d in rows)
mr = sum(d["cdawg"]["mr_nodes"] for d in rows)
print(f"\nrecompression RLSLP g: best8 min-of-2 {g_best/R:.4f} r ({g_best/Z:.3f} z), best8 seed0 {g0/R:.4f} r, "
      f"rand1 {g_r1/R:.4f} r; inventor 0.8630 r (2.232 z)")
gx1 = g_best / R * X1r
gx1_n = g_best / N * X1n
print(f"x1 g = {gx1/1e6:.2f}M by r, {gx1_n/1e6:.2f}M by n, {g_best/Z*X1z/1e6:.2f}M by z")
print(f"CDAWG e {e/R:.4f} r (maximal repeats {mr/R:.4f} r); inventor 1.5914 r / 0.4347 r")
for d in rows:
    g = min(d["rc"]["best8_0"]["g"], d["rc"]["best8_1"]["g"])
    print(f"  block {d['id']}: g {g:,} = {g/d['r']:.3f} r; rule table >= 12 B x g = {12*g/1024:.0f} KiB "
          f"(8 B: {8*g/1024:.0f} KiB) vs L2 256 KiB")

# ---- memoised first-expansion decoder (the OPL row-12 consumer), counted exactly
mc = sum(d["rc"]["best8_0"]["memo"]["copies"] for d in rows)
ml = sum(d["rc"]["best8_0"]["memo"]["lits"] for d in rows)
mm = sum(d["rc"]["best8_0"]["memo"]["merged"] for d in rows)
fe = sum(d["rc"]["best8_0"]["memo"]["first_exp"] for d in rows)
print(f"\nmemoised decoder (best8 seed 0): copies {mc/Z:.3f} z, literal stores {ml/Z:.3f} z, ops P = {(mc+ml)/Z:.3f} z "
      f"(LZ77 z: 1.000); merged copies {mm/Z:.3f} z; first expansions {fe/R:.4f} r (= g)")
hf, exf = addh(None, "hist")
hr, exr = addh(None, "hist_recent")
hm, exm = addh(None, "hist_merged")
print("copy histogram (len <=16/17-32/33-64/>64 x src L1/L2/L3), first-occurrence source:", hf)
print("                                      most-recent pruned occurrence:", hr)
print("                                      LZ77 (most recent source):   ", hz)
lit_ms = ml * 0.52 * sn / 1e6
g0x1 = g0 / R * X1r
rv = g0x1 * RV / 1e6
rv3 = g0x1 * RV_L3 / 1e6
rvs = g0x1 * (16 * 0.006 + 0.5 * 3.65) / 1e6
mcx1_nt = sum(d["rc"]["best8_0"]["memo"]["copies"] - d["rc"]["best8_0"]["memo"]["run_copies"] for d in rows) * sn
cf = OPL.copy_ms(hf, exf, sn)
cr = OPL.copy_ms(hr, exr, sn)
cm = OPL.copy_ms(hm, exm, sn)
print(f"\nx1 ms (pf): settle {SETTLE:.2f}; literal stores {lit_ms:.2f}; rule visits g x 3.155 = {rv:.2f} (L3-sized table "
      f"x {RV_L3:.3f} = {rv3:.2f})")
cases = [
    ("inventor H1: K_class(z) + g x 3.155", K_OPL + rv),
    ("memo decoder, first-occurrence sources (OPL row 12 as defined)", SETTLE + cf + lit_ms + rv),
    ("memo decoder, most-recent sources (memo update stores UNCHARGED)", SETTLE + cr + lit_ms + rv),
    ("flattened + merged parse (merging free, in acquisition), + rule visits", SETTLE + cm + lit_ms + rv),
    ("memo decoder most-recent + memo update store per emission (>= 0.5 ns, P7 CONDITIONAL)",
     SETTLE + cr + lit_ms + rv + (mcx1_nt + g0x1) * 0.5 / 1e6),
    ("preorder-serialised grammar, rule = seq 16 B + 0.5 miss (1.92), first-occ sources", SETTLE + cf + lit_ms + rvs),
    ("preorder-serialised grammar, sources precomputed most-recent (in acquisition)", SETTLE + cr + lit_ms + rvs),
    ("memo decoder first-occ, rule table L3-priced", SETTLE + cf + lit_ms + rv3),
    ("memo decoder most-recent, rule table L3-priced", SETTLE + cr + lit_ms + rv3),
]
for lab, c in cases:
    A = CAP - c
    print(f"  {lab:75s} consumer {c:7.2f}  A = {A:6.2f} ms = {A/X1r*1e6:5.2f} ns/run = "
          f"{A/X1r*1e6*4.881:5.1f} cyc/run; realised events/run at P9 {A/X1r*1e6/P9:.2f}")
print("  copies part: first-occ {:.2f}, most-recent {:.2f}, merged {:.2f}, LZ77 K_class copies {:.2f}".format(cf, cr, cm, Kz - SETTLE - litz * 0.52 * sn / 1e6))

# ---- recompression on runs vs the corrected windows (inventor's counts 1.542 r compositions, 5.929 r scans)
comp = 1.542 * X1r
print(f"\nrecompression-on-runs constructor (inventor counts): compositions at one L2 hop {comp*1.33/1e6:.2f}, at P9 "
      f"{comp*P9/1e6:.2f}; + scans 26.57")
# ---- CDAWG break-even (inventor's consumer model): A = front 11.70
gbe = (CAP - 11.70 - K_OPL) / RV * 1e6
print(f"CDAWG: break-even rules at A = front 11.70 under K_class(z) + 3.155 g: {gbe/1e6:.2f}M = {gbe/X1r:.3f} r; "
      f"counted e {e/R:.3f} r (margin {(e/R)/(gbe/X1r)-1:.1%})")
gbe0 = (CAP - K_OPL) / RV * 1e6
print(f"CDAWG: break-even rules at A = 0 (free acquisition): {gbe0/1e6:.2f}M = {gbe0/X1r:.3f} r")
