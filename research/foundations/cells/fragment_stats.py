import csv, sys

names = "ordinal add xor digit nonA literal inert".split()
rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(open(sys.argv[1]))]
base = [a for a in rows if a["mode"] == 0]
for i, name in enumerate(names):
    r = [a for a in rows if a["mode"] == i]
    assert len(r) == 1606
    print(
        name,
        "lost",
        sum(x["lost"] for x in r),
        "same states",
        sum(a["states"] == b["states"] for a, b in zip(base, r)),
        "same overlap",
        sum(a["k1"] == b["k1"] for a, b in zip(base, r)),
    )
    for key in "states gaps k1 k2 full_pairs full_values only_pairs shifted half halfVal".split():
        data = sorted((a[key], a["used"]) for a in r)

        def quant(j):
            k = sum(p[1] for p in data) * j
            for x, w in data:
                k -= w
                if k <= 0:
                    return x

        print(
            key,
            quant(0.5),
            quant(0.95),
            data[-1][0],
            *(sum(w for x, w in data if x <= t) for t in [16, 64, 128, 256, 512]),
        )
