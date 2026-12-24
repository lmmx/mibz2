"""Own experiment (21:59Z): how much does the representation optimum exceed the practical greedy parse?

ChatGPT (21:59Z) shows greedy is not optimal for threshold coverage and that the fixed-L optimum over ordinary
(non-overlapping, wholly earlier) copies is computable from the grammar. On real data, for sources within k SA rows
(k = 1 is O(r), k = 512 equals unrestricted LZ to within 0.1 point on these files at 200 kB), compare:
  greedy-overlap   : the 21:22Z parse (copy may overlap its source, as in LZ77 decoders);
  greedy-ordinary  : copy length capped at p - src (wholly earlier source);
  optimal-ordinary : minimum spelled bytes by DP, copies of any length in [L, lim(p)] (prefixes of a match are matches).
"""

import sys, os, bz2, heapq, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "k_local_sources.py")).read().split("if __name__")[0])


def lim_k(sa, lcp, k, ordinary):
    n = len(sa)
    x = np.arange(n)
    best = np.zeros(n, np.int64)
    for sign in (-1, 1):
        m = np.full(n, 1 << 60, np.int64)
        for d in range(1, k + 1):
            y = x + sign * d
            ok = (y >= 0) & (y < n)
            yc = np.clip(y, 0, n - 1)
            step = lcp[np.clip(x - d + 1, 0, n)] if sign < 0 else lcp[np.clip(y, 0, n)]
            m = np.where(ok, np.minimum(m, step), 0)
            s = sa[yc]
            earlier = ok & (s < sa)
            val = np.minimum(m, sa - s) if ordinary else m
            best = np.where(earlier, np.maximum(best, val), best)
    out = np.zeros(n, np.int64)
    out[sa] = best
    return out


def greedy(lim, L):
    n = len(lim)
    lp = lim.tolist()
    i = 0
    cov = 0
    while i < n:
        if lp[i] >= L:
            cov += lp[i]
            i += lp[i]
        else:
            i += 1
    return cov / n


def optimal(lim, L):
    """dp[t] = min spelled bytes in T[0:t]; a copy at p may have any length in [L, lim[p]]."""
    n = len(lim)
    lp = lim.tolist()
    dp = [0] * (n + 1)
    heap = []
    for t in range(1, n + 1):
        p = t - L
        if p >= 0 and lp[p] >= L:
            heapq.heappush(heap, (dp[p], p + lp[p]))
        best = dp[t - 1] + 1
        while heap and heap[0][1] < t:
            heapq.heappop(heap)
        if heap:
            best = min(best, heap[0][0])
        dp[t] = best
    return 1 - dp[n] / n


if __name__ == "__main__":
    # sanity: ChatGPT's example aabaaab, L = 3: greedy covers 0, optimum 3
    t = b"aabaaab"
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    lim = lim_k(sa, lcp, len(t), True)
    print("aabaaab L=3: greedy", round(greedy(lim, 3) * 7), "optimal", round(optimal(lim, 3) * 7))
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
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 200000
    for name, raw in tests:
        t = rle1(raw[:N])
        n = len(t)
        sa = sa_doubling(t, False)
        lcp = lcp_array(t, sa)
        print(
            f"{name}: n={n}, r/n {runs_of_bwt(t) / n:.3f}   [greedy-overlap / greedy-ordinary / optimal-ordinary]"
        )
        for k in (1, 4, 512):
            lo = lim_k(sa, lcp, k, False)
            lord = lim_k(sa, lcp, k, True)
            cells = [
                f"L={L}: {greedy(lo, L):.1%} / {greedy(lord, L):.1%} / {optimal(lord, L):.1%}"
                for L in (8, 16, 64)
            ]
            print(f"   k={k:>3}  " + "   ".join(cells))
