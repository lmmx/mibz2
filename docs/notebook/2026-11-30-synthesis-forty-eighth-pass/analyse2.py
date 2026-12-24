"""usage: analyse.py rows.jsonl -> paired geometric-mean ratios, 95% bootstrap CI"""

import json, math, random, sys, statistics as st

rows = [json.loads(l) for l in open(sys.argv[1])]
w = {}
for r in rows:
    w.setdefault((r["file"], r["s"]), {})[r["round"]] = r["wall"]


def ratio(a, b):
    ks = sorted(set(w[a]) & set(w[b]))
    lr = [math.log(w[a][k] / w[b][k]) for k in ks]
    rng = random.Random(1)
    bs = []
    for _ in range(4000):
        x = [rng.choice(lr) for _ in lr]
        bs.append(sum(x) / len(x))
    bs.sort()
    g = math.exp(sum(lr) / len(lr))
    return g, math.exp(bs[100]), math.exp(bs[3899])


for c in sorted(w):
    print(f"{c[0]:5} s={c[1]:2}  median {st.median(w[c].values()) * 1e3:7.1f} ms")
for a, b in [
    (("lbz", 16), ("lbzcut", 16)),
    (("lbzcut", 16), ("base", 16)),
    (("lbz", 16), ("base", 16)),
    (("alt", 16), ("base", 16)),
    (("lbz", 32), ("base", 32)),
    (("lbz", 32), ("lbz", 16)),
    (("base", 32), ("base", 16)),
]:
    g, lo, hi = ratio(a, b)
    print(f"{a[0]}{a[1]}/{b[0]}{b[1]}  {g:.3f} [{lo:.3f}, {hi:.3f}]")
