#!/usr/bin/env python3
"""Instructions, loads and stores a step of each arm's elimination, by callgrind (constructor-only run subtracted):
python3 count.py EXE CAPTURE"""
import concurrent.futures as cf, re, subprocess, sys

exe, capture = sys.argv[1:]
arms = ("rust-general rust-v6 rust-bm8 rust-owned16 rust-owned32 rust-owned-sized blood-v6-first blood-v6-16 "
        "blood-v6-32 blood-owned16 blood-owned32 blood-v6-sized blood-owned-sized").split()

def count(arm, only):
    r = subprocess.run(["valgrind", "--tool=callgrind", "--cache-sim=yes", "--callgrind-out-file=/dev/null",
                        exe, "run", arm, capture, *only], capture_output=True, text=True, check=True)
    ran = int(r.stdout.split()[1])
    return ran, [int(x) for x in re.search(r"Collected : (.*)", r.stderr)[1].split()[:3]]

with cf.ThreadPoolExecutor(4) as pool:
    jobs = {a: (pool.submit(count, a, []), pool.submit(count, a, ["construct"])) for a in arms}
print("arm\tinstructions\tloads\tstores")
for a, (both, construct) in jobs.items():
    steps, x = both.result()
    print(a, *(f"{(p - q) / steps:.1f}" for p, q in zip(x, construct.result()[1])), sep="\t")
