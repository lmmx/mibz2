#!/usr/bin/env python3
"""Interleaved fresh-process rounds over (arm, build) binaries; one JSON line per timed rep.

usage: run_pairs.py OUT.jsonl ROUNDS WORKERS REPS CORPUS label=path [label=path ...]
Order alternates (forward / reverse) each round. Each process verifies its warm-up output
hash and length against the expected values (driver asserts), then times REPS calls.
"""
import json, os, subprocess, sys, time, hashlib, pathlib
out, rounds, workers, reps, corpus = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5]
arms = [a.split("=", 1) for a in sys.argv[6:]]
man = {"corpus_sha256": hashlib.sha256(open(corpus, "rb").read()).hexdigest(),
       "bins": {l: hashlib.sha256(open(p, "rb").read()).hexdigest() for l, p in arms},
       "rounds": rounds, "workers": workers, "reps": reps, "start": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
pathlib.Path(out + ".manifest.json").write_text(json.dumps(man, indent=1))
with open(out, "a") as f:
    for r in range(rounds):
        order = arms if r % 2 == 0 else arms[::-1]
        for label, path in order:
            env = dict(os.environ)
            env.pop("LEDGER_THP", None)
            if "+thp" in label:
                env["LEDGER_THP"] = "1"   # same binary, whole-destination MADV_HUGEPAGE arm
            p = subprocess.run([path, "bench", corpus, "4", workers, reps, label, "838800784", "7c8f9ec6c34a311e"],
                               capture_output=True, text=True, timeout=600, env=env)
            if p.returncode != 0:
                sys.exit(f"{label} failed: {p.stderr[-800:]}")
            for line in p.stdout.splitlines():
                if line.startswith("{"):
                    d = json.loads(line); d["round"] = r; f.write(json.dumps(d) + "\n")
            f.flush()
        print(f"round {r} done", flush=True)
