#!/usr/bin/env python3
"""Per-block least cycles over interleaved rounds. usage: least.py ROUNDS REPS FILE BIN_DIR arm ...
First arm is the control and runs twice a round. Prints each round-set's sum of block minima and
the ratio, with the spread of the ratio over the single rounds."""
import statistics as st, subprocess, sys
rounds, reps, data, root = int(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4]
arms = sys.argv[5:]
names = arms + [arms[0] + '#2']
got = {n: [] for n in names}; waste = {}; crcs = set()
for r in range(rounds):
    order = names[r % len(names):] + names[:r % len(names)]
    for n in order[::-1] if r % 2 else order:
        exe = f"{root}/{n.split('#')[0]}/release/examples/drain"
        lines = subprocess.run(['taskset', '-c', '2', exe, data, '1', reps], capture_output=True, text=True, check=True).stdout.splitlines()
        got[n].append(tuple(map(int, lines[-1].split()[2:])))
        v = lines[0].split(); waste[n] = int(v[1]) / int(v[2]) - 1; visits = int(v[2]); crcs.add(v[5])
assert len(crcs) == 1
print(f'{data} visits {visits} crc {crcs}\narm\twaste\trecord cyc/visit\temit cyc/visit\trecord ratio (median of rounds; least)\temit ratio\tsum ratio')
c = got[arms[0]]
for n in names:
    g = got[n]
    def q(f):
        return '%.3f; %.3f' % (st.median(f(a) / f(b) for a, b in zip(g, c)), min(map(f, g)) / min(map(f, c)))
    print(n, '%.3f' % waste[n], '%.3f' % (min(x[0] for x in g) / visits), '%.3f' % (min(x[1] for x in g) / visits), q(lambda x: x[0]), q(lambda x: x[1]), q(sum), sep='\t')
