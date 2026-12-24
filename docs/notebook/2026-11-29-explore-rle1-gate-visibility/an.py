import sys, math, random, statistics as st
from collections import defaultdict

d = defaultdict(dict)
for l in open(sys.argv[1]):
    r, c, a, w = l.split()
    d[(c, int(r))][a] = float(w)
random.seed(1)
for c in sorted({k[0] for k in d}):
    rows = [v for k, v in d.items() if k[0] == c and len(v) == 3]
    med = {a: st.median(v[a] for v in rows) for a in ("base", "head", "base2")}
    for num, den, lab in (("head", "base", "head/base"), ("base2", "base", "A/A base2/base")):
        lr = [math.log(v[num] / v[den]) for v in rows]
        g = st.mean(lr)
        bs = sorted(st.mean(random.choices(lr, k=len(lr))) for _ in range(4000))
        lo, hi = bs[100], bs[3899]
        print(
            f"{c:8s} {lab:16s} n={len(lr)} {100 * (math.exp(g) - 1):+6.2f}% ({100 * (math.exp(lo) - 1):+6.2f}, {100 * (math.exp(hi) - 1):+6.2f})  med base {med['base'] * 1e3:.1f} ms head {med['head'] * 1e3:.1f} ms"
        )
