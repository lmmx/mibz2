"""Charged budget for the literal-streaks mechanisms (pf 10T x1 ms = count x ns / 1e6).
Prices (map/prices.md, pins there): chase 1.433 ns/visit (s3 chase_or_walk pf; holes.py copies() 'one more
chase hop'); spelled row avoided 1.729 pf (holes.py copies(); optimistic) or 1.121 = 0.493 x 60.43 ms / m
(s3 count weights, conservative); wire_row 0.214 (i9p:5075 H); rand_hop_mlp_open_l1/l2/l3 0.67/1.33/4.45
(i9p:4954/4961/4968 H); psum_avx2 0.296/run (catalogue s5, 1T); segscan_ref 0.644/run (catalogue s5, 1T) x
1.0846 clock (i9p:5244 10T factor) = 0.70; put_inline_le16 5.55 (i9p:5033, 10T); long visit 9.43 (10T,
release-prices:43). Bar 8.05 ms; ThinQ+Bands->Output budget 99.60 ms, ThinQ+Strips->Output 147.44 (pf).
usage: price.py  (reads the *_all.jsonl TOTAL lines in this directory)"""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
def total(fn):
    for line in open(os.path.join(HERE, fn)):
        if line.startswith("TOTAL"):
            return json.loads(line[6:])
    raise SystemExit("no TOTAL in " + fn)
CH, SP_O, SP_C, WR = 1.433, 1.729, 1.121, 0.214
L1, L2, L3 = 0.67, 1.33, 4.45
PSUM, MERGE, PUT, LONGV = 0.296, 0.644 * 1.0846, 5.55, 9.43
R_RUNS, IMG_GAPS = 15141602, 1047953     # r; nonempty gaps (upper bound on image gaps), map/open-structure 1.3
BAR = 8.05
# Applicable saving per removed LITERAL row (every mechanism here keeps the removed row's byte inside a longer
# word, so only the per-row share of spelling is saved): spell_settle pf 60.43 ms = 0.24 out_bytes + 0.267
# long_spells + 0.493 m (map/prices.md s3 count weights).  Per-row share 0.493 x 60.43 / m = 1.121 ns.  The
# holes.py "spelled row avoided" 1.729 = (0.493 + 0.267) x 60.43 / m also carries the long-spell share
# 0.607 ns, which literal rows never incur, so it is NOT applicable here (it was the "optimistic" end in
# checkpoint 2).  Chase share 1.433 ns/visit scaled by the reuse factor F of dead visits' link lines
# (reuse_factor.txt: 0.910 S12, 0.887 H12; analysis model) -> optimistic F = 1, pessimistic F = 0.887.
SAVE_O, SAVE_P = CH + SP_C, 0.887 * CH + SP_C     # 2.554 .. 2.392 ns per removed row
SPELL_LONG_SHARE = 0.267 * 60.43 / 26.567581
def sav(k):
    return k * SAVE_O / 1e6, k * SAVE_P / 1e6
HOLE_OPEN, HOLE_BUDGET = 107.65, 99.60            # ThinQ+Bands->Output (map/prices.md s2)
def row(name, items, saving_o, saving_c):
    cost_o = sum(c * po for _, c, po, _ in items) / 1e6
    cost_p = sum(c * pp for _, c, _, pp in items) / 1e6
    print(f"\n== {name}")
    for lab, c, po, pp in items:
        print(f"  {lab:58s} {c:>12,d} x {po:5.2f}..{pp:5.2f} ns = {c*po/1e6:6.2f}..{c*pp/1e6:6.2f} ms")
    print(f"  added cost {cost_o:6.2f} (optimistic) .. {cost_p:6.2f} (pessimistic) ms")
    print(f"  saving     {saving_o:6.2f} ({SAVE_O:.3f} ns/row) .. {saving_c:6.2f} ({SAVE_P:.3f} ns/row) ms")
    print(f"  NET        best {saving_o - cost_o:+6.2f}  worst {saving_c - cost_p:+6.2f} ms   (bar {BAR}: {'CLEARS' if saving_o - cost_o >= BAR else 'fails'} at best)")
    print(f"  hole body  {HOLE_OPEN + cost_o - saving_o:6.2f} (best) .. {HOLE_OPEN + cost_p - saving_c:6.2f} (worst) vs ThinQ+Bands->Output budget {HOLE_BUDGET}")
    print(f"  max construction that clears the bar: {saving_o - BAR:+6.2f} ms (optimistic saving) / {saving_c - BAR:+6.2f} ms (pessimistic)")
    return dict(cost_o=round(cost_o, 2), cost_p=round(cost_p, 2), save_o=round(saving_o, 2), save_p=round(saving_c, 2),
                net_best=round(saving_o - cost_o, 2), net_worst=round(saving_c - cost_p, 2),
                body_best=round(HOLE_OPEN + cost_o - saving_o, 2), body_worst=round(HOLE_OPEN + cost_p - saving_c, 2))

