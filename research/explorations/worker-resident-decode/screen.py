#!/usr/bin/env python3
"""Iteration screen (exploratory, one round): python3 screen.py BIN FILE THREADS OUT.jsonl LABEL [consumers] [arms]
arms like base,lent,res:2,res:0 ; prints median of repeat calls per cell and res/base."""
import json, statistics, subprocess, sys
b, f, t, out, label = sys.argv[1:6]
cons = (sys.argv[6] if len(sys.argv) > 6 else "none,hash,nl,tok").split(",")
arms = (sys.argv[7] if len(sys.argv) > 7 else "base,lent,res:2").split(",")
cells = {}
with open(out, "a") as fo:
    for c in cons:
        for a in arms:
            arm, w = (a.split(":") + ["2"])[:2]
            rows = [json.loads(l) for l in subprocess.run([b, "run", arm, c, f, t, "4", w], capture_output=True, text=True, check=True).stdout.splitlines()]
            for r in rows:
                r["label"] = label
                fo.write(json.dumps(r) + "\n")
            rep = rows[1:]
            cells[(c, a)] = statistics.median(r["wall_ms"] for r in rep)
            s = rep[-1]
            print(f"{label} {c:4} {a:6} wall {cells[(c,a)]:8.1f}  cpu {statistics.median(r['user_ms']+r['sys_ms'] for r in rep):8.1f}  flt {statistics.median(r['minflt'] for r in rep):7.0f}  owner/other/caller {s['by_owner']}/{s['by_other']}/{s['by_caller']} waits {s['arena_waits']}  /base {cells[(c,a)]/cells[(c,'base')]:.3f}" if (c,'base') in cells else "", flush=True)
