"""split.py NAME WORKERS RUNS OVERLAP FILE.. : the attempt's own peak, split-stock against split-NAME; what is held when it is refused; median and highest of both"""
import subprocess, sys, os, pathlib
from statistics import median
B = pathlib.Path(os.environ["BIN"])  # (`WORK/bin` of build.sh)
name, w, runs, slow, files = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5:]
env = {**os.environ, "OVERLAP": slow}
got, held, refused = {}, {}, {}
def go(n, fs):
    out = subprocess.run([B / f"split-{n}", w, "1", *fs], env=env, capture_output=True, text=True, check=True).stdout.split("\n")[:-1]
    assert len(out) == len(fs)
    for f, l in zip(fs, out):
        a, h, _ = l.rsplit(" ", 1)[1].split("/")
        got.setdefault((f, n), []).append(int(a)); held[f, n] = max(held.get((f, n), 0), 0 if h == "-" else int(h))
        refused.setdefault((f, n), set()).add(h != "-")
for k in range(0, len(files), 20):
    for r in range(runs):
        for n in (["stock", name], [name, "stock"])[r % 2]:
            go(n, files[k:k + 20])
rows = sorted(((100 * median(got[f, name]) / median(got[f, "stock"]) - 100, 100 * max(got[f, name]) / max(got[f, "stock"]) - 100, median(got[f, "stock"]), median(got[f, name]), max(got[f, "stock"]), max(got[f, name]), f)
               for f in files if max(got[f, "stock"]) > 0), reverse=True)
sys.stdout.write(f"{len(files)} files, {w} workers, {runs} runs, overlap {slow}: {sum(refused[f, name] == {True} for f in files)} refused; most held at a refusal {max(held[f, 'stock'] for f in files)} and {max(held[f, name] for f in files)}, not the same in {sum(held[f, 'stock'] != held[f, name] for f in files)};"
                 f" refused by one alone {sum(refused[f, 'stock'] != refused[f, name] for f in files)}; attempt's peak: median above 5%: {sum(r[0] > 5 for r in rows)}, highest above 5%: {sum(r[1] > 5 for r in rows)};"
                 f" worst median {rows[0][0]:+.2f}%, worst highest {max(r[1] for r in rows):+.2f}%, mean {sum(r[0] for r in rows) / len(rows):+.2f}%\n")
for r in rows[:int(os.environ.get("SHOW", 8))]:
    print(f"  {r[0]:+7.2f}% {r[1]:+7.2f}%  median {r[2]:.0f} {r[3]:.0f}  highest {r[4]} {r[5]}  {pathlib.Path(r[6]).parent.name}/{pathlib.Path(r[6]).name}")
if os.environ.get("OVER"):
    open(os.environ["OVER"], "w").write("".join(r[6] + "\n" for r in rows if r[0] > 5 or r[1] > 5))
