"""Cut the four single-worker traces into blocks, for pool.c. python3 blocks.py DIR

Reads DIR/cN.bin (run.py), writes DIR/blocks.u32 and DIR/blocks.idx. A record is class << 29 | write << 28 | line. Class 0 is the
decoder's own memory, 1 links, 2 page tape, 3 the dictionary that a program carries to its finish, 4 output, relative to the
block's first line. An index row is: first record, records in the plan, records in the finish, record at which the chase starts.
"""
import sys

import numpy as np

import run

d = sys.argv[1]
out, idx, at = open(f"{d}/blocks.u32", "wb"), open(f"{d}/blocks.idx", "w"), 0
for w in range(4):
    a = np.fromfile(f"{d}/c{w}.bin", dtype=np.uint64)
    l, wr = (a >> np.uint64(2)).astype(np.int64), (a & np.uint64(1)).astype(np.uint32)
    o = (l >= run.OUT >> 6) & (l < (run.OUT + (32 << 20)) >> 6)
    ix = np.flatnonzero(o)
    cut = np.flatnonzero(np.diff(ix) > 50000)
    st, en = np.r_[ix[0], ix[cut + 1]], np.r_[ix[cut], ix[-1]] + 1
    cls = np.zeros(len(l), np.uint32)
    rel = l.copy()
    for n, c in (("edges", 1), ("tape", 2)):
        lo = run.HOME[n] >> 6
        m = (l >= lo) & (l < lo + (run.SPAN >> 6))
        cls[m], rel[m] = c, l[m] - lo
    cls[o] = 4
    own = cls == 0
    big, inv = np.unique(l[own] >> 14, return_inverse=True)  # 1 MiB pieces, packed
    rel[own] = inv * (1 << 14) + (l[own] & 16383)
    heap = own & (l >= 0x4000000 >> 6) & (l < 0x8000000 >> 6)
    for i in range(1, len(st) - 1):
        if en[i] - st[i] < 100000 or st[i] - en[i - 1] < 1000000:
            continue
        s, m, e = en[i - 1], st[i], en[i]
        r, c = rel[s:e].copy(), cls[s:e].copy()
        first = l[m:e][o[m:e]].min()
        q = o[s:e]
        r[q] = l[s:e][q] - first
        carried = np.unique(l[m:e][heap[m:e]])
        run_ = np.split(carried, np.flatnonzero(np.diff(carried) > 16) + 1)
        run_.sort(key=len, reverse=True)
        for k, x in enumerate(run_[:3]):  # slots, long words, widths
            q = heap[s:e] & (l[s:e] >= x[0]) & (l[s:e] <= x[-1])
            r[q], c[q] = l[s:e][q] - x[0] + k * 16384, 3
        t = np.flatnonzero((c[: m - s] == 2) & (wr[s:m] == 1))
        if len(np.unique(r[c == 0])) > 20000 or len(np.unique(r[c == 1])) < 3000:
            print(w, i, "left out: buffers grow in it")
            continue
        (c << 29 | wr[s:e] << 28 | r.astype(np.uint32)).tofile(out)
        print(at, m - s, e - m, t[0], file=idx)
        print(w, i, "carried runs", [len(x) for x in run_[:5]], "chase at", round(t[0] / (m - s), 2), "links", len(np.unique(r[c == 1])), "tape", len(np.unique(r[c == 2])), "own", len(np.unique(r[c == 0])))
        at += e - s
