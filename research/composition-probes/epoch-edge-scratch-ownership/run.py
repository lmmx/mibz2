#!/usr/bin/env python3
"""`run.py EXE OUT.jsonl ROUNDS ARMS FILE...`: rotated and reversed rounds, a process a sample; then scores."""

import json
import math
import statistics as st
import subprocess
import sys
from pathlib import Path

T = {3: 3.182, 5: 2.571, 7: 2.365, 9: 2.262, 11: 2.201, 15: 2.131, 17: 2.110, 19: 2.093, 23: 2.069}
exe, out, rounds, arms = sys.argv[1], Path(sys.argv[2]), int(sys.argv[3]), sys.argv[4].split(",")
W = "4"
for f in sys.argv[5:]:
    name = Path(f).name.removesuffix(".bz2")
    want = subprocess.check_output([exe, "ref", W, f], text=True).split()
    rows = []
    for r in range(rounds):
        k = (r // 2) % len(arms)
        order = arms[k:] + arms[:k]
        for arm in order[::-1] if r % 2 else order:
            d = json.loads(subprocess.check_output([exe, arm, W, f], text=True))
            if [str(d["len"]), d["hash"]] != want:
                sys.exit(f"{name} {arm}: output differs")
            d |= {"round": r, "file": name}
            rows.append(d)
    with out.open("a") as o:
        o.writelines(json.dumps(d) + "\n" for d in rows)
    med = lambda a, g: st.median(g(d) for d in rows if d["arm"] == a)
    print(f"{name}: {rounds} rounds")
    for a in arms:
        print(f"  {a:5} wall {med(a, lambda d: d['wall']):8.2f} cpu {med(a, lambda d: d['user'] + d['sys']):8.1f}"
              f" scan {med(a, lambda d: d['at'][0]):5.2f} setup {med(a, lambda d: d['at'][1] - d['at'][0]):5.2f}"
              f" idle-spread {med(a, lambda d: d['last_idle'] - d['first_idle']):5.2f}"
              f" last-idle..join {med(a, lambda d: d['at'][2] - d['last_idle']):5.2f}"
              f" join..return {med(a, lambda d: d['wall'] - d['at'][2]):5.2f}"
              f" (state {med(a, lambda d: d['at'][3] - d['at'][2]):5.2f} trim {med(a, lambda d: d['at'][4] - d['at'][3]):5.2f}"
              f" scratch {med(a, lambda d: d['at'][5] - d['at'][4]):5.2f}) rss {med(a, lambda d: d['hwm']) / 1024:7.1f} faults {med(a, lambda d: d['faults']):.0f}")
    by = {(d["round"], d["arm"]): d for d in rows}
    for a in arms[1:]:
        for key in ("wall", "hwm"):
            x = [math.log(by[r, a][key] / by[r, arms[0]][key]) for r in range(rounds)]
            m, h = st.mean(x), T.get(rounds - 1, 2.0) * st.stdev(x) / math.sqrt(rounds)
            print(f"  {a}/{arms[0]} {key} {math.exp(m):.4f} [{math.exp(m - h):.4f}, {math.exp(m + h):.4f}]")
