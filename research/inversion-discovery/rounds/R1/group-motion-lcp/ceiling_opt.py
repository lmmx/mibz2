"""Optimised V2 ceiling (reproduces ceiling_opt.out) from v2.jsonl (gm.py --nolaws output).

  python3 ceiling_opt.py v2.jsonl

CONDITIONAL allowance: groups, parse, leaders, leader text positions FREE. Only groups serving >= 2 phrases are
used; the pre-pass moves each leader's strand writing its bytes straight to the output (cost = the chase it
replaces, so leaders are neutral); non-leaders jump (h) + copy (1.02 + 0.017/B) from the leader's output;
non-leader post-break pieces cost one link read (h) per retained level; detection = one mispredict (3.65) per
used phrase start (non-leaders + leaders of used groups). Removed-visit value as ceiling.py (census-text E:
3.736 ns pf / 4.819 ns direct per visit).
"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
P = {"pf": (39.57e6 / 10_592_326, 1.4331, 8.05), "direct": (51.04e6 / 10_592_326, 1.6051, 10.58)}
print("Optimised V2 (CONDITIONAL allowance: groups, parse, leaders, leader text positions FREE):")
for L0 in (16, 64, 256):
    s = {k: sum(r[f"L{L0}"][k] for r in rows) for k in
         ("vis_nonleaders", "post_nonleaders", "n_nonleaders", "bytes_nonleaders", "groups", "groups_served1")}
    used_groups = s["groups"] - s["groups_served1"]
    for mode, (v, h, bar) in P.items():
        removed = s["vis_nonleaders"] * v / 1e6
        moves = s["post_nonleaders"] * h / 1e6
        jc = (s["n_nonleaders"] * (h + 1.02) + s["bytes_nonleaders"] * 0.017) / 1e6
        det = (s["n_nonleaders"] + used_groups) * 3.65 / 1e6
        net = removed - moves - jc - det
        print(f"  >= {L0:3d} B {mode:6s} : non-leaders {s['n_nonleaders']:,} ({s['bytes_nonleaders']:,} B); removed {removed:.2f}"
              f" - moves {moves:.2f} - jumps/copies {jc:.2f} - detection {det:.2f} = {net:+.2f} ms vs bar {bar} -> margin {net - bar:+.2f}")
