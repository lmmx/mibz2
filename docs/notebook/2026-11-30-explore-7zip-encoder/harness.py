"""9 interleaved rounds of bzcat wall at t=1,4 over every (corpus, encoder) file.
usage: python3 harness.py BZCAT DIR OUT.jsonl"""

import json, os, random, subprocess, sys, time

bz, d, out = sys.argv[1:4]
files = sorted(f for f in os.listdir(d) if f.endswith(".bz2"))
cells = [(f, t) for f in files for t in (1, 4)]
rng = random.Random(20261130)
with open(out, "w") as o:
    for rnd in range(9):
        order = cells[:]
        rng.shuffle(order)
        for f, t in order:
            with open(os.path.join(d, f), "rb") as i:
                t0 = time.perf_counter()
                p = subprocess.run([bz, str(t)], stdin=i, stdout=subprocess.DEVNULL, check=True)
                w = time.perf_counter() - t0
            o.write(json.dumps({"round": rnd, "file": f, "t": t, "wall": w}) + "\n")
