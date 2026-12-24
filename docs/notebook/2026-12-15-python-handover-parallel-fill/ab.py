import subprocess, sys, json, random, statistics

S = sys.argv[1]
n = int(sys.argv[2])
cells = [
    ("wikidata.bz2", 1, 1),
    ("wikidata.bz2", 2, 1),
    ("wikidata.bz2", 4, 1),
    ("small.bz2", 1, 50),
    ("small.bz2", 4, 50),
]
res = {}


def run(arm, f, t, reps):
    o = subprocess.run(
        [f"{S}/v_{arm}/bin/python", f"{S}/one.py", f"{S}/{f}", str(t), str(reps)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split()
    return float(o[0]), float(o[1]), int(o[2])


for i in range(n):
    for f, t, reps in cells:
        order = ["base", "cand"] if i % 2 == 0 else ["cand", "base"]
        r = {a: run(a, f, t, reps) for a in order}
        res.setdefault(f"{f}/t{t}", []).append(r)
json.dump(res, open(f"{S}/ab.json", "w"))
rng = random.Random(0)


def boot(x):
    m = sorted(statistics.median(rng.choices(x, k=len(x))) for _ in range(2000))
    return m[50], m[1949]


for k, v in res.items():
    out = [k]
    for j, name in ((0, "wall"), (1, "cpu"), (2, "hwm")):
        rat = [p["cand"][j] / p["base"][j] for p in v]
        lo, hi = boot(rat)
        out.append(f"{name} {statistics.median(rat):.4f} [{lo:.4f}, {hi:.4f}]")
    out.append(
        f"hwm MiB base {statistics.median(p['base'][2] for p in v) / 1024:.0f} cand {statistics.median(p['cand'][2] for p in v) / 1024:.0f}; wall ms base {statistics.median(p['base'][0] for p in v) * 1e3:.1f} cand {statistics.median(p['cand'][0] for p in v) * 1e3:.1f}"
    )
    print(" | ".join(out))
