"""Own experiment (00:29Z, 9 Dec): copies with clipped residuals, no exact LCP at all.

With h[x] = a(x) + Y_{e(x)}, a copy whose length uses a(x) + min(L', Y_e) in place of h[x] is still a valid copy
(a prefix of the true match), and the threshold decisions min(L, h) are exact for L <= L'. ChatGPT's clipped contexts
C_i = pref_L'(J_i C_{i+1}) supply min(L', Y_e) deterministically, with no LCE and no shortest-path graph.
Measured: k = 1 threshold-greedy coverage with clipped lengths, for L' = L, 2L, 64, 128, against true LCP."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(
    open(os.path.join(HERE, "greedy_vs_optimal.py")).read().split("\nif __name__ == '__main__':")[0]
)


def gap_parts(t, sa, lcp):
    """a[x] (forward connection length) and Y[x] = h[x] - a[x] for every adjacent rank gap x >= 1."""
    n = len(t)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    a8 = np.frombuffer(t, np.uint8)
    F = a8[sa]
    psi = np.where(sa + 1 < n, isa[np.minimum(sa + 1, n - 1)], -1)
    psi_l, F_l = psi.tolist(), F.tolist()
    a = np.zeros(n + 1, np.int64)
    term = np.zeros(n + 1, np.int64)
    done = np.zeros(n + 1, bool)
    for x in range(1, n):
        if done[x]:
            continue
        path = []
        u, v = x - 1, x
        while psi_l[u] >= 0 and psi_l[v] >= 0 and F_l[u] == F_l[v] and psi_l[v] == psi_l[u] + 1:
            path.append(v)
            u, v = psi_l[u], psi_l[v]
            if done[v]:
                break
        if done[v]:
            base, e = a[v], term[v]
        else:
            base, e = 0, v
            done[v] = True
            a[v] = 0
            term[v] = v
        for j, g in enumerate(reversed(path)):
            a[g] = base + j + 1
            term[g] = e
            done[g] = True
    Y = np.zeros(n + 1, np.int64)
    Y[1:n] = lcp[1:n] - a[1:n]
    assert np.all(Y[1:n] == lcp[term[1:n]])  # Y_e = h[e]: residual is the LCP at the terminal gap
    return a, Y


def lim_clipped(sa, lcp, a, Y, clip):
    n = len(sa)
    h = lcp.copy()
    h[1:n] = a[1:n] + np.minimum(Y[1:n], clip)
    return lim_k(sa, h, 1, False)


if __name__ == "__main__":
    tests = [
        (
            "JSON decoder logs + census (Wikidata density)",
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
            "JSONL benchmark records",
            open(
                R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl", "rb"
            ).read(),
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
        a, Y = gap_parts(t, sa, lcp)
        true1 = lim_k(sa, lcp, 1, False)
        print(f"{name}: k=1 threshold-greedy coverage, residual clipped at L' (true LCP last)")
        for L in (8, 16):
            cells = []
            for clip in (L, 2 * L, 64, 128):
                lc = lim_clipped(sa, lcp, a, Y, clip)
                assert np.all(lc <= true1)
                cells.append(f"L'={clip}: {greedy(lc, L):.1%}")
            print(
                f"   L={L:>2}: "
                + ", ".join(cells)
                + f", true: {greedy(true1, L):.1%}; a only (L'=0): {greedy(lim_clipped(sa, lcp, a, Y, 0), L):.1%}"
            )
