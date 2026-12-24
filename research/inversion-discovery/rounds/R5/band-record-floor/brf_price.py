"""R5 band-record-floor: price sheet (x1 ms, pf/10T rows).  usage: python3 brf_price.py counts8.jsonl > price.txt
Prices: map/prices.md rows (cited), R4 M0 uop allowance (A-uop), P9.3 realisation x1.6, P10.2 VM emission (pessimistic
bound only).  Counts: x1 exact where census/R2/R4/P10 give them, else 8-block pooled ratios x x1 denominators."""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
S = {}
for r in rows:
    for k, v in r.items():
        if isinstance(v, bool) or not isinstance(v, (int, float)):
            if isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
                S[k] = [a + b for a, b in zip(S.get(k, [0] * len(v)), v)]
            continue
        S[k] = S.get(k, 0) + v
nl8 = S["short"] + S["long"]

# ---- x1 counts (exact) ---------------------------------------------------------------------------------
B, LIT, SHORT, LONG = 827_858, 458_991, 262_001, 106_866          # prices.md s1; census-tour 2.3
NL = SHORT + LONG
PG, INTERNAL, INTERNAL_LIT = 598_260, 229_598, 213_994             # census-tour 2.3
LONG_BYTES, LONG_DISTINCT = 10_244_526, 6_850_618                   # R2 cut-orbit-bands
WORD_BYTES = 12_072_613                                             # P8/P9 lookups = word bytes
M = 26_567_581
P8_NL_LANE_STEPS = 11_613_622                                       # R4 simd-realisation
P10_OWN, P10_REUSED = 4_961_365, 7_111_248                          # principal P10 (incl. terminal)
P10_OWN_NL = P10_OWN - LIT                                          # literal bands own exactly 1 lookup each
# ---- prices (ns) -----------------------------------------------------------------------------------------
STORE_B = 0.017      # prices.md s0 stores floor 0.017 ns/B (= word_copy_chunk32_byte 10T, i9p:4989)
LE16 = 0.52          # word_copy_le16 10T (i9p:4975)
LE32 = 0.72          # word_copy_le32_avx2 10T (i9p:4996-5004)
MISS = 3.65          # branch_miss 10T (i9p:5146)
SEAL = 11.68         # elim_seal stage pf ns/band (prices.md s3)
SEAL_FLOOR = 5.92    # elim_seal floor 10T (i9f)
SEAL_HARD = 20 / 4.88  # i9f headroom hard floor 20 cyc/band at the 4.88 GHz implied by branch_miss
WIRE_BAND = 3.76     # wiring band_ns (provisional, prices.md s3 weights)
WIRE_BAND_ROW = 8.65 # wire_band 10T (i9p:5082)
WIRE_ROW = 0.214     # wire_row 10T (i9p:5082)
L1HOP = 1.024        # rand_hop_l1_32k 10T (i9p:4905)
CMP8, CMP32 = 0.175, 0.282   # catalogue s5 cmp8_ssse3 / cmp32_avx2 per element (1T physical i9)
UOP = 0.0513         # R4 M0: 4 fused uops/cycle at 4.88 GHz  [allowance A-uop]
REAL = 1.6           # P9.3 realised/static factor [applied to every uop count]
EMIT_VM = 5.0        # P10.2 measured: word copies + 5 record stores ~5 ns/band VM [pessimistic bound only]
BUDGET = {"stale": 39.79, "V6": 35.28}
REPLACED = {"stale": 47.84, "V6": 43.33}
BAR = 8.05
ms = lambda count, ns: count * ns / 1e6

def line(name, v, note=""):
    print(f"  {name:<72s} {v:8.3f}  {note}")

