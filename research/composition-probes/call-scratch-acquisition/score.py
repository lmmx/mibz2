"""score.py FILE.tsv...: paired ratio to base by input and build, bootstrap 95% of the geometric mean"""
import collections, math, random, sys

rows = [l.rstrip("\n").split("\t") for p in sys.argv[1:] for l in open(p)]
cell = collections.defaultdict(dict)
hashes = collections.defaultdict(set)
for b, t, name, r, arm, ms, faults, h, *_ in rows:
    cell[b, t, name][r, arm] = (float(ms), int(faults))
    hashes[name].add(h)
print("outputs equal in every run:", all(len(v) == 1 for v in hashes.values()))
rng = random.Random(1)
med = lambda v: sorted(v)[len(v) // 2]
for key in sorted(cell):
    d = cell[key]
    rs = sorted({r for r, _ in d}, key=int)
    line = f"{key[0]:8} t{key[1]:>2} {key[2]:9} n {len(rs):3} base {med([d[r, 'base'][0] for r in rs]):8.2f} ms"
    for arm in ("baseAA", "cand"):
        x = [math.log(d[r, arm][0] / d[r, "base"][0]) for r in rs]
        bs = sorted(sum(rng.choices(x, k=len(x))) / len(x) for _ in range(4000))
        line += f"  {arm} {math.exp(sum(x) / len(x)):.3f} [{math.exp(bs[100]):.3f}, {math.exp(bs[3899]):.3f}]"
    fb, fc = (med([d[r, a][1] for r in rs]) for a in ("base", "cand"))
    print(line + f"  extra faults {fb} -> {fc} ({fc / fb:.2f})")
