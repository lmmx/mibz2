#!/usr/bin/env python3
"""python3 summarise.py results/vm-timing.jsonl: per (build, corpus, threads, consumer, arm) the
median over rounds of the median repeat call; ratios paired within a round, median over rounds."""
import json, statistics, sys
from collections import defaultdict
per = defaultdict(list)
for line in open(sys.argv[1]):
    r = json.loads(line)
    if r["call"] == 0:
        continue
    assert r["ok"], r
    per[(r["build"], r["file"], r["threads"], r["consumer"], r["armw"], r["round"])].append(r)
cells = defaultdict(dict)
for (b, f, t, c, a, rnd), rs in per.items():
    med = lambda k: statistics.median(k(x) for x in rs)
    dr = lambda x: x["by_owner"] + x["by_other"] + x["by_caller"]
    cells[(b, f, t, c, a)][rnd] = dict(wall=med(lambda x: x["wall_ms"]), cpu=med(lambda x: x["user_ms"] + x["sys_ms"]),
        flt=med(lambda x: x["minflt"]), owner=med(lambda x: x["by_owner"] / dr(x) if dr(x) else 0))
def cell(k, m): return statistics.median(d[m] for d in cells[k].values())
def ratio(k1, k2, m="wall"):
    return statistics.median(cells[k1][r][m] / cells[k2][r][m] for r in cells[k1] if r in cells[k2])
keys = sorted({k[:4] for k in cells})
arms = ["base", "lent", "res:2", "res:4", "res:0"]
print("| build | corpus | T | consumer | base ms | res:2 ms | res:2/base | lent/base | res:4/base | res:0/base | res:2/lent | CPU res:2/base | faults base / res:2 | owner share |")
print("|---|---|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|---|--:|")
worst = []
for (b, f, t, c) in keys:
    k = lambda a: (b, f, t, c, a)
    r2 = ratio(k("res:2"), k("base"))
    worst.append((r2, b, f, t, c))
    print(f"| {b} | {f.split('.')[0]} | {t} | {c} | {cell(k('base'),'wall'):.0f} | {cell(k('res:2'),'wall'):.0f} | **{r2:.3f}** | {ratio(k('lent'),k('base')):.3f} | {ratio(k('res:4'),k('base')):.3f} | {ratio(k('res:0'),k('base')):.3f} | {ratio(k('res:2'),k('lent')):.3f} | {ratio(k('res:2'),k('base'),'cpu'):.3f} | {cell(k('base'),'flt'):.0f} / {cell(k('res:2'),'flt'):.0f} | {cell(k('res:2'),'owner'):.2f} |")
kill = [w for w in worst if w[3] in (1, 4) and w[0] > 1.085]
print()
print("Early-kill rule (VM: resident slower than decode-then-consume by more than 8.5% at 1 or 4 workers): " + ("KILL " + str(kill) if kill else "not met"))
