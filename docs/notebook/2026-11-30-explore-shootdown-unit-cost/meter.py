# usage: meter.py ROWS.jsonl  (descriptive, after pass 42: which meter carries wall?)
import sys, json, random, statistics as st

random.seed(3)
rows = [json.loads(l) for l in open(sys.argv[1])]
col = lambda c, e, k: [x[k] for x in rows if x["corpus"] == c and x["env"] == e]


def bd(c, a, b, k, B=2000):
    xa, xb = col(c, a, k), col(c, b, k)
    d = sorted(
        st.median(random.choices(xa, k=len(xa))) - st.median(random.choices(xb, k=len(xb)))
        for _ in range(B)
    )
    return st.median(xa) - st.median(xb), d[50], d[1949]


def per(c, a, b, num, den, B=2000):
    r = []
    for _ in range(B):
        m = lambda e, k: st.median(random.choices(col(c, e, k), k=30))
        dd = m(a, den) - m(b, den)
        if dd:
            r.append((m(a, num) - m(b, num)) * 1000 / dd)
    r.sort()
    n = len(r)
    return st.median(r), r[int(0.025 * n)], r[int(0.975 * n) - 1]


for c, a, b in [
    ("pattern", "churn", "big"),
    ("pattern", "default", "big"),
    ("text", "churn", "big"),
    ("text", "default", "big"),
]:
    print(
        c,
        a,
        "-",
        b,
        *(
            f"{k} {m:+.2f} [{lo:+.2f}, {hi:+.2f}]"
            for k in ["wall", "ipi", "vcsw"]
            for m, lo, hi in [bd(c, a, b, k)]
        ),
    )
    print(
        "   wall per vcsw us %.0f [%.0f, %.0f]" % per(c, a, b, "wall", "vcsw"),
        " cpu per vcsw us %.0f [%.0f, %.0f]" % per(c, a, b, "cpu", "vcsw"),
    )
