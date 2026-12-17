"""score.py LOG [CONTROL]: per arm median in-API core-ms and API ms (rounds 1-2 of each process,
then the median of per-process means), and paired ratios to CONTROL per iteration."""
import re, sys, statistics as st
from collections import defaultdict
log = sys.argv[1]
rows = defaultdict(lambda: defaultdict(list))
for line in open(log):
    m = re.match(r"arm (\S+) iter (\d+) round (\d+) api_ms (\S+) user_ms (\S+) sys_ms (\S+) core_ms (\S+) minflt (\d+)", line)
    if not m or m.group(3) == "0":
        continue
    a, i = m.group(1), int(m.group(2))
    rows[a][i].append((float(m.group(7)), float(m.group(4)), float(m.group(5)), float(m.group(6))))
arms = list(rows)
ctl = sys.argv[2] if len(sys.argv) > 2 else arms[0]
def per(a, k):
    return {i: st.mean(r[k] for r in v) for i, v in rows[a].items()}
print(f"{'arm':24} {'n':>3} {'core_ms':>8} {'[min,max]':>17} {'api_ms':>7} {'user':>7} {'sys':>6} | core/ctl [q25,q75] wins | api/ctl")
for a in arms:
    c, w, u, s = (per(a, k) for k in range(4))
    rc = sorted(c[i] / per(ctl, 0)[i] for i in c if i in per(ctl, 0))
    ra = sorted(w[i] / per(ctl, 1)[i] for i in w if i in per(ctl, 1))
    q = lambda v, f: v[min(len(v) - 1, int(f * len(v)))]
    print(f"{a:24} {len(c):3d} {st.median(c.values()):8.1f} [{min(c.values()):7.1f},{max(c.values()):7.1f}] {st.median(w.values()):7.1f} {st.median(u.values()):7.1f} {st.median(s.values()):6.1f} | {st.median(rc):.4f} [{q(rc,.25):.4f},{q(rc,.75):.4f}] {sum(x < 1 for x in rc)}/{len(rc)} | {st.median(ra):.4f}")
