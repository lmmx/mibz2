"""usage: harness.py BZCAT DIR OUT.jsonl  (cells and rounds as rule.txt)"""

import json, os, random, subprocess, sys, time

bz, d, out = sys.argv[1:4]
cells = [("base", 8), ("base", 16), ("base", 32), ("alt", 16), ("alt", 32), ("grp", 16)]
rng = random.Random(48)
with open(out, "w") as o:
    for rnd in range(10):
        order = cells[:]
        rng.shuffle(order)
        for f, s in order:
            with open(os.path.join(d, f + ".bz2"), "rb") as i:
                t0 = time.perf_counter()
                subprocess.run([bz, "4", str(s)], stdin=i, stdout=subprocess.DEVNULL, check=True)
                w = time.perf_counter() - t0
            o.write(json.dumps({"round": rnd, "file": f, "s": s, "wall": w}) + "\n")
