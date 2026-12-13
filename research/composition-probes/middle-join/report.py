from collections import defaultdict
from itertools import product
from pathlib import Path
from statistics import median
import sys

directory = Path(sys.argv[1])
names = ("Native", "Immediate", "Gather", "Span")
orders = ("0132", "1203", "2310", "3021")
keep = set(names[1:])
for cpu in (1, 3):
    values = defaultdict(lambda: [0]*6)
    with (directory/f"prices-{cpu}").open() as f:
        assert next(f).strip() == "block rep pos mode make after walk check"
        for block, rep, pos in product(range(431), range(8), range(4)):
            row = list(map(int, next(f).split()))
            mode = int(orders[(block+rep) % 4][pos])
            assert row[:4] == [block, rep, pos, mode]
            a, b, c, d = row[4:]
            assert min(a,b,c,d) >= 0
            target = values[mode, rep]
            for i, v in enumerate([a,b,a+b,c,d,a+b+c+d]):
                target[i] += v
        assert not f.read()
    labels = ["make", "after", "program", "walk", "check", "total"]
    print("CPU", cpu, "median ms", *labels)
    for mode,name in enumerate(names):
        print(name, *(round(median(v)*1e-6,3) for v in
                      zip(*(values[mode, r] for r in range(8)))))
    for mode in (1,2,3):
        for i in (2,3,5):
            ratios = [values[mode,r][i]/values[0,r][i] for r in range(8)]
            m = median(ratios)
            print(names[mode], "/", "Native", labels[i], "median", round(m,4),
                  "all", *(round(x,4) for x in ratios))
            if i==5 and m > 0.90:
                keep.discard(names[mode])
print("qualify", sorted(keep))
