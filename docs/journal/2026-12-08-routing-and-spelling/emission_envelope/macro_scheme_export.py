"""Export the macro-scheme source arrays (int32) of three 800 kB proxies for macro_scheme_sweeps.c, and check that
byte resolution depth equals the offset of row ISA[q+1] within its BWT run. Usage:
  python3 macro_scheme_export.py && cc -O2 -o /tmp/sweeps macro_scheme_sweeps.c && for f in jsonl jsonlogs rust; do /tmp/sweeps $TMPDIR/$f.src; done"""

import sys, os, bz2, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "../../../../")
exec(open(os.path.join(HERE, "macro_scheme_phrase_graph.py")).read().split("if __name__")[0])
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
    t = rle1(raw[:800000])
    n = len(t)
    sa = sa_doubling(t, True)
    isa = np.empty(n, np.int64)
    isa[sa] = np.arange(n)
    L = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    src = scheme(t)
    x = isa[(np.arange(n) + 1) % n]
    head = np.r_[True, L[1:] != L[:-1]]
    hp = np.maximum.accumulate(np.where(head, np.arange(n), 0))
    off = x - hp[x]
    from macro_scheme_fragments import depths

    d = depths(src)
    print(name, "depth == offset of row ISA[q+1] within its BWT run:", bool(np.all(d == off)))
    src.astype(np.int32).tofile(os.path.join(os.environ.get("TMPDIR", "/tmp"), f"{name}.src"))
