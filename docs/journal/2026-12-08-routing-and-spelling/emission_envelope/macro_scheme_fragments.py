"""Own experiment (21:22Z): execute the BWT macro scheme with splits. The phrase graph is cyclic (one giant SCC), but
every byte resolves (byte depth = copy hops to a literal). Cut every copy phrase where byte depth changes: each piece
then has all its sources resolved by the previous level, so a level-ordered (or any topological) execution of the
pieces is a valid memcpy program. Report: pieces F (memcpys), bytes per piece, levels (= max byte depth), and the
level profile (pieces per level: the parallelism available)."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "macro_scheme_phrase_graph.py")).read().split("if __name__")[0])


def depths(src):
    n = len(src)
    d = np.full(n, -1, np.int64)
    d[src < 0] = 0
    # resolve by iterated pointer following (vectorised): d[q] = 1 + d[src[q]]
    todo = np.nonzero(d < 0)[0]
    k = 0
    while len(todo):
        k += 1
        s = src[todo]
        ready = d[s] >= 0
        d[todo[ready]] = d[s[ready]] + 1
        todo = todo[~ready]
        assert k <= n
    return d


def fragments(name, t):
    n = len(t)
    src = scheme(t)
    lit = src < 0
    r = int(lit.sum())
    q = np.arange(n)
    d = depths(src)
    cont = (~lit) & (q > 0) & (~lit[q - 1]) & (src == (src[q - 1] + 1) % n)
    phrase_starts = int(((~lit) & ~cont).sum())
    piece = (~lit) & ~(cont & (d == d[q - 1]))
    F = int(piece.sum())
    D = int(d.max())
    lvl = d[piece]
    width = np.bincount(lvl, minlength=D + 1)[1:]
    narrow = width < 16
    print(
        f"{name}: n={n}, r/n {r / n:.3f}; copy phrases {phrase_starts} ({phrase_starts / r:.2f} r) -> depth-split pieces F={F} "
        f"({F / r:.2f} r, {F / n:.4f} n), {(n - r) / F:.1f} B/piece; levels {D}; byte depth median {int(np.median(d))}, mean {d.mean():.0f}"
    )
    print(
        f"   memcpys + literals per byte: {(F + r) / n:.3f} (LF walk: 1); levels with < 16 pieces: {int(narrow.sum())} of {D}; "
        f"median pieces per level {int(np.median(width))}"
    )
    return F, r, n, D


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
    for N in [int(a) for a in sys.argv[1:]] or [200000, 800000]:
        for name, raw in tests:
            fragments(f"{name} [{N // 1000} kB]", rle1(raw[:N]))
