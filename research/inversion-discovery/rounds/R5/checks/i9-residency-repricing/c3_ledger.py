#!/usr/bin/env python3
"""c3: re-price the candidate's P10-SIMD K-T (and P8-SIMD K-T) against the right budget with the P9/P10 realisation
evidence applied (checker).  x1 ms, pf/10T rows.  Inputs: c1_run.jsonl (lane recount, 8 fresh blocks), the candidate's
s6/s7 terms (re-derived here), R4 simd-realisation tiers, principal P9.3 / P10.2 / P10.4 measurements.
Budgets: Strips->Bands stale 39.79 (replaced 47.84, holes.json) and V6 35.28 (replaced 43.33; RANKING-2 K2:
2,668,970 steps x (elim_step_l2_prod 6.19 -> elim_step_l2_v6 4.5, i9p:5012-5019) = -4.51; used by principal P10.3)."""
import sys, json, heapq
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R5/checks/i9-residency-repricing')
import blocks as B
import c1_p10_lanes as C

BAR = 8.05
BUD = {'stale': (39.79, 47.84), 'V6': (35.28, 43.33)}
OWN, BANDS, LIT = 4_961_365, 827_858, 458_991          # P10 native own lookups x1; bands; literal bands (P10.4)
P8LS, P8LOOK = 11_613_622, 12_072_613
m_x1 = 26_567_581

rows = [json.loads(l) for l in open('/home/user/mibz2/research/inversion-discovery/rounds/R5/checks/i9-residency-repricing/c1_run.jsonl')]
own8 = sum(r['p10_native']['own'] for r in rows); ls8 = sum(r['p10_native']['lanesteps'] for r in rows)
m8 = sum(r['R'] for r in rows)
LS_x1 = OWN * ls8 / own8                                  # native lane-steps x1 (literal fresh bands finish in refill)

def makespan(d, K):
    h = [0] * K
    for x in d:
        t = heapq.heappop(h); heapq.heappush(h, t + x)
    return max(h)

def paid(X, K, W):
    key = f'chunk_X{X}'; tot = 0
    if W == 1:
        for r in rows:
            tot += K * makespan(r[key]['dur'], K)
    else:
        for i in range(0, len(rows) - 1, 2):
            a, b = rows[i][key]['dur'], rows[i + 1][key]['dur']; mix = []
            for k in range(max(len(a), len(b))):
                if k < len(a): mix.append(a[k])
                if k < len(b): mix.append(b[k])
            tot += K * makespan(mix, K)
    return tot / ls8

# mid-comp chunk starts (seed searches) per X, scaled to x1 by retained rows
seeds = {}
for X in (256, 512):
    s = 0
    for r in rows:
        b = B.load(r['id'])
        comps, *_ = C.build(b)
        ch = C.chunked_units(comps, X)
        s += sum(1 for c in ch if not c[0][3])
    seeds[X] = s * m_x1 / m8
cfg = {'F': (512, 8, 2), 'M': (256, 16, 2), 'R': (256, 8, 1)}   # best measured schedule per R4 kernel shape
ratio = {t: paid(*cfg[t]) for t in cfg}
print(f'native lane-steps x1 {LS_x1:,.0f} (own {OWN:,}; 8-block lane-steps/own {ls8/own8:.4f})')
print('paid/native lane-steps (c1 recount):', {t: round(v, 3) for t, v in ratio.items()}, ' configs (X, K, W):', cfg)
print('seed searches x1 (mid-comp chunk starts): X=256 %.0f, X=512 %.0f' % (seeds[256], seeds[512]))

S = {'F': 1.33 * 1.0, 'M': 1.33 + 0.436, 'R': 1.99}        # R4 lane-step tiers WITHOUT drain (drain is in `ratio`)
SEEDP = {'F': 1.0 + 4 * 0.67, 'M': 1.0 + 4 * 0.67, 'R': 14 * 1.024 + 1}   # R4 seed search rows (16-ary L1 / binary)
CTL = {'F': 5.65, 'M': 8.06, 'R': 10.475}                  # candidate per-band control tiers (R4 refill + reuse search)
CACHE = {'F': 0.10, 'M': 0.25, 'R': 0.50}                  # candidate R5-A2 path-cache store per own lookup
FIX = {'F': 8.14, 'M': 11.16, 'R': 14.41}                  # R4 table + balancing + comp-start pieces
REC = {'F': 1.45, 'M': 1.45, 'R': 4.90}                    # R4 records/words/LONG
MISC = 0.59                                                # R4 left margin/publish + byte-log de-interleave
RES = (0.01, 1.21)                                         # candidate W2 + compulsory table lines (accepted)
REC_REAL = BANDS * 5.0 / 1e6                               # P10.2: word copies + 5 record stores ~5 ns/band (VM)
CTL_REAL = (15 * 0.734, 20 * 0.854)                        # candidate R5-A3 (P10.2 VM 15-20 ns x Open ratio)
WALK_REAL = 2.85                                           # P9.3 realised AVX2 interval-walk event (VM, walk16)

def line(t, walk=None, ctl=None, rec=None, fixed=None):
    X = cfg[t][0]
    s = S[t] if walk is None else walk
    lanes = LS_x1 * ratio[t] * s / 1e6
    sd = seeds[X] * SEEDP[t] / 1e6
    c = BANDS * (CTL[t] if ctl is None else ctl) / 1e6
    cw = OWN * CACHE[t] / 1e6
    fx = FIX[t] if fixed is None else fixed
    rc = REC[t] if rec is None else rec
    base = lanes + sd + c + cw + fx + rc + MISC
    return base + RES[0], base + RES[1], dict(lanes=round(lanes, 2), seeds=round(sd, 2), ctl=round(c, 2), cache=round(cw, 2),
                                              fixed=fx, rec=round(rc, 2), misc=MISC)

