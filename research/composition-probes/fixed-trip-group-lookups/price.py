"""Price the census of screen/src/census.rs by CONTRACT.md's step 1 rule.

python3 price.py CENSUS.tsv GHZ corpus=ARM_A_MS ...
"""

import sys
from collections import defaultdict

LOOK, OVER = 7, 7 + 15
rows = defaultdict(list)
for line in open(sys.argv[1]):
    f = line.rstrip("\n").split("\t")
    rows[f[0].split("/")[-1].removesuffix(".dump")].append([int(x) for x in f[3:]])
ghz = float(sys.argv[2])
for arg in sys.argv[3:]:
    name, ms = arg.split("=")
    r = rows[name]
    tot = [sum(c) for c in zip(*r)]
    cycles = float(ms) * 1e6 * ghz
    x = (cycles - LOOK * tot[2]) / tot[0]
    print(f"## {name}: {len(r)} tables, {tot[0]} runs, {tot[5]} groups, {tot[1]} symbols")
    print(
        f"production lookups {tot[2]} ({tot[2] / tot[5]:.2f} a group), {tot[3] / tot[0]:.2f} tail"
        f" lookups a run, {tot[4] / tot[5]:.3f} slow a group; X = {x:.0f} cycles a run"
    )
    print("k\troot\tlookups/group\toverflow/group\tall_fixed\toracle_table\ttables_taken\tgroups_taken")
    for k in range(3):
        for b in range(3):
            i = 8 + 2 * (3 * k + b)
            # an overflow's extra lookups are already in the lookup count: add its misprediction
            fixed = [LOOK * q[i] + (OVER - LOOK) * q[i + 1] for q in r]
            prod = [LOOK * q[2] + x * q[0] for q in r]
            best = sum(min(a, c) for a, c in zip(fixed, prod))
            took = [q for a, c, q in zip(fixed, prod, r) if a < c]
            print(
                f"{k + 1}\t{b + 10}\t{tot[i] / tot[5]:.2f}\t{tot[i + 1] / tot[5]:.2f}"
                f"\t{sum(fixed) / cycles:.3f}\t{best / cycles:.3f}\t{len(took)}/{len(r)}"
                f"\t{sum(q[5] for q in took) / tot[5]:.3f}"
            )
