"""Host-timer hidden fraction of a paced arm: 1 - (J - none) / (S - none), per paired cycle.
usage: hidden.py FILE [ARM=J] [KEY=host_ms]"""
import statistics as st, sys
from collections import defaultdict
arm = sys.argv[2] if len(sys.argv) > 2 else "J"
key = sys.argv[3] if len(sys.argv) > 3 else "host_ms"
v = defaultdict(lambda: defaultdict(list))
for l in open(sys.argv[1]):
    if not l.startswith("cycle"): continue
    t = l.split(); kv = dict(zip(t[8::2], t[9::2]))
    if t[7] == "0": continue
    v[(t[3], t[5])][int(t[1])].append(float(kv[key]))
for b in sorted({k[0] for k in v}):
    m = {a: {c: st.median(x) for c, x in v[(b, a)].items()} for a in ["none", "S", arm]}
    s = [m["S"][c] - m["none"][c] for c in m["S"]]
    j = [m[arm][c] - m["none"][c] for c in m[arm]]
    h = [1 - (m[arm][c] - m["none"][c]) / (m["S"][c] - m["none"][c]) for c in m["S"]]
    print(f"{b} none {key} {st.median(m['none'].values()):.1f}; S delta {st.median(s):.1f} [{min(s):.1f}, {max(s):.1f}]; "
          f"{arm} delta {st.median(j):.1f} [{min(j):.1f}, {max(j):.1f}]; hidden {st.median(h):.2f} [{min(h):.2f}, {max(h):.2f}] n={len(h)}")
