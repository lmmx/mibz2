#!/usr/bin/env python3
"""Price the two bodies of waves/W1/text-order-reconstruction.md in x1 ms (MODEL.md s0-s4 prices, frozen).

Every count below is an E0 count on the 117 x1 TRAIN blocks (out/train.agg.txt, out/twin_train.agg.txt,
out/twin_dist12.jsonl), scaled to the 233 Open blocks of x1 by m (visit terms) or n (byte / phrase terms).
Each item is (central, lo, hi) in ns or ms; net_lo takes every favourable value at its worst end.
Usage: python3 price.py
"""
M_X1 = 26_567_581          # sum of m over the 233 Open blocks (census/out/base-x1-all.tsv)
N_X1 = 209_697_662
M_TR, N_TR = 13_042_101, 105_298_817
SM, SN = M_X1 / M_TR, N_X1 / N_TR


def ms(count, ns):
    return count * ns / 1e6


def tri(f):
    """evaluate f(k) for k in 0 (central), 1 (lo cost / hi value = favourable), 2 (unfavourable)"""
    return [f(k) for k in range(3)]


print("=== Body A: recurrence-logged resume (RLR) for greedy LZ77 copies (free sources) ===")
# counts (byte-level greedy parse, TRAIN): copies 2,906,696; steps 105,288,426; OOL per geometry
cop_A = 2_906_696 * SN
steps_A = 105_288_426 * SN
ool_best = 6_559_020 * SN   # runs-radius32 (2 B/run table), the most generous geometry: 2.26 / copy
ool_r16 = 7_400_167 * SN    # runs-radius16 (4 B/run table): 2.55 / copy
inline_A = steps_A - ool_best
skipped_A = 0.9980 * M_X1   # visits inside the visit-aligned LZ77 copies
p_visit = (2.17, 2.6, 1.71)     # removed visit, realistic / optimistic / chase+short spell only
p_hop = (1.04, 0.98, 1.10)
p_rec = (9.1, 8.6, 9.7)         # LZ77 record consumer, MODEL.md s2 (realised)
p_log = (0.068, 0.068, 0.068)   # 4 B sequential store at the store floor (traffic separate)
p_inl = (0.17, 0.068, 0.37)     # in-line step: source-row read (0.068) + window test (L1 line, 12 lanes)
removed = tri(lambda k: ms(skipped_A, p_visit[k]))
consumer = tri(lambda k: ms(cop_A, p_rec[k]))
row_log = tri(lambda k: ms(N_X1, p_log[k]))           # byte-level source-row log (every text position)
resume_lit = tri(lambda k: ms(M_X1, p_log[k]) + ms((ool_best if k < 2 else ool_r16) + cop_A, p_hop[k]))
inline = tri(lambda k: ms(inline_A, p_inl[k]))
for nm, v in (("removed (0.998 m visits)", removed), ("constructor: byte-level row log", row_log),
              ("consumer: LZ77 records", consumer), ("resume, literal formula (visit log + OOL + hop)", resume_lit),
              ("resume, in-line source steps", inline)):
    print(f"  {nm:48s} {v[0]:8.2f}  [{v[1]:.2f}, {v[2]:.2f}]")
netA = [removed[k] - row_log[k] - consumer[k] - resume_lit[k] - inline[k] for k in range(3)]
netA_lit = [removed[k] - consumer[k] - resume_lit[k] for k in range(3)]
print(f"  net (sources FREE, 276 ns/copy discovery not charged): {netA[0]:.1f} [{netA[2]:.1f}, {netA[1]:.1f}]")
print(f"  net with the literal formula only (in-line steps and row log free): {netA_lit[0]:.1f} "
      f"[{netA_lit[2]:.1f}, {netA_lit[1]:.1f}]")
# P11.2 reading of K: 42-47 ms x1 in total (copy loop 26.9-29.3 + settle 13-16), not 42-47 cycles a record
k_p112 = (44.5, 42.0, 47.0)
netA_p = [removed[k] - k_p112[k] - row_log[k] - resume_lit[k] - inline[k] for k in range(3)]
netA_pl = [removed[k] - k_p112[k] - resume_lit[k] for k in range(3)]
print(f"  same with K = 42-47 ms x1 total (P11.2 reading): full {netA_p[0]:.1f} [{netA_p[2]:.1f}, {netA_p[1]:.1f}], "
      f"literal formula only {netA_pl[0]:.1f} [{netA_pl[2]:.1f}, {netA_pl[1]:.1f}]")
print(f"  traffic: byte-level row log 4 B written + 4 B read per output byte = +8 B/B (cap 3.39 B/B total)")
print(f"  source discovery if charged at the 276 ns/copy floor: {ms(cop_A, 276):.0f} ms")

print("\n=== Body B: twin-bitmap co-travel copies (TBC) in Open's frame ===")
# coverage (BEST_STRICT, TRAIN, out/twin_train.agg.txt) and copies, theta = min visits a copy
COV = {1: 0.4446, 2: 0.3876, 4: 0.3482, 8: 0.3020}
COP = {1: 1_998_002, 2: 659_709, 4: 292_377, 8: 120_419}
# source reads of a forward copy, ns a copy: lines = bytes/64 + 1; L1 (< 4 KiB) free, 4-32 KiB half at L2 1.33,
# 32-256 KiB at L2 1.33, >= 256 KiB at L3 4.45 (lo: same with one line fewer; hi: far lines from DRAM at 20 ns, MLP 4)
# distance shares from out/twin_dist12.jsonl (12 train blocks): theta 4 [0.3845 0.1902 0.1829 0.2424] 98.6 B a copy,
# theta 8 [0.2524 0.2532 0.2079 0.2865] 193.9 B a copy
DIST = {4: ([0.3845, 0.1902, 0.1829, 0.2424], 98.6), 8: ([0.2524, 0.2532, 0.2079, 0.2865], 193.9)}


