"""stages.py LOG...: per arm medians of core/user/sys and the stage timer slots (rounds 1-2)."""
import sys, statistics as st
for f in sys.argv[1:]:
    d = {}
    for l in open(f):
        w = l.split()
        if w[5] == "0": continue
        kv = dict(zip(w[6::2], w[7::2]))
        d.setdefault(w[1], []).append(kv)
    for a, v in d.items():
        keys = [k for k in ["api_ms","core_ms","user_ms","sys_ms","t0_ms","t1_ms","t2_ms","t3_ms","t4_ms"] if k in v[0]]
        print(f.split('/')[-1], a, len(v), " ".join(f"{k[:-3]}={st.median(float(x[k]) for x in v):.0f}" for k in keys))
