#!/usr/bin/env python3
"""Pool bal.py JSON lines: balancing growth/rounds by K, window positions, rigid steps, table sizes."""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
P = lambda k: sum(r[k] for r in rows)
fp = P("fpieces"); m = P("m"); n = P("n")
print(f"blocks {[r['block'] for r in rows]}  n {n:,}  m {m:,}  F-pieces {fp:,} (strip {P('fpieces_strip'):,})")
for K in ("K1", "K3", "K7"):
    new = sum(r[K]["new"] for r in rows); rnd = [r[K]["rounds"] for r in rows]
    hs = sum(r[K]["heavy_splits"] for r in rows)
    print(f"{K}: new pieces {new:,} ({(fp+new)/fp:.4f}x), heavy splits {hs:,}, rounds/block {rnd} mean {sum(rnd)/len(rnd):.2f}")
cap = sum(r["K3_cap16"]["cap_splits"] for r in rows)
print(f"u16 width cap splits: {cap}; strip>65535 {P('strip_w_gt_65535')}, LF(R)>65535 {P('lfr_w_gt_65535')}")
h0 = [sum(r["interior0_hist_0_1_2_3_4_7_8_15_16p"][i] for r in rows) for i in range(7)]
print("unbalanced interior starts per strip-piece image (0,1,2,3,4-7,8-15,16+):", h0, "max", max(r["interior0_max"] for r in rows))
wh = [sum(r["sim"]["win_hist"][i] for r in rows) for i in range(10)]
tot = sum(wh)
print("balanced K3 window position on band-start steps (0..3):", wh[:4], [round(100*x/tot, 2) for x in wh[:4]], "max", max(r["sim"]["win_max"] for r in rows))
S = lambda k: sum(r["sim"][k] for r in rows)
print(f"bands {S('bands'):,} (== Open on all: {all(r['sim']['bands_eq_open'] for r in rows)}), lookups(word bytes) {S('word_bytes'):,}, steps {S('steps'):,}, "
      f"literal {S('lit'):,} short {S('short'):,} long {S('long'):,} (Open long {P('open_long'):,}), components {S('comps'):,}")
print(f"rigid steps (sub-piece image with 0 interior starts): {S('steps_rigid'):,} = {S('steps_rigid')/S('steps'):.3f} of steps")
print("table KB (16 B records, K3): ", [r["table_kb_16B_K3"] for r in rows], " 32 B:", [r["table_kb_32B_K3"] for r in rows])
nonlit = S('bands') - S('lit')
lane_steps = S('word_bytes') - S('lit')
print(f"non-literal bands {nonlit:,}; lane-steps (lookups minus literal) {lane_steps:,}; terminal per lane-step {nonlit/lane_steps:.4f}; "
      f"P(any of 8 lanes terminal) {1-(1-nonlit/lane_steps)**8:.3f}")
