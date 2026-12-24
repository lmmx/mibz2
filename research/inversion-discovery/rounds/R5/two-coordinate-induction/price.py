"""R5 two-coordinate-induction: charged bodies (x1 ms, 233 blocks, par_fused) from the 8-block counts.

Scaling: per-m ratios x m_x1 = 26,567,581 (map/prices.md s1). Prices (ns, 10T unless noted), all from
map/prices.md (row cited) or principal P9/P10 measurements:
  STEP_LB   4.50  elim_step_l2_v6, L2-resident arena, excl. put        (prices s4, i9p:5019)   [optimistic]
  STEP_REAL 11.00 Open elimination stage per step, pf                    (prices s3)
  OPEN      1.33  rand_hop_mlp_open_l2 (rule open = one MLP gather)      (prices s4, i9p:4961)   [optimistic]
  RULE      0.204 12-B rule record = 12 x word_copy_chunk32_byte 0.017   (prices s4, i9p:4989)
  LEAF_LONG 9.43  long visit (> 16 B)                                    (prices s4, release-prices:43)
  COPY      0.52  word_copy_le16 per word (short leaf / repeat memcpy)   (prices s4, i9p:4975)
  CHASE     1.433 chase_or_walk per hop, pf                              (prices s3)
  TILE_LB   1.33  one interval application = one L2 MLP gather           (i9p:4961)  [CONDITIONAL allowance]
  TILE_REAL 2.84  realised exact AVX2 interval walk per lookup (VM)      (principal P9.3: 2.82-2.88)
  PIECE_LB  5.92  per induced piece record = i9 seal floor per band, 10T (prices s3 floors)  [optimistic]
  PIECE_P10 17.5  per-band control realised (VM, scalar)                 (principal P10.2: 15-20 ns)
  BYTE      0.017 per flat word byte (chunk32)                           (i9p:4989)
  SETTLE    14.50 ms fused RLE1 + CRC, pf (0.24 x 60.427)                (prices s0, s7)
  VISIT     3.38  Open's marginal visit pf (chase 1.433 + spell 1.73 + wire 0.22)   (prices s0; principal P4)
Budgets (prices s2): ThinQ+Bands -> Output 99.60 pf (inputs = thin queues Q + bands G with words, exactly the
two-coordinate object), Links -> Output 90.61, Runs -> Output 180.85 (= ThinQ+Bands + Open's pass1+arena+elim+seal
81.25 ms unchanged). Bar 8.05.
"""
import json

D = "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction/out/"
MX1 = 26_567_581
NX1 = 209_697_662
P = dict(STEP_LB=4.50, STEP_REAL=11.00, OPEN=1.33, RULE=0.204, LEAF_LONG=9.43, COPY=0.52, CHASE=1.433,
         TILE_LB=1.33, TILE_REAL=2.84, PIECE_LB=5.92, PIECE_P10=17.5, BYTE=0.017, SETTLE=14.50, VISIT=3.38)
BUD_TB, BUD_LO, BUD_RO, BAR = 99.60, 90.61, 180.85, 8.05
OPEN_CONSTR = 33.41 + 8.82 + 29.35 + 9.67
ms = lambda cnt_per_m, ns: cnt_per_m * MX1 * ns / 1e6
lines = []
pr = lambda s="": (lines.append(s), print(s))

pr("== A. Two-phase Rauzy induction (alternating G and Q), ThinQ+Bands -> Output, x1 ms pf ==")
pr("LB = steps x 4.50 + rules x 0.204 + opens x 1.33 + long leaves x 9.43 + repeats x 0.52 + residual chase W x 1.433 + settle;")
pr("     short/empty leaves charged 0 (favourable). REAL uses 11.00 ns per step (Open's own elimination stage).")
best = None
for o in ["DI", "ID", "CH4", "CH64"]:
    rows = [json.loads(l) for l in open(D + f"twophase-{o}.jsonl")]
    M = sum(r["m"] for r in rows)
    for j in (1, 3, 5):
        cp = [r["checkpoints"][j] for r in rows]
        t = lambda k: sum(c[k] for c in cp) / M
        rep = sum(c["rep"]["n"] for c in cp) / M
        steps_lb = ms(t("steps"), P["STEP_LB"])
        body = (steps_lb + ms(t("rules"), P["RULE"]) + ms(t("opens"), P["OPEN"]) + ms(t("term_long"), P["LEAF_LONG"])
                + ms(rep, P["COPY"]) + ms(t("W"), P["CHASE"]) + P["SETTLE"])
        real = body - steps_lb + ms(t("steps"), P["STEP_REAL"])
        lbl = cp[0]["K"]
        pr(f"  {o:4s} W={lbl:4s} steps {t('steps'):.4f} m: steps {steps_lb:6.1f} | LB body {body:6.1f} vs {BUD_TB} -> margin {BUD_TB - body:+7.1f} | REAL {real:6.1f}"
           f" | +Open constr {body + OPEN_CONSTR:6.1f} vs Runs->Output {BUD_RO}")
        if best is None or body < best[0]:
            best = (body, o, lbl)
pr(f"  best LB body {best[0]:.1f} ms ({best[1]} at W={best[2]}): every checkpoint fails ThinQ+Bands->Output 99.60.")
pr("  Composition alone (DI to W = m, = Open's links as an IET): 0.5489 m steps = %.1f ms at 4.50 ns vs Open's wiring 8.99 ms (x%.1f)."
   % (ms(0.5489, 4.50), ms(0.5489, 4.50) / 8.99))
