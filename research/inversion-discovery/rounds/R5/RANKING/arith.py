#!/usr/bin/env python3
"""R5 RANKING (skeptical): consolidated arithmetic. Build-free; <= 8 blocks loaded (r calibration only).

Prices: map/prices.md rows (cited inline), principal P9.3/P10.x measurements, R5 check ledgers (cited).
Run: python3 arith.py > arith.out   (~10 s)
"""
import sys, csv
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

BAR = 8.052          # pf bar (prices.md s2)
HAIRCUT = 1 - 0.1641 # composition overlap (prices.md s1)
NEED10 = 69.74       # 10 GB/s net need pf (prices.md s0)
m_x1, r_x1, n_x1 = 26_567_581, 15_141_602, 209_697_662
bands_x1 = 827_858
def bars(ms): return ms / BAR

print("== R0. r per block: calibration of r / mtf_runs on 8 fresh blocks, then 233-block distribution ==")
ids8 = [5, 38, 51, 67, 363, 381, 401, 427]   # fit 4 / held-out 4; not in R5 inventor/check sets
cost = {}
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as fh:
    for row in csv.DictReader(fh, delimiter='\t'):
        if row['is_open'] == '1':
            cost[int(row['block'])] = row
ratios = []
for i in ids8:
    b = B.load(i)
    st, ln, by = b.runs()
    r = len(st)
    mr = int(cost[i]['mtf_runs'])
    ratios.append(r / mr)
    print(f"  block {i:3d}: n {b.n:7d} r {r:6d} mtf_runs {mr:6d} r/mtf {r/mr:.4f} m {cost[i]['m']}")
rat = float(np.mean(ratios))
print(f"  pooled r/mtf {rat:.4f} (x1 15,141,602 / 16,320,934 = {r_x1/16_320_934:.4f})")
rb = np.array([int(c['mtf_runs']) for c in cost.values()]) * (r_x1 / 16_320_934)
mb = np.array([int(c['m']) for c in cost.values()])
print(f"  233 blocks: r_b est p10/p50/p90/max = {np.percentile(rb,10):.0f}/{np.median(rb):.0f}/{np.percentile(rb,90):.0f}/{rb.max():.0f}")
L2 = 256 * 1024
for q, v in [('p10', np.percentile(rb, 10)), ('p50', np.median(rb)), ('p90', np.percentile(rb, 90)), ('max', rb.max())]:
    print(f"  select structure must be <= {L2/v:5.2f} B/run for ONE block to fill the whole 256 KiB L2 ({q} r_b {v:.0f});"
          f" with 8 blocks in flight <= {L2/8/v:4.2f} B/run")
print("  (parse-vs-ranks author's minimal select structure >= 160 KB/block; per-run table 8r = 438 KiB median, R5 i9 table)")

print("\n== R1. parse-vs-ranks frame R (Runs->Output acquisition, 10 GB/s allowance 72.0 ms = 4.76 ns/run) ==")
print("   B2 first-visit law: >= r - 1 selects (parse-, order-, source-independent); table r x 0.86 = 13.02 (CA analog)")
table = r_x1 * 0.86 / 1e6
rows = [
    ("1 chain/block, table <=128 KiB, dependent rand_hop_l2_128k 10T 3.91 (i9p:4912)", 3.91),
    (">=2 blocks in flight (tables > 256 KiB), mlp_open_l3 4.45 (i9p:4968)", 4.45),
    ("1 chain/block, table > 256 KiB, dependent rand_hop_l3_1m 10T 21.27 (i9p:4919)", 21.27),
    ("P9.3 realised 2.85 (VM gather, needs 16 chains on L2 data: residency-INCONSISTENT)", 2.85),
    (">=8 chains INSIDE one block, table <= 256 KiB, mlp_open_l2 1.33 (i9p:4961; CA)", 1.33),
]
for lab, p in rows:
    b2 = (r_x1 - 233) * p / 1e6
    tot = b2 + table
    print(f"  {lab:86s}: B2 {b2:6.2f} + table {table:5.2f} = {tot:6.2f} ms ({tot*1e6/r_x1:4.2f} ns/run) -> margin vs 72.0 {72.0-tot:+6.2f}")
