# Registration: exact labelled interval composition and power fragmentation

Frozen before implementation or enumeration on 1 December 2026.

## Question and contract

Can two full-domain labelled piecewise-translation permutations be composed using
only their band boundaries, with an additive bound on output bands, and does that
bound permit compact repeated powers independently of labels?

Input: permutations p, q on original rows [0,n), each partitioned into nonempty
source intervals. Within a band the displacement and emitted finite byte word are
constant. Output at original x is q(p(x)), with word U(x) followed by V(p(x)).
All cycles, including fixed points and multiple cycles, are legal. A power k
returns p^k(x) and the k consecutive source labels starting at x; k=0 emits the
empty word. This is a fixed-step query, not a first-return map or a decoder.

Conjectured bound: the uncoalesced intersection construction has at most
min(n, B_p+B_q-1) bands. A labelled power therefore needs at most
min(n, 1+k(B_1-1)) bands. The experiment will test exact endpoints, all emitted
words, bijectivity and the standard cycle-length split under powers. It will also
test whether a one-step rotation with a single nonzero label attains linear band
growth despite constant-complexity unlabelled powers.

## Primary sources and scope

Repository baseline: 10a0022c (full SHA recorded with the frozen commit).
Primary contract: frontier/atlas/products/2026-11-30-labelled-return-bands.md;
programme: docs/journal/2026-11-30-permutation-research-programme.md;
historical consumer: docs/journal/2026-11-24-algorithm-level/ideal-permutation-structures/results.md
(source witness 943abeb5f6fbe854eb5cb69aa34fe45c826cfd2c).
Existing width-anchor and multi-interval STOPs are preserved. No claim of novelty
in interval-exchange composition itself; the contribution is an exact executable
labelled contract, representation accounting and falsification of a compact-power
assumption that could otherwise enter a constructor.

## Smallest bounded falsifier and decision rule

1. Exhaust all permutation pairs and binary labellings of both inputs for n=1..4.
   Compare every original-row destination and concatenated word to dense arrays.
2. Exhaust each permutation and binary source labelling for n=1..5, powers
   k=0..2n. Compare all destinations and labels, and cycles of length l splitting
   into gcd(l,k) cycles of length l/gcd(l,k) (k=0 handled as identity).
3. Check the rotation family at n=2..64 and k=0..2n; report exact canonical band
   counts against its all-zero-label control. Check invalid interval covers and
   overlapping/out-of-range image intervals are rejected.
4. One seeded 1,000-case diagnostic (seed 20261201), n in 1..64, arbitrary
   permutations and binary labels, tests nontrivial higher compositions.

Any counterexample is retained and refutes the corresponding general claim.
Otherwise publish a proof with assumptions and finite checks, not empirical
proof. Bound the probe to 10 minutes and 512 MiB; no timing comparison, corpus
selection, performance gate, decoder price, production edit or workstation run.
Charge band records, word-DAG nodes, leaves and lookup metadata symbolically;
materialized validation strings are oracle scratch, never a free representation.
