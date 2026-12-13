"""Attempt 4 driver: 12 rounds, one process per arm per round in a seeded order."""
import random, subprocess, sys
lfile = sys.argv[1]
rng = random.Random(1217)
arms = {"A8": ["target/entrant-threads", lfile, "acq", "1", "8"], "Cells": ["target/cells_comparator", lfile, "1"]}
print("round\tpos\tarm\tns\tstrips_ns\tlanes_ns\tgather_ns")
for r in range(12):
    order = list(arms)
    rng.shuffle(order)
    for i, a in enumerate(order):
        out = subprocess.run(arms[a], capture_output=True, text=True, check=True).stdout.split()
        ns = int(out[out.index("ns") + 1])
        ph = [out[out.index(k) + 1] for k in ("strips_ns", "lanes_ns", "gather_ns")] if a == "A8" else ["", "", ""]
        print(r, i, a, ns, *ph, sep="\t", flush=True)
