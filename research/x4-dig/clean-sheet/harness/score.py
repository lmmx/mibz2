"""score.py FILE [CONTROL]: per arm, the median over processes of each process's median of
rounds >= 1 (round 0 discarded), for cpu_ms (in-API user+sys) and api_ms; ratios to CONTROL
with per-process paired ratios (median, min, max)."""
import re, sys, statistics as st
rows = {}
for l in open(sys.argv[1]):
    m = re.search(r'proc (\d+) arm (\S+) w (\d+) round (\d+) api_ms ([\d.]+) user_ms ([\d.]+) sys_ms ([\d.]+) cpu_ms ([\d.]+) minflt (\d+)', l)
    if not m or int(m[4]) == 0: continue
    rows.setdefault(m[2], {}).setdefault(int(m[1]), []).append((float(m[5]), float(m[8]), float(m[6]), float(m[7]), int(m[9])))
ctl = sys.argv[2] if len(sys.argv) > 2 else None
per = {a: {p: tuple(st.median(x[i] for x in v) for i in range(5)) for p, v in d.items()} for a, d in rows.items()}
for a, d in per.items():
    api = [v[0] for v in d.values()]; cpu = [v[1] for v in d.values()]
    line = f"{a:12s} n={len(d)} api {st.median(api):7.1f} [{min(api):.1f},{max(api):.1f}] cpu {st.median(cpu):7.1f} [{min(cpu):.1f},{max(cpu):.1f}] user {st.median(v[2] for v in d.values()):.1f} sys {st.median(v[3] for v in d.values()):.1f} flt {st.median(v[4] for v in d.values()):.0f}"
    if ctl and a != ctl and ctl in per:
        pr = [d[p][1] / per[ctl][p][1] for p in d if p in per[ctl]]
        pa = [d[p][0] / per[ctl][p][0] for p in d if p in per[ctl]]
        line += f" | cpu/ctl {st.median(pr):.4f} [{min(pr):.3f},{max(pr):.3f}] wins {sum(x<1 for x in pr)}/{len(pr)} api/ctl {st.median(pa):.4f}"
    print(line)
