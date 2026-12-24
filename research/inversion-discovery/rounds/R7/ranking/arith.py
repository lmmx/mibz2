"""R7 RANKING arithmetic (build-free; no captures read). All figures x1 ms par_fused unless marked.

Sources (cited inline): map/prices.md s0/s1/s4/s5 (i9p rows), principal notes P9.3/P10.2/P11.1,
R5 parse-vs-ranks out/dp_full.md (exact all-parse frame-R LB), R5 RANKING N1, R7 segment-stitch-delivery
check (realised D0), R7 cycle-certificate (+check), R1 RANKING-2 (A_10), R4 envelope (floor consumer).
"""

R = 15_141_602            # maximal L runs x1 (prices.md s1)
N = 209_697_662           # rows = pre-RLE1 bytes
Z = 5_824_154             # LZ77 phrases x1 (OPL / census-text)
M = 26_567_581
BLOCKS = 233
CAP = 119.16              # 10 GB/s Runs->Output cap (prices.md s0)
BAR, HAIR = 8.052, 9.63

ms = lambda count, ns: count * ns / 1e6
out = []
P = out.append

# ---------------------------------------------------------------- 1. F2 allowance by consumer basis
K = {"floor (R4 env. copies 19.43 + CRC 10.09 + reads)": 29.71,
     "OPL inventor": 34.09,
     "OPL check (central; defines A_10)": 47.15,
     "OPL check high": 54.1}
BOUNDS_CHECK = 0.95       # R7 ssd check: per-copy 0 <= src < t check, uncharged in K
P("## 1. F2 acquisition allowance A = 119.16 - K (+ R7 per-copy bounds check 0.95 moved into K)")
for k, v in K.items():
    a = CAP - v - BOUNDS_CHECK
    P(f"  K {k:52s} {v:6.2f} -> A {a:6.2f} ms = {a * 1e6 / R:4.2f} ns/run")
A10 = CAP - 47.15          # 72.01, the campaign's A_10 (bounds check reported separately below)

# ---------------------------------------------------------------- 2. Last F2 window: intra-block chains (R5 W6-1 / R8)
P("\n## 2. Intra-block multi-chain gap-arithmetic window (R5 W6-1, R8 intra-block-chains)")
TABLE = ms(R, 0.86)        # pass1_thin_run analog, i9p:5167 (R5 parse-vs-ranks)
B2 = R - BLOCKS            # first-visit selects, Lean FirstVisit (R5)
P(f"  table {TABLE:.2f}; B2 selects {B2:,}")

# 2a. R5 dp_full exact all-parse frame-R LB (16 blocks), affine in p per parse -> min is concave in p.
dp16 = {0.67: 43.55, 1.33: 59.68, 2.85: 88.28, 4.45: 118.24}   # incl. table (out/dp_full.md, all 16)
dp8 = {0.67: 43.71, 1.33: 59.96, 2.85: 88.80, 4.45: 119.03}

def chord(tbl, p):
    xs = sorted(tbl)
    for a, b in zip(xs, xs[1:]):
        if a <= p <= b:
            return tbl[a] + (p - a) / (b - a) * (tbl[b] - tbl[a])
    raise ValueError(p)

H_MIN = ms(Z, 0.33)        # necessary per-phrase handling >= 0.33 ns (R5 RANKING N1)
H_MISS = ms(Z, 3.65)       # one mispredict per phrase (i9p:5146)
D0_FLOOR, D0_REAL = 1.90, 7.77   # R7 ssd candidate low / check realised (lane step = record)
CTRL = ms(B2, 1 * 0.0513 * 1.6)  # >= 1 predicated uop per lane step for in-walk emission (A-uop x P9.3 1.6)
tiers = {"L1 CA 0.67": 0.67, "MLP mix 4B/run own L2 (N1) 1.86": 1.86, "L2 CA 1.33": 1.33,
         "kt16 VM floor 2.07 + i9 miss 0.169x3.12": 2.07 + 0.169 * 3.12,
         "kt16 VM floor 2.16 + miss": 2.16 + 0.169 * 3.12,
         "P9.3 2.85 + miss": 2.85 + 0.169 * 3.12}
P("  (a) text-order exact all-parse LB (R5 dp_full, k_c = 2 per crossing, search+insert per copy), chord bound:")
for name, p in tiers.items():
    if p < 0.67 or p > 4.45:
        continue
    lb16, lb8 = chord(dp16, p), chord(dp8, p)
    best = lb16 + H_MIN + D0_FLOOR
    real = lb16 + H_MIN + D0_REAL + CTRL
    P(f"    {name:42s} p {p:4.2f}: LB >= {lb16:6.2f} (8 blk {lb8:6.2f}); + h_min + D0 floor = {best:6.2f} "
      f"(room {A10 - best:+6.2f}); realised D0 + ctrl = {real:6.2f} (room {A10 - real:+6.2f})")

# 2b. order-free form (any chain schedule): B2 selects x p + table + held-row index inserts (R5 dp IDX 1.33 per
#     first visit, favourable L2) + materialised time->row log (3 B/pos at the stores floor; streaming reads free)
#     + one source search per copy (copies at the dp optimum 0.15 r, a labelled favourable stand-in) + h + D0.
ROWLOG = N * 3 * 0.017 / 1e6
INSERTS = ms(B2, 1.33)
COPIES = 0.15 * R
SEARCH = lambda p: ms(COPIES, p)
P(f"  (b) order-free: B2 x p + table + inserts {INSERTS:.2f} + row log {ROWLOG:.2f} + search 0.15r x p + h_min + D0")
for name, p in tiers.items():
    base = ms(B2, p) + TABLE + INSERTS + ROWLOG + SEARCH(p) + H_MIN
    a_ = base + D0_FLOOR
    c_ = base + D0_REAL + CTRL
    P(f"    {name:42s}: D0 floor {a_:6.2f} (room {A10 - a_:+6.2f}); realised D0+ctrl {c_:6.2f} (room {A10 - c_:+6.2f}); "
      f"floor-K rooms {CAP - 29.71 - a_:+6.2f} / {CAP - 29.71 - c_:+6.2f}")
