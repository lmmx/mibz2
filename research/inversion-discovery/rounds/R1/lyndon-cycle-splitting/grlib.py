"""Gessel-Reutenauer / eBWT cycle tools (build-free, numpy). ANALYSIS ONLY.

psi' = sigma o psi for a row permutation sigma (here: products of row swaps in L, i.e. L' = L with entries
exchanged). For a STANDARD psi' (sigma order-preserving per letter: disjoint adjacent swaps at run
boundaries) the cycles are the Gessel-Reutenauer necklaces of L'. For non-standard psi' (swaps inside a
run) cycles may be non-primitive; the dedup measure below is still exact: D = number of distinct infinite
words F[x] F[pi x] F[pi^2 x] ... over rows x = sum over distinct primitive roots of |root|, i.e. the bytes a
decoder that walks one copy of every distinct cycle root would walk.  dedup = n - D.
"""
import numpy as np


def std_perm(L):
    return np.argsort(L, kind="stable").astype(np.int64)


def cycle_labels(pi):
    """label[x] = min row of x's cycle (pointer doubling, ceil(log2 n) rounds)."""
    n = len(pi)
    lab = np.arange(n, dtype=np.int64)
    nxt = pi.astype(np.int64, copy=True)
    span = 1
    while span < n:
        lab = np.minimum(lab, lab[nxt])
        nxt = nxt[nxt]
        span *= 2
    return lab


def word_ranks(pi, F, maxlen):
    """dense rank of the infinite word F[x] F[pi x] ... ; equal ranks <=> equal infinite words
    (prefix doubling to >= 2*maxlen letters; Fine-Wilf for periods <= maxlen)."""
    n = len(pi)
    _, rank = np.unique(F, return_inverse=True)
    rank = rank.astype(np.int64).ravel()
    P = pi.astype(np.int64, copy=True)
    span = 1
    cnt = int(rank.max()) + 1
    while span < 2 * maxlen and cnt < n:
        key = rank * n + rank[P]
        _, rank = np.unique(key, return_inverse=True)
        rank = rank.astype(np.int64).ravel()
        P = P[P]
        span *= 2
        c2 = int(rank.max()) + 1
        if c2 == cnt:  # partition stable => fixed point (prefix-doubling argument)
            break
        cnt = c2
    return rank


def analyse(pi, F):
    """cycle count, lengths, distinct-word count D, necklace classes and multiplicities."""
    n = len(pi)
    lab = cycle_labels(pi)
    clen_all = np.bincount(lab, minlength=n)
    heads = np.flatnonzero(clen_all)
    clen = clen_all[heads]
    rank = word_ranks(pi, F, int(clen.max()))
    D = int(rank.max()) + 1
    # necklace class of a cycle = min word rank over its rows (equal infinite words <=> same root)
    cls = np.full(n, np.iinfo(np.int64).max, np.int64)
    np.minimum.at(cls, lab, rank)
    ccls = cls[heads]
    u, mult = np.unique(ccls, return_counts=True)
    return dict(n=n, cycles=len(heads), clen=clen, D=D, dedup=n - D,
                classes=len(u), dup_cycles=int((mult - 1).sum()), max_mult=int(mult.max()))


def brute(L):
    """reference: walk every cycle, primitive root, canonical (min) rotation."""
    n = len(L)
    F = sorted(L)
    psi = sorted(range(n), key=lambda j: (L[j], j))  # psi[j] = L-row of F-row j (stable)
    psi_arr = [0] * n
    # psi[j]: j-th smallest (letter, position) of L is F-row j's occurrence
    for j, i in enumerate(psi):
        psi_arr[j] = i
    seen = [False] * n
    cyc = []
    for s in range(n):
        if seen[s]:
            continue
        w = []
        x = s
        while not seen[x]:
            seen[x] = True
            w.append(F[x])
            x = psi_arr[x]
        cyc.append(tuple(w))
    roots = []
    for w in cyc:
        m = len(w)
        for d in range(1, m + 1):
            if m % d == 0 and w == w[:d] * (m // d):
                break
        r = w[:d]
        can = min(r[i:] + r[:i] for i in range(d))
        roots.append(can)
    D = sum(len(r) for r in set(roots))
    return dict(cycles=len(cyc), D=D, classes=len(set(roots)))


def brute_pi(pi, F):
    n = len(pi)
    seen = [False] * n
    roots = []
    cyc = 0
    for s in range(n):
        if seen[s]:
            continue
        cyc += 1
        w = []
        x = s
        while not seen[x]:
            seen[x] = True
            w.append(int(F[x]))
            x = int(pi[x])
        w = tuple(w)
        m = len(w)
        for d in range(1, m + 1):
            if m % d == 0 and w == w[:d] * (m // d):
                break
        r = w[:d]
        roots.append(min(r[i:] + r[:i] for i in range(d)))
    return dict(cycles=cyc, D=sum(len(r) for r in set(roots)), classes=len(set(roots)))


def boundary_pairs(L):
    """greedy left-to-right maximal set of DISJOINT adjacent run-boundary pairs (i, i+1), L[i] != L[i+1]."""
    b = np.flatnonzero(L[1:] != L[:-1])  # i with L[i] != L[i+1]
    keep = []
    last = -2
    for i in b.tolist():
        if i > last + 1:  # rows i, i+1 unused
            keep.append(i)
            last = i + 1
    return np.array(keep, dtype=np.int64)


def swap(L, lefts):
    Lp = L.copy()
    Lp[lefts], Lp[lefts + 1] = L[lefts + 1], L[lefts]
    return Lp


if __name__ == "__main__":
    # self-test vs brute force on random small columns, standard and non-standard swaps
    rng = np.random.default_rng(1)
    bad = 0
    tests = 0
    for trial in range(3000):
        n = int(rng.integers(2, 14))
        sig = int(rng.integers(1, 4))
        L = rng.integers(0, sig, n).astype(np.uint8)
        F = np.sort(L)
        # (a) plain standard permutation of a random column
        pi = std_perm(L)
        a = analyse(pi, F)
        bb = brute(list(L))
        tests += 1
        if (a["cycles"], a["D"], a["classes"]) != (bb["cycles"], bb["D"], bb["classes"]):
            bad += 1
            print("std mismatch", L, a["cycles"], a["D"], a["classes"], bb)
        # (b) non-standard: compose a random transposition on L rows
        i, j = rng.integers(0, n, 2)
        sg = np.arange(n)
        sg[i], sg[j] = sg[j], sg[i]
        pi2 = sg[pi]
        a2 = analyse(pi2, F)
        b2 = brute_pi(pi2, F)
        tests += 1
        if (a2["cycles"], a2["D"], a2["classes"]) != (b2["cycles"], b2["D"], b2["classes"]):
            bad += 1
            print("nonstd mismatch", L, i, j, a2["cycles"], a2["D"], a2["classes"], b2)
    print(f"self-test: {tests} cases, {bad} mismatches")
