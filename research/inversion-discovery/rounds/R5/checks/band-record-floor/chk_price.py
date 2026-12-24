"""Check-side price sheet for R5 band-record-floor (x1 ms, pf/10T rows).  usage: python3 chk_price.py fresh8.jsonl INV_counts8.jsonl
Prices: map/prices.md rows (cited), R4 M0 uop allowance (A-uop, unmeasured), P9.3 x1.6 (SIMD) and P9/P10 scalar 1.7-2.0x
realisation, P10.4 measured scalar band control and P10.2 principal estimates (VM, converted by the paired ratio
Open-replaced 236 us/blk VM <-> 43.33 ms V6), P9.3 realised SIMD interval-walk 2.85 ns per lane-step."""
import json
import sys


def pool(path):
    S = {}
    for l in open(path):
        r = json.loads(l)
        for k, v in r.items():
            if isinstance(v, bool):
                continue
            if isinstance(v, (int, float)):
                S[k] = S.get(k, 0) + v
            elif isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
                S[k] = [a + b for a, b in zip(S.get(k, [0] * len(v)), v)]
    return S


C = pool(sys.argv[1])          # check (fresh 8)
I = pool(sys.argv[2])          # inventor (its 8)
cnl, inl = C["short"] + C["long"], I["short"] + I["long"]
ms = lambda count, ns: count * ns / 1e6
# x1 counts
B, LIT, SHORT, LONG = 827_858, 458_991, 262_001, 106_866
NL = SHORT + LONG
INTERNAL, INTERNAL_LIT = 229_598, 213_994
P8_LS = 11_613_622             # R4 simd-realisation, non-literal lane-steps
P10_OWN_NL = 4_961_365 - LIT
# prices
UOP, MISS, LE16, MLP_L3 = 0.0513, 3.65, 0.52, 4.45      # R4 M0; i9p:5146; i9p:4975; i9p:4968
SEAL, WIRE_BAND = 11.68, 3.76                            # prices.md s3
CLOCK = 4.88                                              # GHz (R4 M0)
V6, STALE, REPL_V6, BAR = 35.28, 39.79, 43.33, 8.05
VM2PF = REPL_V6 / 236.0                                   # ms x1 per us/blk (paired: Open replaced 236 us/blk VM, P10)
WALK_REAL = 2.85                                          # P9.3 exact AVX2 interval walk ns per lookup (VM)
TIER_LS = {"F": 1.33, "M": 1.77, "R": 1.99}               # R4 lane-step tiers
DRAIN_INS = {"F": 0.016, "M": 0.052, "R": 0.177}          # R4 in-sample drain
DRAIN_FRESH = {"F": 0.070, "M": 0.111, "R": 0.136}        # R4 check, fresh blocks
SETUP = {"F": 8.86, "M": 12.12, "R": 19.18}               # R4 setup lines (table, balancing, comp-start, seeds, margins, byte log)
NONBAND = {"F": 24.55, "M": 33.68, "R": 46.32}            # R4 totals minus per-band lines (records, refill logic, refill mispredicts)
R4_PERBAND = {"F": 5.30, "M": 6.47, "R": 11.09}
REUSE = (2.72, 8.27)                                      # candidate's P10 reuse search + extras (lo, hi)

def line(name, v, note=""):
    print(f"  {name:<78s} {v:8.3f}  {note}")

print("== 1. Reproduce the candidate's BE arithmetic (its formula, its counts) and the same formula on fresh counts")
def cand_be(S, nl8, w, mode):
    c, cs = S[f"{w}_c_hist_0_1_2_3_4plus"], S[f"{w}_seg_c_hist_0_1_2_3_4plus"]
    e = (S[f"{w}_any_bayes_err_h8"] + sum(c[2:])) / nl8 if mode == "static" else (S[f"{w}_seg_any_bayes_err_h0"] + sum(cs[2:])) / nl8
    if mode == "static":
        return ms(NL, 62 * UOP + e * MISS) + ms(LIT, 10 * UOP) + ms(SHORT, LE16), e
    if mode == "realised":
        return ms(NL, 62 * UOP * 1.6 + e * MISS) + ms(LIT, 10 * UOP * 1.6) + ms(SHORT, LE16), e
    return ms(NL, 53 * UOP * 1.6 + 5.0 + e * MISS) + ms(LIT, 5 * UOP * 1.6 + 5.0), e
