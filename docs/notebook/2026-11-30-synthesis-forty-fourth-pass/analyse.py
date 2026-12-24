# Cross-count W and wall ratios from the 0518/0519/0520 recalibration bundles (pinned family).
# Usage: python3 analyse.py <extracted run dir>... (each holding pinned.jsonl and pin.txt).
# W = sum of the mibz2-N worker threads' thread_cpu (10 ms ticks); S = mibz2-scan.
# Ratios are of medians across the two cells' 12 rounds; 4000-resample bootstrap, the cells resampled independently
# (each count is its own ab run, so rounds do not pair across counts).
import json, sys, random, statistics as st, re
from collections import defaultdict


def W(r):
    d = dict(kv.split("=") for kv in r["thread_cpu"].split())
    w = sum(float(v) for k, v in d.items() if re.fullmatch(r"mibz2-\d+", k))
    return w, float(d.get("mibz2-scan", 0)), float(d.get("main", 0)) + float(d.get("mibz2-read", 0))


def load(p):
    c = defaultdict(list)
    for l in open(p):
        r = json.loads(l)
        if r.get("termination") != "success":
            continue
        w, s, rd = W(r)
        c[(r["corpus"], r["threads"], r["arm"])].append((r["round"], w, s, rd, r["wall"]))
    return c


def boot(a, b, n=4000, seed=1):
    rnd = random.Random(seed)
    m = st.median(a) / st.median(b)
    xs = []
    for _ in range(n):
        xs.append(st.median(rnd.choices(a, k=len(a))) / st.median(rnd.choices(b, k=len(b))))
    xs.sort()
    return m, xs[int(0.025 * n)], xs[int(0.975 * n)]


for p in sys.argv[1:]:
    c = load(p + "/pinned.jsonl")
    pin = open(p + "/pin.txt").read().split("'s")[0].split()[-1][:8]
    print("==", p.split("/")[-1], "decoder", pin)
    for corpus in ["text", "random", "wikidata-x4"]:
        for arm, (hi, lo) in [
            ("mibz2-occ-8-32", (10, 8)),
            ("mibz2-occ-6-24", (10, 8)),
            ("mibz2-occ-6-24", (8, 6)),
            ("mibz2-occ-6-24", (10, 6)),
        ]:
            A = c.get((corpus, hi, arm))
            B = c.get((corpus, lo, arm))
            if not A or not B:
                continue
            for i, name in [(1, "W"), (2, "S"), (4, "wall")]:
                m, l, u = boot([x[i] for x in A], [x[i] for x in B])
                print(
                    f"  {corpus:12s} {arm} {hi}/{lo} cores {name:4s} {m:.3f} [{l:.3f},{u:.3f}]  n={len(A)},{len(B)}  med_hi={st.median([x[i] for x in A]):.3f} med_lo={st.median([x[i] for x in B]):.3f}"
                )
