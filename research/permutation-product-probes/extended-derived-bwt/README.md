# Extended derived BWTs, non-primitive blocks and the primary index

Investigation `permutation-product-discovery--extended-derived-bwt` (6 December 2026).

**Question (frozen at acquisition, before any check ran).** Extend the derived-BWT theorem, the
composition law `D_v(D_w(T)) = D_{η_w(v)w}(T)`, the branching proposition and the
return-boundary theorem from primitive cyclic texts to (a) the extended BWT of a multiset of
primitive necklaces, (b) non-primitive blocks `x^q` and (c) bzip2's primary-index convention.
Prove each statement, or give the corrected statement with a minimal counterexample. Commit
exhaustive checkers next to the existing ones in
`docs/journal/2026-12-05-algebra-of-computational-structures/`.

**Falsifier.** Any single multiset, block, column or `origPtr` in the enumerated ranges on which
a stated identity fails stops the claim as stated. The failure is then recorded as a scoped
correction.

**Result.** No identity failed. All four statements extend, with three corrections of form and
no counterexamples:

- the cyclic order on each first-letter section becomes a permutation;
- copy gaps never separate;
- the family forgets the number of necklaces.

`origPtr` transports as `(π_W, δ_W)`. This proves the derived-column routing primary-row rule for
every column, malformed ones included. Inside `origPtr`'s first-letter section, `π_W` is
determined by the section family. Outside it, it is not (`abbc`/`abcb`).

The note:
[extended-derived-bwts-and-the-primary-index.md](../../../docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md).

**Checker.**
`docs/journal/2026-12-05-algebra-of-computational-structures/extended_derived_bwt_checks.py`
(sha256 `f098ce42…a9cff8`, given in full in `SHA256SUMS`). It needs Python 3.9 or later and the
standard library only. It also uses the system `bz2` module for §6. The run was Python 3.13.18 on
a 2-vCPU Linux container, in 34.5 s wall. Its full output is in `run-output.txt`.

**Scope.** These are finite exhaustive checks over small alphabets and lengths, plus proofs. No
timing or decoder change was made, and no production claim follows. The real-encoder check uses
blocks without runs of four, so RLE1 is the identity.
