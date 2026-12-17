"""Paired per-cycle deltas (core-ms) of each arm against BASE, and the hidden fraction
1 - (I - base)/(S - base) when arms S and I are present. usage: delta.py FILE [BASE]"""
import statistics as st, sys
from collections import defaultdict
import os
KEY = os.environ.get("KEY", "core_ms")
base = sys.argv[2] if len(sys.argv) > 2 else "none"
v = defaultdict(lambda: defaultdict(list))
for line in open(sys.argv[1]):
    if not line.startswith("cycle"): continue
    t = line.split(); kv = dict(zip(t[8::2], t[9::2]))
    if int(t[7]) == 0: continue
    v[(t[3], t[5])][int(t[1])].append(float(kv[KEY]))
for b in sorted({k[0] for k in v}):
    bc = {c: st.median(x) for c, x in v[(b, base)].items()}
    arms = sorted({k[1] for k in v if k[0] == b} - {base})
    d = {}
    for a in arms:
        ac = {c: st.median(x) for c, x in v[(b, a)].items()}
        d[a] = {c: ac[c] - bc[c] for c in ac if c in bc}
        xs = sorted(d[a].values())
        print(f"{b} {a:5} n={len(xs)} delta {KEY} median {st.median(xs):7.1f}  [{xs[0]:.1f} .. {xs[-1]:.1f}]  ({100*st.median(xs)/st.median(bc.values()):+.2f}%)")
    if "S" in d and "I" in d:
        h = [1 - d["I"][c] / d["S"][c] for c in d["S"] if c in d["I"] and d["S"][c] > 20]
        si = [d["S"][c] - d["I"][c] for c in d["S"] if c in d["I"]]
        print(f"{b} S-I core-ms median {st.median(si):.1f} [{min(si):.1f} .. {max(si):.1f}]; hidden fraction per cycle median {st.median(h):.2f} (n={len(h)})")
