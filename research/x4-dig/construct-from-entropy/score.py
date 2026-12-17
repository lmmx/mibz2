#!/usr/bin/env python3
"""score.py RAW.jsonl CONTROL [REP]: per build and W, medians and paired per-round ratios
(arm/control on the same round) for core_ms and api_ms, on call REP (default 1)."""
import json, sys, statistics as st, collections
raw, ctl = sys.argv[1], sys.argv[2]
rep = int(sys.argv[3]) if len(sys.argv) > 3 else 1
d = collections.defaultdict(dict)
for l in open(raw):
    j = json.loads(l)
    if j["rep"] != rep: continue
    d[(j["build"], j["w"], j["arm"])][j["round"]] = j
keys = sorted(d)
for (b, w, a) in keys:
    rows = d[(b, w, a)]; c = d.get((b, w, ctl), {})
    core = [x["core_ms"] for x in rows.values()]; api = [x["api_ms"] for x in rows.values()]
    rc = [rows[r]["core_ms"] / c[r]["core_ms"] for r in rows if r in c]
    ra = [rows[r]["api_ms"] / c[r]["api_ms"] for r in rows if r in c]
    wins = sum(x < 1 for x in rc)
    print(f"{b} W={w} {a:5s} n={len(core)} core med {st.median(core):8.1f} [{min(core):.0f},{max(core):.0f}]  api med {st.median(api):7.1f}"
          + (f"  core/{ctl} {st.median(rc):.4f} [{min(rc):.3f},{max(rc):.3f}] wins {wins}/{len(rc)}  api/{ctl} {st.median(ra):.4f}  d_core {st.median(core)-st.median([x['core_ms'] for x in c.values()]):+.1f}" if a != ctl and rc else ""))
