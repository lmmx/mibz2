#!/usr/bin/env python3
"""R4 word-dag pricer (x1 core ms, par_fused 10T prices from map/prices.md s3-s5; P9/P9.3 realised walk prices).

Counts: exact x1 from R2's all-233 census where available (rounds/R2/cut-orbit-bands/all233-totals.json);
forward-tower (FT) and content-DAG counts projected from the 16 fresh blocks (agg.json, anchors named there).
"""
import json

A = json.load(open("agg.json"))["x1"]
X = dict(strips=755021, rblocks=544612, roots=517936, comps=1299633, bands=827858, lit=458991, short=262001,
         long=106866, word_bytes=12072613, long_bytes=10244526, p8_steps=11244755, pieces=9767342,
         bwd_events=6040140, bwd_log16=4385279, bwd_split_children=309922, bwd_multi=204021, bwd_overlay=1843064,
         bwd_chains=628078, bwd_span_gt16=1114871, open_steps=2668970)
P = dict(  # ns per unit; source rows
    mlp_l1=(0.67, "rand_hop_mlp_open_l1 i9p:4954"), mlp_l2=(1.33, "rand_hop_mlp_open_l2 i9p:4961"),
    mlp_l3=(4.45, "rand_hop_mlp_open_l3 i9p:4968"), hop_l2=(3.91, "rand_hop_l2_128k i9p:4912"),
    le16=(0.52, "word_copy_le16 i9p:4975"), le32=(0.72, "word_copy_le32_avx2 i9p:4996-5004"),
    le64=(1.02, "word_copy_le64_avx2 i9p:4996-5004"), byte=(0.017, "word_copy_chunk32_byte i9p:4989"),
    miss=(3.65, "branch_miss i9p:5146"), rx4=(2.9, "radix_pass_4b i9p:5111-5118"),
    rx8=(4.1, "radix_pass_8b i9p:5111-5118"), rank=(5.2, "rank_wavefront_op i9p:5096"),
    intern=(75.0, "hash_intern_word i9p:5104"), crc=(0.0624, "crc_pclmul s5 (1T catalogue) [A6]"),
    strip_floor=(7.79, "elim_construct floor 10T s3"), step_floor=(5.33, "elimination floor 10T s3"),
    seal_floor=(5.92, "elim_seal floor 10T s3"),
    ev_simd=(2.85, "P9.3 realised interval-walk event, exact AVX2 2x8 lanes, L1/L2 tables (VM)"),
    ev_scalar=(7.9, "P9 floor2 scalar dependent step, low end (VM)"),
)
BUDGET, BAR = 39.79, 8.05
OPEN_STALE, OPEN_FLOOR = 47.84, 25.01


def ms(count, key):
    return count * P[key][0] / 1e6


def table(title, rows):
    print(f"\n## {title}")
    tot = 0.0
    for name, count, key in rows:
        v = ms(count, key)
        tot += v
        print(f"  {name:58s} {count:>12,.0f} x {P[key][0]:>6.3f} ns = {v:7.2f} ms   [{P[key][1]}]")
    print(f"  {'TOTAL':58s} {'':>12s}   {'':>6s}      {tot:7.2f} ms")
    return tot


out = {}
# ---------------------------------------------------------------------------------------------------
print("# A. Content-level suffix DAG (the task premise), three realisations")
a1_extra = table("A1 add-on to R2's backward tower: create each content node once by a (parent content, byte) probe per piece",
                 [("content-table probe per tower piece (table ~6.0M nodes x1, ~26K/block)", X["pieces"], "mlp_l2")])
r2_tierB, r2_long = 33.86, 0.88
r2_walk_real = X["bwd_events"] * 2.85 / 1e6 - X["bwd_events"] * 1.33 / 1e6
print(f"  R2 Tier B 33.86 (A1-A4) - LONG dedup no longer needed {r2_long} + probes {a1_extra:.2f} = {r2_tierB - r2_long + a1_extra:.2f} ms")
print(f"  same with R2's 6.04M events at the realised {P['ev_simd'][0]} ns (P9.3): {r2_tierB - r2_long + a1_extra + r2_walk_real:.2f} ms")
out["A1_tierB"] = r2_tierB - r2_long + a1_extra
out["A1_realised"] = r2_tierB - r2_long + a1_extra + r2_walk_real
a2 = table("A2 backward search over SA intervals: >= 2 rank queries per content node (holes, bands, bytes excluded)",
           [("rank queries (2 per content node)", 2 * A["content_nodes"], "rank")])
out["A2_lower"] = a2
a3 = table("A3 birth interning of band words (word DAG + hash interning, DE:164)",
           [("intern per band", X["bands"], "intern")])
out["A3"] = a3