for w in ("p8", "p10"):
    for mode in ("static", "realised", "pessimistic"):
        v, e = cand_be(I, inl, w, mode)
        line(f"candidate BE {w} {mode} (mispredicts/NL {e:.3f})", v, f"= {v * 1e6 / B:.2f} ns/band")
e_static = (C["ideal_bayes_h8"] + C["ideal_ge2"]) / cnl
e_seg = (C["seg_bayes_h0"] + C["seg_ge2"]) / cnl
line(f"same formula, fresh counts: P8 static (mispredicts {e_static:.3f})", ms(NL, 62 * UOP + e_static * MISS) + ms(LIT, 10 * UOP) + ms(SHORT, LE16))
line(f"same formula, fresh counts: P8 realised (mispredicts {e_seg:.3f})", ms(NL, 62 * UOP * 1.6 + e_seg * MISS) + ms(LIT, 16 * UOP) + ms(SHORT, LE16))

print("\n== 2. Corrected BE (P8 workload).  Uncharged items added:")
print("   U2 seed straddles: a seeded lane's straddle walk ends in a refill slot (50 uops, no record); fresh: 1.027 (X=256) /")
print("      1.099 (X=64) slot executions per NL band; mispredicts h0 + c>=2 + c>=3 (second loop exit) from the seeded schedule")
print("   U3 slot uops 62 -> 73: successor I-start (reload o, load I base, add) 3; dst 1; variable-lane blend vpblendvb (2 uops,")
print("      vpblendd takes only an immediate) x4 = +4; deferred inline16 copy queue after the 8x8 transpose 3")
print("   U4 literal path 10 -> 18 uops: segment merge advance (next piece / component end, compare, select) 5 + 2-stream split 3")
print("   U5 realisation: scalar slot code 1.7x (M) / 2.0x (R) (P9/P10 scalar evidence), not the SIMD walk's 1.6x")
print("   U1 record format: lane-completion order cannot derive span from a neighbour's end (Open derives it from the previous")
print("      record in SEAL order), so each record carries dst:20, I-start:20, span:20, code:>=14 = 74+ bits: 16-B records,")
print("      +2 uops (pack, second store) on every record path and +8 B stored per band (0.017 ns/B); wiring changes order")
print("   U6 refill latency on the lockstep critical path: ~30 cycles per terminal group-step (tzcnt 3, store-forward reload 6,")
print("      add 2, restart-scan 16-B load 5-14, compares 3, initial state 3, vmovd+vpbroadcastd+vpblendvb 7), exposed 0 / 50% / 100%")
seeded = {}
for X in (64, 256):
    seeded[X] = dict(slots=C[f"seedX{X}_terminals"] / cnl, mis=(C[f"seedX{X}_bayes_h0"] + C[f"seedX{X}_ge2"] + C[f"seedX{X}_ge3"]) / cnl,
                     tgs=C[f"seedX{X}_tgs"] / cnl)
x128 = {k: 0.5 * (seeded[64][k] + seeded[256][k]) for k in seeded[64]}
lat_ns = 30 / CLOCK
cfg = {"F": dict(slots=seeded[256]["slots"], mis=e_static, tgs=seeded[256]["tgs"], real=1.0, expo=0.0),
       "M": dict(slots=x128["slots"], mis=x128["mis"], tgs=x128["tgs"], real=1.7, expo=0.5),
       "R": dict(slots=seeded[64]["slots"], mis=seeded[64]["mis"], tgs=seeded[64]["tgs"], real=2.0, expo=1.0)}
BEc = {}
for t, c_ in cfg.items():
    uops_nl = 75 + (c_["slots"] - 1) * 50
    nl_ns = uops_nl * UOP * c_["real"] + c_["mis"] * MISS + c_["expo"] * lat_ns * c_["tgs"]
    lit_ns = 20 * UOP * c_["real"]
    v = ms(NL, nl_ns) + ms(LIT, lit_ns) + ms(SHORT, LE16) + ms(B * 8, 0.017)
    BEc[t] = v
    print(f"  tier {t}: slots/NL {c_['slots']:.3f}, mispredicts/NL {c_['mis']:.3f}, terminal group-steps/NL {c_['tgs']:.3f}, x{c_['real']}, "
          f"latency exposed {c_['expo']:.0%}: NL {nl_ns:5.2f} ns, literal {lit_ns:4.2f} ns -> {v:5.2f} ms = {v * 1e6 / B:.2f} ns/band")
