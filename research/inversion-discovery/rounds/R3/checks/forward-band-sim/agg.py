"""Aggregate run_blocks.py outputs: exact kernel event counts by category vs the candidate's pooled ratios and x1.
usage: python3 agg.py FILE.jsonl ...  (pooled over all rows)"""
import json
import sys

rows = []
for f in sys.argv[1:]:
    rows += [json.loads(l) for l in open(f) if l.strip()]
S = lambda f: sum(f(d) for d in rows)
X_STEPS, X_OPEN, X_M, X_BANDS, X_STRIPS = 11244755, 2668970, 26567581, 827858, 755021
ok = all(d["equal_open"] and not d["replay_vs_tsv"] and d["table_ok"] and d["tour_text_eq_T"] and d["crc_ok"]
         and all(a["equal"] for a in d["alt_primaries"]) for d in rows)
print(f"blocks {len(rows)} {sorted(d['block'] for d in rows)}")
print(f"all exact (bands == Open replay, replay == block-costs, table == LF, tour == T, CRC, alt primaries): {ok}; "
      f"alt primaries {S(lambda d: len(d['alt_primaries']))}; window overflows {S(lambda d: d['lookup_overflow'])}; "
      f"rigid cycles {S(lambda d: d['rigid_cycles'])}")
m, v0, op, bands = S(lambda d: d["m"]), S(lambda d: d["v0_steps"]), S(lambda d: d["open_steps"]), S(lambda d: d["bands"])
root = S(lambda d: d["ev"]["root"]); rrem = S(lambda d: d["ev"]["rrem"]); bc = S(lambda d: d["ev"]["bcont"]); br = S(lambda d: d["ev"]["brem"])
lrc = S(lambda d: sum(d["leaf_rigid_chain"].values()))
allv = root + rrem + bc + br
cand_below = bc + lrc     # the candidate's 'events below the roots' (lookups + chain-into-R, conservative)
print(f"m {m}  bands {bands}  V0 steps {v0} ({v0/m:.4f} m)  Open steps {op}")
print(f"kernel events: root {root}  root-remainders {rrem}  below-root continuations {bc}  below-root remainders {br}  ALL {allv}")
print(f"  candidate-style 'events below roots' = continuations + chain-into-R leaves {lrc} = {cand_below}: "
      f"{cand_below/v0:.4f} of V0 steps (cand 0.2270), {cand_below/op:.4f} of Open steps (cand 0.9496)")
print(f"  all kernel events / Open steps = {allv/op:.4f} (cand 1.26x); all / bands = {allv/bands:.3f}")
print(f"  remainders below / V0 steps {br/v0:.5f} (cand 0.174M/11.24M = 0.01547); root-level remainders / bands {rrem/bands:.4f}")
for name, num in (("root (domain gaps)", root), ("root remainders", rrem), ("continuations", bc), ("remainders below", br),
                  ("candidate-style below", cand_below), ("ALL kernel events", allv)):
    print(f"  x1 {name:<24}: by V0 steps {num/v0*X_STEPS/1e6:.3f}M  by Open steps {num/op*X_OPEN/1e6:.3f}M  "
          f"by m {num/m*X_M/1e6:.3f}M  by bands {num/bands*X_BANDS/1e6:.3f}M")
lit = S(lambda d: d["lit"]); inl = S(lambda d: d["inline"]); lng = S(lambda d: d["long"])
print(f"bands lit {lit} inline {inl} long {lng}; leaves with empty stack (root ends) {S(lambda d: d['leaves_stack_empty'])}")
sp = S(lambda d: sum(d["splits"].values()))
print(f"splits (pushes) {sp}  of which root-level {S(lambda d: d['splits']['root'] + d['splits']['rrem'])}")
strips = S(lambda d: d["strips"]); rig = S(lambda d: d["rigid"]); d1 = S(lambda d: d["rigid_depth1"])
walks = S(lambda d: d["memo_walks"]); pieces = S(lambda d: d["pieces"])
print(f"strips {strips} pieces {pieces} ({pieces/strips:.4f}/strip) rigid {rig} ({rig/strips:.4f}) depth-1 rigid {d1} ({d1/rig:.4f}) "
      f"memo walks (F order) {walks} ({walks/rig:.4f}/rigid)")
fg4 = S(lambda d: d["fill_gt4"]); fx = S(lambda d: d["fill_extra_gt4"])
print(f"idx6: pieces with > 4 entries {fg4} ({fg4/pieces:.4f}); entries beyond 4 in them {fx}")
desc = S(lambda d: d["emitted_I_descents"])
print(f"emission order: D sorted on all blocks {all(d['emitted_D_sorted'] for d in rows)}; adjacent I descents {desc} of {bands - len(rows)} pairs")
hist = {}
for d in rows:
    for k, v in d["scan_hist"].items():
        h = hist.setdefault(k, [0] * 9)
        for j, x in enumerate(v):
            h[j] += x
for k, h in hist.items():
    tot = sum(h)
    print(f"  window scan {k:<10} n={tot:>7} " + " ".join(f"{j}:{x/tot*100:.2f}%" for j, x in enumerate(h) if x))
print(f"max stack {max(d['max_stack'] for d in rows)}  max word depth {max(d['max_depth'] for d in rows)}  chain max {max(d['chain_max'] for d in rows)} "
      f" chain copies > 16 B {S(lambda d: d['chain_copy_gt16'])} of {allv}")
