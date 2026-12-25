"""Three builds side by side: pair.py BIN_DIR CORPORA ROUNDS"""
import itertools, json, subprocess, sys

bins, corpora, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3])
ARMS = ("base", "head", "fix")
ORDERS = list(itertools.permutations(ARMS))
cpu = next(l.split(":")[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name"))
for corpus, threads in (("random", 2), ("random", 1), ("records", 2), ("records", 1)):
    wall, used, hashes = {a: [] for a in ARMS}, {a: [] for a in ARMS}, set()
    for r in range(-1, rounds):  # (round -1 warms up)
        for a in ORDERS[r % 6]:
            pin = ["taskset", "-c", "1"] if threads == 1 else []
            cmd = [*pin, f"{bins}/{a}", "child", "mibz2", str(threads), f"{corpora}/{corpus}.bz2"]
            out = json.loads(subprocess.run(cmd, capture_output=True, text=True, check=True).stdout)
            hashes.add(out["hash"])
            if r >= 0:
                wall[a].append(out["wall"])
                used[a].append(out["cpu"])
    assert len(hashes) == 1, hashes
    print("ROWS", json.dumps(dict(cpu=cpu, corpus=corpus, threads=threads, wall=wall, used=used)), flush=True)
