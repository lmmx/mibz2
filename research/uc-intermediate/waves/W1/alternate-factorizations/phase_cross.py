"""B1 census (E0, exact on captures; T/sa used only as the analysis oracle for the tour order).

Phase-partitioned chase: split Open's retained-rank space [0, m) into contiguous parts P_1..P_k
(each part = a contiguous slice of the links table edges[0..m)), run the chase one part at a time so
that the active slice is cache-resident, and park a lane whenever its next retained row lies in
another part. The parking count is the number of tour edges x -> psi_R(x) whose endpoints lie in
different parts ("crossings").

For each block this prints, for part-size caps (in links; 4 B a link):
  - cap 4096 (16 KiB), 8192 (32 KiB = L1d), 32768 (128 KiB), 65536 (256 KiB = L2)
  - the MINIMUM crossing count over all partitions of [0, m) into contiguous parts of size <= cap
    whose cut points lie on a grid of G retained ranks (exact DP on the grid; G = 64), and
  - the crossing count of the partition cut only at F-bucket boundaries (byte ranges), greedy
    packed under the cap (buckets larger than the cap are cut on the grid),
  - for contrast the oracle text-order partition (k parts of the tour): k - 1 crossings.
Also: the distribution of |rank(x) - rank(psi_R x)| (hop distance in links).

Usage: python3 phase_cross.py ID [ID ...]   (x1 TRAIN ids only)
"""
import sys
import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402
import os
SSET = os.environ.get("SSET", "x1")

CAPS = [4096, 8192, 32768, 65536]
G = 64


def tour_ranks(b):
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    srt = np.flatnonzero(mask)
    rank = np.full(b.n, -1, np.int64)
    rank[srt] = np.arange(len(srt))
    return rank[rows], lens, srt


def min_cross_dp(a, c, m, cap):
    """exact min crossings over contiguous partitions with cuts on multiples of G, parts <= cap."""
    ncell = (m + G - 1) // G
    ca, cb = a // G, c // G
    lo, hi = np.minimum(ca, cb), np.maximum(ca, cb)
    # an edge is internal to group [i, j) of cells iff i <= lo and hi < j
    # internal(i, j) = #edges with lo >= i and hi <= j-1. Count via sorted lists.
    maxc = cap // G
    # cnt[lo][span] where span = hi - lo (only spans < maxc can be internal)
    keep = (hi - lo) < maxc
    lo_k, sp_k = lo[keep], (hi - lo)[keep]
    tab = np.zeros((ncell + 1, maxc), np.int64)
    np.add.at(tab, (lo_k, sp_k), 1)
    # internal(i, j) for j - i <= maxc: sum over lo in [i, j), span <= j-1-lo
    # f[j] = max over i in [j-maxc, j) of f[i] + internal(i, j)
    # internal(i, j) = sum_{l=i}^{j-1} cum[l][j-1-l], cum = prefix over span
    cum = np.cumsum(tab, axis=1)
    f = np.full(ncell + 1, -1, np.int64)
    f[0] = 0
    for j in range(1, ncell + 1):
        best = -1
        s = 0
        # iterate i downward from j-1 to max(0, j-maxc)
        for i in range(j - 1, max(0, j - maxc) - 1, -1):
            s += cum[i][j - 1 - i]
            v = f[i] + s
            if v > best:
                best = v
        f[j] = best
    return len(a) - int(f[ncell])


def bucket_cross(a, c, Fr, m, cap):
    """cut at F-bucket boundaries, pack greedily under cap; oversize buckets cut every cap."""
    starts = np.flatnonzero(np.r_[True, Fr[1:] != Fr[:-1]])
    ends = np.r_[starts[1:], m]
    part = np.empty(m, np.int64)
    pid, cur = 0, 0
    for s, e in zip(starts, ends):
        w = e - s
        if w > cap:
            if cur > 0:
                pid += 1
                cur = 0
            for q in range(s, e, cap):
                part[q:min(q + cap, e)] = pid
                pid += 1
            continue
        if cur + w > cap:
            pid += 1
            cur = 0
        part[s:e] = pid
        cur += w
    if cur == 0:
        pid -= 1
    return int((part[a] != part[c]).sum()), pid + 1


def main(ids):
    print("\t".join(["id", "m", "words16", "hop_med", "hop_le4k", "hop_le32k"]
                    + [f"dp{c}" for c in CAPS] + [f"bk{c}" for c in CAPS] + [f"kpart{c}" for c in CAPS]))
    for i in ids:
        b = B.load(i, SSET)
        tr, lens, srt = tour_ranks(b)
        m = len(tr)
        a, c = tr, np.roll(tr, -1)
        d = np.abs(a - c)
        Fr = b.F()[srt]
        dp = [min_cross_dp(a, c, m, cap) for cap in CAPS]
        bk = [bucket_cross(a, c, Fr, m, cap) for cap in CAPS]
        print("\t".join(map(str, [i, m, int((lens <= 16).sum()), int(np.median(d)), round(float((d <= 4096).mean()), 4),
                                  round(float((d <= 32768).mean()), 4)] + dp + [x[0] for x in bk] + [x[1] for x in bk])),
              flush=True)


if __name__ == "__main__":
    main([int(x) for x in sys.argv[1:]])
