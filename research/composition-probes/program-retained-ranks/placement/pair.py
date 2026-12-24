"""Paired `ab child` decodes of four builds: pair.py BIN_DIR CORPORA [ROUNDS_1T ROUNDS_2T]"""
import json, math, statistics as st, subprocess, sys

bins, corpora = sys.argv[1:3]
one, two = map(int, sys.argv[3:5] or (120, 60))
ARMS = ["base", "head", "base64", "head64"]
cpu = next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name"))
print("CPU", cpu)
for corpus, threads, rounds in (("random", 1, one), ("random", 2, two)):
    wall, hashes = {a: [] for a in ARMS}, set()
    for r in range(-1, rounds):  # (round -1 warms up)
        k = r % 4
        order = ARMS[k:] + ARMS[:k]
        for a in order if r // 4 % 2 else order[::-1]:
            pin = ["taskset", "-c", "1"] if threads == 1 else []
            cmd = [*pin, f"{bins}/{a}", "child", "mibz2", str(threads), f"{corpora}/{corpus}.bz2"]
            out = json.loads(subprocess.run(cmd, capture_output=True, text=True, check=True).stdout)
            hashes.add(out["hash"])
            if r >= 0:
                wall[a].append(out["wall"])
    assert len(hashes) == 1, hashes
    for a, b in (("head", "base"), ("head64", "base64"), ("base64", "base"), ("head64", "head")):
        q = [math.log(x / y) for x, y in zip(wall[a], wall[b])]
        m, e = st.mean(q), 2 * st.stdev(q) / math.sqrt(len(q))
        lo, mid, hi = (math.exp(v) for v in (m - e, m, m + e))
        print(f"{corpus} {threads}T {a}/{b} {mid:.4f} [{lo:.4f}, {hi:.4f}]", flush=True)
    # every round, for the pooled reading
    print("ROWS", json.dumps({"cpu": cpu, "corpus": corpus, "threads": threads, "wall": wall}))