print("== Q1. Floor for constructions emitting one record per sealed band (Open's table format)")
rec_b = B * 8
slot_b = NL * 16 + NL
f0_bytes_d = ms(rec_b + slot_b + LONG_DISTINCT, STORE_B)
f0_bytes_n = ms(rec_b + slot_b + LONG_BYTES, STORE_B)
line("stores, bytes at 0.017 ns/B, LONG dedup (records 8B, slots 16B+lens, distinct LONG bytes)", f0_bytes_d)
line("stores, bytes at 0.017 ns/B, no dedup", f0_bytes_n)
f0_rows = ms(B * 8, STORE_B) + ms(SHORT, LE16) + ms(LONG, LE32) + ms(max(0, LONG_BYTES - 32 * LONG), STORE_B)
line("stores by copy rows (records bytes + inline word_copy_le16 + LONG le32 + chunk32 bytes)", f0_rows)
ctl_cat = ms(B, CMP8)
ctl_uop = ms(B, 8 * UOP)
ctl_uop_r = ms(B, 8 * UOP * REAL)
line("control: cheapest catalogue streaming row cmp8_ssse3 per band", ctl_cat)
line("control: 8 uops/band (pack 4, store 1, ptr 1, class cmov 2) static / x1.6", ctl_uop, f"/ {ctl_uop_r:.3f}")
F0_lo, F0_hi = f0_bytes_d + ctl_cat, f0_rows + ctl_uop_r
line("F0 branch-free floor (lo / hi)", F0_lo, f"/ {F0_hi:.3f}  = {F0_lo*1e6/B:.2f}-{F0_hi*1e6/B:.2f} ns/band")
exits = {"class, D order, h8 (lower bound)": S["cls_D_bayes_err_h8"] / S["bands"],
         "class, I order (seal order), h8": S["cls_I_bayes_err_h8"] / S["bands"],
         "next exact length, D order, h1 (trip-count exit)": S["w_D_all_bayes_err_h1"] / S["bands"],
         "one mispredict per band (R4 tier F, P10 1-2)": 1.0}
for k, e in exits.items():
    line(f"F1 = F0 + exit mispredicts: {k} = {e:.3f}/band", F0_lo + ms(B * e, MISS), f"/ {F0_hi + ms(B * e, MISS):.3f}")
line("serial register chain at seal hard floor 20 cyc/band", ms(B, SEAL_HARD))
line("Open seal floor 5.92 ns/band (i9f) / Open seal stage 11.68 pf", ms(B, SEAL_FLOOR), f"/ {ms(B, SEAL):.3f}")
setup = {"F": 5.88 + 2.26 + 0 + 0.13 + 0.28 + 0.31, "M": 6.82 + 3.50 + 0.84 + 0.37 + 0.28 + 0.31,
         "R": 7.73 + 5.00 + 1.68 + 4.18 + 0.28 + 0.31}
print("  room for lookups under the budget = budget - per-band floor - setup (R4 P8-SIMD setup lines, lookups free):")
for bk, bv in BUDGET.items():
    for t, sv in setup.items():
        worst = F0_hi + ms(B, MISS) + 0  # one exit per band
        print(f"    {bk:5s} tier {t}: setup {sv:5.2f}; room (F0 lo) {bv - sv - F0_lo:6.2f}; room (F0 hi + 1 exit/band) {bv - sv - worst:6.2f}")
    print(f"    {bk:5s} no setup: room {bv - F0_lo:6.2f} .. {bv - F0_hi - ms(B, MISS):6.2f}")

print("\n== Q2. Fewer records: maximal bands, tau pieces, components")
for nm, per in (("Open seal + wiring band_ns", SEAL + WIRE_BAND), ("Open seal floor + wiring band_ns", SEAL_FLOOR + WIRE_BAND),
                ("seal + wire_band row 8.65", SEAL + WIRE_BAND_ROW)):
    line(f"ceiling: {INTERNAL:,} records removed x ({nm} {per:.2f} ns)", ms(INTERNAL, per), f"= {ms(INTERNAL, per)/BAR:.2f} bar")
