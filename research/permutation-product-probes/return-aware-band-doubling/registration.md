# Frozen question and falsifier

2026-12-02. Source master: ad5d4003aab95d05926a871748a2597140918b56.
Investigation: permutation-product-discovery--return-aware-band-doubling.

Can first-anchor stopping be composed in interval space without the cycle-splitting
error of ordinary powers? Build an exact reference for arbitrary finite permutations
of original coordinates, finite byte labels, and any anchor union (including empty).
An anchor query means a *positive* first return. A nonanchor query means first entry.
Cycles missing anchors must explicitly remain unresolved, never fabricate a return.

Candidate: initialise one edge, mark arrival at an anchor, double only unfinished
paths, and freeze completed paths. Investigate whether unfinished images remain
disjoint even though the complete stopped map need not be bijective. If so, test
an additive interval-refinement bound for each doubling; otherwise preserve a
counterexample and revise the algorithm within this record.

Freeze before data: independent row oracle; all permutations, binary labels and
anchor masks through n=5; 400 seeded cases through n=64; fixed-point, multicycle,
empty/all anchors, empty/multibyte labels, and malformed source/image/anchor cases.
Check original destination, ordered word, positive step count, hit flag at every
round, exact first-return cycle order and emitted coverage, and the proposed bound.
Retain deterministic outputs, seed, source/code pins and execution resource report.
A proof/reference operation with zero falsifier failures is a structural result,
not a new speed record. A counterexample bounds the failed statement explicitly.

Budget: 60 minutes elapsed contribution work, at most 300 seconds/512 MiB per
finite-check execution; at most three full executions for implementation repairs.
No corpus timings, production edits, hardware run, catalogue price or adoption.
Charge sorting, record scratch, retained word-DAG nodes and eventual expansion in
the analytical ledger. Never count a decoded transcript as compressed storage.
