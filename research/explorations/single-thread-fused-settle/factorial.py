"""factorial.py BINARY FILE REPEATS: rotated arms, one process each, medians and paired ratios."""
import os, statistics as st, subprocess, sys

exe, path, reps = sys.argv[1], sys.argv[2], int(sys.argv[3])
KEEP = {"MALLOC_MMAP_MAX_": "0", "MALLOC_TRIM_THRESHOLD_": "4294967296", "MALLOC_TOP_PAD_": "0"}
arms = [(f"{p}{'+fused' if f else ''}", "1" if p == "populate" else "0", (KEEP if p == "reuse" else {}) | ({"FUSED": "1"} if f else {}))
        for p in ("fresh", "populate", "reuse") for f in (0, 1)]
rows = {a[0]: [] for a in arms}
for r in range(reps):
    for i in range(len(arms)):
        name, mode, env = arms[(i + r) % len(arms)]
        o = subprocess.run(["taskset", "-c", "2", exe, name, mode, path], env=os.environ | env, capture_output=True, text=True, check=True).stdout.split()
        rows[name].append([float(x) for x in o[1:]])
base = [x[0] for x in rows["fresh"]]
for name, v in rows.items():
    q = [x[0] / b for x, b in zip(v, base)]
    print(f"{os.path.basename(path)}\t{name}\t{st.median(x[0] for x in v):.1f} ms\tpaired {st.median(q):.3f} [{min(q):.3f}, {max(q):.3f}]\tfinish {st.median(x[1] for x in v):.1f}\tfaults {st.median(x[3] for x in v):.0f}")
