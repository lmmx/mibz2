"""R4 feasibility-envelope: per-family lower bounds and per-event budgets for the 10 GB/s cap.

Pure arithmetic over cited counts and prices (no captures). Every constant names its source:
  P.md sN   = research/inversion-discovery/map/prices.md section N (row named)
  i9f       = research/cost-map/results/i9-floors.json `headroom` (floor_10t_ns / floor_1t_ns)
  OPL       = rounds/R1/oracle-price-list.md;  VLB = rounds/R1/visit-lower-bound.md (+ checks/)
  SG        = rounds/R1/sadic-grammar.md;      IC  = rounds/R2/identifier-core.md
  SA        = rounds/R2/settle-algebra.md;      P9  = principal/notes.md P9
Run: python3 envelope.py > envelope.out
"""
import json

# ---------------------------------------------------------------- counts x1 (P.md s1, exact cost map)
n = 209_697_662            # pre-RLE1 bytes = rows
out = 209_691_304          # post-RLE1 bytes
r = 15_141_602             # maximal L runs
rec = 16_320_934           # MTF run records (pass1 unit)
m = 26_567_581             # Open retained rows = visits
strips = 755_021
bands = 827_858
steps = 2_668_970
longv = 1_707_792          # long spells
thin = 14_386_587          # thin runs (IC, pass1-without-arena)
z = 5_824_154              # LZ77 phrases, exact 233 blocks (OPL)
zA = 6_000_000             # greedy copy-or-fresh-letter parse, x1 (VLB: 6.00M)
ident = 11_467_407         # identifier-streak literal visits (census-tour 2.2)
r_min_block = 47_936       # smallest per-block r (manifest; literature s0)

GHZ10 = 4.881              # i9f machine ghz_10t
GHZ1 = 5.294

CAP = 119.16               # P.md s0/s2 Runs->Output 10 GB/s cap, pf
CAP_DI = 90.72             # direct cap (includes first touch)
OPEN = 188.90              # P.md s2 replaced Runs->Output pf
FIRST_TOUCH = 41.34        # P.md s0 (direct only)

# D1 (VLB): stores 0.017 ns/B (P.md s0) + CRC 0.0481 ns/B (P.md s3/s4 crc_unfused 1T, as holes.py) + reads
D1_stores = out * 0.017 / 1e6
D1_crc = out * 0.0481 / 1e6
D1_reads = rec * 2 * 0.006 / 1e6
D1 = D1_stores + D1_crc + D1_reads

# ---------------------------------------------------------------- Open stages: pf stage price, i9f floors
# (name, unit count, pf ns (P.md s3), floor 10T ns (i9f), floor 1T ns (i9f), plausible floor cycles (i9f))
STAGES = [
    ("pass1", rec, 2.046, 1.0653554599467323, 0.9822440498677749, 5.2),
    ("arena (elim_construct)", strips, 11.69, 7.785289899610735, 7.177937287495278, 38.0),
    ("elimination", steps, 11.00, 5.326777299733661, 4.911220249338874, 26.0),
    ("seal", bands, 11.68, 5.920917844703953, 5.459010200226672, 28.9),
    ("wiring", m, 0.338, 0.215119852489244, 0.19833774083868533, 1.05),
    ("chase", m, 1.433, 0.9325514595615774, 0.5119002644503211, 4.55),
    ("spell_settle", m, 2.275, 1.184183568940791, 1.0918020400453345, 5.78),
]
RLE1CRC_ROWS = 0.159       # P.md s3 rle1/crc separate rows on pf (0.134 + 0.025), kept fixed


def ms(count, ns):
    return count * ns / 1e6


def hdr(t):
    print("\n## " + t)


res = {}
hdr("D1 floor (VLB)")
print(f"stores {D1_stores:.3f} + CRC {D1_crc:.3f} + reads {D1_reads:.3f} = {D1:.3f} ms pf; direct + first touch = {D1 + FIRST_TOUCH:.2f}")
res["D1"] = D1

