#!/usr/bin/env python3
"""P11.1 ledger: P10-SIMD (gather-free K-T lanes) with SCATTER-FREE staircase reuse, x1 ms pf, against the frozen
V6 budget (Strips->Bands bar budget 35.28; replaced work 43.33 with elim_step_l2_v6; bar 8.05).
Counts from this directory (24 fresh blocks: 12 fit + 12 held-out; bands == block-costs.tsv): stairlast.py, sched2.py,
sched3.py.  Price terms are the R5 i9-residency check's (c3_ledger.py) unless stated; every non-measured term labelled."""
BAR, V6, REP = 8.05, 35.28, 43.33
OWN_X1 = 4_961_365                 # native P10 own lookups x1 (principal P10 table)
LS_OVER_OWN = 442_671 / 484_511    # this sample: lane-steps / own (literal fresh bands finish in refill)
LS = OWN_X1 * LS_OVER_OWN          # native lane-steps x1
BANDS, LIT = 827_858, 458_991
NONLIT = BANDS - LIT
M_SAMPLE, M_X1 = 2_749_428, 26_567_581
SCHED = {  # paid/native lane-steps (independent recount) and seeds on the sample
    'K16W2 X256 (R5 config, my recount)': (1.350, 10_501),
    'K8W2 X512 (my recount)': (1.150, 5_240),
    'K8W2 guided c1 [128,1024] (new)': (1.114, 2_787),
    'K16W2 X256 (R5 checker c1, optimistic cache persistence)': (1.228, 10_501),
}
STAIR = {'drop-log (exact, = P10 reuse)': (1.000, 0.038, 1.0), 'register last3 (+1.4% steps)': (1.014, 0.115, 0.5),
         'per-step cache, scatter emulated (R5-A2 M)': (1.000, 0.25 / LS_OVER_OWN, 0.0)}
WALK = {'F 1.33 (core hidden)': 1.33, 'M 1.766 (K-T16 static issue)': 1.766, 'R 1.99': 1.99, 'K-T16 measured VM floor 2.12/lane-step': 2.12, 'P9.3 realised walk16 2.85': 2.85}
SEED_NS = 3.68                     # R4 seed search (M)
CTL = {'P10.4 scalar split 10.1 ns/band': LIT * 6.09 + NONLIT * 15.15,
       '+ literal sweep allowance (literal 1-2 ns per merge event, 1.75M events)': None}
FIXED, REC, MISC, RES = 11.16, BANDS * 5.0 / 1e6, 0.59, (0.01, 1.21)

def line(sched, stair, walk, ctl_ns_total, extra=0.0):
    f, s = SCHED[sched]; sm, sc, dec = STAIR[stair]
    lanes = LS * f * sm * (WALK[walk] + sc) / 1e6
    seeds = s * M_X1 / M_SAMPLE * SEED_NS / 1e6
    ctl = ctl_ns_total / 1e6 + NONLIT * dec / 1e6
    base = lanes + seeds + ctl + FIXED + REC + MISC + extra
    return base + RES[0], base + RES[1], dict(lanes=round(lanes, 2), seeds=round(seeds, 2), ctl=round(ctl, 2))

print(f'native lane-steps x1 {LS:,.0f}; V6 budget {V6} (replaced {REP}); fixed {FIXED} rec {REC:.2f} misc {MISC} res {RES}')
ctl0 = CTL['P10.4 scalar split 10.1 ns/band']
sweep = (ctl0 - LIT * 6.09 + 1.75e6 * 1.0, ctl0 - LIT * 6.09 + 1.75e6 * 2.0)
for sched in SCHED:
    print(f'\n## schedule {sched}')
    for stair in STAIR:
        for walk in WALK:
            lo, hi, p = line(sched, stair, walk, ctl0)
            slo, _, _ = line(sched, stair, walk, sweep[0]); _, shi, _ = line(sched, stair, walk, sweep[1])
            c = (lo + hi) / 2
            print(f'  {stair:44s} {walk:28s} {lo:6.2f}-{hi:6.2f} (central {c:6.2f}, V6 margin {V6 - c:+6.2f}, '
                  f'saving {(REP - c) / BAR:+.2f} bars) | with sweep {slo:6.2f}-{shi:6.2f}  {p}')


# ---- paired VM projection (C0 units) with the MEASURED gather-free K-T16 floor (kt16_stage.err, 3 rounds) ----
# VM C0 (Open construct_capped, 233 blocks) 94.1-99.4 ms; floor 24.05-25.09 ms over 12,072,613 lookups of which 458,991
# literal (refill only): 2.07-2.16 ns per lane-step incl. its band-end refill.  Lines (frozen before this run):
# earn (central V6) <= 0.405 C0; kill (optimistic) > 0.491 C0; R5 ranker sub-span kill: walk + control + records > 108 us/blk.
C0 = 96.4; BLK = 233
LS_VM = (2.07, 2.16)
for name, f in (('K16W2 X256', 1.350), ('K8W2 guided', 1.114), ('K8W2 X512', 1.150)):
    for ls in LS_VM:
        walk = 4.533e6 * f * (ls + 0.04) / 1e6          # + drop log
        ctl, rec = 827_858 * 10.1 / 1e6, 827_858 * 5.0 / 1e6   # P10.4 scalar control (VM measured), records
        fixed_lo = (39 + 30 + 15) * BLK / 1e3; fixed_hi = (39 + 30 + 35) * BLK / 1e3   # pieces + Mv32-class records + balancing
        sub = walk + ctl + rec
        lo, hi = sub + fixed_lo + 0.5, sub + fixed_hi + 0.5
        print(f'VM {name:12s} lane-step {ls:.2f}: walk {walk:5.2f} sub-span {sub:5.2f} ms = {sub/BLK*1e3:5.1f} us/blk (kill 108) | '
              f'all-in {lo:5.2f}-{hi:5.2f} ms = {lo/C0:.3f}-{hi/C0:.3f} C0 (earn <= 0.405, kill > 0.491)')
