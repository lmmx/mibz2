module

public import LeanBwt.Settlement.Spiral
public import LeanBwt.Settlement.SwarQuartet
public import LeanBwt.Settlement.IntervalRle
public import LeanBwt.Settlement.PageSettlement

/-!
# End-to-End Composition: Spiral Induction, Deferred Interval-RLE Editing, and Local-Page Settlement

Umbrella module exporting the four verified mathematical components of `mibz2`'s shipped
acceleration, pre-spelling RLE1 exact-length editing, and local-page RLE1+CRC settlement stack:

1. `LeanBwt.Settlement.Spiral` — Euclidean spiral contraction (`spiralStep`, `spiralElimToWidth`,
   exact identity with `WordIET.step^[q]`) and `FlatSlice` 32-bit escaped-length flat word tape
   (`src/open/endpoint.rs::eliminate::<true>`, `src/open/spirals.rs`,
   `src/open/endpoint/out_scratch_flat.rs`).
2. `LeanBwt.Settlement.SwarQuartet` — Exact 128-bit Mycroft SWAR zero-byte test
   (`mycroft_zero_byte_iff`, `hasZeroByte128_iff`), `swarU128HasInteriorQuartet_iff` (zero false
   negatives and zero false positives for `5 ≤ len ≤ 17`), and `scanLongWordFlags` with `MASK13`
   13-lane sliding windows (`src/open/interval_rle.rs:95-169`).
3. `LeanBwt.Settlement.IntervalRle` — Canonical greedy RLE1 reference (`unrleRef`), count-only
   dictionary-edit equivalence under Guards A and B (`countOnlyEdit_eq_unrleRef`,
   `edited_length_exact`), word-level independent editing (`editWordList_flatten_eq_countOnlyEdit`),
   exhaustive 5-case word-boundary quartet classification (`boundary_quartet_classification`),
   single-hop lexicographic interval comparisons (`SingleHopPrefix.cmp2_eq_compare`,
   `SingleHopPrefix.cmp3_eq_compare`), Guard A unfinished-quartet exclusion
   (`guardA_rules_out_unfinished`), and rollback restoration (`rollbackDict_list_inv`)
   (`src/open/interval_rle.rs`, `src/open/out_tail_tour/program.rs`).
4. `LeanBwt.Settlement.PageSettlement` — Executable CRC-32/BZIP2 (`crc32_check_123456789`,
   `crcUpdate_append`), in-place high-water shift no-overwrite safety (`shift_no_overwrite`,
   `shift_step_cursor_safe`), `findRuns` equivalence (`findRuns_expand_eq_unrleRef`), clean-seam
   splitting (`seam_clean_splits_unrle`), general `find_runs` carry-shrinking
   (`findCompleteRunsFrom_splits_unrle`), `atlas-settle-v6` prefix-CRC hand-back soundness and
   necessity witness (`prefix_crc_reuse_sound`, `prefix_crc_reuse_expandWithRuns`,
   `prefix_crc_guard_necessary`), and `SettleState` / `SettleOutcome` end-to-end soundness
   (`src/open/out_tail_tour.rs::PageSettlement`, `src/crc.rs::CleanRle1Result`, `src/rle.rs`).

Below we compose all four modules directly with the existing `LeanBwt.BWT` / `LeanBwt.Inversion`
theorems into two end-to-end BWT-to-verified-output-and-CRC theorems.
-/

@[expose] public section

namespace LeanBwt.Settlement

