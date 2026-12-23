# Frozen contract (written before any variant was timed; 19 December 2026)

- **Question:** can the shipped construction pass 1 (`construct_first_slot8` +
  `process_chunk_slot8_avx2` + `take_thick` + `OutQMeta::push_slow`, master a3dff72abe) be made
  materially faster per record by fixing what its compiled hot loop is bound by?
- **Inputs:** every Open block's real pass-1 input (`records`, `p`, `cap`, `out.len()`), dumped at
  a3dff72abe by a throwaway hook in `construct_capped` (`dump.patch`), from `corpora/wikidata.bz2`
  (SHA-256 82f65ace…, 233 Open blocks, 16,320,934 records). The generated `text.bz2`
  (`examples/ab.rs gen DIR 16`) has no block that reaches the slot8 first pass, so it has no
  kernel input; it stays a whole-decode guard only.
- **Exactness (an arm that fails is void):** against verbatim `A` on all 233 blocks: `First`
  (all four 256-arrays, `m`, `mark`, `mark_byte`, `runs`), `ns`, `heads`, `in_out`,
  `used_chunks`, `over`, the written `edges`, `Spill::next/ovf/cuts`, and **every byte of `out`**,
  on a zeroed and on a dirty (`0xA5`) buffer, with fresh and with warm (reused) scratch.
- **Timing:** whole-corpus pass-1 time per arm, 15 interleaved rounds with the arm order rotated
  each round, warm scratch, both the default release build and
  `-C llvm-args=-x86-branches-within-32B-boundaries`. Paired per-round ratio vs `A`.
- **Keep rule:** paired median vs `A` <= 0.915 (the elimination-chain screen's 8.5% step-level
  bar) in **both** builds, and the thin hot path has no stack reference (spill audit). Otherwise
  kill. A diagnostic arm (`D*`) is not exact by design and decides nothing.
- **Budget:** at most ten variants; VM only; no i9 spend.
