import json, sys, collections, math, random

rows = []
for f in sys.argv[1:]:
    rows += [dict(json.loads(l), _f=f) for l in open(f)]


def side(a):
    exe = a.split("@")[1] if "@" in a else "cand-target"
    build = "jcc" if "jcc" in exe else "base"
    who = "base" if ("base-" in exe) else "cand"
    return build, who, a.split("@")[0]


d = collections.defaultdict(dict)
for r in rows:
    if r["corpus"] != "wikidata":
        continue
    build, who, arm = side(r["arm"])
    if arm != "mibz2-workers-lazy":
        continue
    d[(build, r["threads"], r["_f"], r["round"])][who] = r
cells = collections.defaultdict(list)
for (b, t, f, rd), v in d.items():
    if "base" in v and "cand" in v:
        cells[(b, t)].append(
            (
                v["cand"]["cpu"] / v["base"]["cpu"],
                v["cand"]["wall"] / v["base"]["wall"],
                v["cand"]["rss_kb"] / v["base"]["rss_kb"],
            )
        )


def gm(x):
    return math.exp(sum(map(math.log, x)) / len(x))


def boot(x, B=4000):
    random.seed(1)
    bs = sorted(gm([random.choice(x) for _ in x]) for _ in range(B))
    return bs[int(0.025 * B)], bs[int(0.975 * B)]


for k in sorted(cells):
    v = cells[k]
    c = [a for a, _, _ in v]
    w = [b for _, b, _ in v]
    r = [z for *_, z in v]
    print(
        k,
        "n",
        len(v),
        "cpu %.4f [%.4f,%.4f]" % (gm(c), *boot(c)),
        "wall %.4f [%.4f,%.4f]" % (gm(w), *boot(w)),
        "rss %.4f" % gm(r),
    )
