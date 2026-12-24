"""Own experiment (21:11Z): the BWT's bidirectional macro scheme. For every text position q with x = ISA[q+1] not a
run head (L[x] == L[x-1]), T[q] = T[SA[x-1]-1]; run heads give r literals. Measure phrases (maximal runs of
consecutive q with consecutive sources), acyclicity, and resolution depth (copy hops to a literal), which is the number
of copy passes an emitter executing the scheme with no LF walk would need."""

import sys, bz2, numpy as np, collections
import os

exec(
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "lz77_envelope.py"))
    .read()
    .split("src=bz2.decompress")[0]
)


def scheme(t):
    n = len(t)
    sa = sa_doubling(t, True).tolist()
    isa = [0] * n
    for i, p in enumerate(sa):
        isa[p] = i
    a = t
    L = [a[(p - 1) % n] for p in sa]
    src = [-1] * n
    for q in range(n):
        x = isa[(q + 1) % n]
        if x > 0 and L[x] == L[x - 1]:
            src[q] = (sa[x - 1] - 1) % n
    lits = sum(1 for s in src if s < 0)
    phrases = sum(
        1
        for q in range(n)
        if src[q] < 0 or q == 0 or src[q - 1] < 0 or src[q] != (src[q - 1] + 1) % n
    )
    depth = [-1] * n
    for q0 in range(n):
        path = []
        q = q0
        while depth[q] < 0 and src[q] >= 0 and len(path) <= n:
            path.append(q)
            q = src[q]
        base = 0 if src[q] < 0 and depth[q] < 0 else depth[q]
        if depth[q] < 0:
            depth[q] = 0
        for p in reversed(path):
            base += 1
            depth[p] = base
    assert all(t[q] == t[src[q]] for q in range(n) if src[q] >= 0)
    d = sorted(depth)
    return lits, phrases, d


for name, raw in [
    (
        "JSONL records",
        open(
            os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../")
            + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl",
            "rb",
        ).read()[:200000],
    ),
    (
        "Rust source",
        bz2.decompress(
            open(
                os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../")
                + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
                "rb",
            ).read()
        )[:200000],
    ),
]:
    lits, ph, d = scheme(raw)
    n = len(raw)
    print(
        f"{name}: n={n}, literals {lits} (= r), phrases {ph} ({ph / lits:.2f} r), mean phrase {n / ph:.1f} B; resolution depth mean {sum(d) / n:.1f}, median {d[n // 2]}, 99% {d[99 * n // 100]}, max {d[-1]}"
    )
