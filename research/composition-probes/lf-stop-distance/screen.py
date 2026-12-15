import random
import subprocess as sp
import sys
import time
from pathlib import Path

folder, which, corpus, jobs, n = sys.argv[1:]
d = Path(folder)
rng = random.Random(22170311)
for i in range(int(n) + 1):
    for name in rng.sample(["stock", which], 2):
        start = time.monotonic_ns()
        length, ns = sp.check_output([d / name / "probe", d / corpus, jobs]).split()
        print(
            i,
            "stock" if name == "stock" else "test",
            int(ns),
            time.monotonic_ns() - start,
            flush=True,
        )
