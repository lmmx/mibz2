"""Census of the staged whole-worker traces.

Census of the staged whole-worker traces (Valgrind Lackey of the real binary at 9a5bb2f5;
stages: before = scanner and setup, front = MTF and Open's construction, walk, after = the
driver's copy out). Valgrind splits string instructions (rep stos / rep movs) into one access a
byte: those are counted apart as `fill` records (runs of >= 64 sequential one-byte accesses).
"""

import os, re, sys
import numpy as np

sys.path.insert(0, os.path.dirname(__file__))
from dstl import read


def fills(r):
    """Mark records in runs of >= 64 sequential one-byte accesses (split string ops)."""
    one = r["size"] == 1
    a = r["addr"].astype(np.int64)
    seq = np.zeros(len(r), bool)
    same = (np.diff(a) == 1) & one[1:] & one[:-1] & (r["kind"][1:] == r["kind"][:-1])
    seq[1:] |= same
    seq[:-1] |= same
    # keep only runs >= 64
    out = np.zeros(len(r), bool)
    i, n = 0, len(r)
    idx = np.flatnonzero(seq)
    if len(idx) == 0:
        return out
    starts = np.flatnonzero(np.diff(idx) != 1) + 1
    for s, e in zip(np.r_[0, starts], np.r_[starts, len(idx)]):
        if e - s >= 64:
            out[idx[s] : idx[e - 1] + 1] = True
    return out


if __name__ == "__main__":
    print(
        "block\tstage\tinstructions\trecords\tloads\tstores\tfill_records\treal_loads\treal_stores\tstore_share_real\tlines_KiB"
    )
    for path in sys.argv[1:]:
        b = re.search(r"staged-(\d+)", path).group(1)
        txt = open(path.replace(".dstl", ".txt")).read()
        ins = [int(x) for x in re.search(r"instructions \[([^\]]*)\]", txt).group(1).split(",")]
        h, r = read(path)
        names = {v: k for k, v in h["stages"].items()}
        for sname in ["front", "walk"]:
            s = r[r["stage"] == names[sname]]
            if len(s) == 0:
                continue
            f = fills(s)
            ld, st = int((s["kind"] == 0).sum()), int((s["kind"] == 1).sum())
            rl, rs = int(((s["kind"] == 0) & ~f).sum()), int(((s["kind"] == 1) & ~f).sum())
            lines = len(np.unique(np.r_[s["addr"] >> 6, (s["addr"] + s["size"] - 1) >> 6]))
            print(
                f"{b}\t{sname}\t{ins[['before', 'front', 'walk', 'after'].index(sname)]}\t{len(s)}\t{ld}\t{st}\t{int(f.sum())}\t{rl}\t{rs}\t{rs / (rl + rs):.3f}\t{lines * 64 / 1024:.0f}"
            )
