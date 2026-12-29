#!/usr/bin/env python3
"""Paired, interleaved rounds of the drain harness, pinned to one core.
usage: pair.py OUT.tsv ROUNDS REPS FILE CONTROL_BIN name=BIN ...   (order rotates each round)"""
import math, random, statistics as st, subprocess, sys, time
out, rounds, reps, data, control = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5]
arms = {'control': control, 'control2': control}
arms.update(a.split('=', 1) for a in sys.argv[6:])
names = list(arms)
rows = {n: [] for n in names}
hashes = set()
with open(out, 'w') as f:
    f.write('round\tarm\trep\twall_ns\tsteps\tvisits\trecord_cyc\temit_cyc\tcrc\n')
    for r in range(rounds):
        order = names[r % len(names):] + names[:r % len(names)]
        if r % 2:
            order.reverse()
        for n in order:
            p = subprocess.run(['taskset', '-c', '2', arms[n], data, '1', reps], capture_output=True, text=True, check=True)
            best = None
            for i, line in enumerate(p.stdout.splitlines()):
                v = line.split()
                hashes.add(v[5])
                f.write('\t'.join([str(r), n, str(i)] + v) + '\n')
                v = list(map(int, v[:5]))
                best = v if best is None else [min(a, b) for a, b in zip(best, v)]
            rows[n].append(best)
assert len(hashes) == 1, hashes
rng = random.Random(1)
def ratio(n, f):
    d = [math.log(f(a) / f(b)) for a, b in zip(rows[n], rows['control'])]
    boot = sorted(st.median(rng.choices(d, k=len(d))) for _ in range(4000))
    return '%.4f [%.4f, %.4f]' % tuple(map(math.exp, (st.median(d), boot[100], boot[3899])))
print('arm\twaste\trecord\temit\trecord+emit\twall')
for n in names:
    w = rows[n][0]
    print(n, '%.3f' % (w[1] / w[2] - 1), ratio(n, lambda v: v[3]), ratio(n, lambda v: v[4]), ratio(n, lambda v: v[3] + v[4]), ratio(n, lambda v: v[0]), sep='\t')