# ---------------------------------------------------------------- Family 1: row-identifying, bands as Open
hdr("F1 Open's event shape: stage vs floor, per-stage cap budgets")
stage_ms = {s[0]: ms(s[1], s[2]) for s in STAGES}
floor_ms = {s[0]: ms(s[1], s[3]) for s in STAGES}
floor1_ms = {s[0]: ms(s[1], s[4]) for s in STAGES}
S_stage = sum(stage_ms.values()) + RLE1CRC_ROWS
S_floor = sum(floor_ms.values()) + RLE1CRC_ROWS
S_floor1 = sum(floor1_ms.values()) + RLE1CRC_ROWS
ratio_need = (CAP - RLE1CRC_ROWS) / (S_floor - RLE1CRC_ROWS)
slack = CAP - S_floor
print(f"stage sum {S_stage:.2f} (holes 188.90); 10T floor sum {S_floor:.2f}; 1T floor sum {S_floor1:.2f}")
print(f"cap {CAP}: floor slack {slack:.2f} ms; required uniform realisation (price/floor) {ratio_need:.4f}; now {(S_stage-RLE1CRC_ROWS)/(S_floor-RLE1CRC_ROWS):.3f}")
print(f"share of all stage-minus-floor headroom the cap needs: {(OPEN-CAP)/(S_stage-S_floor):.3f}")
print("| stage | count | pf ns | pf ms | floor10T ns | floor ms | now/floor | budget@uniform ns (cyc) | max if others at floor ns (cyc) | keep-at-pf feasible? | cut needed @uniform ms |")
rows = []
for name, cnt, pf, f10, f1, pcyc in STAGES:
    ub = f10 * ratio_need
    mx = (CAP - (S_floor - floor_ms[name])) / cnt * 1e6
    keep = (S_floor - floor_ms[name] + stage_ms[name]) <= CAP
    cut = stage_ms[name] - ms(cnt, ub)
    rows.append(dict(stage=name, count=cnt, pf_ns=pf, pf_ms=stage_ms[name], floor_ns=f10, floor_ms=floor_ms[name],
                     ratio=pf / f10, budget_uniform_ns=ub, budget_uniform_cyc=ub * GHZ10, plausible_floor_cyc=pcyc,
                     max_ns=mx, max_cyc=mx * GHZ10, keep_ok=keep,
                     total_if_kept=S_floor - floor_ms[name] + stage_ms[name], cut_ms=cut))
    print(f"| {name} | {cnt:,} | {pf} | {stage_ms[name]:.2f} | {f10:.4f} | {floor_ms[name]:.2f} | {pf/f10:.2f} | "
          f"{ub:.3f} ({ub*GHZ10:.1f}; plausible floor {pcyc}) | {mx:.3f} ({mx*GHZ10:.1f}) | "
          f"{'yes' if keep else 'NO'} ({S_floor - floor_ms[name] + stage_ms[name]:.2f}) | {cut:.2f} |")
res["F1"] = dict(stage_sum=S_stage, floor_sum=S_floor, floor_sum_1t=S_floor1, slack=slack, ratio_need=ratio_need, rows=rows)

# sub-holes keeping part of Open at stage prices (caps P.md s2)
hdr("F1 sub-holes: keep part of Open at stage prices, rest at floors")
fm = floor_ms
sub = [
    ("ThinQ+Strips->Output (pass1 kept)", 85.76, fm["arena (elim_construct)"] + fm["elimination"] + fm["seal"] + fm["wiring"] + fm["chase"] + fm["spell_settle"] + RLE1CRC_ROWS),
    ("ThinQ+Bands->Output (pass1..seal kept)", 37.91, fm["wiring"] + fm["chase"] + fm["spell_settle"] + RLE1CRC_ROWS),
    ("Links->Output (pass1..wire kept)", 28.92, fm["chase"] + fm["spell_settle"] + RLE1CRC_ROWS),
    ("Runs->Tour (spell kept)", 58.58, fm["pass1"] + fm["arena (elim_construct)"] + fm["elimination"] + fm["seal"] + fm["wiring"] + fm["chase"]),
    ("Runs->Links (chase+spell kept)", 20.51, fm["pass1"] + fm["arena (elim_construct)"] + fm["elimination"] + fm["seal"] + fm["wiring"]),
]
for name, cap, body in sub:
    print(f"{name}: cap {cap}; body at floors {body:.2f} -> {'EXCLUDED' if body > cap else 'feasible'} (margin {cap-body:+.2f})")
