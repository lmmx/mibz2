#!/usr/bin/env python3
"""highest.py NAME WORKERS OVERLAP MOST FILE..: does the shipped decoder's peak ever come as high as NAME's? (BIN: `WORK/bin` of
`../fused/memory/build.sh`)

With several workers a file's peak is a matter of which worker finds which block, and when: it changes from run to run by a buffer or by a whole
worker's, in both programs. So the medians of two times 31 runs may lie far apart where the programs are the same. What can be compared is the highest
that the schedule allows. The two run in turn, ten times each at least, and a file is done when the shipped one has been as high as NAME ever was
(within 0.1%); or it is named, with both, after MOST runs."""
import os
import pathlib
import subprocess
import sys

B = pathlib.Path(os.environ["BIN"])
name, w, slow, most, files = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5:]
env = {**os.environ, "OVERLAP": slow}
high = {(f, n): 0 for f in files for n in ("stock", name)}
left, runs = list(files), 0
while left and runs < most:
    for n in (["stock", name], [name, "stock"])[runs % 2]:
        for k in range(0, len(left), 20):
            out = subprocess.run([B / f"split-{n}", w, "1", *left[k:k + 20]], env=env, capture_output=True, text=True, check=True).stdout.splitlines()
            for f, l in zip(left[k:k + 20], out, strict=True):
                high[f, n] = max(high[f, n], int(l.rsplit(" ", 1)[1].split("/")[0]))
    runs += 1
    if runs >= 10:
        left = [f for f in left if high[f, name] > 1.001 * high[f, "stock"]]
over = [100 * high[f, name] / max(1, high[f, "stock"]) - 100 for f in files]
print(f"{len(files)} files, {w} workers, overlap {slow}, {runs} runs: the attempt's highest peak at most {max(over):+.3f}% of shipped's highest; above 0.1%: {len(left)}")
for f in left:
    print(f"  {pathlib.Path(f).name}: shipped {high[f, 'stock']}, {name} {high[f, name]}")
