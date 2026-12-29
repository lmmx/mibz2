# Lean 4 Formalization of Spiral Induction, Deferred Interval-RLE1 Editing, and Local-Page Settlement

**Date:** 2026-12-27
**Investigation:** `explore--lean-bzip2-interval-rle-settlement`
**Base commit:** `b1ae85b5fc506e857441ca9871f6a59bf9b482ae` (`master`)
**Branch:** `research/lean-bzip2-interval-rle-settlement`
**Production `src/` edits:** none

---

## Summary

To move `research/lean-bwt` from `WordIET` / first-return BWT inversion toward a complete mathematical description of shipped `mibz2`, this tranche audits and formalizes the four default-enabled acceleration and settlement layers sitting between `WordIET` elimination and final post-RLE1 block bytes + CRC-32/BZIP2:

1. **Euclidean spiral contraction & `FlatSlice` compact tape** ([`LeanBwt/Settlement/Spiral.lean`](../../research/lean-bwt/LeanBwt/Settlement/Spiral.lean), 907 lines) — `src/open/endpoint.rs::eliminate::<true>`, `src/open/spirals.rs`, `src/open/endpoint/out_scratch_flat.rs`.
2. **128-bit Mycroft SWAR interior-quartet detector & `MASK13` long-word scan** ([`LeanBwt/Settlement/SwarQuartet.lean`](../../research/lean-bwt/LeanBwt/Settlement/SwarQuartet.lean), 736 lines) — `src/open/interval_rle.rs:95-169`, `src/crc.rs::has_rle1_quartet`.
3. **Pre-spelling deferred interval-tour RLE1 exact-length & dictionary editing** ([`LeanBwt/Settlement/IntervalRle.lean`](../../research/lean-bwt/LeanBwt/Settlement/IntervalRle.lean), 885 lines) — `src/open/interval_rle.rs`, `src/open/out_tail_tour/program.rs`.
4. **Local-page fused RLE1 + CRC-32 settlement, in-place high-water shift safety, and `atlas-settle-v6` prefix-CRC hand-back** ([`LeanBwt/Settlement/PageSettlement.lean`](../../research/lean-bwt/LeanBwt/Settlement/PageSettlement.lean), 903 lines) — `src/open/out_tail_tour.rs::PageSettlement`, `src/crc.rs::CleanRle1Result`, `src/rle.rs::unrle_in_place`.
5. **Umbrella end-to-end BWT composition** ([`LeanBwt/Settlement.lean`](../../research/lean-bwt/LeanBwt/Settlement.lean), 134 lines, exported via `public import LeanBwt.Settlement` in `LeanBwt.lean`) — composes all four modules directly with existing `LeanBwt.BWT` and `LeanBwt.Inversion.tourReadout_bwt`.

Total addition: **3,565 lines** of Lean 4.37.1 proofs across 5 modules. Full `lake build` passes cleanly across all **6,749** targets (zero errors, zero warnings in new modules, zero `sorry`, all existing proofs untouched). All **63** exported theorems were verified with `#print axioms` (`research/explorations/lean-bzip2-interval-rle-settlement/axioms-check.txt`) and depend strictly on standard Lean axioms (`propext`, `Classical.choice`, `Quot.sound`).

---

## Key Mathematical Results

### 1. Spiral Contraction & `FlatSlice` Tape (`LeanBwt.Settlement.Spiral`)

