# Canonical word identifiers: frozen investigation

Baseline: 19feff7eb3922a18e655d4e14b1837cd06a3a41e. Source: the exact labelled-band
composition receipt, which explicitly distinguishes DAG identity from semantic
word equality. Investigation: permutation-product-discovery--canonical-word-concat.

Question: can exact, parenthesization-independent word identifiers coalesce bands
without expanding emitted words, and does dyadic canonicalization actually offer
cheap concatenation under a one-byte alignment shift?

Contract: finite byte words in one arena; empty words allowed; canonical shape
splits length n>1 at its largest power of two strictly below n. Exact interning
uses child identities (Python dictionaries compare complete keys, no probabilistic
fingerprint equality). Equal canonical root IDs must be equivalent to equal words.
Band coalescing additionally requires adjacency and equal displacement; coordinates,
source labels, first-return stopping, cycles and coverage are otherwise unchanged.
No decoded transcript is a compressed representation; all DAG nodes count.

Before measurements: implement canonical concatenation/slicing and retain a raw
structural-DAG comparator. Exhaust binary words through length 8 over all binary
parenthesizations; seeded arbitrary byte strings through 256 with random splits;
empty and unequal words; prove shape induction. Differential-check adjacent-band
coalescing against expanded bytes. Compare counted visits/new nodes, not timing,
on powers of two through 65536: homogeneous, period-2 and a deterministic
order-2 byte de Bruijn prefix with distinct adjacent pairs. Control is aligned
concatenation; treatment is one-byte prepend/shift. Huge shared periodic words
(up to 2^40 bytes) must be handled without materializing their output.

Decision: exactness failure blocks the operation. A claim of universally
logarithmic canonical concatenation is rejected by a linear counted family;
finite byte witnesses are reported as finite witnesses, not an asymptotic theorem.
If full canonicalization is costly, test demand-only exact comparison by paired
DAG traversal that skips equal node IDs and memoizes interval comparisons; charge
all visited pairs and cache records. No hash-only acceptance or relaxed equality.

Budget: 60 minutes active work; at most 120 seconds execution per probe and 512 MiB
RSS. No root production edits, workstation runs, new dependency or paid compute.
One source-pinned operation/obstruction receipt, reproducible raw counts and delta.
No decoder speed, i9 transfer, universal compressed-string bound or adoption claim.

## Append-only execution record

- 2026-12-02: implementation pinned at 310be8ce before the first successful run.
  `/usr/bin/time` was absent, so the command used Python `resource` and
  `time.monotonic` only to verify the finite execution budget, with `timeout 120s`.
  First successful probe: 129,959 binary parenthesizations exact; 8.90 s,
  153,656 KiB maximum RSS. At n=65,536 the unique-pair shift allocated 98,302
  nodes versus one for aligned doubling; periodic length 2^40 used 79 shift nodes.
  The log-time universal-concat hypothesis is rejected on this finite family.
- Next within the same scope: add memory-accounting counters (intern/cache records,
  reachable roots) and reverse/unequal raw-grammar checks. These are diagnostic
  refinements, not a changed decision rule. Preserve the first results separately.
- Accounting refinement at eaaa313f: same exactness passes; 7.60 s / 153,712 KiB.
  For n=65,536 unique pairs, all 65,535 final internal nodes are new; 294,891
  concat/slice cache records remain, separately from 65,535 demand-comparison
  records. A finite family alone does not disprove an asymptotic big-O bound:
  the first-run wording about universal log-time is only a finite cost falsifier.
- Analytical refinement: binary de Bruijn cycles of order h=2^t have length
  n=2^h. Rotating by one byte requires n/h fresh canonical length-h nodes,
  because all h-substrings are distinct and old/new alignments are disjoint.
  This proves an infinite-family Omega(n/log2 n) node lower bound in the
  specified canonical representation. Check h=2,4,8,16; no claim that the
  finite byte-pair witness proves a universal linear lower bound.