post = ms(B, 3 * CMP32)
line("cost: D-order post-pass merge, 3 u32 fields x cmp32_avx2 per sealed record", post)
lit_merge = ms(LIT, 4 * UOP * REAL)
line("cost: on-the-fly literal coalescing in the segment merge (4 uops x1.6 per literal)", lit_merge)
line("saving: literal records removed x wiring band_ns (consumer side only)", ms(INTERNAL_LIT, WIRE_BAND))
tau_rec = S["tau_pieces"] / S["maximal"] * PG
tau_rows = S["tau_resolve_rows"] / S["m"] * M
comp_rec = S["components"] / S["bands"] * B
comp_rows = S["comp_resolve_rows"] / S["m"] * M
line(f"tau records (8-blk ratio) {tau_rec:,.0f}: fewer than maximal by {PG - tau_rec:,.0f}; saving at seal+wire", ms(PG - tau_rec, SEAL + WIRE_BAND))
line(f"  resolution: {tau_rows:,.0f} visits x wire_row 0.214 (lowest) / x L1 hop 1.024", ms(tau_rows, WIRE_ROW), f"/ {ms(tau_rows, L1HOP):.3f}")
line(f"component records {comp_rec:,.0f}: fewer than sealed by {B - comp_rec:,.0f}; saving at seal+wire", ms(B - comp_rec, SEAL + WIRE_BAND))
line(f"  resolution: {comp_rows:,.0f} visits x wire_row / x L1 hop", ms(comp_rows, WIRE_ROW), f"/ {ms(comp_rows, L1HOP):.3f}")

print("\n== Q3. Batched branch-free band emitter BE for a K=8 forward lane walk (per terminal lane: 62 uops)")
U_NL, U_LIT, U_EMIT = 62, 10, 9
mis = {}
for w in ("p8", "p10"):
    c = S[f"{w}_c_hist_0_1_2_3_4plus"]; cs = S[f"{w}_seg_c_hist_0_1_2_3_4plus"]
    ge2, ge2s = c[2] + c[3] + c[4], cs[2] + cs[3] + cs[4]
    mis[w] = {"ideal h8": (S[f"{w}_any_bayes_err_h8"] + ge2) / nl8, "ideal h0": (S[f"{w}_any_bayes_err_h0"] + ge2) / nl8,
              "serial h8": (S[f"{w}_seg_any_bayes_err_h8"] + ge2s) / nl8, "serial h0": (S[f"{w}_seg_any_bayes_err_h0"] + ge2s) / nl8}
    print(f"  {w}: mispredicts per non-literal band (guard + loop exit at c>=2): " +
          ", ".join(f"{k} {v:.3f}" for k, v in mis[w].items()))
def be(w, case, mode):
    e = mis[w][case]
    if mode == "static":
        return ms(NL, U_NL * UOP + e * MISS) + ms(LIT, U_LIT * UOP) + ms(SHORT, LE16)
    if mode == "realised":
        return ms(NL, U_NL * UOP * REAL + e * MISS) + ms(LIT, U_LIT * UOP * REAL) + ms(SHORT, LE16)
    return ms(NL, (U_NL - U_EMIT) * UOP * REAL + EMIT_VM + e * MISS) + ms(LIT, (U_LIT - 5) * UOP * REAL + EMIT_VM)
BEv = {}
for w in ("p8", "p10"):
    for case, mode in (("ideal h8", "static"), ("serial h0", "realised"), ("serial h0", "pessimistic")):
        v = be(w, case, mode)
        BEv[(w, mode)] = v
        line(f"BE {w} {mode:11s} ({case})", v, f"= {v*1e6/B:.2f} ns/band")
print("  compare: Open seal 9.67 (11.68 ns/band); seal floor %.2f; R4 P8-SIMD per-band lines F 5.30 / M 6.47 / R 11.09" % ms(B, SEAL_FLOOR))

print("\n== Family substitution (bodies for Strips->Bands; budget stale 39.79 / V6 35.28)")
nonband = {"F": 29.85 - (1.45 + 0.83 + 3.02), "M": 40.15 - (1.45 + 1.24 + 3.78), "R": 57.41 - (4.90 + 1.66 + 4.53)}
for t, nb in nonband.items():
    vals = [nb + BEv[("p8", m)] for m in ("static", "realised", "pessimistic")]
    hs = {bk: (bv - nb) * 1e6 / B for bk, bv in BUDGET.items()}
    print(f"  P8-SIMD tier {t}: non-band {nb:6.2f}; with BE static/realised/pess {vals[0]:6.2f} / {vals[1]:6.2f} / {vals[2]:6.2f}; "
          f"per-band allowance h* stale {hs['stale']:6.2f} ns, V6 {hs['V6']:6.2f} ns")
