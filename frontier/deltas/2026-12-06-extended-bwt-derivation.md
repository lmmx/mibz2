claim: permutation-product-discovery--extended-bwt-derivation
by: claude-code
outcome: done
evidence: docs/journal/2026-12-05-algebra-of-computational-structures/extended-bwt-derivation.md; docs/journal/2026-12-05-algebra-of-computational-structures/extended_bwt_checks.py

# Derived BWTs hold for the extended BWT, periodic blocks and the primary index

- **Question:** do the derived-BWT theorem, the composition law and the return-boundary theorem extend beyond primitive cyclic texts, to several cycles, non-primitive blocks and bzip2's `origPtr`?
- **Result:** yes, with ω-order and copy-index ties. Each cycle derives separately, distinct necklaces stay distinct, and cycles without the context drop out. A block `x^q` is the eBWT of `q` copies. Its decoder LF has `q` cycles and is never the block's own shift, and `D_w(x^q) = D_w(x)^q` (derivation preserves the exponent). The primary of a derived column is a pair `(row, offset)` that reconstructs the block exactly. Proofs are in the note.
- **Checks:** exhaustive over all multisets of primitive necklaces (total length ≤ 10 binary, ≤ 7 ternary), all blocks (≤ 12 binary, ≤ 8 ternary) and libbz2 output (≤ 14 binary, ≤ 9 ternary). Counts are in the note §8, zero failures. Mutations (letters by `r`, finite rotation order, links without overlaps) are caught.
- **Decoder-relevant:** `I(w) ∪ {primary row}` is not an LF in 2.8% of checked sections (smallest `ababb`, `b`). A coded derived column therefore needs the derived-column-routing probe's split-excursion exception, now proved exact and necessary. That probe's "cycle never meets the interval" case is impossible for a single bzip2 block, because every LF cycle is a copy of `x`.
- **Observed:** libbz2's `origPtr` for periodic blocks is a row equal to rotation 0, but not a fixed member of that class (usually the last, sometimes the first or a middle one). Decoding is unaffected; a positional tie assumption would be wrong.
- **Next:** the dendric census on held-out Wikidata (the other half of this run's preference) remains untaken here. Cross-block derived columns (several blocks as one multiset) are unexplored.
- **Caveats:** finite exhaustive checks plus proofs; no timing, no decoder change.
- **Incidents:** none
- **Utility:** 1 | closes the scope gap of three journal theorems and fixes the primary convention a coded derived column must use.
