#!/usr/bin/env python3
"""How many copies would a copy-parse of Open's output need? Paper bound for links -> output.

Output could be copies from a neighbour strand (lex-parse, sources at the lexicographically preceding
suffix) or from any earlier text (LZ77). Either pays only if phrases are much longer than
Open's visits. Counts both on consecutive 900,000-byte pieces of the Wikidata text (bzip2 blocks hold
900,000 bytes before RLE1, so this is within 0.1% of the real blocks), with the suffix array from
pydivsufsort (pip install pydivsufsort; not a dependency of the repository):
python3 copy_parse_bound.py CORPUS.bz2 PIECES [FIRST]. A third parse copies from the predecessor
only while the two suffixes stay adjacent rows, which is all that bands and links expose without LCPs.
"""
import bz2, sys
import numpy as np
from pydivsufsort import divsufsort, kasai

BLOCK = 900_000
OPEN_BYTES_PER_VISIT = 209_697_662 / 26_567_581  # results/census-wikidata-233-open.txt


def parses(t):
    n = len(t)
    sa = divsufsort(t).astype(np.int64)
    lcp = kasai(t, sa).astype(np.int64)  # lcp[i] = lcp(sa[i], sa[i+1])
    rank = np.empty(n, np.int64)
    rank[sa] = np.arange(n)
    # lex-parse: copy from the lexicographic predecessor, length PLCP
    plcp = np.zeros(n, np.int64)
    has = rank > 0
    plcp[has] = lcp[rank[has] - 1]
    v, i = 0, 0
    while i < n:
        i += max(1, int(plcp[i]))
        v += 1
    # copies that bands alone can see: from the predecessor row only while the two stay adjacent rows
    phi = np.full(n, -1, np.int64)
    phi[has] = sa[rank[has] - 1]
    adj = np.zeros(n, bool)
    ok = (phi >= 0) & (phi < n - 1)
    ok[n - 1] = False
    idx = np.nonzero(ok)[0]
    adj[idx] = rank[idx + 1] == rank[phi[idx] + 1] + 1
    a, i = 0, 0
    run = np.zeros(n + 1, np.int64)  # steps the pair stays adjacent from i
    for j in range(n - 1, -1, -1):
        run[j] = run[j + 1] + 1 if adj[j] else 0
    while i < n:
        i += max(1, min(int(run[i]) + 1, int(plcp[i])) if plcp[i] else 1)
        a += 1
    return n, v, a


def lz77(t):
    """Greedy LZ77 phrase count, by direct suffix-array PSV/NSV (Goto-Bannai style, O(n log n) here)"""
    n = len(t)
    sa = divsufsort(t).astype(np.int64)
    lcp = kasai(t, sa).astype(np.int64)
    rank = np.empty(n, np.int64)
    rank[sa] = np.arange(n)
    sal, lcpl = sa.tolist(), lcp.tolist()
    # psv/nsv in SA order by text position, with the lcp to each (min of lcp over the span)
    psv_pos, psv_l = [-1] * n, [0] * n
    st = []  # (pos, lcp to the next entry in SA order, accumulated)
    for k in range(n):
        p = sal[k]
        run = lcpl[k - 1] if k else 0
        while st and st[-1][0] > p:
            run = min(run, st.pop()[1])
        if st:
            psv_pos[p], psv_l[p] = st[-1][0], run
        st.append((p, run))
    nsv_pos, nsv_l = [-1] * n, [0] * n
    st = []
    for k in range(n - 1, -1, -1):
        p = sal[k]
        run = lcpl[k] if k < n - 1 else 0
        while st and st[-1][0] > p:
            run = min(run, st.pop()[1])
        if st:
            nsv_pos[p], nsv_l[p] = st[-1][0], run
        st.append((p, run))
    z, i = 0, 0
    while i < n:
        best = 0
        for q, l in ((psv_pos[i], psv_l[i]), (nsv_pos[i], nsv_l[i])):
            if q >= 0:
                best = max(best, l)
        i += max(1, best)
        z += 1
    return z


def main():
    path, k = sys.argv[1], int(sys.argv[2])
    first = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    with bz2.open(path, "rb") as f:  # several streams
        text = f.read((first + k) * BLOCK)
    print(f"piece  bytes   lex-parse v  bytes/phrase  LZ77 z  bytes/phrase  adjacent-row a  bytes/phrase   (Open: {OPEN_BYTES_PER_VISIT:.2f} bytes a visit)")
    tv = tz = ta = 0
    for j in range(k):
        t = bytes(text[(first + j) * BLOCK:(first + j + 1) * BLOCK])
        n, v, a = parses(t)
        z = lz77(t)
        tv, tz, ta = tv + v, tz + z, ta + a
        print(f"{j:5} {n:7} {v:12} {n / v:13.2f} {z:7} {n / z:13.2f} {a:15} {n / a:13.2f}")
    print(f"all   {k * BLOCK:7} {tv:12} {k * BLOCK / tv:13.2f} {tz:7} {k * BLOCK / tz:13.2f} {ta:15} {k * BLOCK / ta:13.2f}")


if __name__ == "__main__":
    main()
