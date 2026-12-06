"""Score the frozen development screen (README section 4 and screen parameters)."""
import json
import statistics as st
import sys
from collections import defaultdict

rows = [json.loads(line) for line in open(sys.argv[1])]
proc = defaultdict(list)
for r in rows:
    proc[(r['pair'], r['arm'])].append(r)
pairs = sorted({p for p, _ in proc})
E = {}
for key, reps in proc.items():
    reps = sorted(reps, key=lambda r: r['replay_walk_ns'])
    med = reps[len(reps) // 2]
    E[key] = med
    assert med['replay_fallback'] == 0 and med['replay_lanes'] > 0
diffs, wall_diffs, copy = [], [], defaultdict(list)
for p in pairs:
    a, b = E[(p, 'open')], E[(p, 'residual')]
    diffs.append(a['replay_walk_ns'] - b['replay_walk_ns'])
    wall_diffs.append(a['wall_ns'] - b['wall_ns'])
    for arm, r in (('open', a), ('residual', b)):
        copy[arm].append(r['replay_edge_copy_ns'])
wins = sum(d > 0 for d in diffs)
blocks = E[(pairs[0], 'open')]['replay_lanes']
for arm in ('open', 'residual'):
    walk = [E[(p, arm)]['replay_walk_ns'] for p in pairs]
    wall = [E[(p, arm)]['wall_ns'] for p in pairs]
    print(f'{arm:9s} walk E median {st.median(walk) / 1e6:8.2f} ms (summed worker)  per block {st.median(walk) / blocks / 1e3:7.1f} us'
          f'  edge copy {st.median(copy[arm]) / 1e6:6.2f} ms  wall median {st.median(wall) / 1e6:7.2f} ms  substituted {E[(pairs[0], arm)]["substituted"]}')
g = st.median(diffs)
print(f'pairs {len(pairs)}  residual faster in {wins}/{len(pairs)}  g = median(E_A - E_B) = {g / 1e6:.2f} ms summed worker '
      f'({g / blocks / 1e3:.1f} us per block over {blocks} blocks)  wall median diff {st.median(wall_diffs) / 1e6:.2f} ms')
print('VERDICT', 'BUDGET g' if wins >= 7 and g > 0 else 'NO BUDGET')
