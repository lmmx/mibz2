"""sweep.py NAME WORKERS RUNS OVERLAP FILE..  : peaks-stock against peaks-NAME, a process each in turn, RUNS times; median and highest of both"""
import subprocess, sys, os, statistics, pathlib
B = pathlib.Path(os.environ["BIN"])  # (`WORK/bin` of build.sh)
name, w, runs, slow, files = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5:]
env = {**os.environ, "OVERLAP": slow}
got = {}
def go(n, fs):
    out = subprocess.run([B / f"peaks-{n}", w, "1", *fs], env=env, capture_output=True, text=True, check=True).stdout.split("\n")[:-1]
    assert len(out) == len(fs)
    for f, l in zip(fs, out):
        got.setdefault((f, n), []).append(int(l.rsplit(" ", 1)[1]))
for k in range(0, len(files), 20):
    for r in range(runs):
        for n in (["stock", name], [name, "stock"])[r % 2]:
            go(n, files[k:k + 20])
rows = []
for f in files:
    a, b = got[f, "stock"], got[f, name]
    m = statistics.median
    rows.append((100 * m(b) / m(a) - 100, 100 * max(b) / max(a) - 100, m(a), m(b), max(a), max(b), f))
rows.sort(reverse=True)
over = [r for r in rows if r[0] > 5]
print(f"{len(rows)} files, {w} workers, {runs} runs, overlap {slow}: median above 5%: {len(over)}, highest above 5%: {sum(r[1] > 5 for r in rows)}; worst median {rows[0][0]:+.2f}%, worst highest {max(r[1] for r in rows):+.2f}%")
for r in rows[:int(os.environ.get('SHOW', 8))]:
    print(f"  {r[0]:+7.2f}% {r[1]:+7.2f}%  median {r[2]:.0f} {r[3]:.0f}  highest {r[4]} {r[5]}  {pathlib.Path(r[6]).name}")
if os.environ.get("OVER"):
    open(os.environ["OVER"], "w").write("\n".join(r[6] for r in rows if r[0] > 5 or r[1] > 5))
