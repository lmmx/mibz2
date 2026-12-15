claim: aarch64-neon-pmull-kernels
by: codex
outcome: partial
evidence: #3397, #3399, #3423, research/composition-probes/aarch64-native-validation/README.md

**Objective.** Preserve the ARM speedup on the compact scanner handover in
production after #3399. No ARM result is evidence for the i9.

**Implementation.** The NEON records front packs 64 bytes directly into the
two bitmaps. It supplies the implicit end marker even on a word boundary,
shares its list update with the public front and uses the scalar path when
the sparse list is nonempty. The NEON column path consumes those side entries
and the implicit marker with safe iterators. Neither path widens the block.
The four review findings in #3423 are addressed with little-endian dispatch,
fresh-capacity tests, Miri coverage and the trusted-records proof.

**Next.** Recheck correctness, run the unchanged native stop test once on this
new decoder and obtain independent B5 review of the changed implementation.
Retain the previous measurement and review for their original scope.
