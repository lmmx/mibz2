# Nested first-return induction — frozen investigation

Base: cb6fc017f0441e3878387bc6c75c908c36661396. Sources: the labelled-return-band
and sparse-labelled-coordinate receipts at that revision. This is an exact
adapter for existing operations, not a novelty claim for induction transitivity.

Question: for B subset A in a finite labelled permutation, can first-return bands
on A produce the first-return map on B without consulting base rows, preserving
original coordinates, source-word order and original step counts? Does small
output band count bound the work of a simple interval constructor?

Contract: arbitrary finite bijection; sparse A; nonempty B subset A; finite byte
source words (including empty); positive first return; cycles missing B omitted.
Every input band has one displacement, one word and one positive base-step count.
Output words concatenate in traversal order and counts add. No root decoder or
malformed-bzip2 behavior changes; reject malformed interval/map/word contracts.

Before data: implement an interval propagation reference using only input bands,
B intervals and an exact concatenation DAG, with no dense row/rank table inside
construction. Compare against an independent dense orbit oracle. Test exhaustive
permutations, nested subsets and binary labels through n=4, all nested subsets
and permutations with constant labels through n=5, 1,000 seeded multicycle and
sparse-coordinate cases through n=128, empty/multibyte labels, and invalid inputs.
Compare nested and direct destinations, words, base-step counts and induced cycle
coverage. Check the structural output bound K <= b + (r-a) + e, where a and b
are component counts of A and B, r input bands, and e adjacent-within-A changes
of B membership. Preserve any counterexample; do not weaken the bound after data.

Construct the one-anchor rotation family with m=16,64,256,1024 to expose the
interval-step and DAG-storage costs even if output has one band. This is an
operation-count comparison, not a hardware timing claim. Charge all validation,
splitting, dictionaries, intermediates and actual output emission. No transcript
is a compressed representation; literals remain input payload and concatenations
are explicit nodes.

Budget: 90 minutes reasoning/implementation; <=120 CPU seconds per finite check,
<=256 MiB max RSS. Stop on a decisive scoped obstruction or exhausted budget.
Deliver one proof/operation receipt, executable checks, raw deterministic JSON
and delta. No corpus performance, workstation run, adoption or catalogue import.
