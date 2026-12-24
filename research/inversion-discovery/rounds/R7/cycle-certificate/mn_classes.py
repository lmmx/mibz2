"""R7 cycle-certificate: can a ONE-PASS, small-state streaming certificate exist?

A one-pass streaming certificate over L (left to right) with S bits of state induces at most 2^S classes of
prefixes X such that every X in one class has the same answer single(X.Y) for every suffix Y (Myhill-Nerode for
the language of single-cycle columns of length N + M).  Count the distinct suffix-signatures
  sig(X) = ( single-cycle(X . Y) for all Y in Sigma^M )
over all prefixes X in Sigma^N.  If #classes ~ |Sigma|^N, the state must hold ~ N log|Sigma| bits: the prefix
itself (no compression), so a parity-like O(1)-state streaming certificate cannot be exact.
Also reported: the same count restricted to prefixes with equal byte histogram (a streaming certificate that
keeps the histogram for free still needs the rest).
"""
import itertools
import json
import sys
from collections import defaultdict

import numpy as np


def single_cycle_batch(Ls):
    """Ls: (k, n) uint8 array -> bool array, psi = stable argsort per row, cycle containing 0 has length n"""
    k, n = Ls.shape
    psi = np.argsort(Ls, axis=1, kind="stable")
    x = np.zeros(k, np.int64)
    ar = np.arange(k)
    length = np.zeros(k, np.int64)
    alive = np.ones(k, bool)
    for t in range(1, n + 1):
        x = psi[ar, x]
        hit = (x == 0) & alive
        length[hit] = t
        alive &= ~hit
    return length == n


def classes(sigma, N, M):
    Ys = np.array(list(itertools.product(range(sigma), repeat=M)), np.uint8).reshape(-1, M)
    sigs = {}
    hist_groups = defaultdict(set)
    for X in itertools.product(range(sigma), repeat=N):
        Xa = np.array(X, np.uint8)
        Ls = np.concatenate([np.broadcast_to(Xa, (len(Ys), N)), Ys], axis=1)
        s = single_cycle_batch(Ls).tobytes()
        sigs[X] = s
        hist_groups[tuple(np.bincount(Xa, minlength=sigma))].add(s)
    distinct = len(set(sigs.values()))
    within_hist = sum(len(v) for v in hist_groups.values())
    return dict(sigma=sigma, N=N, M=M, prefixes=sigma ** N, classes=distinct,
                bits_needed=round(np.log2(distinct), 3), bits_prefix=round(N * np.log2(sigma), 3),
                classes_summed_within_histogram_groups=within_hist, histogram_groups=len(hist_groups))


if __name__ == "__main__":
    out = []
    for sigma, N, M in ((2, 4, 4), (2, 5, 5), (2, 6, 6), (2, 7, 7), (2, 8, 8), (2, 8, 10), (3, 3, 3), (3, 4, 4), (3, 4, 6)):
        out.append(classes(sigma, N, M))
        print(json.dumps(out[-1]), flush=True)