res["F1_subholes"] = [dict(hole=a, cap=b, body_floor=c) for a, b, c in sub]

# Open's own events on direct
hdr("F1 on direct")
lbdi = S_floor + FIRST_TOUCH
print(f"floor sum + first touch = {lbdi:.2f} vs direct cap {CAP_DI} -> {'EXCLUDED' if lbdi > CAP_DI else 'feasible'}")

# LIMIT knee re-priced at floors (P4 counts, rauzy-census results-2 s1.1)
hdr("F1 LIMIT knee at floors (P4 deltas vs LIMIT 16)")
visit_floor = floor_ms_per = (0.215119852489244 + 0.9325514595615774 + 1.184183568940791)
for lim, dm_, dst, dstr, dbd, dlong in [(4, -9.51e6, 3.54e6, 1.06e6, 0.82e6, -0.40e6), (2, -12.5e6, 6.34e6, 1.93e6, 1.37e6, 0)]:
    # long-visit premium at floor: pf long weight 9.43 ns x (bundle floor / spell_settle pf) (labelled estimate)
    lp = 9.43 * 1.184183568940791 / 2.275
    d = (dm_ * visit_floor + dst * 5.326777299733661 + dstr * 7.785289899610735 + dbd * 5.920917844703953 + dlong * lp) / 1e6
    print(f"LIMIT {lim}: delta at floors {d:+.2f} ms (positive = worse)")

# ---------------------------------------------------------------- Family 2: copy / LZ from runs alone
hdr("F2 copy family (full left-to-right parse from runs alone; OPL row 1)")
K = 34.09; Kp = 70.00; K_di = 77.15; K_copy = 19.43
A10 = CAP - K; A10p = CAP - Kp; A10_di = CAP_DI - K_di
print(f"A_10 = {A10:.2f} ms (pessimistic consumer {A10p:.2f}; direct {A10_di:.2f})")
for lab, A in [("optimistic consumer", A10), ("pessimistic consumer", A10p), ("direct", A10_di)]:
    print(f"  {lab}: per LZ77 phrase {A/z*1e6:.2f} ns ({A/z*1e6*GHZ10:.1f} cyc); per phrase-start rank {A/zA*1e6:.2f}; "
          f"per run {A/r*1e6:.3f} ns ({A/r*1e6*GHZ10:.1f} cyc); per byte {A/n*1e6:.4f} ns")
REAL = [("P9 cycle-portable 17 cyc @4.881", 17 / GHZ10), ("P9 convention 5x L2 hop 1.33", 5 * 1.33), ("P9 convention 15x", 15 * 1.33)]
for lab, e in REAL:
    print(f"  realised interval-walk events allowed at {lab} = {e:.2f} ns: {A10/e*1e6/1e6:.2f}M = {A10/e*1e6/r:.3f}/run = {A10/e*1e6/z:.2f}/phrase"
          f" (pessimistic {A10p/e*1e6/r:.3f}/run)")
