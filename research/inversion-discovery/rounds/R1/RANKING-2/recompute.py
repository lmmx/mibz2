"""RANKING-2 decisive-arithmetic recomputation (build-free, arithmetic + the candidates' own tables).

Prices: map/prices.md (cost map 0.5.35, i9-prices.json 10T); budgets holes-output.txt; overlap alpha
research/cost-map/plan.py:51 (0.1641, applied by plan.py when >= 2 top-level stages improve; holes.py
budgets do NOT apply it). All ms are x1 core ms on the 233 Open blocks, par_fused unless marked.
"""
import csv, math

ALPHA = 0.1641
BAR_PF, BAR_DI = 8.052, 10.58
HBAR_PF, HBAR_DI = BAR_PF / (1 - ALPHA), BAR_DI / (1 - ALPHA)
n, r, m, z = 209_697_662, 15_141_602, 26_567_581, 5_824_154
mtf = 16_320_934
print(f"[0] haircut bars: pf {HBAR_PF:.2f} ms (+{HBAR_PF-BAR_PF:.2f}), direct {HBAR_DI:.2f} ms (+{HBAR_DI-BAR_DI:.2f})")

# ---------------------------------------------------------------- [1] oracle-price-list row 1 allowance
REPL_RUNS_PF, BUD_RUNS_PF, CAP_PF = 188.90, 180.85, 119.16
K_cand, K_corr, K_lo, K_hi = 34.09, 47.15, 38.0, 54.1
for lab, K in (("candidate K", K_cand), ("checker K", K_corr), ("K lo", K_lo), ("K hi", K_hi)):
    A = BUD_RUNS_PF - K
    Ah = REPL_RUNS_PF - HBAR_PF - K
    A10 = CAP_PF - K
    print(f"[1] {lab:12s} {K:6.2f}: A_max {A:6.2f} ({A*1e6/r:5.2f} ns/run, {A*1e6/z:5.2f} ns/phrase); "
          f"haircut {Ah:6.2f} ({Ah*1e6/r:5.2f} ns/run); A_10 {A10:6.2f} ({A10*1e6/r:4.2f} ns/run)")
# minimal per-run touch already inside the allowance (pass1 is replaced by Runs->Output)
for lab, ns in (("psum_avx2 1T", 0.296), ("pass1_thin_run", 0.86), ("pass1 stage pf per MTF record", 2.046)):
    print(f"    run-decoding touch {lab}: {ns} ns x {'mtf' if 'MTF' in lab else 'r'} = "
          f"{(mtf if 'MTF' in lab else r)*ns/1e6:.2f} ms of A")

# ---------------------------------------------------------------- [2] kempa-lz L2-gated tau=4 repricing
rows = []
for fn in ("K233-fit.tsv", "K233-held.tsv"):
    with open(f"/home/user/mibz2/research/inversion-discovery/rounds/R1/kempa-lz/{fn}") as f:
        rows += [{k: int(v) for k, v in q.items()} for q in csv.DictReader(f, delimiter="\t")]
assert len(rows) == 233 and sum(q["n"] for q in rows) == n
K = {t: sum(q[f"K{t}"] for q in rows) for t in (2, 3, 4, 6, 8, 12, 16)}
STORES, CRC, SETTLE = 3.56, 10.09, 0.24 * 60.427
for t in (2, 3, 4):
    steps = n / t
    base_psum, base_p1 = r * 0.296 / 1e6, r * 0.86 / 1e6
    lab_pieces = K[t] * math.ceil(t / 16) * 0.52 / 1e6
    words = steps * 0.52 / 1e6
    for dlab, dp in (("disc L2-MLP 1.33", 1.33), ("disc stream 2.90", 2.90)):
        disc = K[t] * dp / 1e6
        checker = base_psum + K[t] * 1.33 / 1e6 + steps * 1.33 / 1e6 + STORES + CRC
        fixed = base_p1 + disc + lab_pieces + words + STORES + SETTLE
        be = (BUD_RUNS_PF - fixed) * 1e6 / steps
        beh = (REPL_RUNS_PF - HBAR_PF - fixed) * 1e6 / steps
        print(f"[2] tau {t}: K {K[t]/1e6:6.2f}M steps {steps/1e6:6.2f}M | checker floors-only @1.33/1.33 {checker:6.1f} | "
              f"full non-walk ({dlab}) {fixed:6.1f} ms -> walk break-even {be:5.2f} ns/step (haircut {beh:5.2f}); "
              f"body @1.33 walk {fixed + steps*1.33/1e6:6.1f}")

# ---------------------------------------------------------------- [3] lyndon C-thin predictor budget
m8 = 89874 + 65112 + 91587 + 231600 + 124013 + 102494 + 204281 + 130337
scale = m / m8
groups8 = 105_469
for lab, net8 in (("greedy4 s=11 (1066 grp)", 0.429), ("greedy4 s=0 (1596 grp)", 0.470)):
    net = net8 * scale
    for blab, bar in (("bar 8.05", BAR_PF), ("haircut 9.63", HBAR_PF)):
        room = net - bar
        print(f"[3] {lab}: net {net:5.2f} ms x1; {blab}: room {room:5.2f} ms = {room/scale*1e6/groups8:5.2f} ns per "
              f"thin group (105,469 / 8 blk), {room*1e6/3_534_847:5.2f} ns per thin run w>=2 (x1 3.53M)")
print(f"    checker's stated budget: 0.43 ms/8 blk / 105k = {0.43e6/groups8:.2f} ns (= whole net, zero margin)")

# ---------------------------------------------------------------- [4] literal-streaks
gross_hi, gross_lo, cost_opt, cost_pes, ca4 = 15.27, 14.30, 10.36, 26.89, 4.0
for lab, g, c in (("opt", gross_hi, cost_opt), ("pes", gross_lo, cost_pes), ("CA4", gross_hi, ca4), ("CA4 pes", gross_lo, ca4)):
    net = g - c
    print(f"[4] literal-streaks {lab}: net {net:+6.2f} vs bar {BAR_PF:.2f} ({net-BAR_PF:+.2f}) vs haircut "
          f"{HBAR_PF:.2f} ({net-HBAR_PF:+.2f}); max construction for haircut bar {g-HBAR_PF:.2f} ms = "
          f"{(g-HBAR_PF)*1e6/5_980_130:.2f} ns/removed row")

# ---------------------------------------------------------------- [5] group-motion V5-D
for lab, net, bar, hbar in (("pf NET", 6.83, BAR_PF, HBAR_PF), ("direct NET", 11.21, BAR_DI, HBAR_DI),
                            ("direct UB est", 12.3, BAR_DI, HBAR_DI)):
    print(f"[5] V5-D {lab} {net:5.2f}: vs bar {net-bar:+5.2f}, vs haircut {net-hbar:+5.2f} (A1 parse FREE)")

# ---------------------------------------------------------------- [6] orbit lazy claim L=8
U = 0.262 * m
walked = m - U
for lab, margin in (("favourable", 7.70), ("honest hot", 5.41), ("honest DRAM", 2.54)):
    mh = margin - (HBAR_PF - BAR_PF)
    print(f"[6] lazy L=8 {lab}: margin {margin:5.2f} -> c_t <= {margin*1e6/walked:5.3f} ns; haircut margin {mh:5.2f}"
          f" -> c_t <= {mh*1e6/walked:5.3f} ns/walked step")
LONG = 9.45
for share in (0.0, 0.05, 0.093, 0.10, 0.15):
    d = (share - 0.10) * U * LONG / 1e6
    print(f"    skipped-long share {share:5.3f} of U: value change vs assumed 10% {d:+6.2f} ms")