- `wordPower_eq_replicate_flatten` / `wordPower_length`: binary exponentiation (`Elim::power`) equals `(List.replicate q w).flatten`.
- `topSpiral_iterate_eq`, `botSpiral_iterate_eq`, `spiralStep_eq_iterate_step`: when the two rightmost active pieces `x ≠ y` are adjacent on the winning side, one Euclidean spiral contraction equals `WordIET.step^[q]` identically for `q = (winner_width - 1) / loser_width`.
- `spiralStep_wellFormed`, `spiralStep_represents`, `spiralStep_totalWidth_lt`, `spiralElimToWidth_spec`, `spiralElimToWidth_tourReadout_bwt`: lifts `WordIET.WellFormed`, `WordIET.Represents (lf (bwtLast t)) (bwtLast t)`, strict width decrease, and `tourReadout_bwt` directly to spiral-accelerated elimination.
- `FlatSlice.create_atom_spec`, `FlatSlice.append_preserves_valid`, `FlatSlice.put_failed_mono`, `FlatSlice.put_spec`: proves exact 32-bit handle decoding `(min len 8191 << 19) | offset` with 4-byte LE length escape (`u32FromLeBytes_u32ToLeBytes`), preservation of all previously issued handles under append-only growth, and sticky failure semantics for fallback to `induced_inline_short`. Surfaced the non-emptiness precondition `0 < m + n` required to avoid `FLAT_SPACE % FLAT_SPACE = 0` wrap-around (guaranteed by `spiralStep_word_pos`).

### 2. Mycroft SWAR Interior-Quartet Scan (`LeanBwt.Settlement.SwarQuartet`)

- `mycroft_zero_byte_iff`, `LO128_eq_hex`, `HI128_eq_hex`, `hasZeroByte128_iff`: proves `(q - LO) & (~q) & HI ≠ 0 ↔ ∃ j < n, byteAt q j = 0` by induction on byte lanes for all `2^(8n)` values (specialized to `BitVec 128`).
- `swarU128HasInteriorQuartet_iff`: proves both zero false negatives and zero false positives across all `5 ≤ len ≤ 17`.
- `check16At_iff`, `scanLongWordFlags_interior_iff`, `scanLongWordFlags_suff_eq`: proves exactness of `scan_long_word_flags` (`interval_rle.rs:120-169`). Notably, `MASK13 = !0u128 << (13 * 8)` checks 13 lanes (`len = 17`), not 12 (`len = 16`), because at every loop offset `i ≤ len - 17`, lane `d = 12` has its 5th count byte at `i + 16 < len`, strictly inside `bytes` even though byte `16` lies outside the 16-byte load.

### 3. Pre-Spelling Deferred Interval-RLE1 Editing (`LeanBwt.Settlement.IntervalRle`)

- `countOnlyEdit_eq_unrleRef`, `edited_length_exact`, `editWordList_flatten_eq_countOnlyEdit`: under `IntervalRleGuards` (Guards A, B1 `c ≠ letter`, B2 `¬ hasQuartetAt raw p`), replacing only each count byte `raw[p]` by `List.replicate raw[p].toNat raw[p - 1]` — independently per return word — matches greedy `unrleRef raw` byte-for-byte with exact pre-spelling output length `n + sumExtras - countHits`. The strong-induction invariant `∀ d < 4, isCount (i + d) = false` shows why Guard B1 rules out false hits at `i + 5, i + 6, i + 7` and Guard B2 rules out `i + 8`.
- `locateInWords_spec`, `boundary_quartet_classification`: exhaustive 5-case partition of every quartet in `ws.flatten` into strictly interior (`s ≥ 5`) vs trailing run `s ∈ {1, 2, 3, 4}` followed by `4 - s` matching bytes in `(ws.drop (k + 1)).flatten` (`J(a, 4 - s)`).
- `SingleHopPrefix.cmp2_eq_compare`, `SingleHopPrefix.cmp3_eq_compare`: proves exact single-hop lexicographic comparisons (`interval_rle.rs:182-258`) for binary-searching `J(a, 2)` and `J(a, 3)`.
- `guardA_rules_out_unfinished`: proves checking cyclic hits landing in `{0, 1, 2, 3}` eliminates terminal unfinished quartets (`(n - 4 + 4) % n = 0 < 4`).
- `rollbackDict_step_inv`, `rollbackDict_list_inv`: proves LIFO revert log replay + length truncation restores `DictState` identically on any `edited_length` refusal (`program.rs:79`).

### 4. Local-Page Fused Settlement & `atlas-settle-v6` (`LeanBwt.Settlement.PageSettlement`)