print("  => the frame-R 10 GB/s exclusion holds at every residency-CONSISTENT single-chain or multi-block price (>= 72.2).")
print("     It opens only with >= 8 independent chains inside one block over an L2-resident select structure (<= ~4 B/run")
print("     at median r_b, nothing else resident): margin 72.0 - 33.2 = 38.8 ms for copies, chain starts, stitching, per-phrase")
print("     handling and the parse itself. Intra-block chains need anchor rows (R7 cycle-certificate / segment-stitch premise).")
z = 5_824_154   # LZ77 phrases x1 (census-text; principal P3)
print(f"     z (LZ77, census-text) = {z/1e6:.2f}M phrases: 38.8 ms = {38.8e6/z:.2f} ns per phrase all-in; one mispredict 3.65 (i9p:5146) per phrase = {z*3.65/1e6:.1f} ms")

print("\n== R2. qfree-consumer (A2) inverse-G wiring: break-even extra uops per store segment ==")
seg = 14_442_079; uop = 0.0391      # DERIVED 0.86/22 (pass-1.md: 22 uops / 4.28 cyc, issue-bound) -> consistent with 4-wide fused
body0 = 12.37 + 0.24 + 0.20 + 0.20  # skeleton + MTF snapshot (CONDITIONAL) + re-fetch + straddle mispredicts (check sens.py)
for lab, wr, wb in [("stage anchor wiring 0.2212/row + 3.76/band (s3, provisional)", 0.2212, 3.76),
                    ("i9p primitives wire_row 0.214 + wire_band 8.65 (i9p:5075-5082, H)", 0.214, 8.65)]:
    repl = 12.37 + wr * m_x1 / 1e6 + wb * bands_x1 / 1e6 + 0.35 + 0.15
    be = (repl - body0 - BAR) / (seg * uop / 1e6)
    s = {u: repl - body0 - u * seg * uop / 1e6 for u in (0, 3, 8, 11)}
    print(f"  {lab}: replaced {repl:5.2f}; saving at +0/+3/+8/+11 uops/seg: "
          + " / ".join(f"{s[u]:5.2f}" for u in (0, 3, 8, 11)) + f" ms; break-even (1 bar) <= {be:4.2f} uops/seg")
print("  => at the stage anchor even the check's reopen premise (<= +3 uops) gives 7.17 ms < 8.05: the reopen line is")
print("     <= 1.4 extra uops per segment, i.e. no second store and no code OR: effectively closed. Only the i9p band price")
print("     (wiring = 12.85 ms, 43% above its own stage anchor 8.99) opens ~1 bar. Composition with split-flatq overlaps.")

print("\n== R3. Strips->Bands forward family at V6 (replaced 43.33, budget 35.28) ==")
REPL6 = 43.33
fam = [
    ("P10-SIMD K-T, i9 check: R4 M tiers (static control 8.06, records 1.45)", 31.30, 32.50),
    ("P10-SIMD K-T, i9 check: + realised records + P10.4 control 10.1 ns/band", 35.70, 36.90),
    ("P10-SIMD K-T, i9 check: + realised records + R5-A3 control 11.0-17.1", 36.43, 42.66),
    ("P10-SIMD K-T, i9 check: + P9.3 walk 2.85 (all realisation)", 41.72, 48.68),
    ("P10-SIMD M setup + BE, band-record-floor check, at 2.85 lo / hi", 31.96, 45.75),
    ("P10-SIMD M setup + BE, band-record-floor check, at 2.85 mid", 39.41, 39.41),
    ("P8-SIMD M + BE, at R4 lane price / at 2.85", 40.86, 56.16),
    ("word-dag FT checked central / range (R4 check)", 34.00, 43.92),
    ("R2 tower checked central / AVX2 events 2.85", 38.59, 43.00),
]
for lab, lo, hi in fam:
    print(f"  {lab:78s}: {lo:6.2f}-{hi:6.2f} ms -> saving {REPL6-lo:+6.2f}..{REPL6-hi:+6.2f} ms = {bars(REPL6-lo):+5.2f}..{bars(REPL6-hi):+5.2f} bar")