lane_price = {"F": (1.33, 0.016), "M": (1.77, 0.052), "R": (1.99, 0.177)}
L2HOP = 3.91         # rand_hop_l2_128k 10T (i9p:4912): reuse-search probes into an old path-log entry
FULL_P = (53_228 / NL, S["p10_full_reuse"] / nl8)  # P10 x1 full-reuse share / this script's rule
p10_extra = (ms(NL, 6 * UOP * REAL) + ms(NL, 4 * UOP * REAL) + ms(NL * S["p10_reuse_nl_hist_0_1to8_9to32_33to64_65plus"][4] / nl8, MISS),
             ms(NL * FULL_P[0], MISS), ms(NL * FULL_P[1], MISS))
print("  P10 extras: start state from path log 6 uops %.2f; fixed 64-B prefix copy 4 uops %.2f; long-prefix loop exits %.2f; "
      "full-reuse refill exits %.2f-%.2f ms" % (ms(NL, 6 * UOP * REAL), ms(NL, 4 * UOP * REAL), p10_extra[0] - ms(NL, 10 * UOP * REAL), p10_extra[1], p10_extra[2]))
print("  P10-SIMD projection (INDICATIVE, not a body price: R4 setup + R4 lane-step tiers on P10 own lookups + reuse search):")
for t, (lp, dr) in lane_price.items():
    lanes = ms(P10_OWN_NL * (1 + dr), lp)
    lanes_loss = ms(P10_OWN_NL * 1.31 * (1 + dr), lp)
    reuse_lo = ms(NL, 5 * L1HOP) + ms(P10_REUSED, STORE_B) + ms(P10_OWN_NL, 0.5 * UOP) + p10_extra[0] + p10_extra[1]
    reuse_hi = ms(NL, 5 * L2HOP) + ms(P10_REUSED, STORE_B) + ms(P10_OWN_NL, 0.5 * UOP) + p10_extra[0] + p10_extra[2]
    nb_lo = setup[t] + lanes + reuse_lo
    nb_hi = setup[t] + lanes_loss + reuse_hi
    lo = nb_lo + BEv[("p10", "static")]
    mid = 0.5 * (nb_lo + nb_hi) + BEv[("p10", "realised")]
    hi = nb_hi + BEv[("p10", "pessimistic")]
    print(f"    tier {t}: setup {setup[t]:5.2f} lanes {lanes:5.2f}..{lanes_loss:5.2f} reuse+extras {reuse_lo:4.2f}..{reuse_hi:4.2f} -> "
          f"body lo/mid/hi {lo:6.2f} / {mid:6.2f} / {hi:6.2f}  (stale 39.79, V6 35.28)")
print("  break-even price per lane-step (budget - setup - BE - extras) / lane-steps; R4 tiers F 1.33 / M 1.77 / R 1.99 ns:")
for bk, bv in BUDGET.items():
    for t in ("F", "M", "R"):
        p8 = [(bv - setup[t] - BEv[("p8", m)]) * 1e6 / (P8_NL_LANE_STEPS * 1.052) for m in ("realised", "pessimistic")]
        reuse_lo = ms(NL, 5 * L1HOP) + ms(P10_REUSED, STORE_B) + ms(P10_OWN_NL, 0.5 * UOP) + p10_extra[0] + p10_extra[1]
        reuse_hi = ms(NL, 5 * L2HOP) + ms(P10_REUSED, STORE_B) + ms(P10_OWN_NL, 0.5 * UOP) + p10_extra[0] + p10_extra[2]
        p10a = (bv - setup[t] - BEv[("p10", "realised")] - reuse_lo) * 1e6 / (P10_OWN_NL * 1.052)
        p10b = (bv - setup[t] - BEv[("p10", "pessimistic")] - reuse_hi) * 1e6 / (P10_OWN_NL * 1.31 * 1.052)
        print(f"    {bk:5s} setup {t}: P8 {p8[0]:5.2f} (BE realised) / {p8[1]:5.2f} (BE pess) ns;  P10 {p10a:5.2f} (realised, L1 search) / {p10b:5.2f} (pess, L2 search, reuse loss) ns")
