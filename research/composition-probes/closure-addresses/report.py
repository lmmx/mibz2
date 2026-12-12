from collections import defaultdict
from itertools import permutations, product
from pathlib import Path
from statistics import median
import sys

base = Path(sys.argv[1])
arms = ("Index", "Unit", "Wide")
metrics = ("pack", "link", "program", "walk", "delivery", "total")
keep = set(arms[1:])
for cpu in (1, 3):
    data = defaultdict(lambda: [0]*6)
    with (base / f"samples-{cpu}").open() as f:
        assert next(f).split() == "block power pass order position mode pack link walk deliver".split()
        orders = list(permutations(range(3)))
        for b, power, rep, pos in product(range(431), (1, 2), range(6), range(3)):
            row = list(map(int, next(f).split()))
            order = (rep+b) % 6
            mode = orders[order][pos]
            assert row[:6] == [b, power, rep, order, pos, mode]
            a, l, w, d = row[6:]
            assert min(a, l, w, d) >= 0
            dest = data[power, arms[mode], rep]
            for i, x in enumerate((a, l, a+l, w, d, a+l+w+d)):
                dest[i] += x
        assert not f.read()
    print("CPU", cpu, "median ms", *metrics)
    for power in (1, 2):
        for name in arms:
            cols = zip(*(data[power, name, r] for r in range(6)))
            print(power, name, *(round(median(c)*1e-6, 3) for c in cols))
        for name in arms[1:]:
            for j in [2,3,5]:
                ratios = [
                    data[power, name, r][j] / data[power, arms[0], r][j] for r in range(6)
                ]
                m = median(ratios)
                print(power, name+"/Index", metrics[j], "median", round(m,4),
                      "all", *(round(v,4) for v in ratios))
                if power == 2 and j in (3,5) and m > (0.90 if j == 3 else 1.00):
                    keep.discard(name)
print("qualify", sorted(keep))
