import csv, sys
from collections import defaultdict, Counter

table = defaultdict(lambda: defaultdict(list))
for row in csv.DictReader(open(sys.argv[1])):
    r = {k: int(x) for k, x in row.items()}
    table[r["b"], r["ctx"]][r["block"], r["book"]].append(r)
for t, v in sorted(table.items()):
    print(t, len(v))
    for mode in ("col", "depth", "anti", "any", "lane", "full", "uniq", "free"):
        a = [next((r for r in s if r[mode] <= 16), None) for s in v.values()]
        if None in a:
            print(mode, "missing", a.count(None))
            continue
        print(
            mode,
            sum(r["lost"] for r in a),
            max(r["slots"] for r in a),
            max(r["h"] for r in a),
            dict(sorted(Counter(r["h"] for r in a).items())),
        )
    base = [next(r for r in s if r["col"] <= 16) for s in v.values()]
    print(
        "excess",
        *(
            f"{k}={sum(r[k] > 16 for r in base)}/{max(r[k] for r in base)}"
            for k in ("depth", "anti", "any", "free", "lane")
        ),
    )
