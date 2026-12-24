"""A local obstruction to mapping each whole line to one destination line."""

from collections import Counter
from pathlib import Path
import csv
import struct
import sys


def score(target, width, offset):
    # A common alignment for sources and targets. Count the partial ends too.
    n = len(target)
    bad = lower = internal = 0
    for start in range(-offset, n, width):
        end = min(n, start + width)
        line = target[max(0, start) : end]
        counts = Counter((x + offset) // width for x in line)
        need = len(line) - max(counts.values())
        bad += int(need > 0)
        internal += int(need > 0 and len(line) == width)
        lower += need
    return bad, lower, internal


out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow("block m width offset bad lower full_bad".split())
for b in (0, 2, 85, 143, 207, 210):
    buf = (Path(sys.argv[1]) / f"{b}.bin").read_bytes()
    m, _, _ = struct.unpack_from("<III", buf)
    f = [x for x, _ in struct.iter_unpack("<II", buf[12 : 12 + 8 * m])]
    assert sorted(f) == list(range(m))
    for d in (7, 16):
        for r in range(d):
            out.writerow([b, m, d, r, *score(f, d, r)])