LB_F2 = K_copy + D1_crc + D1_reads + zA * 0.60 / 1e6   # one L1-priced random access per rank, most optimistic
LB_F2_l3 = K_copy + D1_crc + D1_reads + zA * 4.05 / 1e6
print(f"LB_F(copy) = copies {K_copy} + CRC {D1_crc:.2f} + reads {D1_reads:.2f} + z_A x 0.60 (mlp_l1 1T) = {LB_F2:.2f} ms; with an L3-priced access {LB_F2_l3:.2f}")
# R1 constructor classes at the cap (VLB charged-budget table: navigation at floors) + consumer + front
front = thin * 0.86 / 1e6   # pass1_thin_run 10T (P.md s4 i9p:5167) per thin run: rank/queue front of any tour
print(f"front (pass1_thin_run 0.86 x thin runs) = {front:.2f} ms")
classes = [
    ("tour of any per-run local R >= S_A (VLB)", 139.5, False),
    ("tour of per-run local R >= S_B", 106.2, False),
    ("stepping + bookkeeping, S_A best L=255", 100.9, True),
    ("stepping + bookkeeping, S_B best L=128", 92.1, True),
    ("stepping, NO bookkeeping (free sources), S_A", 88.0, True),
    ("stepping, NO bookkeeping (free sources), S_B (R1 check: UNDECIDED at bar)", 81.4, True),
    ("offset rule a0 + bookkeeping, no arena law", 68.3, True),
    ("offset rule a1 + bookkeeping, no arena law", 58.4, True),
    ("offset rule a1, no bookkeeping, no arena law", 56.2, True),
    ("offset rule a0 + arena law (strip floor)", 97.3, True),
    ("offset rule a1 + arena law (strip floor)", 89.6, True),
]
cl = []
for name, nav, tour in classes:
    tot = nav + K + (front if tour else 0.0)
    totp = nav + Kp + (front if tour else 0.0)
    print(f"  {name}: nav {nav} + consumer {K} + front {front if tour else 0:.2f} = {tot:.2f} -> {'EXCLUDED' if tot > CAP else 'not excluded'}"
          f" (margin {CAP - tot:+.2f}; pessimistic consumer {totp:.2f})")
    cl.append(dict(cls=name, nav=nav, total=tot, total_pess=totp, excluded=tot > CAP))
# floor-priced consumer: settle at the CRC floor instead of the fused 14.66; front at the pass1 hard floor 3.97 cyc/run
K_floor = K_copy + D1_crc + D1_reads
front_floor = thin * 3.97 / GHZ10 / 1e6
print(f"floor-priced variant: consumer {K_floor:.2f} (copies {K_copy} at measured primitives + CRC floor + reads), front {front_floor:.2f} (pass1 hard floor 3.97 cyc/run)")
for c, (name, nav, tour) in zip(cl, classes):
    tf = nav + K_floor + (front_floor if tour else 0.0)
    c["total_floor"] = tf
    print(f"  {name}: {tf:.2f} -> {'EXCLUDED' if tf > CAP else 'not excluded'} (margin {CAP - tf:+.2f})")
res["F2"] = dict(A10=A10, A10p=A10p, A10_di=A10_di, LB_F=LB_F2, LB_F_l3=LB_F2_l3, front=front, front_floor=front_floor,
                 K_floor=K_floor, classes=cl)

# Open-frame hybrid (Links->Output frame, OPL row 1c) at stage prices and at floors
hdr("F2 hybrid in Open's frame (pass1..wire kept)")
open_constr_floor = sum(floor_ms[k] for k in ["pass1", "arena (elim_construct)", "elimination", "seal", "wiring"])
open_constr_stage = sum(stage_ms[k] for k in ["pass1", "arena (elim_construct)", "elimination", "seal", "wiring"])
print(f"stage prices: construction {open_constr_stage:.2f} + K {K} = {open_constr_stage + K:.2f}; A_10 = {CAP - open_constr_stage - K:.2f} (OPL: -5.17)")
print(f"floors: construction {open_constr_floor:.2f} + K {K} = {open_constr_floor + K:.2f}; A_10 = {CAP - open_constr_floor - K:.2f} "
      f"({(CAP - open_constr_floor - K)/z*1e6:.2f} ns/phrase); beats F1-at-floors only if A < {floor_ms['chase'] + floor_ms['spell_settle'] - K:.2f}")

# ---------------------------------------------------------------- Family 3: grammar
hdr("F3 grammar family (SLP consumer = copy loop + 3.155 ns/rule, OPL row 12)")
RV = 3.155
gcap = (CAP - K) / RV * 1e6
gcap_di = (CAP_DI - K_di) / RV * 1e6
print(f"g cap (free acquisition) = {gcap/1e6:.2f}M = {gcap/z:.2f} z = {gcap/r:.2f} r = {gcap/n:.4f} n; direct {gcap_di/1e6:.2f}M (< z = {z/1e6:.2f}M -> direct EXCLUDED, z <= g)")
for g in [z, 2 * z, 0.274 * n]:
    A = CAP - K - RV * g / 1e6
    print(f"  g = {g/1e6:.2f}M: acquisition budget {A:.2f} ms ({A/g*1e6 if A > 0 else float('nan'):.2f} ns/rule, {A/r*1e6:.3f} ns/run)")