anchor_scalar = 36 * VM2PF                       # P10.4 prb3 band control: literal ~12 + non-literal ~24 us/blk (VM)
simd_mgmt = ms(NL, 22.4 * UOP * 1.7)             # lane extraction/insertion a scalar walk does not have
anchor = anchor_scalar + simd_mgmt
est_p10_2 = 12 * (REPL_V6 / 55.0)                # P10.2 P8-SIMD estimate: refill ~8 + emission ~4 ms x1 VM, Open replaced ~55 ms VM
line("measured anchor: P10.4 scalar band control 36 us/blk x paired ratio", anchor_scalar, f"+ SIMD lane mgmt {simd_mgmt:.2f} = {anchor:.2f} ms = {anchor * 1e6 / B:.2f} ns/band")
line("principal estimate: P10.2 P8-SIMD refill + emission (12 ms x1 VM, paired)", est_p10_2, f"= {est_p10_2 * 1e6 / B:.2f} ns/band")
awired = ms(B, MLP_L3)
line("A-wireD (unpriced): one random queue read per band at rand_hop_mlp_open_l3 4.45 (sign unknown)", awired, "(+/-)")

print("\n== 3. Family substitution (P8-SIMD + BE), budget V6 35.28 (stale 39.79), replaced 43.33")
for t in ("F", "M", "R"):
    be_lo, be_hi = BEc[t], (anchor if t == "M" else (est_p10_2 if t == "R" else BEc[t]))
    ls_r4 = ms(P8_LS, TIER_LS[t]) * (1 + DRAIN_FRESH[t])
    ls_real = ms(P8_LS, WALK_REAL) * (1 + DRAIN_FRESH[t])
    nb_r4 = NONBAND[t] - ms(P8_LS, TIER_LS[t]) * (1 + DRAIN_INS[t]) + ls_r4
    nb_real = NONBAND[t] - ms(P8_LS, TIER_LS[t]) * (1 + DRAIN_INS[t]) + ls_real
    print(f"  tier {t}: BE {be_lo:5.2f}..{be_hi:5.2f}; body at R4 lane price {TIER_LS[t]} (fresh drain) {nb_r4 + be_lo:6.2f}..{nb_r4 + be_hi:6.2f}; "
          f"at P9.3 {WALK_REAL} ns {nb_real + be_lo:6.2f}..{nb_real + be_hi:6.2f}  (candidate {NONBAND[t] + {'F': 3.70, 'M': 3.70, 'R': 3.70}[t]:.2f} realised)")
    for bk, bv in (("V6", V6), ("stale", STALE)):
        lo = (bv - SETUP[t] - be_hi) * 1e6 / (P8_LS * (1 + DRAIN_FRESH[t]))
        hi = (bv - SETUP[t] - be_lo) * 1e6 / (P8_LS * (1 + DRAIN_FRESH[t]))
        print(f"      break-even P8 lane-step price ({bk}): {lo:.2f}..{hi:.2f} ns  (P9.3 realised {WALK_REAL})")
print(f"  BE saving vs R4 per-band lines M {R4_PERBAND['M']}: {R4_PERBAND['M'] - BEc['M']:+.2f} (model) / {R4_PERBAND['M'] - anchor:+.2f} (anchor) ms "
      f"= {(R4_PERBAND['M'] - BEc['M']) / BAR:+.2f} / {(R4_PERBAND['M'] - anchor) / BAR:+.2f} bar; candidate +2.77")

print("\n== 4. P10-SIMD projection (INDICATIVE; P10 lane statistics are the inventor's, seeding increments extrapolated from P8)")
p10 = dict(static=(I["p10_any_bayes_err_h8"] + sum(I["p10_c_hist_0_1_2_3_4plus"][2:])) / inl,
           seg=(I["p10_seg_any_bayes_err_h0"] + sum(I["p10_seg_c_hist_0_1_2_3_4plus"][2:])) / inl,
           tgs=I["p10_seg_terminal_groupsteps"] / inl)
