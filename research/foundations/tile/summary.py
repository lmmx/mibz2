import sys, csv, collections

a = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(open(sys.argv[1]))]
for e in [0, 1]:
    for b in [7, 8]:
        f = [r for r in a if r["end"] == e and r["b"] == b]
        print(
            "end", e, "tile", b, "tables", len(f), "symbols", sum(r["used"] for r in f)
        )
        for key in ("exact", "delay"):
            print(key, collections.Counter(r["states"] - r[key] for r in f))
        for k in range(1, 5):
            p = "p" + str(k)
            l = "f" + str(k)
            d = "r" + str(k)
            print(
                k,
                max(r[p] for r in f),
                *[sum(r["used"] for r in f if r[x] <= 16) for x in [p, l, d]],
                "max Δ",
                max(r[l] - r[p] for r in f),
                "num unequal",
                sum(r[l] != r[p] for r in f),
            )
