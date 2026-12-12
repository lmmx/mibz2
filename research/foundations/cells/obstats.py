import csv, sys, collections

all = collections.defaultdict(lambda: collections.defaultdict(list))
for r in csv.DictReader(open(sys.argv[1])):
    all[int(r["mode"])][r["block"], r["book"]].append({k: int(v) for k, v in r.items()})
for mode, name in enumerate(["mask", "time", "chain", "given_raw", "depth_given_raw"]):
    g = all[mode]
    print(name, len(g))
    base = [s[0] for s in g.values()]
    print("first", max(v["hi"] for v in base), sum(v["mass"] for v in base))
    for key in ("best", "direct", "hard", "mild"):
        a = [next((v for v in s if v[key] <= 16), None) for s in g.values()]
        print(
            key,
            "miss",
            a.count(None),
            "over",
            sum(v[key] > 16 for v in base),
            "mass",
            sum(v["mass"] for v in base if v[key] <= 16),
            "lost_if",
            sum(v["lost"] if v is not None else r["mass"] for r, v in zip(base, a)),
        )
