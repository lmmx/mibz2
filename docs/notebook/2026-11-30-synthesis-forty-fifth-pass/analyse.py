# Synthesis 45: the four §5c recalibration bundles (0518, 0519, 0520, 0522), pinned family.
# Usage: python3 analyse.py <extracted run dir>...  (each holding pinned.jsonl, pin.txt, console.log)
# Per bundle: text's input size (ab gen's console line); text k=8 10/8-core W and wall; the k=6 regime-only
# 10/8 wall; their quotient (k=8's wall beyond the regime switch), each bootstrapped (4000 resamples,
# the four cells resampled independently: each thread count is its own ab run); and per-MB medians.
# W = sum of the mibz2-N worker threads' thread_cpu (10 ms ticks), as pass 44's analyse.py.
import json, sys, random, statistics as st, re, glob
from collections import defaultdict


def W(r):
    d = dict(kv.split("=") for kv in r["thread_cpu"].split())
    return sum(float(v) for k, v in d.items() if re.fullmatch(r"mibz2-\d+", k))


def load(p):
    c = defaultdict(list)
    for l in open(p):
        r = json.loads(l)
        if r.get("termination") != "success":
            continue
        c[(r["corpus"], r["threads"], r["arm"])].append((W(r), r["wall"]))
    return c


def textsize(p):
    for l in open(p + "/console.log"):
        m = re.search(r"/text\.bz2: (\d+) -> (\d+) bytes", l)
        if m:
            return int(m.group(1)), int(m.group(2))


med = st.median


def boot(f, cells, n=4000, seed=1):
    rnd = random.Random(seed)
    xs = []
    for _ in range(n):
        xs.append(f(*[rnd.choices(c, k=len(c)) for c in cells]))
    xs.sort()
    return f(*cells), xs[int(0.025 * n)], xs[int(0.975 * n)]


for p in sys.argv[1:]:
    c = load(p + "/pinned.jsonl")
    pin = open(p + "/pin.txt").read().split("'s")[0].split()[-1][:8]
    raw, z = textsize(p)
    mb = raw / 1e6
    g = lambda T, arm, i: [x[i] for x in c[("text", T, arm)]]
    k8hi, k8lo = g(10, "mibz2-occ-8-32", 1), g(8, "mibz2-occ-8-32", 1)
    k6hi, k6lo = g(10, "mibz2-occ-6-24", 1), g(8, "mibz2-occ-6-24", 1)
    w8hi, w8lo = g(10, "mibz2-occ-8-32", 0), g(8, "mibz2-occ-8-32", 0)
    ex = boot(lambda a, b, cc, d: (med(a) / med(b)) / (med(cc) / med(d)), [k8hi, k8lo, k6hi, k6lo])
    wr = boot(lambda a, b: med(a) / med(b), [w8hi, w8lo])
    print(f"{p.rstrip('/').split('/')[-1]} decoder {pin} text {raw:,} B ({z:,} compressed)")
    print(
        f"  k=8 W 10/8 {wr[0]:.3f} [{wr[1]:.3f}, {wr[2]:.3f}]; k=8 wall beyond k=6 regime-only {ex[0]:.3f} [{ex[1]:.3f}, {ex[2]:.3f}]"
    )
    print(
        f"  per MB: k=8@8 wall {1e3 * med(k8lo) / mb:.3f} ms, k=8@10 {1e3 * med(k8hi) / mb:.3f} ms, k=6@8 {1e3 * med(k6lo) / mb:.3f} ms, k=8@8 W {1e3 * med(w8lo) / mb:.2f} ms"
    )
