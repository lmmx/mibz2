# usage: harness.py PROBE PATTERN.bz2 TEXT.bz2 ROUNDS OUT.jsonl   (rule.txt frozen first)
import os, sys, json, random, subprocess, time

probe, pat, txt, R, out = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5]
envs = {
    "churn": {"MALLOC_MMAP_THRESHOLD_": "131072"},
    "big": {"MALLOC_MMAP_THRESHOLD_": "268435456", "MALLOC_TRIM_THRESHOLD_": "268435456"},
    "default": {},
}
corp = {"pattern": pat, "text": txt}


def tlb():
    for l in open("/proc/interrupts"):
        if l.strip().startswith("TLB:"):
            return sum(int(x) for x in l.split()[1:] if x.isdigit())


f = open(out, "w")
for r in range(R):
    cells = [(c, e) for c in corp for e in envs]
    random.shuffle(cells)
    for c, e in cells:
        env = dict(os.environ)
        env.update(envs[e])
        i0 = tlb()
        p = subprocess.run(
            [probe, corp[c], "4"], env=env, capture_output=True, text=True, check=True
        )
        i1 = tlb()
        row = json.loads(p.stdout)
        row.update(round=r, corpus=c, env=e, ipi=i1 - i0, cpu=row["user"] + row["sys"])
        f.write(json.dumps(row) + "\n")
        f.flush()
