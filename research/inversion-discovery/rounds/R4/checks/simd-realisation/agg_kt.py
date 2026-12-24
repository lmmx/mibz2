#!/usr/bin/env python3
"""Pool ktsim.py JSON lines (check of R4 simd-realisation)."""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
S = lambda f: sum(f(r) for r in rows)
print("blocks", [r["block"] for r in rows])
nb = S(lambda r: r["bands"]["bands"]); ob = S(lambda r: r["bands"]["open_bands"])
print(f"bands {nb:,} (Open {ob:,}); all eq_open {all(r['bands']['eq_open'] for r in rows)}; cover==m {all(r['bands']['cover_eq_m'] for r in rows)}; dl==0 at serial starts {all(r['bands']['dl0_all'] for r in rows)}")
lit = S(lambda r: r["bands"]["lit"]); sh = S(lambda r: r["bands"]["short"]); lg = S(lambda r: r["bands"]["long"])
lk = S(lambda r: r["bands"]["lookups"]); ls = S(lambda r: r["bands"]["lanesteps"]); st = S(lambda r: r["bands"]["steps"])
m = S(lambda r: r["m"])
print(f"literal {lit:,} ({lit/nb:.4f}) short {sh:,} long {lg:,}; lookups {lk:,} ({lk/m:.4f} m); lane-steps {ls:,}; steps {st:,} ({st/m:.4f} m); m {m:,}")
print(f"lookups per band {lk/nb:.3f}; lane-steps per non-literal band {ls/(nb-lit):.2f}; max band w {max(r['bands']['max_w'] for r in rows)}")
fp = S(lambda r: r["fpieces"]); new = S(lambda r: r["K3"]["new"]); nmf = S(lambda r: r["K3_maxfill"]["new"])
print(f"F-pieces {fp:,}; K3 new {new:,} growth {(fp+new)/fp:.4f}; rounds {[r['K3']['rounds'] for r in rows]}; max-fill rule new {nmf:,} ({(fp+nmf)/fp:.4f})")
wh = [S(lambda r, i=i: r["window_hist"][i]) for i in range(4)]; tw = sum(wh)
print("window position over all executed steps:", wh, [round(100 * x / tw, 2) for x in wh])
rd = [S(lambda r, i=i: r["restart_dist_hist_0_1_2_3_4p"][i]) for i in range(5)]
print("restart sub-piece distance (0,1,2,3,>=4):", rd, "max", max(r["restart_dist_max"] for r in rows))
print("u16 fits all:", all(r["u16"]["fits"] for r in rows), " max orig width", max(r["u16"]["max_orig_w"] for r in rows),
      " max sub-pieces", max(r["u16"]["n_sub"] for r in rows), " max strip piece w", max(r["max_strip_piece_w"] for r in rows),
      " max LF(R) block w", max(r["max_lfr_block_w"] for r in rows))
for L in (8, 16):
    u = S(lambda r: r[f"drain{L}"]["useful"]); p = S(lambda r: r[f"drain{L}"]["paid"])
    print(f"drain W1 no seeds, {L} lanes: useful {u:,} paid {p:,} waste {p/u-1:+.4f}; per-block waste {[r[f'drain{L}']['waste'] for r in rows]}; max comp share {[r[f'drain{L}']['max_comp_share'] for r in rows]}")
for X in ("64", "256"):
    sd = S(lambda r: r["seeds"][X]["seeds"]); ok = all(r["seeds"][X]["exact"] for r in rows)
    sl = S(lambda r: r["seeds"][X]["straddle_lanesteps"]); stc = S(lambda r: r["seeds"][X]["straddle"])
    print(f"seeds X={X}: {sd:,} seeds, left-margin rule exact {ok}; straddling {stc:,}; straddle walk lane-steps {sl:,} ({sl/ls:.4f} of useful)")
c = lambda k: sum(r["control"][k] * r["bands"]["bands"] for r in rows) / nb
print(f"control per band: P(literal) {c('p_lit'):.4f} P(last in comp) {c('p_last'):.4f}; min-error 0th order lit {c('minerr_lit'):.3f} last {c('minerr_last'):.3f}; 1st-order Markov lit {c('markov_lit'):.3f} last {c('markov_last'):.3f}")
term = nb - lit
for L in (8, 16):
    pa = 1 - (1 - term / ls) ** L
    print(f"{L} lanes: P(any terminal per group-step) {pa:.3f}; terminal events per group-step {L*term/ls:.3f}; any-terminal exits per band {pa/(L*term/ls)*term/nb:.3f}")
