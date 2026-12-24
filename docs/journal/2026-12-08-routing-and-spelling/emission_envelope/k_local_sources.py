"""Own experiment (21:22Z): how far from the copy target, in suffix-array rows, does LZ77 have to look?

The connection parse copies a position from its adjacent SA rows only (k = 1); LZ77's longest previous factor uses the
nearest earlier suffix above and below in SA order (PSV/NSV), at any row distance. For k = 1, 2, 4, ..., restrict the
source of position i to earlier suffixes within k rows of ISA[i] (match length = min LCP over the rows between) and
run the threshold-greedy parse: at i take the longest k-local previous factor if it is >= L, else spell one byte.
Pairs of rows at distance <= k persist under psi until one of the k adjacent pairs between them breaks, so a k-local
copy structure has at most k*r pairs (k = 1: the r - 1 connections)."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "lz77_envelope.py")).read().split("def lz_envelope")[0])


def lcp_array(t, sa):
    n = len(t)
    rk = np.empty(n, np.int64)
    rk[sa] = np.arange(n)
    sa_l = sa.tolist()
    rk_l = rk.tolist()
    lcp = [0] * (n + 1)
    h = 0
    for i in range(n):
        r = rk_l[i]
        if r > 0:
            j = sa_l[r - 1]
            while i + h < n and j + h < n and t[i + h] == t[j + h]:
                h += 1
            lcp[r] = h
            if h:
                h -= 1
        else:
            h = 0
    return np.array(lcp, np.int64)  # lcp[x] = lcp(sa[x-1], sa[x]); lcp[0] = lcp[n] = 0


def lpf_k(sa, lcp, k):
    n = len(sa)
    x = np.arange(n)
    best = np.zeros(n, np.int64)
    m = np.full(n, 1 << 60, np.int64)  # rows above: x-1 ... x-k
    for d in range(1, k + 1):
        y = x - d
        ok = y >= 0
        m = np.where(ok, np.minimum(m, lcp[np.clip(x - d + 1, 0, n)]), 0)
        earlier = ok & (sa[np.clip(y, 0, n - 1)] < sa)
        best = np.where(earlier, np.maximum(best, m), best)
    m = np.full(n, 1 << 60, np.int64)  # rows below: x+1 ... x+k
    for d in range(1, k + 1):
        y = x + d
        ok = y < n
        m = np.where(ok, np.minimum(m, lcp[np.clip(y, 0, n)]), 0)
        earlier = ok & (sa[np.clip(y, 0, n - 1)] < sa)
        best = np.where(earlier, np.maximum(best, m), best)
    out = np.zeros(n, np.int64)
    out[sa] = best
    return out  # indexed by text position


def coverage(lpf, n, L, detail=False):
    i = 0
    cov = 0
    lp = lpf.tolist()
    phrases = 0
    gaps = 0
    ingap = False
    while i < n:
        l = lp[i]
        if l >= L:
            cov += l
            i += l
            phrases += 1
            ingap = False
        else:
            if not ingap:
                gaps += 1
            ingap = True
            i += 1
    return (cov / n, phrases, gaps) if detail else cov / n


if __name__ == "__main__":
    tests = [
        (
            "JSONL benchmark records",
            open(
                R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl", "rb"
            ).read(),
        ),
        (
            "JSON decoder logs + census",
            b"".join(
                open(R + p, "rb").read()
                for p in [
                    "docs/journal/2026-10-29-cooperative-decoder/coop-decoder-20261029T174657Z.jsonl",
                    "docs/journal/2026-11-05-binding-census/results.json",
                    "docs/notebook/2026-12-02-default-a5a6a-vm-gate/run1-guards.jsonl",
                ]
            ),
        ),
        (
            "Rust source",
            bz2.decompress(
                open(
                    R + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", "rb"
                ).read()
            ),
        ),
    ]
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 400000
    ks = [1, 2, 4, 8, 16, 64, 256, 4096]  # 4096 equals unrestricted on these files (checked)
    for name, raw in tests:
        t = rle1(raw[:N])
        n = len(t)
        sa = sa_doubling(t, False)
        lcp = lcp_array(t, sa)
        r = runs_of_bwt(t)
        print(
            f"{name}: n={n}, r/n {r / n:.3f}. Coverage of the threshold-greedy parse with sources within k SA rows:"
        )
        print("      k " + "".join(f"{('k=' + str(k)):>8}" for k in ks))
        rows = {L: [] for L in (8, 16, 32, 64)}
        for k in ks:
            lp = lpf_k(sa, lcp, k)
            for L in rows:
                rows[L].append(coverage(lp, n, L))
        for L, v in rows.items():
            print(f"   L={L:>3} " + "".join(f"{c:8.1%}" for c in v))
        for k in (1, 4, n):
            c, ph, g = coverage(lpf_k(sa, lcp, k) if k < n else lpf_k(sa, lcp, 4096), n, 16, True)
            print(
                f"   L=16, k={'inf' if k == n else k}: {ph / n * 1000:.1f} copies per kB (mean {c * n / max(ph, 1):.0f} B), "
                f"{g / n * 1000:.1f} spelled intervals per kB (mean {(1 - c) * n / max(g, 1):.0f} B)"
            )
