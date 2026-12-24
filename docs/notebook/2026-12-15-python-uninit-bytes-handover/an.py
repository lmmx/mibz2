import re, sys, statistics as st, math, collections

d = collections.defaultdict(lambda: collections.defaultdict(list))
for line in open(sys.argv[1]):
    m = re.match(
        r"(\w+) r(\d+) (\w+) (\d+) wall=([\d.]+) cpu=([\d.]+) rss_mib=([\d.]+) len=(\d+) sha=(\w+)",
        line,
    )
    if not m:
        continue
    v, r, op, t, w, c, rss, n, sha = m.groups()
    d[(op, int(t))][v].append((int(r), float(w), float(c), float(rss), sha))
print(f"{'cell':16} {'n':>2} {'wall':>22} {'cpu':>22} {'rss med b->c':>18}")
for k in sorted(d):
    b = {x[0]: x for x in d[k]["base"]}
    c = {x[0]: x for x in d[k]["cand"]}
    rs = sorted(set(b) & set(c))
    assert all(b[r][4] == c[r][4] for r in rs), k
    out = []
    for i in (1, 2):
        lr = [math.log(c[r][i] / b[r][i]) for r in rs]
        m = st.mean(lr)
        se = st.stdev(lr) / math.sqrt(len(lr))
        out.append(f"{math.exp(m):.3f} [{math.exp(m - 2 * se):.3f},{math.exp(m + 2 * se):.3f}]")
    rb = st.median(b[r][3] for r in rs)
    rc = st.median(c[r][3] for r in rs)
    print(
        f"{k[0] + '/' + str(k[1]):16} {len(rs):>2} {out[0]:>22} {out[1]:>22} {rb:7.1f}->{rc:6.1f} {rc / rb:.3f}"
    )
