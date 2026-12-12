import csv, sys, collections

profiles = collections.defaultdict(list)
for r in csv.DictReader(open(sys.argv[1])):
    profiles[r["block"], r["book"]].append(r)
for mode in [
    ("width",),
    ("free",),
    ("fit",),
    ("hard",),
    ("morph",),
    ("hard", "morph", "fit"),
]:
    rows = [
        next(r for r in v if min(int(r[k]) for k in mode) <= 16)
        for v in profiles.values()
    ]
    print(
        mode,
        len(rows),
        sum(int(r["lost"]) for r in rows),
        "lowered",
        sum(r != v[0] for r, v in zip(rows, profiles.values())),
    )
x = collections.Counter()
for rr in profiles.values():
    t = next(r for r in rr if int(r["free"]) <= 16)
    x[tuple(k for k in ("fit", "hard", "morph") if int(t[k]) <= 16)] += 1
    if all(int(t[k]) > 16 for k in ("fit", "hard", "morph")):
        print(t["block"], t["book"], t["min"], t["needs"])
print(x)
