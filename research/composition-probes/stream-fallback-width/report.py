"""report.py SAMPLES: medians, and each arm's user CPU over `spin`'s by round."""
import collections, json, statistics as s, sys
g = collections.defaultdict(lambda: collections.defaultdict(list))
for l in open(sys.argv[1]):
    r = json.loads(l)
    g[r["file"], r["arm"]][r["round"]].append(r)
for f in dict.fromkeys(k[0] for k in g):
    print(f)
    for arm in ("idle", "spin", "cap", "write", "copies", "t4"):
        rows = {n: {k: s.mean(x[k] for x in v) for k in v[0] if isinstance(v[0][k], (int, float))} for n, v in g[f, arm].items()}
        base = {n: s.mean(x["user"] for x in v) for n, v in g[f, "spin"].items()}
        ratio = [rows[n]["user"] / base[n] for n in rows]
        med = lambda k: s.median(x[k] for x in rows.values())
        print("  %-7s wall %6.1f user %6.1f sys %6.1f ms  flt %6d  vcsw %5d  user/spin %.3f (>1.2 in %d of %d)" % (
            arm, med("wall") * 1e3, med("user") * 1e3, med("sys") * 1e3, med("minflt"), med("nvcsw"),
            s.median(ratio), sum(x > 1.2 for x in ratio), len(ratio)))