# ---------------------------------------------------------------------------------------------------
print("\n# B. Forward tower FT (same-past prefix sharing; the row-space DAG), x1 pf")
setup = table("B setup (shared by variants)", [
    ("strip images bucketed by byte (F order)", X["strips"], "rx8"),
    ("component + root records (D-starts, I-starts) [A5]", X["comps"] + X["roots"], "le16"),
    ("overlay merge components x F-segments (R-block overlaps, fn flags, cut lists) [A2]", A["overlay_pieces"], "rx4"),
    ("forward chain precomposition into F-segment records (memo hop)", A["strips_nested_fwd"], "hop_l2"),
    ("  chain string (<= 44 B; 99.9% <= 32 B)", A["strips_nested_fwd"], "le64"),
])
walk_common = [
    ("chain-string pushes at precomposed jumps", A["fwd_jumps"], "le32"),
    ("word-stack byte store per search event (conservative)", A["fwd_searches"], "le16"),
    ("split: mispredict per multi-overlap piece [A4]", A["fwd_multi"], "miss"),
    ("split: stack push per extra child", A["fwd_split_children"], "mlp_l1"),
    ("band end: one mispredict (scalar refill path) [A4]", X["bands"], "miss"),
]
bands = table("B bands (as R2)", [
    ("band records (D order) [A5]", X["bands"], "le16"),
    ("inline16 words copied from the stack", X["short"], "le16"),
    ("LONG: hash bytes [A6]", X["long_bytes"], "crc"),
    ("LONG: 1024-entry probe", X["long"], "mlp_l1"),
    ("LONG: compare + copy bytes", X["long_bytes"], "byte"),
])
dwire = table("B wiring delta: D-order bands read Q_a[I..I+w) per band [A7, outside the hole, labelled]",
              [("one Q_a gather per band", X["bands"], "mlp_l2")])
wV2 = table("B walk V2 (R2-style cut lists, 16-ary SIMD search; no balancing)", [
    ("FT search events (pieces in non-fn strips + R-block starts) [realised, CONDITIONAL]", A["fwd_searches"], "ev_simd"),
    ("16-ary SIMD search steps on L1 cut lists [A3]", A["fwd_log16"], "mlp_l1")] + walk_common)
wV1 = table("B walk V1 (balanced move structure, fixed 4-window as P9.3; balancing 3-8 ms added below)", [
    ("FT search events [realised, CONDITIONAL]", A["fwd_searches"], "ev_simd")] + walk_common)
wS = table("B walk S (scalar realisation, reject check)", [
    ("FT search events at the scalar floor2 price", A["fwd_searches"], "ev_scalar"),
    ("16-ary search steps", A["fwd_log16"], "mlp_l1")] + walk_common)
nonev_V2 = wV2 - ms(A["fwd_searches"], "ev_simd")
v2 = setup + wV2 + bands
v1_lo, v1_hi = setup + 3.0 + wV1 + bands, setup + 8.0 + wV1 + bands
s_ = setup + wS + bands
print("\n## B totals (x1 ms pf)")
print(f"  V2 cut lists          {v2:6.2f}   margin vs {BUDGET}: {BUDGET - v2:6.2f} ({(BUDGET - v2) / BAR:.2f} bars); +D-order wiring delta {v2 + dwire:6.2f}")
print(f"  V1 balanced (3-8 ms)  {v1_lo:6.2f}-{v1_hi:5.2f}   margin {BUDGET - v1_hi:6.2f} to {BUDGET - v1_lo:6.2f}")
print(f"  S scalar              {s_:6.2f}   margin {BUDGET - s_:6.2f}  -> REJECT (over budget)")
be = (BUDGET - setup - nonev_V2 - bands) / A["fwd_searches"] * 1e6
be_floor = (OPEN_FLOOR - setup - nonev_V2 - bands) / A["fwd_searches"] * 1e6
print(f"  break-even FT event price (V2) vs budget {BUDGET}: {be:.2f} ns/event; vs Open's floors {OPEN_FLOOR}: {be_floor:.2f} ns")
print(f"  vs Open stale replaced {OPEN_STALE}: V2 saves {OPEN_STALE - v2:.2f} ms; vs Open floors {OPEN_FLOOR}: {OPEN_FLOOR - v2:.2f}")
out.update(B_setup=setup, B_walk_V2=wV2, B_walk_V1=wV1, B_walk_S=wS, B_bands=bands, B_V2=v2, B_V1=[v1_lo, v1_hi],
           B_S=s_, B_breakeven_ns=be, B_breakeven_vs_floor_ns=be_floor, B_wire_delta=dwire)

# Tier A (P8 convention: one MLP L2 hop per event, table at strip floor, band finish at seal floor) ---------
print("\n## Tier A (P8/R2 convention, like-for-like only; NOT a realisable price per P9)")
for name, ev in [("FT precomposed searches", A["fwd_searches"]), ("FT events without precomposition", A["fwd_events"]),
                 ("R2 backward tower pieces", X["pieces"]), ("P8 exact steps", X["p8_steps"])]:
    t = ev * 1.33 / 1e6 + X["strips"] * 7.79 / 1e6 + X["bands"] * 5.92 / 1e6
    print(f"  {name:34s} {ev:>12,.0f} events -> {t:6.2f} ms")
    out[f"tierA_{name}"] = t

# Like-for-like event counts at the realised price ------------------------------------------------------
print("\n## Event counts x1 at the realised 2.85 ns (walk floor only)")
for name, ev in [("P8 lookups (exact, P9)", X["word_bytes"]), ("P8 steps (exact)", X["p8_steps"]),
                 ("P8 + same chain precomposition (unshared searches)", A["unshared_events"] * 0 + 363915 / 716689 * X["p8_steps"]),
                 ("R2 backward compressed events (exact)", X["bwd_events"]),
                 ("FT events (searches + jumps)", A["fwd_events"]), ("FT precomposed searches", A["fwd_searches"]),
                 ("Open elimination steps (exact; not SIMD)", X["open_steps"])]:
    print(f"  {name:52s} {ev:>12,.0f}  {ev * 2.85 / 1e6:6.2f} ms   ({ev / X['open_steps']:.2f} x Open steps)")
json.dump(out, open("price.json", "w"), indent=1)
