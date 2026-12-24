"""Price the group-aligned greedy parse (greedy.py output) with the same generous scheme as ceiling.py.

  python3 greedy_price.py g12.jsonl [v2.jsonl]

value  = rigid non-leader visits x v + post-break non-leader visits x (v - h)      (generous: v includes the
         long-spell weight of LZ77 phrases >= 64 B; post-break pieces still pay a link read h)
cost   = every selected phrase: one jump hop h + one detection mispredict 3.65 ns;
         every non-leader: one word copy 1.02 ns + 0.017 ns per byte
CONDITIONAL allowance: groups, parse, leaders, text positions, pre-pass scheduling all FREE.
Scaled to x1 by m (visits) and by n (bytes) of the sample.
"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
ids = {r["id"] for r in rows}
m = sum(r["m"] for r in rows)
n = sum(r["n"] for r in rows)
M_X1, N_X1 = 26_567_581, 209_697_662
P = {"pf": (39.57e6 / 10_592_326, 1.4331, 8.05), "direct": (51.04e6 / 10_592_326, 1.6051, 10.58)}
print(f"blocks {sorted(ids)}  n {n:,}  m {m:,}")
for L0 in (16, 64):
    s = {k: sum(r[f"L{L0}"][k] for r in rows) for k in ("sel_phrases", "sel_groups_multi", "leader_visits", "nonleader_n",
                                                         "nonleader_visits", "nonleader_rigid_visits", "nonleader_bytes",
                                                         "covered_bytes")}
    post = s["nonleader_visits"] - s["nonleader_rigid_visits"]
    print(f"\n>= {L0} B: selected phrases {s['sel_phrases']:,} (multi groups {s['sel_groups_multi']:,}); covered {s['covered_bytes']/n:.3f} of n;"
          f" non-leaders {s['nonleader_n']:,}, {s['nonleader_bytes']/n:.3f} of n; non-leader visits {s['nonleader_visits']/m:.4f} of m"
          f" (rigid {s['nonleader_rigid_visits']/m:.4f}); visits per non-leader {s['nonleader_visits']/max(1,s['nonleader_n']):.2f}")
    for mode, (v, h, bar) in P.items():
        value = s["nonleader_rigid_visits"] * v + post * (v - h)
        cost = s["sel_phrases"] * (h + 3.65) + s["nonleader_n"] * 1.02 + s["nonleader_bytes"] * 0.017
        net_sample = (value - cost) / 1e6
        # scale: visits by m, phrases by m as well (they scale with structure), bytes by n
        net_x1 = (value * M_X1 / m - (s["sel_phrases"] * (h + 3.65) + s["nonleader_n"] * 1.02) * M_X1 / m
                  - s["nonleader_bytes"] * 0.017 * N_X1 / n) / 1e6
        print(f"   {mode:6s}: value {value/1e6:.3f} ms - cost {cost/1e6:.3f} ms = {net_sample:+.3f} ms on the sample;"
              f" scaled x1 {net_x1:+.2f} ms vs bar {bar} -> margin {net_x1 - bar:+.2f}")
    # best case without detection and with free copies (pure visit accounting)
    v, h, bar = P["pf"]
    pure = (s["nonleader_rigid_visits"] * v + post * (v - h) - s["sel_phrases"] * h) * M_X1 / m / 1e6
    print(f"   pf, no detection, free copies: {pure:+.2f} ms x1 vs bar 8.05")
for r in rows:
    print(r["id"], "top group >=16:", r["L16"]["top_group"][:3], repr(r["L16"]["top_group"][3][:50]))