def show(name, lo, hi, parts=None):
    out = [f'{name:62s} {lo:6.2f}-{hi:6.2f}']
    for k, (bud, rep) in BUD.items():
        out.append(f'{k}: margin {bud - lo:+6.2f}..{bud - hi:+6.2f}, saving {(rep - lo) / BAR:+.2f}..{(rep - hi) / BAR:+.2f} bars')
    print(' | '.join(out))
    if parts:
        print('      parts', parts)

print('\n## P10-SIMD K-T (candidate s7, re-derived): F 22.59-23.79 / M 32.29-33.49 / M-realised 34.73-40.81 / R 52.33-53.53')
for nm, lo, hi in (('candidate F', 22.59, 23.79), ('candidate M', 32.29, 33.49), ('candidate M-realised (R5-A3)', 34.73, 40.81),
                   ('candidate R', 52.33, 53.53)):
    show(nm, lo, hi)
print('\n## checker recomposition (c1 lane-steps and seeds replace the candidate drain + seed-reuse terms)')
for t in 'FMR':
    lo, hi, parts = line(t)
    show(f'{t}: R4 tiers, c1 lanes', lo, hi, parts)
lo, hi, parts = line('M', ctl=CTL_REAL[0]); lo2, hi2, _ = line('M', ctl=CTL_REAL[1])
show('M: + realised band control 11.0-17.1 ns (R5-A3, VM-derived)', lo, hi2)
lo, hi, _ = line('M', ctl=CTL_REAL[0], rec=REC_REAL); lo2, hi2, _ = line('M', ctl=CTL_REAL[1], rec=REC_REAL)
show('M: + realised records (P10.2 ~5 ns/band)', lo, hi2)
lo, hi, _ = line('M', walk=WALK_REAL, ctl=CTL_REAL[0], rec=REC_REAL); lo2, hi2, _ = line('M', walk=WALK_REAL, ctl=CTL_REAL[1], rec=REC_REAL)
show('M: + P9.3 realised walk 2.85 ns/lane-step (all P9/P10 realisation)', lo, hi2)
lo, hi, _ = line('F', walk=WALK_REAL, ctl=CTL_REAL[0], rec=REC_REAL); lo2, hi2, _ = line('F', walk=WALK_REAL, ctl=CTL_REAL[1], rec=REC_REAL)
show('F fixed costs + all P9/P10 realisation (K8 W2 schedule)', lo, hi2)
# break-even lane-step price at V6 for the M fixed set with realised control + records
for bud_name, (bud, rep) in BUD.items():
    for ctl in CTL_REAL:
        lo, hi, parts = line('M', walk=0.0, ctl=ctl, rec=REC_REAL)
        need_bar = (rep - BAR - lo) / (LS_x1 * ratio['M']) * 1e6
        print(f'break-even lane-step for >= 1 bar, {bud_name}, ctl {ctl:.1f} ns: {need_bar:.2f} ns (R4 M 1.766, P9.3 2.85)')
# per-band view
print(f'\nper band: V6 budget {35.28e6/BANDS:.1f} ns/band, V6 replaced {43.33e6/BANDS:.1f}, stale replaced {47.84e6/BANDS:.1f}')

print('\n## P8-SIMD K-T (candidate s7: F 29.87-31.26 / M 40.17-41.56 / R 57.43-58.82)')
for nm, lo, hi in (('candidate F', 29.87, 31.26), ('candidate M', 40.17, 41.56), ('candidate R', 57.43, 58.82)):
    show(nm, lo, hi)
show('candidate M + P10.2 realised records', 40.17 + REC_REAL - 1.45, 41.56 + REC_REAL - 1.45)
show('candidate M + P9.3 walk 2.85 (11.61M x 1.052) + records', 40.17 + P8LS * 1.052 * (2.85 - 1.766) / 1e6 + REC_REAL - 1.45,
     41.56 + P8LS * 1.052 * (2.85 - 1.766) / 1e6 + REC_REAL - 1.45)

print('\n## P10.4 band-control split (VM, scalar prb3 with literal fast path: literal ~6.1 ns, non-literal ~15.2 ns; reject-only)')
ctl_p104 = (LIT * (12e3 / 1970) + (BANDS - LIT) * (24e3 / 1584)) / BANDS     # 12 us/blk over 1,970 lit; 24 us/blk over 1,584
lo, hi, parts = line('M', ctl=ctl_p104, rec=REC_REAL)
show(f'M: band control {ctl_p104:.1f} ns/band (P10.4 split) + realised records', lo, hi, parts)
lo, hi, parts = line('M', walk=WALK_REAL, ctl=ctl_p104, rec=REC_REAL)
show(f'M: same + P9.3 walk 2.85', lo, hi)
# joint thresholds for >= 1 bar at V6 (cost <= 35.28) with realised records
base_fixed = line('M', walk=0.0, ctl=0.0, rec=REC_REAL)[0]
room = 35.28 - base_fixed
print(f'V6 >= 1 bar: non-lane non-control fixed {base_fixed:.2f} ms; room {room:.2f} ms for lanes ({LS_x1 * ratio["M"] / 1e6:.3f}M paid) + control ({BANDS:,} bands)')
for s in (1.33, 1.766, 2.85):
    rem = room - LS_x1 * ratio['M'] * s / 1e6
    print(f'  lane-step {s:.3f} ns -> band control must be <= {rem * 1e6 / BANDS:5.2f} ns/band')
room_st = 39.79 - base_fixed
for s in (1.766, 2.85):
    rem = room_st - LS_x1 * ratio['M'] * s / 1e6
    print(f'  (stale 39.79) lane-step {s:.3f} ns -> band control <= {rem * 1e6 / BANDS:5.2f} ns/band')
