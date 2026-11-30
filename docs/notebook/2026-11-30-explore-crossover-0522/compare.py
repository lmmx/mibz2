"""Compare two bench-crossover runs.jsonl files cell by cell (head/base medians)."""

import json, sys, re, statistics as st, random


def load(p):
    """Group successful rows by (arm, threads)."""
    d = {}
    for l in open(p):
        r = json.loads(l)
        if r["termination"] != "success":
            continue
        k = (r["arm"], r["threads"])
        w = len([t for t in r.get("observed_threads", "").split() if re.fullmatch(r"mibz2-\d+", t)])
        d.setdefault(k, []).append((r["wall"], r["cpu"], r["rss_kb"], w, r["cpus"]))
    return d


a = load(sys.argv[1])
b = load(sys.argv[2])
random.seed(1)


def ci(x, y):
    """Bootstrap 95% interval of median(y)/median(x)."""
    rs = []
    for _ in range(4000):
        rs.append(st.median(random.choices(y, k=len(y))) / st.median(random.choices(x, k=len(x))))
    rs.sort()
    return rs[100], rs[3899]


print("arm thr | W0 W1 | wall0 wall1 ratio [CI] | cpu ratio [CI] | rss0 rss1 | W*wall0 W*wall1")
for k in sorted(a):
    if k not in b:
        continue
    A = a[k]
    B = b[k]
    w0 = st.median([x[0] for x in A])
    w1 = st.median([x[0] for x in B])
    c0 = st.median([x[1] for x in A])
    c1 = st.median([x[1] for x in B])
    W0 = st.mode([x[3] for x in A])
    W1 = st.mode([x[3] for x in B])
    lo, hi = ci([x[0] for x in A], [x[0] for x in B])
    clo, chi = ci([x[1] for x in A], [x[1] for x in B])
    print(
        f"{k[0]:16s} {k[1]:2d} | {W0} {W1} | {w0:.4f} {w1:.4f} {w1 / w0:.3f} [{lo:.3f},{hi:.3f}] | {c1 / c0:.3f} [{clo:.3f},{chi:.3f}] | {st.median([x[2] for x in A]) // 1024} {st.median([x[2] for x in B]) // 1024} | {W0 * w0:.3f} {W1 * w1:.3f}"
    )
