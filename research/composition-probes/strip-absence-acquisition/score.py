"""Apply PLAN.md's frozen rules to cost.csv (#3149 charge.cpp) and rounds.csv (this harness)."""
import csv, statistics, sys
from pathlib import Path

d = Path(sys.argv[1])
pe = {'P': [], 'E': [], 'B': []}
for r in csv.DictReader(open(d / 'cost.csv')):
    if int(r['triplet']) > 0:
        pe[r['arm']].append(int(r['wall_ns']) / 1e6)
sa = {'S': [], 'A': []}
for r in csv.DictReader(open(d / 'rounds.csv')):
    if int(r['round']) > 0:
        sa[r['arm']].append(int(r['wall_ns']) / 1e6)
m = {k: statistics.median(v) for k, v in {**pe, **sa}.items()}
for k in 'PEBSA':
    v = (pe | sa)[k]
    print(f'{k} median {m[k]:.3f} ms, n {len(v)}, min {min(v):.3f}, max {max(v):.3f}')
P, E, S, A = m['P'], m['E'], m['S'], m['A']
print(f'E/P {E / P:.5f}  (recorded #3149 .80500)')
print(f'E/S {E / S:.5f}; min E {min(pe["E"]):.3f} vs max S {max(sa["S"]):.3f}')
print(f'rule 1: E > S {E > S}: ' + ('no paid serial benefit against stock' if E > S else 'open'))
print(f'(A+E)/S {(A + E) / S:.5f}')
g = (P - E) / (A + P)
print(f'rule 2: g = (P-E)/(A+P) {g:.5f}, material {g >= 0.05}')
print(f'A/S {A / S:.5f}; P-E {P - E:.3f} ms; (P-E)/S {(P - E) / S:.5f}')
