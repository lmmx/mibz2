#!/usr/bin/env python3
"""Interleaved fresh-process rounds. Usage:
run.py OUT.jsonl ROUNDS WORKERS COPIES CORPUS BUILD_TAG ARM=BIN [ARM=BIN ...]
An ARM name selects XDIG_ARM (oracle arms share a binary). Order rotates every round."""
import json, os, subprocess, sys
out, rounds, workers, copies, corpus, tag = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5], sys.argv[6]
arms = [a.split("=", 1) for a in sys.argv[7:]]
with open(out, "a") as f:
    for r in range(rounds):
        k = r % len(arms)
        for pos, (arm, b) in enumerate(arms[k:] + arms[:k]):
            env = dict(os.environ, XDIG_ARM=arm.split(":")[0])
            res = subprocess.run([b, "bench", corpus, copies, workers], env=env, check=True, capture_output=True, text=True)
            row = json.loads(res.stdout.strip().splitlines()[-1])
            row.update(arm=arm, build=tag, round=r, pos=pos)
            f.write(json.dumps(row) + "\n"); f.flush()
        print(f"[{tag} W={workers}] round {r+1}/{rounds}", file=sys.stderr)