print("  The 2.85 ns walk is a VM-measured gather price. Open's VM->i9 ratio (0.734-0.854, prices.md s6) would map it to")
print(f"  {2.85*0.734:.2f}-{2.85*0.854:.2f} ns, but the i9's gathers are GDS-microcoded (R4: walk16 port 1.08-5.71 ns/lane-step), so the")
print("  gather form does not transfer and the gather-free K-T form is measured nowhere: the decisive unknown.")
# kill lines in VM C0 units (principal P10/P11): C0 ~ 236/0.549 us/blk; all-in <= 0.447 C0 at V6 = exactly 1 bar
C0 = 236 / 0.549
kill = 0.549 * 35.28 / 43.33
fixed_now = (30 + 39 + 15, 30 + 39 + 35)   # Mv32 build ~30 (P10.2), pieces ~39 (P9), balancing 15-35 (est.) us/blk
print(f"  VM kill line (1 bar at V6): all-in <= {kill:.3f} C0 = {kill*C0:.0f} us/blk (C0 ~ {C0:.0f} us/blk)")
for lab, fx in [("current fixed costs 84-104 us/blk", fixed_now), ("optimised fixed ~25 us/blk (P11 estimate)", (25, 25))]:
    print(f"   walk + band control + records must be <= {kill*C0-fx[1]:.0f}-{kill*C0-fx[0]:.0f} us/blk"
          f" ({(kill*C0-fx[1])/C0:.3f}-{(kill*C0-fx[0])/C0:.3f} C0) with {lab}")
print("   measured scalar prb3 (P10.4): own lookups ~117 + band control ~24 + literal ~12 + emission ~17 = ~170 us/blk")

print("\n== R4. two-coordinate hybrid residual (ThinQ+Bands->Output, replaced 107.65, budget 99.60) ==")
REPL = 107.65
# check's natural-set bodies at fused-extent links tile (TILE 1.75); then charges the LP omits
sets = {"T_4 (P5.92)": 94.4, "T_8 (P15)": 96.9, "T_8 (P5.92)": 94.5, "T_32 (P5.92)": 96.9}
S = {"T_4 (P5.92)": 0.5634, "T_8 (P15)": 0.6164, "T_8 (P5.92)": 0.6164, "T_32 (P5.92)": 0.7315}
for k, body in sets.items():
    nonS = (1 - S[k]) * m_x1
    extent_lo, extent_hi = 14_442_079 * 3 * 0.0391 / 1e6, 0.338 * m_x1 / 1e6   # fused into wiring segments .. own pass
    ident = (0.0, 0.338 * m_x1 / 1e6)                                           # free .. one streaming pass
    regist = 0.5 * nonS / 1e6           # P7: >= one scattered time[]/address store per tower-covered row (>= 0.5 ns, CONDITIONAL)
    best = REPL - body - extent_lo - ident[0]
    mid = REPL - body - extent_lo - ident[0] - regist
    worst = REPL - body - extent_hi - ident[1] - regist
    print(f"  {k:12s}: body {body:5.1f}; gross {REPL-body:+5.2f}; - extent {extent_lo:4.2f}..{extent_hi:4.2f} - ident 0..{ident[1]:4.2f}"
          f" - output registration >= {regist:4.2f} ({nonS/1e6:4.1f}M tower-covered rows x 0.5 ns)"
          f" -> best {best:+5.2f} / mid {mid:+5.2f} / worst {worst:+6.2f} ms ({bars(mid):+4.2f} bar mid)")
print("  Tower-covered rows are distinct text positions: their bytes go to distinct output offsets, which the walk does not")
print("  know without per-row registration (P7 time[]; DE:283 per-visit bookkeeping 3.2x chase; R1 cylinder-copies). The LP")
print("  floors price tiles and flat bytes but not the output address of each tower-covered row.")

