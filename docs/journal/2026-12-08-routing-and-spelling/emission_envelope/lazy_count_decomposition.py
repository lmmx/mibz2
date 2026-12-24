"""Own check (00:54Z, 9 Dec): ChatGPT's identity E_k = z_k + g_k + sum over spelled gaps of |H_k ∩ (a, b)|, on the
proxies, to see which term keeps E_k flat in k at Wikidata density."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(
    open(os.path.join(HERE, "lazy_neighbourhood_cost.py"))
    .read()
    .split("\nif __name__ == '__main__':")[0]
)


def decompose(t, sa, lcp, k, L):
    n = len(t)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    bwt = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    longj = np.zeros(n + 1, np.int64)
    longj[1:n] = (bwt[1:] != bwt[:-1]) & (lcp[1:n] >= L)
    cum = np.cumsum(longj)
    x = np.arange(n)
    marked = ((cum[np.minimum(x + k, n - 1)] - cum[np.maximum(x - k, 0)]) > 0)[isa].tolist()
    lim = lim_k(sa, lcp, k, False).tolist()
    i = 0
    z = g = inner = E = 0
    gap_start = None
    while i < n:
        if lim[i] >= L:
            if gap_start is not None:
                gap_start = None
            z += 1
            E += 1
            i += lim[i]
        else:
            if gap_start is None:
                gap_start = i
                g += 1
                E += 1
            elif marked[i]:
                inner += 1
                E += 1
            i += 1
    S, E2, z2, rL = lazy_cost(t, sa, lcp, k, L)
    assert (E, z) == (E2, z2) and E == z + g + inner
    return z, g, inner, rL


if __name__ == "__main__":
    raw = b"".join(
        open(R + p, "rb").read()
        for p in [
            "docs/journal/2026-10-29-cooperative-decoder/coop-decoder-20261029T174657Z.jsonl",
            "docs/journal/2026-11-05-binding-census/results.json",
            "docs/notebook/2026-12-02-default-a5a6a-vm-gate/run1-guards.jsonl",
        ]
    )
    t = rle1(raw[:200000])
    n = len(t)
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    print(f"JSON (Wikidata density), per kB: E = z + g + interior marked gap positions")
    for L in (8, 16):
        for k in (1, 2, 4, 8):
            z, g, inner, rL = decompose(t, sa, lcp, k, L)
            f = 1000 / n
            print(
                f"   L={L:>2} k={k}: E={(z + g + inner) * f:5.1f} = z {z * f:5.1f} + g {g * f:5.1f} + interior {inner * f:5.1f}   (long joins {rL * f:.1f}/kB)"
            )
