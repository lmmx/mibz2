"""Cold re-read of two CI Benchmark logs: per-cell paired ratios as ab computes them
(geometric mean of per-round wall ratios, Student-t 95% interval on logs)."""

import re, sys, math, collections, json

T = [
    12.706,
    4.303,
    3.182,
    2.776,
    2.571,
    2.447,
    2.365,
    2.306,
    2.262,
    2.228,
    2.201,
    2.179,
    2.160,
    2.145,
    2.131,
]
ROW = re.compile(
    r"(?:^|Z )r(\d+) (\w+)\s+t=(\d+) (\S+)\s+wall\s+([\d.]+) cpu\s+([\d.]+) rss\s+(\d+)MB"
)


def load(path):
    d = collections.defaultdict(dict)
    for line in open(path):
        m = ROW.search(line)
        if not m:
            continue
        r, c, t, arm, w, cpu, rss = m.groups()
        if "workers-lazy" in arm:
            continue
        d[(c, int(t), arm)][int(r)] = (float(w), float(cpu), int(rss))
    return d


def ci(xs):
    l = [math.log(x) for x in xs]
    n = len(l)
    m = sum(l) / n
    sd = math.sqrt(sum((x - m) ** 2 for x in l) / (n - 1))
    h = T[n - 2] * sd / math.sqrt(n)
    return math.exp(m), math.exp(m - h), math.exp(m + h)


def pair(d, a, b, k=0):
    out = {}
    for c, t, arm in sorted(d):
        if arm != a:
            continue
        A, B = d[(c, t, a)], d.get((c, t, b), {})
        rs = [A[r][k] / B[r][k] for r in A if r in B and B[r][k] > 0]
        if len(rs) >= 3:
            out[(c, t)] = ci(rs)
    return out


def miss(v):
    return v[1] > 1 and v[0] > 1.02


sw, pl = load(sys.argv[1]), load(sys.argv[2])
res = {
    "switch R/O": pair(sw, "mibz2", "mibz2-rle-old"),
    "switch R/B": pair(sw, "mibz2", "mibz2@base/ab"),
    "switch O/B (placebo)": pair(sw, "mibz2-rle-old", "mibz2@base/ab"),
    "placebo H/B": pair(pl, "mibz2", "mibz2@base/ab"),
}
cells = sorted(set().union(*[set(v) for v in res.values()]))
print("cell".ljust(14) + "".join(k.rjust(26) for k in res))
for cell in cells:
    print(
        f"{cell[0]}/{cell[1]}".ljust(14)
        + "".join(
            (
                ("{:.3f} [{:.3f},{:.3f}]".format(*v[cell]) + ("*" if miss(v[cell]) else " "))
                if cell in v
                else "-"
            ).rjust(26)
            for v in res.values()
        )
    )
print()
for k, v in res.items():
    sec = {c: x for c, x in v.items() if c[0] not in ("text", "wikidata")}
    print(
        f"{k}: {sum(miss(x) for x in v.values())}/{len(v)} cells miss (2% bar); secondary {sum(miss(x) for x in sec.values())}/{len(sec)}; "
        f"slower-beyond-noise {sum(x[1] > 1 for x in v.values())}, faster-beyond-noise {sum(x[2] < 1 for x in v.values())}"
    )
# between-binary layout spread: two layout-only arms, same cells
a, b = res["switch O/B (placebo)"], res["placebo H/B"]
common = [c for c in a if c in b]
la = [math.log(a[c][0]) for c in common]
lb = [math.log(b[c][0]) for c in common]


def sd(x):
    m = sum(x) / len(x)
    return math.sqrt(sum((y - m) ** 2 for y in x) / (len(x) - 1))


print(
    f"\nlayout-only arms over {len(common)} cells: sd(log point) switch-O/B {sd(la):.4f}, placebo-H/B {sd(lb):.4f}; "
    f"pooled RMS of point ratio |log| {math.sqrt(sum(x * x for x in la + lb) / len(la + lb)):.4f}"
)
hw = [math.log(v[2] / v[0]) for v in list(a.values()) + list(b.values())]
print(f"mean within-run half-width (log) of the same arms: {sum(hw) / len(hw):.4f}")
diff = [x - y for x, y in zip(la, lb)]
print(
    f"same cell, two placebo builds: sd(log diff)/sqrt2 = {sd(diff) / math.sqrt(2):.4f}; corr {sum((x - sum(la) / len(la)) * (y - sum(lb) / len(lb)) for x, y in zip(la, lb)) / ((len(la) - 1) * sd(la) * sd(lb)):+.2f}"
)
# quantisation: smallest median wall in each cell
print(
    "\nsmallest logged walls (3-decimal quantisation):",
    sorted(
        {
            (c, t): min(w for w, _, _ in sw[(c, t, "mibz2")].values())
            for (c, t, arm) in sw
            if arm == "mibz2"
        }.items(),
        key=lambda x: x[1],
    )[:4],
)
json.dump(
    {k: {f"{c}/{t}": v for (c, t), v in r.items()} for k, r in res.items()},
    open(sys.argv[3], "w"),
    indent=1,
)