out = {}
# A: exact towers (variant A, keep entry and top)
if os.path.exists(os.path.join(HERE, "towers_W2_all.jsonl")):
    t = total("towers_W2_all.jsonl")
    eff = t["towers"] - t["h_hist"][0]
    steps = t["chain_steps"] - t["h_hist"][0]
    items = [("run-start bitmap B_L, all maximal runs (psum_avx2)", R_RUNS, PSUM, PSUM),
             ("exact LF test per candidate (B_L window, L2)", t["tested_runs"], L2, L2),
             ("nxt scatter per exact link", t["exact_links"], L2, L2),
             ("chain walk per step (MLP L2 .. serial dependent l2 3.91)", steps, L2, 3.91),
             ("tower code (put_inline_le16)", eff, PUT, PUT),
             ("entry rewire: 2 random link lines per tower (L3)", 2 * eff, L3, L3),
             ("entry rewire per row (wire_row)", t["entry_rows_inline"] + t["entry_rows_long"], WR, WR),
             ("long entry visits (9.43 - 1.729)", t["entry_rows_long"], LONGV - SP_O, LONGV - SP_C)]
    out["A"] = row("A exact towers (W0=2)", items, *sav(t["rm_rows"]))
if os.path.exists(os.path.join(HERE, "hchains_W2_all.jsonl")):
    h = total("hchains_W2_all.jsonl")
    items = [("run-start bitmap B_L, all maximal runs (psum_avx2)", R_RUNS, PSUM, PSUM),
             ("LF-side test per candidate (B_L window, L2)", h["cand_runs"], L2, L2),
             ("psi-side uniform-literal merge: candidates + image gaps", h["cand_runs"] + IMG_GAPS, MERGE, MERGE),
             ("independence lookup H[R-] per H run (L2)", h["H_runs"], L2, L2),
             ("nxt scatter + chain step per exact link (2 x L2)", h["exact_links_removed"], 2 * L2, 2 * L2),
             ("chain code (put_inline_le16)", h["chains"], PUT, PUT),
             ("rewire: 2 random link lines per chain (L3)", 2 * h["chains"], L3, L3),
             ("rewire per row: read top link + write (2 x wire_row)", h["rewired_rows"], 2 * WR, 2 * WR),
             ("long chain words (9.43 - spell)", h["rewired_long"], LONGV - SP_O, LONGV - SP_C)]
    out["H"] = row("H uniform-run chains (W0=2)", items, *sav(h["rm_rows"]))
for W in (2, 4, 6):
    fn = f"skipwire2_W{W}_all.jsonl"
    if not os.path.exists(os.path.join(HERE, fn)):
        continue
    s = total(fn)
    items = [("per-byte candidate record in Pass 1 (psum .. pass1_thin_run 0.86)", s["cand_runs"], PSUM, 0.86),
             ("merge candidates + image gaps -> literal flag, successor slot", s["cand_runs"] + IMG_GAPS, MERGE, MERGE),
             ("per run event: successor Q line (L2 .. L3)", s["run_events"], L2, L3),
             ("per run event: composite code lookup (L1 .. L2)", s["run_events"], L1, L2),
             ("per J row: second queue read + compose (wire_row)", s["j_rows"], WR, WR),
             ("composite code allocation (put_inline_le16)", s["comp_words"], PUT, PUT)]
    out[f"S{W}"] = row(f"skip-wiring K=2 (W0={W})", items, *sav(s["dead"]))

