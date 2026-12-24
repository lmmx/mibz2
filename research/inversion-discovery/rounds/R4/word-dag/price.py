#!/usr/bin/env python3
"""R4 word-dag pricer: x1 core ms at par_fused 10T prices (map/prices.md s3-s5), P9/P9.3 realised walk prices,
P10 measured per-band scalar handling (VM, used only to reject).

Counts: exact x1 from R2's all-233 census where the operation is the same one (rounds/R2/cut-orbit-bands.md,
all233-totals); forward-tower (FT) and content-DAG counts projected from the 16 fresh blocks (agg.json; each
anchor is printed in agg16.txt).
"""
import json

A = json.load(open("agg.json"))["x1"]
X = dict(strips=755021, rblocks=544612, roots=517936, comps=1299633, bands=827858, lit=458991, short=262001,
         long=106866, word_bytes=12072613, long_bytes=10244526, p8_steps=11244755, pieces=9767342,
         bwd_events=6040140, bwd_log16=4385279, overlay=1843064, bwd_chains=628078, open_steps=2668970,
         p10_own=4961365)
P = dict(  # ns per unit; source rows
    mlp_l1=(0.67, "rand_hop_mlp_open_l1 i9p:4954"), mlp_l2=(1.33, "rand_hop_mlp_open_l2 i9p:4961"),
    hop_l2=(3.91, "rand_hop_l2_128k i9p:4912"), le16=(0.52, "word_copy_le16 i9p:4975"),
    le32=(0.72, "word_copy_le32_avx2 i9p:4996-5004"), le64=(1.02, "word_copy_le64_avx2 i9p:4996-5004"),
    byte=(0.017, "word_copy_chunk32_byte i9p:4989"), miss=(3.65, "branch_miss i9p:5146"),
    rx4=(2.9, "radix_pass_4b i9p:5111-5118"), rx8=(4.1, "radix_pass_8b i9p:5111-5118"),
    isect=(7.4, "interval_isect i9p:5089 (VM-derived)"), rank=(5.2, "rank_wavefront_op i9p:5096"),
    intern=(75.0, "hash_intern_word i9p:5104"), crc=(0.0624, "crc_pclmul s5, 1T only"),
    ev_simd=(2.85, "P9.3 realised interval-walk event: exact AVX2 2x8 lanes, L1/L2 tables (VM)"),
    ev_scalar=(7.9, "P9 floor2: realised scalar dependent step, low end (VM)"),
)
BUDGET, BAR, OPEN_STALE, OPEN_FLOOR = 39.79, 8.05, 47.84, 25.01


def ms(count, key):
    return count * P[key][0] / 1e6


def table(title, rows):
    print(f"\n## {title}")
    tot = 0.0
    for name, count, key in rows:
        v = ms(count, key)
        tot += v
        print(f"  {name:66s} {count:>12,.0f} x {P[key][0]:>6.3f} ns = {v:7.2f} ms   [{P[key][1]}]")
    print(f"  {'TOTAL':66s} {'':>12s}   {'':>6s}      {tot:7.2f} ms")
    return tot


out = {}
print("# A. Content-level suffix DAG (the task premise)")
a1 = table("A1 R2 backward tower + create each content node once by a (parent content, byte) probe per piece",
           [("content-table probe per tower piece (~6.0M nodes x1)", X["pieces"], "mlp_l2")])
out["A1_tierB"] = 33.86 - 0.88 + a1
out["A1_realised"] = out["A1_tierB"] - X["bwd_events"] * 1.33 / 1e6 + ms(X["bwd_events"], "ev_simd")
print(f"  R2 Tier B 33.86 - LONG dedup 0.88 (no longer needed) + probes {a1:.2f} = {out['A1_tierB']:.2f} ms")
print(f"  with R2's 6,040,140 events at the realised 2.85 ns instead of 1.33 (P9.3): {out['A1_realised']:.2f} ms")
out["A2_lower"] = table("A2 backward search over SA intervals: >= 2 rank queries per content node (lower bound)",
                        [("rank queries (2 per content node)", 2 * A["content_nodes"], "rank")])
out["A3_intern"] = table("A3 birth interning of band words (DE:164, already STOP)",
                         [("intern per band", X["bands"], "intern")])

print("\n# B. Forward same-past tower FT (row-space prefix DAG), x1 pf")
ws, lx, sp, jm = A["fwd_walk_searches"], A["lane_band_exits"], A["fwd_walk_multi"], A["fwd_jumps"]
setup = table("B setup (R2's setup rows; the overlay is the same operation, exact R2 count)", [
    ("strips bucketed by byte (F order of images)", X["strips"], "rx8"),
    ("component records, row order, D-starts [A5]", X["comps"], "le16"),
    ("overlay merge F-segments x components (+ literal bands, fn flags, cut lists) [A2]", X["overlay"], "rx4"),
    ("forward chain precomposition: memo hop per fn strip", A["strips_nested_fwd"], "hop_l2"),
    ("  chain string (max 44 B; 99.86% <= 32 B)", A["strips_nested_fwd"], "le64"),
])
common = [
    ("chain-string pushes at precomposed jumps", jm, "le32"),
    ("lane word-stack byte store per walk search (not charged by R2)", ws, "le16"),
    ("lane exit into a root: one mispredict [A4]", lx, "miss"),
    ("walk split (piece crosses an F-segment end): one mispredict [A4]", sp, "miss"),
    ("lane refill pop (step-0 children + pushed siblings)", A["lane_starts"], "mlp_l1"),
    ("split: push per extra overlap", A["fwd_walk_overlaps_multi"] - sp, "mlp_l1"),
]
wV2 = table("B walk V2 (R2-style cut lists, 16-ary SIMD search)", [
    ("walk search events (non-fn strips, step > 0) [C1 realised SIMD]", ws, "ev_simd"),
    ("16-ary SIMD search steps on L1 cut lists [A3]", ws + A["fwd_span_gt16"], "mlp_l1"),
    ("span > 16: one mispredict [A4]", A["fwd_span_gt16"], "miss")] + common)