- `crcUpdate_append`, `crc32_check_123456789` (`0xFC891918`), `crc32_nil` (`0x00000000`): executable CRC-32/BZIP2 specification and chunk homomorphism.
- `shift_no_overwrite`, `shift_step_cursor_safe`, `expandWithRuns_take_before_first`: proves that shifting `data[first..n]` up by `shift = max_{0 ≤ k ≤ R} ∑_{r < k} (e_r - 1)` maintains `dst_k ≤ src_k` before and after every run expansion (exact safety gap `shift - excess_k ≥ 0`) and leaves `data[..first]` untouched, covering both `src/rle.rs::unrle_in_place` and `PageSettlement::settle`.
- `findRuns_expand_eq_unrleRef`: proves `findRuns` + `expandWithRuns` equals canonical `unrleRef` including exact `RleError.runUnfinished`.
- `seam_clean_splits_unrle` & `SettleState.stepClean_inv`: proves the `≤ 7`-byte seam + clean-commit fast path (`out_tail_tour.rs:170-205`).
- `findCompleteRunsFrom_splits_unrle` & `SettleState.stepRuns_inv`: proves the general `find_runs` + carry-shrinking path (`carry = min(4, end - src)`, `out_tail_tour.rs:208-262`), including when `find_runs` hits a mid-block 4-byte unfinished quartet on a non-last page (`find_runs.is_err() && !last`).
- `prefix_crc_reuse_sound`, `prefix_crc_reuse_expandWithRuns`, `prefix_crc_guard_necessary`: proves sufficiency of `prefix_len ≤ first_rel ∧ prefix_len ≤ committed.length` for `atlas-settle-v6` prefix-CRC hand-back, plus a constructive 7-byte counterexample `[1, 2, 7, 7, 7, 7, 0]` proving `prefix_len ≤ first_rel` is strictly necessary (`0x2DA65737 ≠ 0x8349E991`).
- `SettleState.complete_sound`, `resolveSettleOutcome_sound`: proves `SettleOutcome::Finished`, `NotApplied`, and `RetryFromRuns` all agree with `unrleRef` + `crc32` on every valid and malformed block.

### 5. End-to-End Composition (`LeanBwt.Settlement`)

- `spiralElim_intervalRle_endToEnd`: composes `WordIET.ofColumn (bwtLast t)` → `spiralElimToWidth` → `tourReadout_bwt` → `editWordList` → exact `unrleRef (List.ofFn t)`, exact pre-spelling length, and exact `crc32`.
- `spiralElim_pageSettlement_endToEnd`: composes `WordIET.ofColumn (bwtLast t)` → `spiralElimToWidth` → `tourReadout_bwt` → arbitrary chunk partition → `settleChunks` → `resolveSettleOutcome`, proving exact output + `crc32` on valid blocks and exact `RleError.runUnfinished` on malformed blocks.

---

## Coverage Matrix & Remaining Assumptions

The complete per-mechanism coverage matrix and seam contracts for integration with sibling tranches (`FrontEnd`, `Routes`, `CellsLanes`, `BackEnd`, `Parallel`) live in [`research/explorations/lean-bzip2-interval-rle-settlement/README.md`](../../research/explorations/lean-bzip2-interval-rle-settlement/README.md). The main explicit assumptions remaining outside this tranche's scope are:
1. Rust-to-Lean implementation refinement (doubly-linked `Elim`, AVX2 `FlatSlice` copies, `AaBand`/`SuffixBand` band collectors, and `find_runs_avx2`/`find_runs_neon`).
2. Algebraic equivalence of PCLMULQDQ 4-lane tree folding + Barrett reduction (`src/crc.rs:368-451`) to `crcUpdate` over GF(2)[x].
3. Upstream bitstream/Huffman/MTF decoding (`FrontEnd`), route dispatch (`Routes`/`CellsLanes`), and stream-level framing/parallel placement (`BackEnd`/`Parallel`), which are formalized in disjoint sibling tranches.
