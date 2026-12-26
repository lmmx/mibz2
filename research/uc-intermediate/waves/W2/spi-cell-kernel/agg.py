"""Pool the check JSONL (counts) over a split; scale to x1 by r (TRAIN r x1 = 15.55 M: r_train x 2.0371)."""
import json, sys
f = sys.argv[1]
L = [json.loads(l) for l in open(f)]
S = 26567581 / 13042101   # W1 x1 scaling (Open visits x1 / TRAIN visits)
r = sum(d['r'] for d in L); V = sum(d['V'] for d in L); n = sum(d['n'] for d in L)
def tot(k, s='ii'): return sum(d[s][k] for d in L)
ev = tot('ev_nonfinal') + tot('ev_final')
print(f"{f}: blocks {len(L)}  exact ii {sum(d['ii_exact'] for d in L)} iii {sum(d['iii_exact'] for d in L)}")
print(f"  n {n}  r {r} ({r/len(L):.0f}/blk)  V {V} ({V/len(L):.0f}/blk)  V/n {V/n:.4f}")
for k in ['init','ev_nonfinal','ev_final','pushes','skip','skip_windows','slow','nodes','copies','copy_bytes','relocs','rounds','drains','words','word_bytes','pieces']:
    t = tot(k)
    print(f"  {k:14s} {t:>12d}  /r {t/r:7.4f}  /blk {t/len(L):10.1f}  x1(M, TRAIN only) {t*S/1e6 if 'x1' in f else 0:8.3f}")
print(f"  events (cells) {ev}  /r {ev/r:.4f}  pieces merged ii {sum(d['ii_merged'] for d in L)}")
print(f"  max inflight cells (ii) max {max(d['ii']['max_inflight'] for d in L)}  arena max {max(d['ii']['arena'] for d in L)} mean {tot('arena')/len(L):.0f}")
print(f"  iii max stack cells {max(d['iii']['max_cells'] for d in L)}  maxdepth {max(d['iii']['maxdepth'] for d in L)}  stack_moves/r {tot('stack_moves','iii')/r:.4f}")
