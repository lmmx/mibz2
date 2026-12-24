"""Paired `ab child` decodes of four builds: pair.py BIN_DIR CORPORA ROUNDS"""
import json, math, statistics as st, subprocess, sys

bins, corpora, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3])
ARMS = ["base", "head", "base64", "head64"]
T975 = 2.069  # 23 degrees of freedom
assert rounds == 24
cpu = next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name"))
print("CPU", cpu)
for corpus, threads in (("random", 1), ("random", 2), ("records", 1)):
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
        m, e = st.mean(q), T975 * st.stdev(q) / math.sqrt(len(q))
        lo, mid, hi = (math.exp(v) for v in (m - e, m, m + e))
        print(f"{corpus} {threads}T {a}/{b} {mid:.4f} [{lo:.4f}, {hi:.4f}]", flush=True)
