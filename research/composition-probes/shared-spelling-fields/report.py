"""Apply the frozen screen. Durations are elapsed nanoseconds on a single VM CPU."""
import itertools
from pathlib import Path
from statistics import median
import sys


def lines(path):
    return [list(map(int, line.split())) for line in path.read_text().splitlines()[1:]]


def shape(root):
    data = lines(root / "shape.txt")
    assert [(r[0], r[1]) for r in data] == list(itertools.product(range(431), range(13, 20)))
    print("s   bad blocks   bad banks   worst bank  descriptors")
    ok = []
    for s in range(13, 20):
        rows = [r for r in data if r[1] == s]
        failures = sum(r[6] > 0 for r in rows)
        print(s, failures, sum(r[6] for r in rows), max(r[5] for r in rows),
              sum(r[4] for r in rows))
        if s <= 16 and not failures:
            ok.append(s)
    assert max(ok) == 16
    rows = [r for r in data if r[1] == max(ok)]
    assert sum(r[2] for r in rows) == 71819967
    print("visits, same-line count, descriptors, Stride and Group spelling lines, last used +1")
    for name, fn in (("sum", sum), ("max", max)):
        print(name, *(fn(r[j] for r in rows) for j in [2, 3, 4, 7, 8, 9, 10]))
    links = sum((r[2]+15)//16 for r in rows)
    print("link lines", links, "physical lines touched in the final tables",
          sum(r[3] for r in rows), *(links + sum(r[j] for r in rows) for j in (7, 8)))


def profile(root, cpu):
    ps = list(itertools.permutations(range(3)))
    data = lines(root / f"prices-{cpu}")
    combos = list(itertools.product(range(431), (1, 2), range(6), range(3)))
    assert len(combos) == len(data)
    totals = {}
    for row, (i, power, run, pos) in zip(data, combos, strict=True):
        order = (i + run) % 6
        arm = ps[order][pos]
        assert row[:6] == [i, power, run, order, pos, arm]
        a, b, c, d = row[6:]
        assert min(a, b, c, d) >= 0
        v = totals.setdefault((power, arm, run), [0] * 6)
        for j, cost in enumerate([a, b, a+b, c, d, a+b+c+d]):
            v[j] += cost

    print("CPU", cpu, "median elapsed ms in assignment, linking, programming, walk, deliver, total")
    pairs = {}
    for p in (1, 2):
        for arm, name in enumerate(("Line", "Stride", "Group")):
            print(p, name, *(round(median(totals[p, arm, i][j] for i in range(6))/1e6, 3)
                             for j in range(6)))
        for j, stage in ((2, "program"), (3, "walk"), (5, "total")):
            for a, b, label in [(1, 0, "Stride/Line"), (2, 0, "Group/Line"),
                                (1, 2, "Stride/Group")]:
                values = [totals[p, a, i][j] / totals[p, b, i][j] for i in range(6)]
                print(p, label, stage, "median", round(median(values), 4),
                      "all", *(round(x, 4) for x in values))
                pairs[p, stage, a, b] = median(values)
                pairs[p, stage, b, a] = median(1/x for x in values)
    return pairs


def run(root):
    shape(root)
    results = [profile(root, cpu) for cpu in (1, 3)]
    keep = all(r[2, "program", 1, 0] <= 0.90 and r[2, "total", 1, 0] <= 1.00
               for r in results)
    print("P2", "continue Stride" if keep else "stop Stride")
    winners = [f"{stage} {a}/{b}" for stage in ("program", "walk")
               for a, b in [(1, 2), (2, 1)] if all(r[2, stage, a, b] >= 1.1 for r in results)]
    print("P2 same names, costlier at 1.10 or more on both CPUs", winners or "none")


if __name__ == "__main__":
    run(Path(sys.argv[1]))
