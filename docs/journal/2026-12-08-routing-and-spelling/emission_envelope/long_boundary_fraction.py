"""Fraction of BWT run boundaries whose irreducible LCP is at least 8, 16, 64 (the boundaries the parse can use)."""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = HERE + "/../../../../"
exec(open(os.path.join(HERE, "k_local_sources.py")).read().split("if __name__")[0])
tests = [
    (
        "jsonl",
        open(
            R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl", "rb"
        ).read(),
    ),
    (
        "jsonlogs",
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
        "rust",
        bz2.decompress(
            open(R + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", "rb").read()
        ),
    ),
]
for name, raw in tests:
    t = rle1(raw[:200000])
    n = len(t)
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    L = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    b = np.nonzero(L[1:] != L[:-1])[0] + 1  # rows x with a run boundary between x-1 and x
    v = lcp[b]
    print(
        name,
        f"r={len(b) + 1}: boundaries with irreducible LCP >= 8, 16, 64:",
        " ".join(f"{(v >= k).mean():.1%}" for k in (8, 16, 64)),
    )
