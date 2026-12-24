"""Own experiment (00:29Z, 9 Dec): the residuals Y_e of the forward-LCP equations, and the size of their system.

ChatGPT (00:29Z): h[x] = a(x) + Y_{e(x)}, where a(x) = forward connection length and e(x) its terminal gap;
Y_e = 0 if the first letters differ there, else Y_e = 1 + min_{u < x <= v} (a(x) + Y_{e(x)}) with u = psi(e-1),
v = psi(e). Exact deterministic cost O(G + Lambda) with Lambda = max Y_e; clipped decisions O(G + L).
Measured here on the proxies (RLE1 bytes, linear SA):
  * the distribution of Y_e over positive terminals: median, P(Y >= 16), P(Y >= 64), Lambda, sum (Y - L)+;
  * the incidence count of the closed system: sum over queries (u, v] of the elementary rank intervals cut out by
    all query endpoints (the leaf-to-Y edges of the graph; ChatGPT bounds each interval's multiplicity by sigma);
  * the corrected mark-only baseline: continuity of phi counted only across rows that are not labelled run heads
    (ChatGPT: numerical continuity can hold across a labelled cut, so the 22:09Z proxy needed its clip)."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(
    open(os.path.join(HERE, "greedy_vs_optimal.py")).read().split("\nif __name__ == '__main__':")[0]
)


def census(name, t):
    n = len(t)
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    a8 = np.frombuffer(t, np.uint8)
    F = a8[sa]
    L = a8[(sa - 1) % n]
    psi = np.where(sa + 1 < n, isa[np.minimum(sa + 1, n - 1)], -1)
    psi_l, F_l, lcp_l = psi.tolist(), F.tolist(), lcp.tolist()
    term = {}
    Y = []
    queries = []
    for x in range(1, n):
        u, v, l = x - 1, x, 0
        while psi_l[u] >= 0 and psi_l[v] >= 0 and F_l[u] == F_l[v] and psi_l[v] == psi_l[u] + 1:
            u, v, l = psi_l[u], psi_l[v], l + 1
        e = v
        if e in term:
            continue
        y = lcp_l[x] - l
        term[e] = y
        if y > 0 and psi_l[u] >= 0 and psi_l[v] >= 0 and F_l[u] == F_l[v]:
            Y.append(y)
            queries.append((psi_l[u], psi_l[v]))
    Y = np.array(Y)
    r = runs_of_bwt(t)
    ends = np.unique(np.array([p for q in queries for p in q]))
    inc = sum(
        int(np.searchsorted(ends, v) - np.searchsorted(ends, u, side="right")) + 1
        for u, v in queries
    )
    print(
        f"{name}: n={n}, r={r}; terminals {len(term)} ({len(term) / r:.2f} r), positive residuals {len(Y)}"
    )
    print(
        f"   Y: median {int(np.median(Y))}, mean {Y.mean():.1f}, P(Y>=16) {np.mean(Y >= 16):.1%}, P(Y>=64) {np.mean(Y >= 64):.1%}, "
        f"Lambda = max {int(Y.max())} ({Y.max() / r:.2f} r); sum (Y-16)+ = {int(np.maximum(Y - 16, 0).sum()) / r:.2f} r, "
        f"sum (Y-64)+ = {int(np.maximum(Y - 64, 0).sum()) / r:.2f} r"
    )
    print(
        f"   leaf-to-Y incidences over elementary intervals: {inc} ({inc / r:.2f} r); rows a naive scan reads: "
        f"{sum(v - u for u, v in queries) / n:.1f} n"
    )
    # corrected mark-only baseline
    head = np.r_[True, L[1:] != L[:-1]]
    tail = np.r_[L[:-1] != L[1:], True]
    out = np.zeros(n, np.int64)
    for sign, cut in ((-1, head), (1, tail)):
        y = isa + sign
        ok = (y >= 0) & (y < n)
        phi = np.where(ok, sa[np.clip(y, 0, n - 1)], -1)
        # T[j] = T[phi(j)] is guaranteed when row ISA[j+1] is not labelled-cut (head for phi, tail for phi^-1)
        nxt = np.r_[isa[1:], 0]
        cont = np.zeros(n, bool)
        cont[:-1] = ok[:-1] & ~cut[nxt[:-1]] & (phi[1:] == phi[:-1] + 1)
        m = np.zeros(n + 1, np.int64)
        c = cont.tolist()
        for i in range(n - 1, -1, -1):
            m[i] = m[i + 1] + 1 if c[i] else 0
        out = np.where(ok & (phi < np.arange(n)), np.maximum(out, m[:n]), out)
    true1 = lim_k(sa, lcp, 1, False)
    assert np.all(out <= true1)
    print(
        "   corrected mark-only baseline (greedy coverage at L = 8, 16, 64): "
        + ", ".join(
            f"{greedy(out, Lt):.1%} (true LCP {greedy(true1, Lt):.1%})" for Lt in (8, 16, 64)
        )
    )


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
        census(name, rle1(raw[:N]))