for Klab, Kc in (("floor 29.71 (no RLE1)", 29.71), ("OPL 34.09 (fused settle 14.66)", 34.09)):
    A = CAP - Kc
    P(f"  (a'/b') consumer K {Klab}: A = {A:.2f}; rooms [dp chord: D0 floor / realised] [order-free: D0 floor / realised]")
    for name, p in tiers.items():
        lb16 = chord(dp16, p)
        ob = ms(B2, p) + TABLE + INSERTS + ROWLOG + SEARCH(p) + H_MIN
        P(f"    {name:42s}: {A - (lb16 + H_MIN + D0_FLOOR):+6.2f} / {A - (lb16 + H_MIN + D0_REAL + CTRL):+6.2f}   "
          f"{A - (ob + D0_FLOOR):+6.2f} / {A - (ob + D0_REAL + CTRL):+6.2f}")
# break-even select price (order-free form, realised D0 + ctrl, searches at the same p)
for lab, Kc in (("K 47.15", 47.15), ("K OPL 34.09", 34.09), ("K floor 29.71", 29.71)):
    A = CAP - Kc
    fixed = TABLE + INSERTS + ROWLOG + H_MIN + D0_REAL + CTRL
    p_be = (A - fixed) / ((B2 + COPIES) / 1e6)
    P(f"  break-even select (all-in incl. miss and control), {lab}: {p_be:.2f} ns "
      f"(VM kt16 pure-lookup floor 2.07-2.16 before i9 misses and control)")

for lab, Kc in (("K 47.15", 47.15), ("K OPL 34.09", 34.09), ("K floor 29.71", 29.71)):
    A = CAP - Kc
    lo, hi = 0.67, 4.45
    f = lambda p: chord(dp16, p) + H_MIN + D0_REAL + CTRL - A
    if f(lo) > 0:
        P(f"  dp-chord break-even, {lab}: none (closed even at L1 CA)"); continue
    for _ in range(60):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if f(mid) < 0 else (lo, mid)
    P(f"  dp-chord break-even access price (text order, realised D0), {lab}: {lo:.2f} ns")

# ---------------------------------------------------------------- 3. certificate effect (R7 cycle-certificate)
P("\n## 3. Certificate charge for non-orbit-local constructors (R7 cycle-certificate + check)")
for lab, c in (("H floor chase_k4 0.450 x (r-1) [premise: >=1 dependent access/op]", ms(R - 1, 0.450)),
               ("full-t check stream floor (check)", 7.55), ("full-t check at floors (check)", 28.0),
               ("Open split w/o spelling at floors (cheapest exact found)", 55.51)):
    P(f"  {lab:70s} {c:6.2f} -> A_10 left {A10 - c:6.2f} ({(A10 - c) * 1e6 / R:4.2f} ns/run)")

# ---------------------------------------------------------------- 4. forward band family after P11.1
P("\n## 4. Forward band family (P11.1 measured kt16 floor projection, all-in 0.47-0.53 C0)")
for replaced, lab in ((47.84, "stage pf replaced"), (43.33, "V6 replaced")):
    lo, hi = (0.549 - 0.53) / 0.549 * replaced, (0.549 - 0.47) / 0.549 * replaced
    P(f"  {lab:20s} {replaced:5.2f}: saving {lo:4.2f}..{hi:4.2f} ms = {lo / BAR:4.2f}..{hi / BAR:4.2f} bar")

# ---------------------------------------------------------------- 5. composition of live levers (skeptical)
P("\n## 5. Composition (groups: C construction max; V-wide max; W wiring; V-lit; S settle)")
skept = {"C forward family (P11.1 central 0.50 C0, V6)": (0.549 - 0.50) / 0.549 * 43.33,
         "W qfree A2 composed (R5 N5)": 2.10,
         "V-wide max (C-thin forest DP, R5/R6)": 3.40,
         "V-lit identifier-core D2 (price-conditional STOP)": 2.18,
         "S settle-algebra (STOP at every price row)": 0.0}
worst = {k: 0.0 for k in skept}
tot = sum(skept.values())
P("  skeptical central: " + ", ".join(f"{k} {v:.2f}" for k, v in skept.items()))
P(f"  sum {tot:.2f} x (1 - 0.1641) = {tot * 0.8359:.2f} ms = {tot * 0.8359 / 69.74 * 100:.1f}% of 69.74; worst defensible 0")
P(f"  R7 adds no lever: run-signature best exact -5.26 (ceiling +1.88), pair-quotient -15..-36.7, certificates/delivery are costs")

# ---------------------------------------------------------------- 6. run-signature and pair-quotient bars
P("\n## 6. R7 STOP margins")
P(f"  run-signature W=1 symmetric Model C: net -5.26; free registration+reverse +1.88 vs bar {BAR} / haircut {HAIR}")
P(f"  pair-quotient T5 pairing cap 2.23-5.45 vs bar {BAR}; Q1 steps +3,333,162 x 4.50..11.00 = "
  f"{ms(3_333_162, 4.50):.1f}..{ms(3_333_162, 11.00):.1f} ms cost")

print("\n".join(out))
