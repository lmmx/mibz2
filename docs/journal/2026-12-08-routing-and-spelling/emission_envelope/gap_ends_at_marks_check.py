"""Lemma check (21:22Z): in the k = 1 threshold-greedy parse every spelled interval ends at a copy start whose SA row
is a run head or run tail (a mark), so every gap is an LF walk from a known row."""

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
    rk = np.empty(n, np.int64)
    rk[sa] = np.arange(n)
    L = np.frombuffer(t, np.uint8)[
        (sa - 1) % n
    ]  # BWT letter (non-cyclic: sa=0 row wraps, harmless here)
    head = np.r_[True, L[1:] != L[:-1]]
    tail = np.r_[L[:-1] != L[1:], True]
    for Lth in (8, 16, 64):
        lp = lpf_k(sa, lcp, 1).tolist()
        i = 0
        ends = []
        starts_mid = 0
        ingap = False
        while i < n:
            if lp[i] >= Lth:
                if ingap:
                    ends.append(i)
                ingap = False
                i += lp[i]
            else:
                ingap = True
                i += 1
        ok = [head[rk[b]] or tail[rk[b]] for b in ends]
        print(
            f"{name} L={Lth}: {len(ends)} spelled intervals end at a copy start; at a run-boundary row: {sum(ok)}/{len(ends)}"
        )
