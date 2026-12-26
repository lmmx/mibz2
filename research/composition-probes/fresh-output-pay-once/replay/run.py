"""Replays named arms over the four window traces. python3 -I run.py DIR ARM [ENV=V ...]

DIR holds wN.bin (filter.c records), wN.reg (the trace program's output) and `replay`. The regions differ between windows, so
each worker gets its own process-wide list: the traces are first rewritten to one common address map, once.
"""
import array, os, subprocess, sys

SITES = {"syms": "block.rs:732", "rle": "runs/ranks.rs:342", "strips": "runs/ranks.rs:348", "edges": "open.rs:765", "tape": "program.rs:118"}
HOME = {n: 0x10_0000_0000 + (i << 28) for i, n in enumerate(SITES)}  # where every window's region goes


def common(d):
    import numpy as np
    for w in range(4):
        out = f"{d}/c{w}.bin"
        if os.path.exists(out):
            continue
        a = np.fromfile(f"{d}/w{w}.bin", dtype=np.uint64)
        l, bit = (a >> np.uint64(2)).astype(np.int64), a & np.uint64(3)
        new = l.copy()
        size = {}
        for line in open(f"{d}/w{w}.reg"):
            p = line.split()
            if p[0] == "DST":
                lo, hi = int(p[1], 16) >> 6, (int(p[2], 16) >> 6) + 1
                m = (l >= lo) & (l < hi)
                new[m] = l[m] - lo + (0x20_0000_0000 >> 6)
            for n, s in SITES.items():
                if len(p) > 3 and s in p[3]:
                    # a later region of the same site replaces an earlier one; both keep distinct homes by address
                    lo, hi = int(p[1], 16) >> 6, (int(p[2], 16) >> 6) + 1
                    m = (l >= lo) & (l < hi)
                    new[m] = l[m] - lo + (HOME[n] >> 6)
                    size[n] = max(size.get(n, 0), (hi - lo) * 64)
        ((new.astype(np.uint64) << np.uint64(2)) | bit).tofile(out)
        print(w, {n: f"{v >> 10} KiB" for n, v in size.items()}, file=sys.stderr)


if __name__ == "__main__":
    d = sys.argv[1]
    common(d)
