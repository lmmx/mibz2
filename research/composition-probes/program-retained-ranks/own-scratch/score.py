"""README.md's rule over saved logs: score.py LOG... | score.py --self-test"""
import json, math, random, statistics as st, sys

CPU, CELL, LIMIT = "EPYC 9V45", ("random", 2), 1.05
PAIRS = (("head", "base"), ("fix", "base"), ("fix", "head"))


def ratio(rows, key, a, b):
    q = [math.log(x / y) for r in rows for x, y in zip(r[key][a], r[key][b], strict=True)]
    m, e = st.mean(q), 1.96 * st.stdev(q) / math.sqrt(len(q))
    return math.exp(m - e), math.exp(m), math.exp(m + e)


def judge(jobs):
    """jobs: one list of rows a log. (verdict, lines)"""
    jobs = [[r for r in j if CPU in r["cpu"]] for j in jobs]
    jobs = [j for j in jobs if j]
    if not jobs:
        return "UNRESOLVED", [f"no {CPU}"]
    lines, pooled = [], {}
    for cell in dict.fromkeys((r["corpus"], r["threads"]) for j in jobs for r in j):
        rows = [[r for r in j if (r["corpus"], r["threads"]) == cell] for j in jobs]
        for a, b in PAIRS:
            pooled[cell, a, b] = p = ratio(sum(rows, []), "wall", a, b)
            each = "; ".join("{1:.3f} [{0:.3f}, {2:.3f}]".format(*ratio(j, "wall", a, b)) for j in rows)
            c = ratio(sum(rows, []), "used", a, b)
            lines.append("{} {}T {}/{} {:.4f} [{:.4f}, {:.4f}], CPU {:.4f} | by job: {}".format(*cell, a, b, p[1], p[0], p[2], c[1], each))
        lo, mid, _ = pooled[cell, "fix", "base"]
        if cell != CELL and lo > 1:
            lines.append("{} {}T: the fix loses to the base{}".format(*cell, ", OVER THE LIMIT" if mid > LIMIT else ""))
    head, fix, gain = (pooled[CELL, a, b] for a, b in PAIRS)
    each = [ratio([r for r in j if (r["corpus"], r["threads"]) == CELL], "wall", "fix", "base") for j in jobs]
    if max(e[0] for e in each) > min(e[2] for e in each):
        return "UNRESOLVED", [*lines, "the jobs disagree"]
    if head[0] <= 1:
        return "NOT REPRODUCED", lines
    if gain[2] < 1 and fix[2] < LIMIT:
        return "FIXED", lines
    if fix[0] > 1 and (fix[1] > LIMIT or gain[2] >= 1):
        return "NOT FIXED", lines
    return "UNRESOLVED", lines


def self_test():
    def job(head, fix, cpu="AMD EPYC 9V45 96-Core Processor", noise=0.02, seed=1, records=1.0):
        g = random.Random(seed)
        t = lambda x: [x * math.exp(g.gauss(0, noise)) for _ in range(200)]  # noqa: E731
        w = lambda h, f: {"base": t(1), "head": t(h), "fix": t(f)}  # noqa: E731
        return [dict(cpu=cpu, corpus=c, threads=n, wall=w(*x), used=w(*x)) for c, n, x in (("random", 2, (head, fix)), ("records", 1, (1, records)))]

    cases = [
        ([job(1.07, 1.00)], "FIXED"), ([job(1.07, 1.02)], "FIXED"), ([job(1.07, 1.07)], "NOT FIXED"), ([job(1.09, 1.06)], "NOT FIXED"),
        ([job(1.02, 1.02)], "NOT FIXED"), ([job(1.00, 1.00)], "NOT REPRODUCED"), ([job(1.07, 1.045, noise=0.15)], "UNRESOLVED"),
        ([job(1.07, 1.00, cpu="AMD EPYC 7763")], "UNRESOLVED"), ([job(1.07, 1.00), job(1.07, 1.07, seed=2)], "UNRESOLVED"),
        ([job(1.07, 1.00), job(1.00, 1.09, cpu="AMD EPYC 9V74", seed=3)], "FIXED"),
    ]
    for i, (jobs, want) in enumerate(cases):
        got = judge(jobs)
        assert got[0] == want, (i, want, got)
    assert any("OVER THE LIMIT" in x for x in judge([job(1.07, 1.0, records=1.08)])[1])
    print(f"score.py: the rule holds on {len(cases) + 1} made-up runs")


if sys.argv[1:] == ["--self-test"]:
    self_test()
else:
    logs = [[json.loads(l.split("ROWS ", 1)[1]) for l in open(f) if "ROWS {" in l] for f in sys.argv[1:]]
    verdict, lines = judge(logs)
    print(*lines, f"VERDICT {verdict}", sep="\n")