def p_src(th):
    sh, nb = DIST[th]
    out = []
    for k, (extra, far) in enumerate(((1, 4.45), (0, 4.45), (2, 20.0))):
        ln = nb / 64 + extra
        out.append(ln * (sh[1] * 0.5 * 1.33 + sh[2] * 1.33 + sh[3] * far))
    return out


f_real = (0.85, 0.95, 0.75)      # lane split + registration delay + page truncation + code-vs-word twins (s5.3)
rev = (0.315, 0.25, 0.40)        # copier earlier in text than walker (R9 CER lanes measurement, D = 1; transfer unverified)
p_tw = (0.05, 0.035, 0.13)       # twin bits: in-band compare in the wiring fill + band-edge merge (hi: separate pass)
tau = (0.30, 0.12, 0.60)         # per chased visit: bitmap window load + run lengths + live-stack mask + walked bit
p_reg = (2.1, 1.8, 5.3)          # per registration: 16 B record (L2) + flag RMW in the partner's link word + checks
reg_per_copy = (1.3, 1.1, 1.6)
p_cchase = (6.0, 5.0, 9.0)       # per copy, chase: flag branch (mispredict) + record probe + lane resume latency
p_cemit = (14.6, 10.6, 22.6)     # per forward copy, emit: COPY escape 3.65 + source offset resolution + wild-copy issue
p_revread = 4.45                 # reversed copy: remote tape page read (then spelled as usual)
p_off = (0.30, 0.20, 0.50)       # offset table, one u32 store per 32 spelled codes
best = None
for th in (4, 8):
    sk = tri(lambda k: COV[th] * M_X1 * f_real[k])
    cp = tri(lambda k: COP[th] * SM * f_real[k])
    val = tri(lambda k: ms(sk[k], (1 - rev[k]) * p_visit[k] + rev[k] * p_hop[k]))
    k1 = tri(lambda k: ms(M_X1, p_tw[k]))
    trk = tri(lambda k: ms(M_X1 - sk[k], tau[k]))
    reg = tri(lambda k: ms(cp[k] * reg_per_copy[k], p_reg[k]))
    cch = tri(lambda k: ms(cp[k], p_cchase[k]))
    ps = p_src(th)
    cem = tri(lambda k: ms(cp[k] * (1 - rev[k]), p_cemit[k] + ps[k]))
    rvr = tri(lambda k: ms(cp[k] * rev[k], p_revread))
    off = tri(lambda k: ms(M_X1 / 32, p_off[k]))
    cost = [k1[k] + trk[k] + reg[k] + cch[k] + cem[k] + rvr[k] + off[k] for k in range(3)]
    net = [val[k] - cost[k] for k in range(3)]
    book = [trk[k] + reg[k] + cch[k] + cem[k] + rvr[k] + off[k] for k in range(3)]
    net13 = [val[k] - k1[k] - 1.3 * book[k] for k in range(3)]
    free = [val[k] - k1[k] for k in range(3)]
    print(f" theta {th}: skipped {sk[0] / 1e6:.2f} M x1 ({COV[th] * f_real[0]:.3f} m), copies {cp[0] / 1e6:.3f} M x1")
    for nm, v in (("removed (chase + spelling per event; reversed: chase only)", val), ("K1 twin bitmap", k1),
                  ("tracking tau x chased visits", trk), ("registrations", reg), ("copy events, chase", cch),
                  ("forward copies, emit + source lines", cem), ("reversed copies, remote page read", rvr),
                  ("emit offset table", off)):
        print(f"    {nm:58s} {v[0]:7.2f}  [{v[1]:.2f}, {v[2]:.2f}]")
    print(f"    NET {net[0]:.2f}  [lo {net[2]:.2f}, hi {net[1]:.2f}];  at 1.3x bookkeeping {net13[0]:.2f}; "
          f"free-bookkeeping ceiling {free[0]:.2f} [{free[2]:.2f}, {free[1]:.2f}]")
    net0 = [val[k] - k1[k] - reg[k] - cch[k] - cem[k] - rvr[k] - off[k] for k in range(3)]
    print(f"    tracking fully hidden (tau = 0): {net0[0]:.2f}  [lo {net0[2]:.2f}, hi {net0[1]:.2f}]")
    be_tau = (val[0] - k1[0] - reg[0] - cch[0] - cem[0] - rvr[0] - off[0] - 9.80) / ((M_X1 - sk[0]) / 1e6)
    print(f"    break-even tau for the 9.80 bar at central: {be_tau:.3f} ns per chased visit")
    if best is None or net[0] > best[1][0]:
        best = (th, net)
th1 = tri(lambda k: COV[1] * M_X1 * f_real[k])
ceil = ms(COV[1] * M_X1, 2.6)
print(f" family free ceiling (theta 1, f_real 1, all forward, 2.6 ns a visit, zero bookkeeping): {ceil:.1f} ms x1 "
      f"= {ceil / 130.1:.1%}-{ceil / 108.8:.1%} of the 108.8-130.1 gap")
print(f" best body: theta {best[0]}, net {best[1][0]:.2f} [{best[1][2]:.2f}, {best[1][1]:.2f}]")
