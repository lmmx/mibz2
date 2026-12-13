"""Score width-deadline-execution by the frozen rule in PLAN.md. Usage: score.py DIR"""
import csv
import re
import statistics
import sys
from pathlib import Path

d = Path(sys.argv[1])
rows = [r for r in csv.DictReader(open(d / 'cost.csv')) if int(r['round']) > 0]
wall = {}
for r in rows:
    wall[(int(r['round']), r['arm'])] = int(r['wall_ns'])
rounds = sorted({k[0] for k in wall})
assert rounds == list(range(1, 13)), rounds
arms = 'DAROP'


def paired(a, b):
    return [wall[(k, a)] / wall[(k, b)] for k in rounds]


def material(a, b):
    x = paired(a, b)
    m = statistics.median(x)
    below = sum(v < 1 for v in x)
    return m, below, m < 0.90 and below >= 10


for a in arms:
    v = [wall[(k, a)] for k in rounds]
    print(f'{a} execution median ms {statistics.median(v) / 1e6:.3f} min {min(v) / 1e6:.3f} max {max(v) / 1e6:.3f}')

verdict = {}
for a in 'RA':
    m, below, saving = material(a, 'D')
    rm, rbelow, cost = material('D', a)
    verdict[a] = 'SUPPORTED' if saving else ('COST' if cost else 'UNRESOLVED')
    print(f'P {a}/D median {m:.5f}, faster {below}/12; D/{a} median {rm:.5f}, faster {rbelow}/12; {verdict[a]}')

for a, b in [('O', 'R'), ('P', 'R'), ('O', 'P'), ('R', 'A'), ('P', 'D')]:
    m, below, _ = material(a, b)
    print(f'descriptive {a}/{b} median {m:.5f}, faster {below}/12')

construct = list(csv.DictReader(open(d / 'construct.csv')))
charge = {a: [0, 0, 0, 0] for a in arms}
for r in construct:
    c = charge[r['arm']]
    c[0] += int(r['walk_wall_ns'])
    c[1] += int(r['walk_cpu_ns'])
    c[2] += int(r['group_wall_ns'])
    c[3] += int(r['group_cpu_ns'])
for a in arms:
    c = charge[a]
    print(f'{a} charged walk wall {c[0] / 1e6:.3f} cpu {c[1] / 1e6:.3f}, group wall {c[2] / 1e6:.3f} cpu {c[3] / 1e6:.3f} ms')
for a in 'RA':
    extra = (charge[a][0] + charge[a][2]) - (charge['D'][0] + charge['D'][2])
    saving = statistics.median([wall[(k, 'D')] - wall[(k, a)] for k in rounds])
    keeps = verdict[a] == 'SUPPORTED' and extra < saving
    print(f'net {a}: extra walk+group {extra / 1e6:+.3f} ms, median paired execution saving {saving / 1e6:+.3f} ms; '
          f'{"KEEPS" if keeps else "does not keep"} a supported saving')

text = (d / 'conditions.txt').read_text()
bound = {m.group(1): int(m.group(2)) for m in re.finditer(r'^(\w) meetings, four-lane sum of max bytes \d+ (\d+)', text, re.M)}
for a in 'RAOP':
    print(f'model {a}/D four-lane bound {bound[a] / bound["D"]:.5f}; measured median {statistics.median(paired(a, "D")):.5f}')
