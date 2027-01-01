"""Compare probe builds, one process a sample, interleaved: `pair.py ROUNDS FILE...`.

The environment gives ARMS, T, LAY, SIDES, INNER and OUT. Paths are those of the review VM.
"""

import subprocess, json, sys, os, time, math, statistics as s, random

rounds = int(sys.argv[1])
files = sys.argv[2:]
arms = os.environ.get("ARMS", "lent-hash").split(",")
T = os.environ.get("T", "4")
lay = os.environ.get("LAY", "D,J").split(",")
sides = os.environ.get("SIDES", "stock,fix").split(",")
out = open(os.environ["OUT"], "a")
inner = int(os.environ.get("INNER", "3"))
d = {}
cpus = "0-%d" % (int(T) - 1)
for r in range(rounds):
    for f in files:
        for a in arms:
            for l in lay:
                o = sides[:]
                random.Random(r * 7 + len(f)).shuffle(o)
                if r % 2:
                    o.reverse()
                for x in o:
                    p = f"/home/user/wt/pr-{x}/target-{l}/release/inmem-probe"
                    R = [
                        json.loads(q)
                        for q in subprocess.check_output(
                            ["taskset", "-c", cpus, p, a, f"/home/user/corp/{f}", T, str(inner)],
                            text=True,
                        ).splitlines()
                    ]
                    w = min(q["wall_ms"] for q in R[1:] or R)
                    c = s.mean(q["cpu_ms"] for q in R[1:] or R)
                    m = R[-1]["rss_kb"] / 1024
                    rec = dict(
                        round=r,
                        file=f,
                        arm=a,
                        layout=l,
                        side=x,
                        T=int(T),
                        wall=w,
                        first=R[0]["wall_ms"],
                        cpu=c,
                        rss=m,
                        tag=R[0]["tag"],
                    )
                    out.write(json.dumps(rec) + "\n")
                    d.setdefault((f, a, l, x), []).append(rec)


def ci(q):
    """Geometric mean and 2.3 standard errors either side."""
    m = s.mean(q)
    h = 2.3 * s.stdev(q) / len(q) ** 0.5 if len(q) > 1 else 0
    return "%.3f [%.3f %.3f]" % (math.exp(m), math.exp(m - h), math.exp(m + h))


for f in files:
    for a in arms:
        for x in sides[1:]:
            res = []
            for l in lay:
                A, B = d[f, a, l, sides[0]], d[f, a, l, x]
                assert {q["tag"] for q in A} == {q["tag"] for q in B}
                res.append(
                    l
                    + " "
                    + ci([math.log(b["wall"] / c["wall"]) for b, c in zip(B, A)])
                    + " first "
                    + ci([math.log(b["first"] / c["first"]) for b, c in zip(B, A)])
                    + " cpu %.2f"
                    % (s.mean(q["cpu"] for q in B) / max(0.1, s.mean(q["cpu"] for q in A)))
                    + " rss %.1f->%.1f"
                    % (s.median(q["rss"] for q in A), s.median(q["rss"] for q in B))
                )
            print(f"{f:16} T{T} {a:11} {x}/{sides[0]}", " | ".join(res), flush=True)