/-- **End-to-End Composition A (Deferred Exact-Length Placement Route)**:
Starting from any non-empty pre-RLE1 block `t : Fin n → UInt8`, running spiral-accelerated
elimination `spiralElimToWidth target` from `WordIET.ofColumn (bwtLast t)`, decomposing
`tourReadout` into tour words `ws`, and applying count-only dictionary edits under Guards A and B
recovers **`unrleRef (List.ofFn t)`** identically, with exact output length known before spelling
and exact block CRC-32/BZIP2. -/
theorem spiralElim_intervalRle_endToEnd {n : ℕ} [NeZero n]
    (t : Fin n → UInt8) (target : ℕ)
    (hmeet : ∃ k : ℕ, ((Tuple.sort (bwtLast t))^[k] (bwtOrigPtr t)).val <
      (spiralElimToWidth target (WordIET.ofColumn (bwtLast t))
        (WordIET.ofColumn_wellFormed (bwtLast t))).totalWidth)
    {ws : List (List UInt8)}
    (hws : ws.flatten =
      let S' := spiralElimToWidth target (WordIET.ofColumn (bwtLast t))
        (WordIET.ofColumn_wellFormed (bwtLast t))
      tourReadout S' (startRow (lf (bwtLast t)) S'.totalWidth (bwtOrigPtr t) hmeet).val
        (startOffset (lf (bwtLast t)) S'.totalWidth (bwtOrigPtr t) hmeet) n)
    {isCount : ℕ → Bool}
    (hg : IntervalRleGuards ws.flatten isCount) :
    let edited := (editWordList ws.flatten isCount 0 ws).flatten
    unrleRef (List.ofFn t) = .ok edited ∧
    edited.length + countHitsFrom ws.flatten isCount 0 =
      n + sumExtrasFrom ws.flatten isCount 0 ∧
    (unrleRef (List.ofFn t)).map (fun out => (out, crc32 out)) = .ok (edited, crc32 edited) := by
  have ⟨hrep, hw, _⟩ := spiralElimToWidth_spec target
    (WordIET.ofColumn_represents (bwtLast t))
    (fun _ => WordIET.ofColumn_word_pos (bwtLast t))
  obtain ⟨hout, hlen⟩ := bwt_tourReadout_intervalRle_eq hrep hw hmeet hws hg
  refine ⟨hout, hlen, ?_⟩
  simp [hout, Except.map]

/-- Chunked local-page settlement driver stepping `SettleState.stepRuns` over any list of
raw chunks (e.g. 8 KiB pages) and finalizing with `SettleState.complete`. -/
def settleChunks (chunks : List (List UInt8)) : SettleOutcome :=
  (chunks.foldl SettleState.stepRuns SettleState.init).complete

/-- Inductive preservation of `SettleState.Inv` across any chunk partition `chunks`. -/
theorem settleChunks_foldl_inv (st : SettleState) (chunks : List (List UInt8))
    (rem target : List UInt8)
    (hinv : st.Inv (chunks.flatten ++ rem) target) :
    (chunks.foldl SettleState.stepRuns st).Inv rem target := by
  induction chunks generalizing st with
  | nil => simpa using hinv
  | cons c cs ih =>
    simp only [List.foldl_cons]
    simp only [List.flatten_cons, List.append_assoc] at hinv
    exact ih (st.stepRuns c) (SettleState.stepRuns_inv hinv)

/-- **End-to-End Composition B (Local-Page Fused Settlement Route)**:
Starting from any non-empty pre-RLE1 block `t : Fin n → UInt8`, running spiral-accelerated
elimination `spiralElimToWidth target`, partitioning `tourReadout` into ANY list of chunks
`chunks` (arbitrary page boundaries), and running `settleChunks chunks` yields:
1. `.finished out crc` iff `unrleRef (List.ofFn t) = .ok out`, with `crc = crc32 out`;
2. `.retryFromRuns` iff `unrleRef (List.ofFn t) = .error .runUnfinished`;
3. `resolveSettleOutcome (settleChunks chunks) (List.ofFn t)` equals
   `(unrleRef (List.ofFn t)).map (fun out => (out, crc32 out))` on EVERY valid and malformed block! -/
theorem spiralElim_pageSettlement_endToEnd {n : ℕ} [NeZero n]
    (t : Fin n → UInt8) (target : ℕ)
    (hmeet : ∃ k : ℕ, ((Tuple.sort (bwtLast t))^[k] (bwtOrigPtr t)).val <
      (spiralElimToWidth target (WordIET.ofColumn (bwtLast t))
        (WordIET.ofColumn_wellFormed (bwtLast t))).totalWidth)
    {chunks : List (List UInt8)}
    (hchunks : chunks.flatten =
      let S' := spiralElimToWidth target (WordIET.ofColumn (bwtLast t))
        (WordIET.ofColumn_wellFormed (bwtLast t))
      tourReadout S' (startRow (lf (bwtLast t)) S'.totalWidth (bwtOrigPtr t) hmeet).val
        (startOffset (lf (bwtLast t)) S'.totalWidth (bwtOrigPtr t) hmeet) n) :
    (match settleChunks chunks with
      | .finished out crc => unrleRef (List.ofFn t) = .ok out ∧ crc = crc32 out
      | .retryFromRuns => unrleRef (List.ofFn t) = .error .runUnfinished
      | .notApplied => False) ∧
    resolveSettleOutcome (settleChunks chunks) (List.ofFn t) =
      (unrleRef (List.ofFn t)).map (fun out => (out, crc32 out)) := by
  have ht : chunks.flatten = List.ofFn t :=
    hchunks.trans (spiralElimToWidth_tourReadout_bwt t target hmeet)
  have hinv0 : SettleState.init.Inv (chunks.flatten ++ []) (List.ofFn t) := by
    rw [List.append_nil, ht]
    exact SettleState.init_inv (List.ofFn t)
  have hinvEnd := settleChunks_foldl_inv SettleState.init chunks [] (List.ofFn t) hinv0
  have hcomp := SettleState.complete_sound hinvEnd
  refine ⟨hcomp, ?_⟩
  apply resolveSettleOutcome_sound
  intro out crc hfin
  unfold settleChunks at hcomp hfin
  rw [hfin] at hcomp
  exact hcomp

end LeanBwt.Settlement