wV1 = table("B walk V1 (P9.3 balanced pieces, fixed 4-window; balancing 3-8 ms added to setup)", [
    ("walk search events [C1 realised SIMD]", ws, "ev_simd")] + common)
bands = table("B bands (R2's rows)", [
    ("band records [A5]", X["bands"], "le16"),
    ("inline16 words copied from the lane stack", X["short"], "le16"),
    ("LONG: hash bytes [A6]", X["long_bytes"], "crc"),
    ("LONG: 1024-entry probe", X["long"], "mlp_l1"),
    ("LONG: compare + copy bytes", X["long_bytes"], "byte"),
])
v2 = setup + wV2 + bands
v1 = (setup + 3.0 + wV1 + bands, setup + 8.0 + wV1 + bands)
ev_delta_scalar = ms(ws, "ev_scalar") - ms(ws, "ev_simd")
exits = lx + sp
a4_exit_part = ms(lx, "miss") + ms(sp, "miss") + ms(A["lane_starts"], "mlp_l1") + ms(A["fwd_walk_overlaps_multi"] - sp, "mlp_l1")
p10 = (exits * 25.0 / 1e6 - a4_exit_part, exits * 40.0 / 1e6 - a4_exit_part)
a2_fail = ms(X["overlay"], "isect") - ms(X["overlay"], "rx4")
print("\n## B totals and sensitivities (x1 ms pf)")
print(f"  V2 catalogue + C1:                         {v2:6.2f}  margin vs {BUDGET}: {BUDGET - v2:5.2f} = {(BUDGET - v2) / BAR:.2f} bars")
print(f"  V1 balanced (balancing 3-8 ms, P9.3 est.):  {v1[0]:6.2f}-{v1[1]:5.2f}")
print(f"  V2, scalar events at 7.9 ns (P9):           {v2 + ev_delta_scalar:6.2f}  -> no bar left: scalar STOP")
print(f"  V2, P10 per-band handling on the {exits:,.0f} scalar exits (25-40 ns, VM): {v2 + p10[0]:6.2f}-{v2 + p10[1]:5.2f}")
print(f"  V2, overlay at interval_isect 7.4 (A2 fails): {v2 + a2_fail:6.2f}")
print(f"  V2, P10 exits + A2 fails:                   {v2 + p10[0] + a2_fail:6.2f}-{v2 + p10[1] + a2_fail:5.2f}  -> over budget")
be = (BUDGET - (v2 - ms(ws, "ev_simd"))) / ws * 1e6
print(f"  break-even walk-event price vs {BUDGET}: {be:.2f} ns; vs Open floors {OPEN_FLOOR}: "
      f"{(OPEN_FLOOR - (v2 - ms(ws, 'ev_simd'))) / ws * 1e6:.2f} ns")
print(f"  vs Open stale {OPEN_STALE}: saves {OPEN_STALE - v2:.2f} (catalogue), "
      f"{OPEN_STALE - v2 - p10[1]:.2f}-{OPEN_STALE - v2 - p10[0]:.2f} (P10 exits); vs Open floors {OPEN_FLOOR}: {OPEN_FLOOR - v2:.2f}")
r2_real = 33.86 - X["bwd_events"] * 1.33 / 1e6 + ms(X["bwd_events"], "ev_simd")
print(f"  R2 backward tower Tier B with its 6,040,140 events at 2.85 ns: {r2_real:.2f} (over budget)")
out.update(B_setup=setup, B_walk_V2=wV2, B_walk_V1=wV1, B_bands=bands, B_V2=v2, B_V1=list(v1),
           B_V2_scalar=v2 + ev_delta_scalar, B_V2_p10=[v2 + p10[0], v2 + p10[1]], B_V2_a2fail=v2 + a2_fail,
           B_breakeven_ns=be, R2_tierB_realised=r2_real, scalar_exits=exits)

print("\n## Tier A (P8/R2 convention: one MLP L2 hop per event, table at the strip floor, finish at the seal floor)")
for name, ev in [("FT walk searches", ws), ("FT searches + jumps (no precomposition)", A["fwd_events"]),
                 ("R2 backward tower pieces", X["pieces"]), ("P8 exact steps", X["p8_steps"])]:
    t = ev * 1.33 / 1e6 + X["strips"] * 7.79 / 1e6 + X["bands"] * 5.92 / 1e6
    print(f"  {name:42s} {ev:>12,.0f} -> {t:6.2f} ms")

print("\n## Dependent walk events x1 (ratio to Open's 2,668,970 elimination steps)")
for name, ev in [("P8 lookups (exact)", X["word_bytes"]), ("P8 steps (exact)", X["p8_steps"]),
                 ("R2 backward tower compressed events (exact)", X["bwd_events"]),
                 ("R3 rigid-chain super-steps", 5055000), ("P10 own lookups (exact)", X["p10_own"]),
                 ("FT searches + jumps", A["fwd_events"]), ("FT walk searches (precomposed chains)", ws)]:
    print(f"  {name:46s} {ev:>12,.0f}  {ev / X['open_steps']:.3f}x")
print(f"\n  scalar exits per band: FT {(exits) / X['bands']:.3f} (lane exits {lx:,.0f} + walk splits {sp:,.0f});"
      f" literal bands from the overlay {X['lit']:,} ({X['lit'] / X['bands']:.3f})")
json.dump(out, open("price.json", "w"), indent=1)
