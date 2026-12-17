#!/usr/bin/env python3
"""Paired interleaved rounds: each round runs every (arm, build) once as a fresh process
(2 calls; both recorded), order rotated per round. Usage:
run.py OUT.jsonl W ROUNDS ARM[,ARM..] [BUILD,..]"""
import json, subprocess, sys, time
S = "/tmp/claude-0/s/808643391968/scratchpad/stage"
C = "/home/user/mibz2/corpora/wikidata.bz2"
out, w, rounds, arms = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4].split(",")
builds = sys.argv[5].split(",") if len(sys.argv) > 5 else ["def", "jcc"]
cells = [(a, b) for b in builds for a in arms]
with open(out, "a") as f:
    for r in range(rounds):
        k = r % len(cells)
        order = cells[k:] + cells[:k]
        if r % 2:
            order = order[::-1]
        for a, b in order:
            exe = f"{S}/tgt-{a}-{b}/release/examples/dig"
            p = subprocess.run([exe, "bench", C, "4", str(w), "2"], capture_output=True, text=True, check=True)
            for line in p.stdout.splitlines():
                j = json.loads(line); j.update(arm=a, build=b, w=w, round=r, t=time.time())
                f.write(json.dumps(j) + "\n")
        f.flush()
        print("round", r, "done", flush=True)