# skip-wiring K=2, sequential J_side pre-pass (skipwire3: x literal), the cheapest realisation found
STRIPS, LIT_ROWS = 755021, 21672913
for W in (2, 3, 4, 6):
    fn = f"skipwire3_W{W}_all.jsonl"
    if not os.path.exists(os.path.join(HERE, fn)):
        continue
    s = total(fn)
    k2 = os.path.join(HERE, f"skipwire4_K2_W{W}_all.jsonl")
    if os.path.exists(k2):   # composite codes must exist for every WRITTEN entry (skipwire4 counts them)
        s["comp_words"] = total(os.path.basename(k2))["comp2"]
    items = [("Pass-1 candidate record (psum 0.296 .. pass1_thin_run 0.86)", s["cand_runs"], PSUM, 0.86),
             ("merge candidates + strips in F order (segscan 0.70)", s["cand_runs"] + STRIPS, MERGE, MERGE),
             ("pre-pass per run: J_side stream setup (psum..pass1) + code (L1..L2)", s["pre_runs"], PSUM + L1, 0.86 + L2),
             ("pre-pass per row: Q sweep 2 B + J_side write 4 B (0.006..0.06 ns/B)", s["pre_rows"], 0.036, 0.36),
             ("wiring per literal-band row: valid bit test .. J_side read", LIT_ROWS, 0.02, 0.24),
             ("wiring per J row: select + write (wire_row/2 .. wire_row)", s["j_rows"], WR / 2, WR),
             ("composite code allocation (put_inline_le16)", s["comp_words"], PUT, PUT)]
    items.append(("validity bitmap: clear m bits + set per pre-row (0.006/8 .. put_byte 0.095)", s["pre_rows"], 0.006 / 8, 0.095))
    items.append(("validity bitmap clear, m bits = m/8 B (0.006 .. 0.06 ns/B)", 26567581 // 8, 0.006, 0.06))
    out[f"Q{W}"] = row(f"skip-wiring K=2, sequential pre-pass (W0={W}, x literal)", items, *sav(s["dead"]))
    out[f"Q{W}"]["dead"] = s["dead"]
# K=3: a second sequential composition round (skipwire4 K=3); increments over the W0=2 K=2 sequential design
if os.path.exists(os.path.join(HERE, "skipwire4_K3_W2_all.jsonl")) and "Q2" in out:
    k3 = total("skipwire4_K3_W2_all.jsonl"); s3 = total("skipwire3_W2_all.jsonl")
    items = [("K=2 sequential design (Q2 items, optimistic..pessimistic)", 1, out["Q2"]["cost_o"] * 1e6, out["Q2"]["cost_p"] * 1e6),
             ("round 2 per run: stream setup + 3-byte code (psum+L1 .. pass1+L2)", k3["pre_runs"], PSUM + L1, 0.86 + L2),
             ("round 2 per row: J1 forward read 4 B + J2 write 4 B (0.006..0.06 ns/B)", k3["pre_rows"], 0.048, 0.48),
             ("wiring: J2 stream read per literal-band row", LIT_ROWS, 0.02, 0.24),
             ("wiring per J2 row: select (wire_row/2 .. wire_row)", k3["j2_rows"], WR / 2, WR),
             ("3-byte composite code allocation (put_inline_le16)", k3["comp3"], PUT, PUT)]
    out["K3"] = row("skip-wiring K=3 (two sequential rounds, W0=2)", items, *sav(k3["dead"]))
    print(f"  code space: {k3['code_over']} of 233 blocks overflow 2^(31-bits) (worst use {k3['worst_code_use']})")
print(f"\nlong-spell share excluded from the per-row saving: {SPELL_LONG_SHARE:.3f} ns/row")
lit = 21672913; w2lit = 12099848
print(f"family ceiling, every literal visit removed at zero cost: {lit * SAVE_O / 1e6:.2f} .. {lit * SAVE_P / 1e6:.2f} ms (10 GB/s needs 69.74)")
print(f"run-amortised ceiling, literal visits in w>=2 thin runs: {w2lit * SAVE_O / 1e6:.2f} .. {w2lit * SAVE_P / 1e6:.2f} ms")
json.dump(out, open(os.path.join(HERE, "price_out.json"), "w"), indent=1)
