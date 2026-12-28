"""Record and score raw split-allocator readings, including control repeats."""
import argparse
import os
from pathlib import Path
from statistics import median
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("bin", type=Path)
parser.add_argument("workers", type=int, choices=(1, 2, 4, 10))
parser.add_argument("overlap", type=int)
parser.add_argument("files", nargs="+", type=Path)
parser.add_argument("--control", action="store_true")
a = parser.parse_args()
n = 1 if a.workers == 1 else 31
env = dict(os.environ, OVERLAP=str(a.overlap))
print("input\tworkers\tdelay_ms\tmedian_pct\tmax_pct\tstock\tguarded\tcontrol", flush=True)
for start in range(0, len(a.files), 20):
    batch = a.files[start:start + 20]
    arms = ["S", "G", "again"] if a.control else ["S", "G"]
    samples = {(f, arm): [] for f in batch for arm in arms}
    for i in range(n):
        for arm in arms if i % 2 == 0 else arms[::-1]:
            exe = a.bin / ("split-G" if arm == "G" else "split-S")
            lines = subprocess.check_output([exe, str(a.workers), "1", *batch], text=True, env=env)
            for f, line in zip(batch, lines.splitlines(), strict=True):
                name, value = line.rsplit(" ", 1)
                assert name == f.name
                samples[f, arm].append(value)
    for f in batch:
        peaks = [[int(s.split("/")[0]) for s in samples[f, arm]] for arm in arms]
        def delta(fn):
            return 100 * (fn(peaks[1]) / fn(peaks[0]) - 1)
        print(f.name, a.workers, a.overlap, f"{delta(median):.6f}", f"{delta(max):.6f}",
              *(",".join(samples.get((f, arm), [])) for arm in ("S", "G", "again")),
              sep="\t", flush=True)
