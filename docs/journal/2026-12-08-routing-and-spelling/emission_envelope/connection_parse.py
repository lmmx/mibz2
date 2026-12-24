"""Own experiment (21:11Z): the connection parse. Each original gap connection (bottom cut (x-1, x) followed under LF
until a top cut) is a pair of equal text intervals of length l - 1 ending just before SA[x-1] and SA[x] (cyclic text).
Copy the later occurrence from the earlier; report the fraction of text bytes covered by such copies of length >= L,
against the greedy LZ77 envelope and the induction-grammar frontier (uniform policy) on the same 200 kB samples."""

import sys, bz2, numpy as np
import os

exec(
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "lz77_envelope.py"))
    .read()
    .split("src=bz2.decompress")[0]
)


def conn_cover(t, Ls=(16, 32, 64, 128)):
    n = len(t)
    sa = sa_doubling(t, True)
    a = np.frombuffer(t, dtype=np.uint8)
    L = a[(sa - 1) % n]
    order = np.argsort(L, kind="stable")
    lf = np.empty(n, dtype=np.int64)
    lf[order] = np.arange(n)
    sa = sa.tolist()
    lf = lf.tolist()
    L = L.tolist()
    finv = [0] * n
    for x in range(n):
        finv[lf[x]] = x
    cov = {l: np.zeros(n, dtype=bool) for l in Ls}
    npairs = 0
    lens = []
    for x in range(1, n):
        # bottom cut: preimages of x-1, x are not an adjacent same-letter pair
        a0, b0 = finv[x - 1], finv[x]
        if b0 == a0 + 1 and L[a0] == L[b0]:
            continue
        # follow forward under LF while letters agree (top cut = letters differ)
        u, v = x - 1, x
        l = 0
        while L[u] == L[v]:
            u, v = lf[u], lf[v]
            l += 1
            if v != u + 1:
                break
        lens.append(l)
        npairs += 1
        if l < min(Ls):
            continue
        p, q = (
            sa[x - 1],
            sa[x],
        )  # text positions of the two rows; the equal intervals are [p-l, p) and [q-l, q)
        later = max(p, q)
        for Lth in Ls:
            if l >= Lth:
                s = later - l
                if s >= 0:
                    cov[Lth][s:later] = True
                else:
                    cov[Lth][0:later] = True
                    cov[Lth][s % n :] = True
    return npairs, {l: cov[l].mean() for l in Ls}, (lens, cov)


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
    k, cov, (lens, _c) = conn_cover(raw)
    ph = lz_envelope(raw)
    n = len(raw)
    print(
        f"{name}: connections {k}, mean length {sum(lens) / len(lens):.1f}, total {sum(lens)} (n-1={n - 1})"
    )
    for Lth in (16, 32, 64, 128):
        lz = sum(l for i, l, s in ph if l >= Lth and s >= 0) / n
        print(
            f"   L={Lth:3d}: connection-parse copy coverage {cov[Lth]:6.1%}   LZ77 envelope {lz:6.1%}"
        )

print(
    "--- coverage at small thresholds, and the uncovered intervals a residual walk would have to spell ---"
)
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
    n = len(raw)
    k, cov, (lens, c) = conn_cover(raw, Ls=(1, 2, 4, 8, 16))
    print(
        f"{name}: coverage by connection copies of length >= 1, 2, 4, 8, 16: "
        + ", ".join(f"{cov[l]:.1%}" for l in (1, 2, 4, 8, 16))
    )
    # uncovered intervals at L=8
    for Lth in (8, 16):
        u = ~c[Lth]
        starts = int(u[0]) + int(((~u[:-1]) & u[1:]).sum())
        ulen = int(u.sum())
        print(
            f"   L={Lth}: uncovered bytes {ulen / n:.1%} in {starts} intervals (mean length {ulen / max(starts, 1):.1f})"
        )
