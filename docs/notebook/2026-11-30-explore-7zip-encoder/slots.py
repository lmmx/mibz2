"""Descriptive, after the frozen rule's data: bzcat wall by explicit slot count.
usage: python3 slots.py BZCAT DIR OUT.jsonl"""

import json, os, random, subprocess, sys, time

bz, d, out = sys.argv[1:4]
files = ["bin.bzip2.bz2", "bin.lbzip2.bz2", "bin.7z9.bz2"]
cells = [(f, t, s) for f in files for (t, s) in ((1, 2), (1, 4), (1, 8), (4, 8), (4, 16), (4, 32))]
rng = random.Random(7)
with open(out, "w") as o:
    for rnd in range(7):
        order = cells[:]
        rng.shuffle(order)
        for f, t, s in order:
            with open(os.path.join(d, f), "rb") as i:
                t0 = time.perf_counter()
                subprocess.run([bz, str(t), str(s)], stdin=i, stdout=subprocess.DEVNULL, check=True)
                w = time.perf_counter() - t0
            o.write(json.dumps({"round": rnd, "file": f, "t": t, "s": s, "wall": w}) + "\n")