# induction-derived: steps >= r - 1 (Cost.lean steps >= P0 - P_K), one rule per loser (SG) -> g >= r - 1
gi = r - 1
Ki = K + RV * gi / 1e6
s_need = (CAP - Ki) / gi * 1e6
print(f"induction on psi (r pieces): g >= steps >= r-1 -> consumer >= {Ki:.2f}; step budget <= {s_need:.2f} ns all-in "
      f"({s_need*GHZ10:.1f} cyc) vs elim floor 5.33 (10T) / 4.91 (1T), l2_v6 4.50/4.15 (excl puts), l3_v4d 18.0/9.39, P9 >= {17/GHZ10:.2f}")
for lab, s in [("P9 17 cyc", 17 / GHZ10), ("elim floor 10T", 5.326777299733661), ("l2_v6 10T", 4.5), ("l3_v4d 10T (applicable)", 18.0)]:
    print(f"  at {lab} {s:.2f} ns: total {Ki + gi*s/1e6:.2f} ms ({'EXCLUDED' if Ki + gi*s/1e6 > CAP else 'feasible'})")
print(f"  measured right-end full induction 1.812 r = {1.812*r/1e6:.2f}M steps; monodromy order 1.279 r = {1.279*r/1e6:.2f}M (SG)")
res["F3"] = dict(gcap=gcap, gcap_di=gcap_di, step_need=s_need, K_induction=Ki)

# ---------------------------------------------------------------- Family 4: plain traversal
hdr("F4 plain traversal (>= 1 table-dependent random load per output byte)")
allow = (CAP - D1) / n * 1e6
print(f"per-step allowance with free construction: {allow:.4f} ns = {allow*GHZ10:.2f} cyc @4.881")
for lab, p in [("mlp_l1 1T 0.60 (table <= 32 KiB: impossible)", 0.60), ("mlp_l1 10T 0.67", 0.67), ("mlp_l2 1T 1.15", 1.15),
               ("L3 LFB limit 1T 10.32/10", 1.032), ("mlp_l3 10T 4.45 (applicable: tables > 256 KiB)", 4.45),
               ("measured best layout M 0.736 (stops ledger s0)", 0.736), ("P9 17 cyc", 17 / GHZ10)]:
    print(f"  {lab}: n x p + D1 = {n*p/1e6 + D1:.1f} ms ({(n*p/1e6 + D1)/CAP:.2f}x cap)")
print(f"smallest psi table: r_min {r_min_block} pieces x 4 B = {r_min_block*4/1024:.0f} KiB (> 32 KiB L1); x 6 B = {r_min_block*6/1024:.0f} KiB; "
      f"x 8 B (balanced move structure: destination row + destination piece) = {r_min_block*8/1024:.0f} KiB (> 256 KiB L2)")
print(f"  L1-hot 4-lane chase (catalogue chase_k4 0.450, needs a <= 32 KiB table: impossible here): n x 0.45 + D1 = {n*0.45/1e6 + D1:.1f} ms")
print(f"cheapest table fill alone (runs_fill 0.45/rec + 0.55/row, i9p:5244): {(rec*0.45 + n*0.55)/1e6:.1f} ms")
res["F4"] = dict(allow_ns=allow)

# ---------------------------------------------------------------- per-run scale
hdr("Per maximal run and per byte scale")
for lab, v in [("cap", CAP), ("Open stage", OPEN), ("F1 floors", S_floor), ("D1", D1)]:
    print(f"{lab}: {v:.2f} ms = {v/r*1e6:.3f} ns/run ({v/r*1e6*GHZ10:.1f} cyc) = {v/n*1e6:.4f} ns/B ({v/n*1e6*GHZ10:.2f} cyc/B)")

json.dump(res, open("envelope.json", "w"), indent=1, default=float)
