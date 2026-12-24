# usage: analyse.py ROWS.jsonl
import sys, json, random, statistics as st

random.seed(1)
rows = [json.loads(l) for l in open(sys.argv[1])]


def col(c, e, k):
    return [x[k] for x in rows if x["corpus"] == c and x["env"] == e]


def bdiff(c, k, a="churn", b="big", B=2000):
    xa, xb = col(c, a, k), col(c, b, k)
    d = [
        st.median(random.choices(xa, k=len(xa))) - st.median(random.choices(xb, k=len(xb)))
        for _ in range(B)
    ]
    d.sort()
    return st.median(xa) - st.median(xb), d[int(0.025 * B)], d[int(0.975 * B) - 1]


def bk(c, B=2000):
    ca, cb, ia, ib = (
        col(c, "churn", "cpu"),
        col(c, "big", "cpu"),
        col(c, "churn", "ipi"),
        col(c, "big", "ipi"),
    )
    ks = []
    for _ in range(B):
        di = st.median(random.choices(ia, k=len(ia))) - st.median(random.choices(ib, k=len(ib)))
        dc = st.median(random.choices(ca, k=len(ca))) - st.median(random.choices(cb, k=len(cb)))
        ks.append(dc * 1000 / di if di > 0 else float("inf"))
    ks.sort()
    di = st.median(ia) - st.median(ib)
    dc = st.median(ca) - st.median(cb)
    return (dc * 1000 / di if di else float("nan")), ks[int(0.025 * B)], ks[int(0.975 * B) - 1]


for c in ["pattern", "text"]:
    print(f"== {c} (n per env: {len(col(c, 'big', 'cpu'))})")
    for e in ["churn", "default", "big"]:
        print(
            "  "
            + e.ljust(8)
            + "  ".join(
                f"{k} {st.median(col(c, e, k)):.1f}"
                for k in ["wall", "user", "sys", "cpu", "ipi", "vcsw", "minflt"]
            )
        )
    for k in ["cpu", "sys", "user", "wall", "ipi", "vcsw"]:
        m, lo, hi = bdiff(c, k)
        print(f"  churn-big {k:5s} {m:+.2f} [{lo:+.2f}, {hi:+.2f}]")
    k, lo, hi = bk(c)
    print(f"  k = dCPU/dIPI = {k:.1f} us [{lo:.1f}, {hi:.1f}]")