pr("  Marginal law below W = m: (steps(m/4) - steps(m)) / (0.75 m) = %.3f steps per removed visit (DI); at LB step+open+rule"
   % ((1.0368 - 0.5489) / 0.75))
pr("  %.2f ns per removed visit vs <= 3.38 saved (Open's marginal visit): every further visit removed loses money."
   % ((1.0368 - 0.5489) / 0.75 * (P["STEP_LB"] + P["OPEN"] + P["RULE"])))

pr("")
pr("== B. Any stopping set S built by following itineraries (tiles), ThinQ+Bands -> Output, x1 ms pf ==")
pr("body = tiles x TILE + P_S x PIECE + |S| x (chase 1.433 + one word copy 0.52) + flat word bytes x 0.017 + settle 14.50")
rows = [json.loads(l) for l in open(D + "tiles8.jsonl")]
M = sum(r["m"] for r in rows)
N = sum(r["n"] for r in rows)
C = sum(r["C"] for r in rows) / M
names = [c["S"] for c in rows[0]["fams"]]
bestB = None
for j, nm in enumerate(names):
    cs = [r["fams"][j] for r in rows]
    S = sum(c["size"] for c in cs) / M
    Ps = sum(c["P_S"] for c in cs) / M
    tl = sum(c["tiles"] for c in cs) / M
    wb = sum(c["words_bytes_flat"] for c in cs) / N
    fixed = ms(S, P["CHASE"] + P["COPY"]) + wb * NX1 * P["BYTE"] / 1e6 + P["SETTLE"]
    lb = ms(tl, P["TILE_LB"]) + ms(Ps, P["PIECE_LB"]) + fixed
    real = ms(tl, P["TILE_REAL"]) + ms(Ps, P["PIECE_P10"]) + fixed
    pr(f"  {nm:30s} |S| {S:.3f} m tiles {tl:.3f} m P_S {Ps:.3f} m: LB {lb:6.1f}  REAL {real:6.1f}  (budget {BUD_TB}; margin LB {BUD_TB - lb:+6.1f})")
    if S < 1 and (bestB is None or lb < bestB[0]):
        bestB = (lb, nm)
pr(f"  best LB with |S| < m: {bestB[0]:.1f} ms ({bestB[1]}) > {BUD_TB}.")
pr("  Rigorous floor for |S| < m from B3 (tiles >= C - |S| + P_S, P_S >= 1): body >= TILE x (C - |S|) + 1.953 x |S| + settle;")
for tile in (P["TILE_LB"], P["TILE_REAL"]):
    lo = min(ms(C - s, tile) + ms(s, P["CHASE"] + P["COPY"]) + P["SETTLE"] for s in [x / 100 for x in range(0, 101)])
    pr(f"    at TILE = {tile}: min over |S| in [0, m] = {lo:.1f} ms (P_S, words and long leaves uncharged)")
pr("  i.e. the pure bound needs the measured P_S / widths to close at TILE_LB; at the realised TILE it closes alone only")
pr("  together with Open's visit content: see the verdict for the scoped statement.")

pr("")
pr("== C. Composed maps harvested on top of Open's paid elimination (item 3) ==")
bp = [json.loads(l) for l in open(D + "byproducts8.jsonl")]
Mb = sum(r["m"] for r in bp)
comp = sum(r["composed_rows_all"] for r in bp) / Mb
det = sum(r["det_rows"] for r in bp) / Mb
pr(f"  composed (Psi^2 strip-map) rows {comp:.4f} m -> saving ceiling with FREE composition and FREE words = {ms(comp, P['VISIT']):.2f} ms < bar {BAR}")
pr(f"  even all successor-deterministic rows ({det:.4f} m, not translations) = {ms(det, P['VISIT']):.2f} ms ceiling (needs per-row composition anyway)")

pr("")
pr("== D. Depth coordinates: doubled tour links2 = C_2 o G_2, G_2 = Psi^2 D -> I_2 = G' o G (0.1121 m pieces) ==")
save = ms(0.5, P["CHASE"] + 1.73)
i2_lo = ms(0.4777, 0.86) + ms(1.0, 0.2)
i2_hi = ms(1.0, 4.1)
gprime = ms(0.1026, P["PIECE_LB"])
g2 = ms(0.1121, P["PIECE_LB"])
g2_real = ms(0.1121, 15.0)
wire_extra = ms(0.1121 - 0.0232, 8.65)
pr(f"  saving ceiling: m/2 visits x (chase 1.433 + spell 1.73) = {save:.1f} ms (links2 replaces links: wiring itself nets 0)")
pr(f"  costs >= C_2 = I_2 order {i2_lo:.1f} (0.4777 m I->I2 conversion pieces x pass1_thin_run 0.86, i9p:5167, + m x 0.2) .. {i2_hi:.1f} (radix_pass_8b 4.1, i9p:5118)")
pr(f"        + G' = band map of LF(R) (Psi in I -> I2, 0.1026 m pieces) records at seal floor 5.92: {gprime:.1f} (its elimination uncharged)")
pr(f"        + G_2 records 0.1121 m x 5.92 = {g2:.1f} (realised per-band control 15 ns, P10.2: {g2_real:.1f})")
pr(f"        + extra wire_band 8.65 (i9p:5082) on the (0.1121 - 0.0232) m additional bands: {wire_extra:.1f}")
tot = i2_lo + gprime + g2 + wire_extra
pr(f"  = >= {tot:.1f} ms vs ceiling {save:.1f}: net <= {save - tot:+.1f} ms (G_2 records alone at the realised price {g2_real:.1f} > ceiling).")
open(D + "price.txt", "w").write("\n".join(lines) + "\n")
