"""pool.py FILE.tsv: geometric mean over inputs of the paired ratio, bootstrap by round within input"""
import collections, math, random, sys

d = collections.defaultdict(dict)
for l in open(sys.argv[1]):
    b, t, name, r, arm, ms, *_ = l.split("\t")
    d[b][name, int(r), arm] = float(ms)
rng = random.Random(2)
for b, v in sorted(d.items()):
    names = sorted({k[0] for k in v})
    for arm in ("baseAA", "cand"):
        x = {n: [math.log(v[n, r, arm] / v[n, r, "base"]) for (m, r, a) in v if m == n and a == arm] for n in names}
        mean = lambda s: sum(sum(q) / len(q) for q in s) / len(names)
        bs = sorted(mean([rng.choices(q, k=len(q)) for q in x.values()]) for _ in range(4000))
        print(f"{b:8} {arm:7} {math.exp(mean(x.values())):.4f} [{math.exp(bs[100]):.4f}, {math.exp(bs[3899]):.4f}]")
