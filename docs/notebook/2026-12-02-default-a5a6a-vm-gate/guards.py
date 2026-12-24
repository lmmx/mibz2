import json, sys, collections, math, random

rows = [json.loads(l) for l in open(sys.argv[1])]


def armkey(a):
    return ("base" if "@" in a else "cand", a.split("@")[0])


d = collections.defaultdict(dict)
bad = 0
hashes = collections.defaultdict(set)
for r in rows:
    if r.get("err"):
        bad += 1
    side, arm = armkey(r["arm"])
    d[(r["corpus"], r["threads"], arm, r["round"])][side] = r
    hashes[r["corpus"]].add(r.get("sha256") or r.get("hash"))
print("errors", bad, "distinct output hashes per corpus", {k: len(v) for k, v in hashes.items()})
cells = collections.defaultdict(list)
for (c, t, arm, rd), v in d.items():
    if "base" in v and "cand" in v:
        cells[(c, t, arm)].append(
            (
                v["cand"]["wall"] / v["base"]["wall"],
                v["cand"]["cpu"] / v["base"]["cpu"],
                v["cand"]["rss_kb"] / v["base"]["rss_kb"],
            )
        )


def gm(x):
    return math.exp(sum(map(math.log, x)) / len(x))


def boot(x, B=4000):
    random.seed(1)
    bs = sorted(gm([random.choice(x) for _ in x]) for _ in range(B))
    return bs[int(0.025 * B)], bs[int(0.975 * B)]


print(f"{'corpus':10} t {'arm':20} n  wall_gm [ci]            cpu_gm [ci]             rss_gm")
for k in sorted(cells):
    v = cells[k]
    w = [a for a, _, _ in v]
    c = [b for _, b, _ in v]
    r = [z for *_, z in v]
    wl, wh = boot(w)
    cl, ch = boot(c)
    print(
        f"{k[0]:10} {k[1]} {k[2]:20} {len(v):2} {gm(w):.4f} [{wl:.4f},{wh:.4f}]  {gm(c):.4f} [{cl:.4f},{ch:.4f}]  {gm(r):.4f}"
    )