dmis = {"F": 0.0, "M": x128["mis"] - e_seg, "R": seeded[64]["mis"] - e_seg}
dtgs = {"F": 0.0, "M": x128["tgs"] - C["seg_tgs"] / cnl, "R": seeded[64]["tgs"] - C["seg_tgs"] / cnl}
BE10 = {}
for t, c_ in cfg.items():
    mis = p10["static"] if t == "F" else p10["seg"] + dmis[t]
    tg = p10["tgs"] + dtgs[t]
    nl_ns = (75 + (c_["slots"] - 1) * 50) * UOP * c_["real"] + mis * MISS + c_["expo"] * lat_ns * tg
    BE10[t] = ms(NL, nl_ns) + ms(LIT, 20 * UOP * c_["real"]) + ms(SHORT, LE16) + ms(B * 8, 0.017)
    print(f"  BE P10 tier {t}: mispredicts/NL {mis:.3f}, terminal group-steps/NL {tg:.3f} -> {BE10[t]:5.2f} ms (candidate static/realised/pess 2.24/3.43/6.97)")
for price, nm in ((1.77, "R4 tier M 1.77"), (WALK_REAL, "P9.3 realised 2.85")):
    lanes_lo = ms(P10_OWN_NL, price) * (1 + DRAIN_FRESH["M"])
    lanes_hi = lanes_lo * 1.31
    lo = SETUP["M"] + lanes_lo + REUSE[0] + BE10["F"]
    mid = SETUP["M"] + 0.5 * (lanes_lo + lanes_hi) + 0.5 * sum(REUSE) + BE10["M"]
    hi = SETUP["M"] + lanes_hi + REUSE[1] + BE10["R"]
    print(f"  M setup, lanes at {nm}: body lo / mid / hi {lo:6.2f} / {mid:6.2f} / {hi:6.2f}  (candidate 25.47 / 30.73 / 38.34; V6 35.28)"
          f"; saving vs 43.33 {(REPL_V6 - lo) / BAR:+.2f} / {(REPL_V6 - mid) / BAR:+.2f} / {(REPL_V6 - hi) / BAR:+.2f} bars")
for bk, bv in (("V6", V6), ("stale", STALE)):
    best = (bv - SETUP["M"] - BE10["M"] - REUSE[0]) * 1e6 / (P10_OWN_NL * (1 + DRAIN_FRESH["M"]))
    worst = (bv - SETUP["M"] - BE10["M"] - REUSE[1]) * 1e6 / (P10_OWN_NL * 1.31 * (1 + DRAIN_FRESH["M"]))
    print(f"  break-even P10 lane-step price ({bk}, M setup, BE M): {worst:.2f} (L2 search, reuse loss) .. {best:.2f} (L1 search, no loss) ns"
          f"  (candidate V6 1.28..3.59; P9.3 {WALK_REAL})")

print("\n== 5. B1 floor and B2 ceiling (reproduced) and what realised per-band handling leaves")
f0_lo = ms(B * 8 + NL * 17 + 6_850_618, 0.017) + ms(B, 0.175)
f0_hi = ms(B * 8, 0.017) + ms(SHORT, 0.52) + ms(LONG, 0.72) + ms(10_244_526 - 32 * LONG, 0.017) + ms(B, 8 * UOP * 1.6)
line("F0 branch-free floor lo / hi (candidate 0.481 / 0.985)", f0_lo, f"/ {f0_hi:.3f}")
line("predicated lane slot (one slot per group-step, P8, fresh G/NL x 62 uops), static", ms(NL, C['ideal_G'] / cnl * 62 * UOP),
     "(a forward walk cannot reach F0: its terminal events must be handled)")
for t in ("F", "M", "R"):
    room = V6 - SETUP[t] - BEc[t]
    print(f"  V6 room for lane-steps after setup {t} and corrected BE {t}: {room:6.2f} ms = {room * 1e6 / (P8_LS * (1 + DRAIN_FRESH[t])):.2f} ns/lane-step (P8)")
b2 = ms(INTERNAL, SEAL + WIRE_BAND)
nl_int = INTERNAL - INTERNAL_LIT
walk_save = ms(nl_int * C["nl_word_bytes"] / cnl, WALK_REAL)
line("B2 ceiling: 229,598 x (seal 11.68 + wiring 3.76)", b2, f"= {b2 / BAR:.2f} bar")
line(f"B2 + skipping the walks of {nl_int:,} merged non-literal bands at 2.85 ns/lane-step", b2 + walk_save, f"= {(b2 + walk_save) / BAR:.2f} bar")
