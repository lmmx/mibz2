"""Own check (22:09Z): how much of each irreducible (run-boundary) forward LCP is a forward connection, and how much
is a residual range minimum? For a boundary row x (L[x-1] != L[x]) walk the pair (x-1, x) forward under psi while the
first letters agree and the images stay adjacent: l steps. At the top either the first letters differ (LCP[x] = l)
or the images u', v' are not adjacent and LCP[x] = l + 1 + min LCP over (u', v']. Verified at every boundary; reports
the share of boundary LCP mass that the forward connection length l alone accounts for."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "k_local_sources.py")).read().split("\nif __name__ == '__main__':")[0])


def check(name, t):
    n = len(t)
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    a = np.frombuffer(t, np.uint8)
    F = a[sa]
    L = a[(sa - 1) % n]
    psi = np.where(sa + 1 < n, isa[np.minimum(sa + 1, n - 1)], -1)
    sa_l, psi_l, F_l, lcp_l = sa.tolist(), psi.tolist(), F.tolist(), lcp.tolist()
    # sparse table for range minimum
    tab = [lcp]
    j = 1
    while (1 << j) <= n + 1:
        prev = tab[-1]
        tab.append(np.minimum(prev[: -(1 << (j - 1))], prev[(1 << (j - 1)) :]))
        j += 1

    def rmq(lo, hi):  # min lcp[lo..hi]
        k = (hi - lo + 1).bit_length() - 1
        return int(min(tab[k][lo], tab[k][hi - (1 << k) + 1]))

    tot = conn = 0
    nb = 0
    resid_nonzero = 0
    for x in range(1, n):
        if L[x - 1] == L[x]:
            continue
        u, v, l = x - 1, x, 0
        while psi_l[u] >= 0 and psi_l[v] >= 0 and F_l[u] == F_l[v] and psi_l[v] == psi_l[u] + 1:
            u, v, l = psi_l[u], psi_l[v], l + 1
        if F_l[u] != F_l[v] or psi_l[u] < 0 or psi_l[v] < 0:
            want = l + (1 if (F_l[u] == F_l[v] and min(psi_l[u], psi_l[v]) < 0) else 0)
            resid = want - l
        else:
            pu, pv = psi_l[u], psi_l[v]
            lo, hi = min(pu, pv) + 1, max(pu, pv)
            want = l + 1 + rmq(lo, hi)
            resid = want - l
        assert want == lcp_l[x], (x, want, lcp_l[x])
        nb += 1
        tot += want
        conn += l
        resid_nonzero += resid > 0
    print(
        f"{name}: {nb} boundaries verified; forward-connection length accounts for {conn / max(tot, 1):.1%} of boundary LCP mass; "
        f"residual > 0 at {resid_nonzero / nb:.1%} of boundaries; mean boundary LCP {tot / nb:.1f}, mean connection part {conn / nb:.1f}"
    )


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
    for name, raw in tests:
        check(name, rle1(raw[:200000]))