print("\n== R5. Composition of compatible levers (each fails alone), x1 ms pf ==")
lev = [  # (name, skeptical central, optimistic upper end)
    ("forward family: P10-SIMD K-T (brf check mid at 2.85 / lo)", 43.33 - 39.41, 43.33 - 31.96),
    ("qfree A2 composed with forward bands (head[isucc] 2.20..7.7 off; stage / i9p anchor)", 4.3 - 2.20, 8.19 - 2.20),
    ("V-wide visit lever, max of lazy claims / C-thin / hybrid (not additive)", 3.4, 13.25),
    ("V-lit identifier-core D2 meas branch-free at lambda 0.52 / candidate", 2.18, 6.4),
    ("settle-algebra skeptical central / ceiling", 1.28, 7.44),
]
sc = sum(a for _, a, _ in lev); su = sum(b for _, _, b in lev)
for nm, a, b in lev:
    print(f"  {nm:88s} {a:6.2f} {b:6.2f}")
print(f"  sum {sc:.2f} / {su:.2f}; with the 2+-stage overlap haircut x{HAIRCUT:.4f}: {sc*HAIRCUT:.2f} / {su*HAIRCUT:.2f}"
      f" = {100*sc*HAIRCUT/NEED10:.1f}% / {100*su*HAIRCUT/NEED10:.1f}% of the 69.74 ms 10 GB/s need")
print("  => no composition of live levers reaches 10 GB/s even at optimistic upper ends; only Runs->Output routes")
print("     (F2 copy parse from runs with a constructor; F1 Open events near i9 floors) have the arithmetic room.")

print("\n== R6. B2 select stream residency (sim_b2.py, 8 fresh blocks 9 26 43 56 | 365 386 403 423; LRU 64 B lines, 4-way) ==")
import json, os
here = os.path.dirname(os.path.abspath(__file__))
rows = [json.loads(l) for l in open(os.path.join(here, 'sim_b2.jsonl'))]
E = sum(r['events'] for r in rows); Mm = sum(r['m'] for r in rows)
def pool(k, w): return sum(r[k] * r[w] for r in rows) / sum(r[w] for r in rows)
print(f"  calibration: Open links stream (1 lane, 4 B/row) miss@256K {pool('open_links_256k','m'):.3f} "
      f"(qfree-consumer LRU model 0.290; same model)")
TBL = r_x1 * 0.86 / 1e6
for lay in ('F',):
    for esz in (4, 8):
        for size, lab in ((256, 'one block owns L2 (>= 8 chains INSIDE a block)'), (32, '8 blocks interleaved per core')):
            s = pool(f'b2_{lay}{esz}_{size}k', 'events')
            p_mlp = (1 - s) * 1.33 + s * 4.45          # mlp_open_l2 / l3 (i9p:4961/4968)
            p_rl = 2.85 + s * (4.45 - 1.33)            # P9.3 realised window select + miss penalty
            for pl, p in (('MLP mix', p_mlp), ('P9.3 2.85 + miss', p_rl)):
                tot = (r_x1 - 233) * p / 1e6 + TBL
                print(f"  {lay}-order {esz} B, {lab:46s} miss {s:.3f}; {pl:17s} {p:4.2f} ns -> B2 + table {tot:6.2f} ms"
                      f" vs 72.0: {72.0 - tot:+6.2f} ({(72.0 - tot)*1e6/5_824_154:+5.2f} ns per LZ77 phrase left)")
print("  => the check's rescue (every select at L3 4.45: 80.4 ms) overstates: at 8 blocks/core the miss share is 0.78-0.87,")
print("     B2 + table = 70.1-74.0 ms, i.e. straddling 72.0 before any parse work; it closes with >= 0.33 ns per phrase of")
print("     necessary parse handling (one mispredict per phrase = 21.3 ms). The open escape is intra-block chains over a")
print("     4-8 B/run table owning the L2: 41.2-56.4 ms at the MLP mix (15.6-30.8 ms left = 2.7-5.3 ns/phrase), 64.2-79.4 at")
print("     the P9.3-realised select (+7.8..-7.4). Single chain per block: hits at dependent L2 latency 3.91 -> excluded.")
