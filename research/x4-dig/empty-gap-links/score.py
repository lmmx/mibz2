"""score.py FILE CONTROL: per arm median API/core-ms, and per-round paired ratio vs CONTROL
(median ratio, min-max, wins)."""
import json, sys, statistics
from collections import defaultdict
rows = [json.loads(l) for l in open(sys.argv[1])]
ctl = sys.argv[2]
by = defaultdict(dict)
for r in rows: by[r["arm"]][r["round"]] = r
print(f"{'arm':10} {'n':>3} {'api_ms':>8} {'core_ms':>8} {'user':>7} {'sys':>6} | {'core/ctl':>8} {'[min,max]':>17} {'wins':>5} | {'api/ctl':>7}")
for arm, rr in by.items():
    rs = sorted(rr)
    api = statistics.median(rr[k]["api_ms"] for k in rs); core = statistics.median(rr[k]["core_ms"] for k in rs)
    us = statistics.median(rr[k]["user_ms"] for k in rs); sy = statistics.median(rr[k]["sys_ms"] for k in rs)
    common = [k for k in rs if k in by[ctl]]
    cr = [rr[k]["core_ms"] / by[ctl][k]["core_ms"] for k in common]
    ar = [rr[k]["api_ms"] / by[ctl][k]["api_ms"] for k in common]
    print(f"{arm:10} {len(rs):>3} {api:8.1f} {core:8.1f} {us:7.1f} {sy:6.1f} | {statistics.median(cr):8.4f} [{min(cr):.4f},{max(cr):.4f}] {sum(c < 1 for c in cr):>2}/{len(cr):<2} | {statistics.median(ar):7.4f}")
