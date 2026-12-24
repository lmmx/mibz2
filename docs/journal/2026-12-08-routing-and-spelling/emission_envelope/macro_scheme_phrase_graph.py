"""Own experiment (21:22Z): the BWT's bidirectional macro scheme as a program of memcpys.

For text position q with x = ISA[q+1]: if x is not a run head, T[q] = T[SA[x-1]-1] (equivalently T[i-1] = T[phi(i)-1]
with phi the r-index phi function); run heads give r literals. Copy phrases are maximal intervals of consecutive q
with consecutive sources. Questions measured:
  * counts: literals, copy phrases, bytes per copy phrase;
  * is the phrase dependency graph (P depends on Q when source(P) meets Q, Q a copy phrase) acyclic? SCC sizes;
  * if acyclic: critical path in phrases (levels) and the level-width profile, i.e. the parallelism a topological
    memcpy emitter has; the bytes moved per level.
Self-overlap is ignored: a phrase whose source overlaps itself is resolved by copying in the right direction.
"""

import sys, os, bz2, glob, numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import connected_components

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "lz77_envelope.py")).read().split("src=bz2.decompress")[0])


def scheme(t):
    n = len(t)
    sa = sa_doubling(t, True)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    a = np.frombuffer(t, np.uint8)
    L = a[(sa - 1) % n]
    x = isa[(np.arange(n) + 1) % n]
    ok = (x > 0) & (L[x] == L[np.maximum(x - 1, 0)])
    src = np.where(ok, (sa[np.maximum(x - 1, 0)] - 1) % n, -1)
    assert np.all(a[src[ok]] == a[np.nonzero(ok)[0]])
    return src


def analyse(name, t):
    n = len(t)
    src = scheme(t)
    lit = src < 0
    r = int(lit.sum())
    q = np.arange(n)
    start = (~lit) & ((q == 0) | lit[q - 1] | (src != (src[q - 1] + 1) % n))
    starts = np.nonzero(start)[0]
    # phrase end: next start or next literal
    brk = np.nonzero(start | lit)[0]
    nxt = np.append(brk[1:], n)
    pos_in_brk = np.searchsorted(brk, starts)
    ends = nxt[pos_in_brk]
    lens = ends - starts
    ps = src[starts]
    P = len(starts)
    assert lens.sum() == n - r
    # owner phrase of each byte (-1 for literals)
    owner = np.full(n, -1, np.int64)
    for i in range(P):
        owner[starts[i] : ends[i]] = i
    rows, cols = [], []
    for i in range(P):
        s, l = ps[i], lens[i]
        idx = (np.arange(s, s + l)) % n
        dep = np.unique(owner[idx])
        dep = dep[(dep >= 0) & (dep != i)]
        rows += [i] * len(dep)
        cols += dep.tolist()
    E = len(rows)
    G = csr_matrix((np.ones(E, np.int8), (rows, cols)), shape=(P, P))
    ncomp, lab = connected_components(G, directed=True, connection="strong")
    sizes = np.bincount(lab)
    big = np.sort(sizes)[::-1]
    print(
        f"{name}: n={n}, r={r} (r/n {r / n:.3f}), copy phrases {P} ({P / r:.2f} r), mean copy {lens.mean():.1f} B, "
        f"median {int(np.median(lens))} B, edges {E} ({E / max(P, 1):.2f}/phrase)"
    )
    print(
        f"   SCCs: {ncomp}; nontrivial {int((sizes > 1).sum())}, phrases in them {int(sizes[sizes > 1].sum())}, largest {big[:5].tolist()}"
    )
    # levels on condensation
    C = ncomp
    cr = lab[rows]
    cc = lab[cols]
    m = cr != cc
    import collections

    succ = collections.defaultdict(list)
    indeg = np.zeros(C, np.int64)
    pairs = set(zip(cc[m].tolist(), cr[m].tolist()))  # edge dependency -> dependent
    for u, v in pairs:
        succ[u].append(v)
        indeg[v] += 1
    level = np.zeros(C, np.int64)
    frontier = [c for c in range(C) if indeg[c] == 0]
    seen = 0
    while frontier:
        nf = []
        for u in frontier:
            seen += 1
            for v in succ[u]:
                level[v] = max(level[v], level[u] + 1)
                indeg[v] -= 1
                if indeg[v] == 0:
                    nf.append(v)
        frontier = nf
    assert seen == C
    lv = level[lab]
    D = int(lv.max()) + 1
    width = np.bincount(lv, minlength=D)
    byts = np.bincount(lv, weights=lens, minlength=D)
    cum = np.cumsum(byts) / (n - r)
    q50 = int(np.searchsorted(cum, 0.5))
    q90 = int(np.searchsorted(cum, 0.9))
    q99 = int(np.searchsorted(cum, 0.99))
    print(
        f"   critical path of the SCC condensation {D} levels; bytes resolved by level 1: {cum[0]:.1%}, 50% by level {q50 + 1}, 90% by {q90 + 1}, 99% by {q99 + 1}"
    )
    print(
        f"   width: level 1 {width[0]} phrases; levels with < 8 phrases: {int((width < 8).sum())} ({(width < 8).sum() / D:.0%}) holding {byts[width < 8].sum() / (n - r):.1%} of copied bytes"
    )
    return dict(n=n, r=r, P=P, D=D)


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
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 200000
    for name, raw in tests:
        analyse(name, rle1(raw[:N]))
