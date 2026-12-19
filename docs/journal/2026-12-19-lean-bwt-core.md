# Lean 4 Core Formalisation of mibz2 BWT Inversion

*19 December 2026. Standalone Layer 1 mathematical formalisation under `research/lean-bwt/`, covering the Burrows–Wheeler transform, LF as a discrete interval exchange, right-end Rauzy–Veech / Narrow elimination, prefix tour-and-spelling readout, and full BWT inversion.*

## 1. Scope and architecture

This development formalises the mathematics behind mibz2's BWT inversion in Lean 4 (`v4.37.1`) over Mathlib (`v4.37.1`), with no Rust, pointers, or bytes. It is **Layer 1** of a two-layer verification architecture:

- **Layer 1 (this project, `research/lean-bwt/`)**: proves the mathematical algorithm — that building a discrete interval exchange from the runs of a BWT column `L`, applying right-end elimination steps down to a retained prefix `[0, m)` (or all the way to `target = 0`), and reading out by touring the forward first-return map and concatenating piece words recovers the original block `t`.
- **Layer 2 (separate, later)**: an Anneal refinement proof showing that mibz2's unsafe Rust elimination loop (PR #3724's Narrow step and open-complement readout) preserves memory safety and implements these abstract steps.

Following a core-first design, the formalisation is factored into five small modules under `research/lean-bwt/LeanBwt/`:

| Module | Role |
|---|---|
| `LeanBwt/BWT.lean` | Cyclic rotations, BWT last column, `origPtr`, `lf := (Tuple.sort L).symm`, piecewise-translation property, and reference `Ψ`-walk inversion |
| `LeanBwt/FirstReturn.lean` | General discrete Poincaré first-return map `firstReturn` and forward-order `returnWord` for any permutation on a finite type, including one- and two-step tower laws |
| `LeanBwt/IET.lean` | `WordIET` (weighted discrete interval exchange carrying return words), `flip`, `eval`, `wordAt`, `toPerm`, and `ofColumn L` via `List.splitBy` + `Tuple.sort` |
| `LeanBwt/Elimination.lean` | Four-branch right-end elimination step (`WordIET.step`), the `Represents` invariant, width drop, orbit-word preservation, self-closing orbits, and removed-suffix preimage tracking |
| `LeanBwt/Inversion.lean` | Prefix tour-and-spelling readout (`tourReadout`), intrinsic starting row (`startRow` / `startOffset`) when `origPtr ∉ [0, m)`, partial elimination (`elimToPrefix`), and full inversion (`invertBWT`) as the `target = 0` special case |

Mathlib primitives are used directly without thin wrappers: `Tuple.sort` (with `Tuple.monotone_sort`, `Tuple.isStable_sort`, `Tuple.unique_monotone`), `Lex`, `Equiv.Perm`, `List.splitBy`, `Function.minimalPeriod`, `Function.update`, `List.Perm`, and `List.Nodup`.

---

## 2. Definitions and theorem statements in plain English

### 2.1 `LeanBwt/BWT.lean` — BWT and the LF mapping

- **`rotation t k`**: the `k`-th cyclic rotation of a block `t : Fin n → α`, viewed in Mathlib's lexicographic order `Lex (Fin n → α)`.
- **`bwtPerm t`**: `Tuple.sort (rotation t)`, the stable permutation sorting all cyclic rotations of `t` into nondecreasing lexicographic order.
- **`bwtLast t`** and **`bwtOrigPtr t`**: the last column `L i = t (bwtPerm t i - 1)` and the row index `(bwtPerm t).symm 0` of the unrotated block `t`.
- **`lf L`** (abbrev `(Tuple.sort L).symm`): the Last-to-First permutation of any column `L : Fin n → α`; its inverse `Tuple.sort L` is the forward walk `Ψ`.
- **`lf_lt_lf_iff`**: `lf L j < lf L i` iff `L j < L i`, or `L j = L i` and `j < i`.
- **`lf_val_eq_count`**: `(lf L i).val` equals the number of entries strictly smaller than `L i` plus the number of earlier occurrences of `L i`.
- **`lf_step_eq_add_one`** and **`lf_const_run_translate`**: on any contiguous constant-symbol run `[start, start + len)` of `L`, `lf L` acts as a uniform translation (`+d` at offset `d`).
- **`rotation_bwtPerm_lf`** and **`rotation_bwtPerm_iterate_lf`**: for every block `t` (primitive *or* periodic) and every row `i`, applying `lf (bwtLast t)` `k` times yields the cyclic rotation shifted backwards by `k` positions. (Stating equality of *rotations* rather than raw rotation offsets avoids assuming `t` is primitive.)
- **`bwtLast_iterate_psi_origPtr`**: stepping forward `j + 1` times under `Ψ = Tuple.sort (bwtLast t)` from `bwtOrigPtr t` reads `t j`.

### 2.2 `LeanBwt/FirstReturn.lean` — Discrete Poincaré first-return maps

- **`exists_return`**, **`firstReturnTime`**, **`firstReturn`**: for any permutation `π : Equiv.Perm α` on a finite type and any subset `S`, every `x ∈ S` returns to `S` in a least positive number of steps `firstReturnTime π S x hx`; the induced map `firstReturn π S : Equiv.Perm S` is a bijection whose inverse is `firstReturn π.symm S`.
- **`returnWord`**: the forward-order list of symbols `[L (π^[r-1] x), …, L (π^[0] x)]` collected along `x`'s excursion under `π` before returning to `S` (reversed relative to `π = LF` so that reading along `π⁻¹ = Ψ` emits symbols in forward text order).
- **`firstReturn_univ_val`** and **`returnWord_univ`**: on `Set.univ`, the first-return map is `π` and the return word of `x` is `[L x]`.
- **`firstReturn_subset_one`**: if `T ⊆ S`, `x ∈ T`, and `π_S(x) ∈ T`, then `π_T(x) = π_S(x)` and `returnWord` at `x` is unchanged.
- **`firstReturn_subset_two`**: if `T ⊆ S`, `x ∈ T`, `y = π_S(x) ∉ T`, and `π_S(y) ∈ T`, then `π_T(x) = π_S(y)`, return times add, and the forward-order return word concatenates as `returnWord(y) ++ returnWord(x)`.
- **`firstReturnTime_eq_minimalPeriod_of_fixed`** and **`returnWord_fixed_getElem`**: a fixed point `x` of `firstReturn π S` has return time equal to `Function.minimalPeriod π x`, and stepping forward by `π.symm` from `q = π^[r] x` reads `returnWord` cyclically starting at index `w.length - r`.

### 2.3 `LeanBwt/IET.lean` — Weighted discrete interval exchange and LF as an IET

- **`locate`** and **`startOf`**: locate the unique piece and intra-piece offset containing row `k`, and compute the starting row coordinate of piece `a` in an ordered tiling.
- **`WordIET α ι`**: a discrete interval exchange with domain order `top`, image order `bot`, piece widths `width : ι → ℕ`, and piece return words `word : ι → List α`.
- **`WellFormed`**: `top` and `bot` are duplicate-free permutations of the same active pieces, all with strictly positive width.
- **`totalWidth`**, **`flip`**, **`eval`**, **`wordAt`**, **`toPerm`**: total active row count `m`, the inverse IET (`top`/`bot` swapped), piecewise translation on `[0, m)`, per-row carried word, and the induced bijection `Equiv.Perm (Fin S.totalWidth)`.
- **`ofColumn L`**: builds the initial `WordIET α ℕ` from the maximal equal-symbol runs of `L` (`List.splitBy`), with `top = [0, …, r - 1]`, `bot` stably sorted by run symbol (`Tuple.sort`), run lengths as widths, and `[sym]` as words.
- **`ofColumn_wellFormed`**, **`ofColumn_totalWidth`**, **`ofColumn_word_pos`**, **`ofColumn_wordAt`**: `ofColumn L` is well-formed of total width `n`, with every row `i` carrying `[L i]`.
- **`ofColumn_eval_eq_lf`**: evaluating `ofColumn L` at any row `i : Fin n` equals `(lf L i).val`.

### 2.4 `LeanBwt/Elimination.lean` — Right-end elimination step and orbit preservation

- **`WordIET.step`**: one right-end elimination step comparing the rightmost `top` piece `x` (width `aw`) and rightmost `bot` piece `y` (width `bw`), with composed word `w' = word x ++ word y`:
  1. `x = y` (**self-closing**): pop `x` from both `top` and `bot`.
  2. `aw < bw` (**bottom wins**): pop `x` from `top`, insert `x` immediately after `y` in `top`, shrink `width y` to `bw - aw`, set `word x := w'`.
  3. `bw < aw` (**top wins**): pop `y` from `bot`, insert `y` immediately after `x` in `bot`, shrink `width x` to `aw - bw`, set `word y := w'`.
  4. `aw = bw` (**equal**): pop `x` from `top`, replace `y` with `x` in `top`, pop `y` from `bot`, set `word x := w'`.
- **`WordIET.Represents π L S`**: the induction invariant on the active prefix `activePrefix n m = { j : Fin n | j.val < m }` (`m = S.totalWidth ≤ n`): `S` is well-formed, `S.eval` agrees with `firstReturn π [0, m)`, and `S.wordAt` agrees with `returnWord π L [0, m)` on every row `i < m`.
- **`ofColumn_represents`**: base case — `ofColumn L` represents `(lf L, L)` on `[0, n)`.
- **`step_wellFormed`**, **`step_word_pos`**, **`step_totalWidth`**: one step preserves well-formedness and positive piece word lengths, and drops `totalWidth` by exactly `min (width x) (width y) > 0`.
- **`step_eval_wordAt`**: purely combinatorial step specification — for every surviving row `k < S.step.totalWidth`, either `S.eval k` stays in `[0, m')` (leaving `eval` and `wordAt` unchanged) or `S.eval k` lands in `[m', m)`, in which case `S.eval (S.eval k) < m'`, `S.step.eval k = S.eval (S.eval k)`, and `S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k`.
- **`step_represents`**: main induction theorem — if `S.Represents π L`, then `S.step.Represents π L`.
- **`selfClose_eval_eq`** and **`selfClose_orbit`**: when `x = y`, every row in `[m', m)` is a fixed point of `S.eval` and `firstReturn π [0, m)`, and `S.word x` is its complete orbit word of length `Function.minimalPeriod π i`.
- **`preimage_in_removed_suffix`**: when `x ≠ y`, every row `p ∈ [m', m)` has its `Ψ`-preimage `S.flip.eval p < m'`, whose old word was `S.word y` and whose new word is `S.word x ++ S.word y`.
- **`wordAt_length_le_step`**: surviving rows' word lengths never decrease across a step.

### 2.5 `LeanBwt/Inversion.lean` — Prefix tour readout and full BWT inversion

- **`tourWords S p k`** and **`tourReadout S p r n`**: walk the forward first-return map `S.flip.eval` (`Ψ_m = (S.toPerm hS).symm`) from row `p`, concatenating each visited row's forward-order return word; `tourReadout` first emits the tail of `S.wordAt p` strictly after `origPtr` (`(S.wordAt p).drop ((S.wordAt p).length - r)`), appends `tourWords S p n`, and takes `n` symbols.
- **`startOffset`** and **`startRow`** (finding the starting row when `origPtr` lies outside `[0, m)`): given `hmeet : ∃ k, (π.symm^[k] origPtr).val < m`, `startOffset` is the least `r ≥ 0` such that `π.symm^[r] origPtr ∈ [0, m)` (in particular `0` when `origPtr < m`), and `startRow` is `π.symm^[r] origPtr`.
- **`startRow_spec`**: `(startRow, startOffset)` satisfies `p < m`, `r < (S.wordAt p).length`, and `π^[r] p = origPtr`.
- **`tourReadout_eq_walk`**: for any `S.Represents π L` and any tracked starting pair `(p, r)` with `p < m`, `r < (S.wordAt p).length`, and `π^[r] p = q`, `tourReadout S p r n` equals the `n`-symbol forward `π.symm`-walk from `q`.
- **`tourReadout_startRow_eq_walk`**: instantiates `tourReadout_eq_walk` at `(startRow, startOffset)` for any column `L : Fin n → α` and any `origPtr` whose `Ψ`-orbit meets `[0, m)`.
- **`tourReadout_bwt`**: for any non-empty block `t : Fin n → α` and any `S` representing `(lf (bwtLast t), bwtLast t)` on `[0, m)` meeting `bwtOrigPtr t`'s orbit, `tourReadout` from `(startRow, startOffset)` recovers `List.ofFn t`.
- **`elimToPrefix target S hS p r hp`**: runs `WordIET.step` until `S.totalWidth ≤ target` or the tracked row `p` enters a self-closing piece `x = y`; whenever `p` falls into a non-closing removed suffix `[m', m)`, it updates `(p, r) ↦ (S.flip.eval p, r + (S.word y).length)` (the algorithmic counterpart to `startRow`/`startOffset`).
- **`elimToPrefix_spec`**: `elimToPrefix` preserves `Represents π L`, positive piece word lengths, and the tracked origin relation `π^[r'] p' = q` with `r' < (S'.wordAt p').length`.
- **`elimToPrefix_zero_fixed`**: when `target = 0`, `elimToPrefix` stops at a self-closing state where `p'` is a fixed point of `S'.flip.eval`.
- **`tourReadout_of_fixed`**: at any fixed point of `S.flip.eval`, `tourReadout` reduces to cyclic `readout` of the single closed orbit word `S.wordAt p`.
- **`invertBWT`** (retaining nothing, `target = 0`): runs `elimToPrefix 0` from `ofColumn L` and `(origPtr, 0)` and reads out the closed orbit word.
- **`invertBWT_eq_walk`** and **`invertBWT_bwt`**: direct corollaries of `tourReadout_of_fixed`, `tourReadout_eq_walk`, and `bwtLast_iterate_psi_origPtr`: for any column `L`, `invertBWT L origPtr` reproduces the forward `Ψ`-walk; for any non-empty block `t` (primitive or periodic), `invertBWT (bwtLast t) (bwtOrigPtr t) = t`.

---

## 3. What is proved and verification details

- **Status**: 100% proved across all five modules — **zero `sorry`s**, **zero warnings**, **zero custom axioms**.
- **Axiom check**: `#print axioms` on `ofColumn_represents`, `step_represents`, `tourReadout_eq_walk`, `tourReadout_startRow_eq_walk`, `tourReadout_bwt`, `elimToPrefix_spec`, `invertBWT_eq_walk`, and `invertBWT_bwt` reports only `[propext, Classical.choice, Quot.sound]`.
- **Heartbeat budget**: `maxHeartbeats = 200000` is enforced globally in `research/lean-bwt/lakefile.toml` with no local overrides anywhere.
- **Separate compression pass**: after the first green build, a dedicated compression pass factored repeated list/coordinate patterns (`mem_dropLast_of_ne`, `startOf_getLast_eq`, `bot_ne_nil`, `unchanged_step_spec`), merged the duplicated `eval`/`wordAt` branches in `step_represents`, unified self-closing fixed-point reasoning via `selfClose_eval_eq` (removing a duplicate proof in `Inversion.lean`), factored `elimFull_spec`, simplified `exists_return` via `wlog`, simplified `rotation_sub_one_le` via `neg_one_add_mk_succ`, and simplified `startOf_range_add_width_le` via `List.take_append_drop`.

| File | Before compression | After compression | Delta |
|---|---:|---:|---:|
| `LeanBwt.lean` | 7 | 7 | 0 |
| `LeanBwt/BWT.lean` | 304 | 286 | −18 |
| `LeanBwt/FirstReturn.lean` | 282 | 277 | −5 |
| `LeanBwt/IET.lean` | 724 | 698 | −26 |
| `LeanBwt/Elimination.lean` | 1,193 | 1,075 | −118 |
| `LeanBwt/Inversion.lean` | 531 | 483 | −48 |
| **Total** | **3,041** | **2,826** | **−215 (−7.1%)** |

Build verification (`lake build` inside `research/lean-bwt/`): all 1,845 jobs succeed cleanly (`BWT` 2.1s, `FirstReturn` 2.3s, `IET` 3.7s, `Elimination` 8.4s, `Inversion` 3.1s, `LeanBwt` 1.1s).

---

## 4. What remains and where later layers attach

1. **bzip2 RLE1 (initial run-length encoding)**: attaches strictly *outside* `LeanBwt/BWT.lean` and `LeanBwt/Inversion.lean`. A bzip2 encoder computes `t = rle1 raw` before taking `(bwtLast t, bwtOrigPtr t)`, so proving `rle1Decode (rle1 raw) = raw` composes directly with `tourReadout_bwt` and `invertBWT_bwt`.
2. **MTF + RLE2 + Huffman**: attaches strictly *before* `WordIET.ofColumn`. Those stages encode and decode the BWT last column `L` (equivalently, its maximal equal-symbol runs).
3. **Block seams and CRCs**: multi-block stream framing, block boundaries, and combined CRC-32 checks compose over independent blocks `(L, origPtr)` above `invertBWT_bwt` / `tourReadout_bwt`.
4. **Spiral contraction (Euclidean acceleration)**: mibz2's Narrow step accelerates repeated `aw < bw` / `bw < aw` steps into a quotient-and-remainder spiral (`q = (bw - 1) / aw`, doubling/repeating words). Because `step_represents` holds for every single step, an accelerated spiral step only needs a lemma showing it equals `WordIET.step^[q]` on the active prefix.
5. **Open-complement terminal prefix (`out_scratch_flat.rs`)**: mibz2's production endpoint kernel stops elimination at a small retained prefix (typically the first symbol's bucket or a small piece budget) and runs the tour-and-spelling pass over a flat tape. `tourReadout_bwt` and `elimToPrefix_spec` already give the mathematical specification for that stopping boundary; an additional lemma connecting a piece-count/symbol-bucket stopping predicate to `hmeet` (guaranteeing `origPtr`'s orbit meets `[0, m)`, or handling the self-closed early-exit case) completes the bridge.
6. **Layer 2 (Anneal proof on Rust)**: proves memory safety and refinement of PR #3724's `eliminate_narrow` (linked-list piece representation, flat word tape, and unchecked indexing) against `WordIET.step` and `tourReadout`.

---

## 5. Proof-quality and readability pass

A dedicated readability and proof-factoring pass kept **every public definition and theorem statement completely unchanged** (verified against commit `59981656`), while restructuring the longest proofs into named mathematical steps, adding module- and theorem-level documentation linking each result to the mibz2 Rust implementation, and auditing API hygiene and Mathlib reuse.

### 5.1 Before and after metrics

Clean `LeanBwt` rebuilds were timed on the same machine with warm Mathlib oleans (`rm -rf .lake/build/lib/lean/LeanBwt* && time lake build`). All 1,845 jobs build cleanly with zero `sorry`, zero warnings, `maxHeartbeats = 200000` (no local overrides), and `#print axioms` reporting only `[propext, Classical.choice, Quot.sound]` on every main theorem.

| File | Total lines (before → after) | Code lines (before → after) | Doc/comment lines (before → after) | `have` count (before → after) | Build time (before → after) |
|---|---:|---:|---:|---:|---:|
| `LeanBwt.lean` | 7 → 34 (+27) | 6 → 6 (0) | 0 → 24 (+24) | 0 → 0 | 1.1s → 0.8s |
| `LeanBwt/BWT.lean` | 286 → 291 (+5) | 221 → 198 (−23) | 39 → 63 (+24) | 47 → 39 (−8) | 2.2s → 2.4s |
| `LeanBwt/FirstReturn.lean` | 277 → 295 (+18) | 204 → 200 (−4) | 42 → 62 (+20) | 23 → 23 (0) | 2.1s → 2.3s |
| `LeanBwt/IET.lean` | 698 → 768 (+70) | 596 → 610 (+14) | 54 → 96 (+42) | 113 → 94 (−19) | 3.2s → 2.8s |
| `LeanBwt/Elimination.lean` | 1,075 → 1,107 (+32) | 971 → 916 (−55) | 49 → 115 (+66) | 248 → 170 (−78) | 7.6s → 5.4s |
| `LeanBwt/Inversion.lean` | 483 → 507 (+24) | 388 → 389 (+1) | 66 → 86 (+20) | 67 → 66 (−1) | 2.5s → 2.6s |
| **Total** | **2,826 → 3,002 (+176)** | **2,386 → 2,319 (−67)** | **250 → 446 (+196)** | **498 → 392 (−106, −21.3%)** | **18.3s → 15.9s (−13%)** |

Total line count increased by **+176 lines** even though non-comment code lines **decreased by 67 lines** (`Elimination.lean` code dropped by 55 lines and `BWT.lean` by 23 lines). The net growth comes entirely from **+196 lines of prose docstrings** (plain-prose module docstrings for all six files, Rust-code cross-references on the main theorems, and docstrings on the newly extracted private lemmas) plus the signatures of the factored helper lemmas in `IET.lean`. Build time improved from **18.3s to 15.9s** (with `Elimination.lean` dropping from 7.6s to 5.4s) because smaller, modular lemmas reduce per-proof elaboration work.

**Five longest proofs (code lines from header to proof end):**

| Rank | Before | Lines | After | Lines |
|---:|---|---:|---|---:|
| 1 | `IET.lean :: ofColumn_eval_eq_lf` | 162 | `Elimination.lean :: stepSpec_of_top_splice` (private) | 63 |
| 2 | `Elimination.lean :: step_spec_botWins` (private) | 143 | `IET.lean :: ofColumn_lf_predecessors_partition` (private) | 53 |
| 3 | `Elimination.lean :: step_spec_equal` (private) | 118 | `Elimination.lean :: step_wellFormed` | 53 |
| 4 | `Elimination.lean :: step_spec_topWins` (private) | 116 | `Elimination.lean :: step_spec_topWins` (private) | 53 |
| 5 | `Elimination.lean :: step_wellFormed` | 74 | `Elimination.lean :: step_totalWidth` | 48 |

Target proof reductions:
- `IET.lean :: ofColumn_eval_eq_lf`: **162 → 36 lines** (now a single 6-step `calc` chain).
- `IET.lean :: card_filter_locate_eq_sum`: **72 → 9 lines**.
- `Elimination.lean :: step_spec_botWins`: **143 → 46 lines**.
- `Elimination.lean :: step_spec_equal`: **118 → 27 lines**.
- `Elimination.lean :: step_spec_topWins`: **116 → 53 lines**.
- `Elimination.lean :: step_wellFormed`: **74 → 53 lines**.
- `Inversion.lean :: elimToPrefix_spec`: **66 → 42 lines**.

### 5.2 What was factored

- **`LeanBwt/Elimination.lean`**:
  - Extracted list-splicing and coordinate lemmas: `locate_dropLast`, `locate_getLast`, `nodup_perm_insertAfter_of_mem`, `nodup_perm_replace_of_mem`, and `startOf_insertAfter_shrink` (the dual bottom-order invariance needed by `topWins`), plus shared boundary helpers (`top_dropLast_sum_eq`, `bot_dropLast_sum_eq`, `startOf_bot_getLast`, `mem_top_dropLast_of_ne_last`, `mem_bot_dropLast_of_ne_last`, `startOf_bot_eq_dropLast`, `startOf_bot_update_of_mem_dropLast`, `topWins_startOf_bot`).
  - Introduced a private `abbrev StepSpec` capturing the two-branch postcondition of `step_eval_wordAt`, and factored the shared skeleton across all four branches into four lemmas:
    - `startOf_add_lt_step_totalWidth` and `stepSpec_of_botDropLast` (every row landing in `S.bot.dropLast` stays inside `[0, m')` unchanged);
    - `stepSpec_of_sublist` (shared by `selfClose` and the outer windows of `botWins`/`equal`);
    - `stepSpec_of_composed` (the unified two-step composition branch for all three non-closing cases);
    - `stepSpec_of_top_splice` (the unified `t₁ ++ mid ++ t₂` split shared by `botWins` and `equal`, leaving each case proof to check only the spliced `y`-window).
- **`LeanBwt/IET.lean`**:
  - Introduced private `abbrev`s `columnRuns`, `columnRunSym`, `runRows` (decidable via `Option.map Prod.fst = some k`, eliminating `classical` throughout the file), and `precedesRun` (decidable via `dite`).
  - Split `card_filter_locate_eq_sum` and `ofColumn_eval_eq_lf` into the exact steps of the prose proof that LF is the interval exchange over runs:
    1. `card_filter_interval` (interval cardinality, reused by both `card_runRows` and the intra-run count `sameRunBefore`);
    2. `card_runRows`, `pairwiseDisjoint_runRows`, and `filter_locate_eq_biUnion_runRows` (partitioning filtered rows into disjoint run intervals);
    3. `ofColumn_run_lt_iff` and `ofColumn_bot_take_perm_precedes` (characterising runs before `k` in `bot` as those with smaller symbol or equal symbol and earlier index);
    4. `ofColumn_startOf_bot_eq_card_precedes` (`calc` proof that `startOf bot k` counts all rows in preceding runs);
    5. `ofColumn_lf_predecessors_partition` (disjoint union of preceding-run rows and earlier same-run rows equals the LF counting-sort predecessor set);
    6. `ofColumn_eval_eq_lf` (6-line `calc` chain combining the above with `lf_val_eq_count`).
- **`LeanBwt/BWT.lean`**: rewrote `lf_val_eq_count` as a 4-step `calc` block and derived `bwtLast_iterate_psi_origPtr` directly from `rotation_bwtPerm_iterate_lf` using `(Tuple.sort (bwtLast t)).left_inv.iterate`, removing a duplicate 19-line induction.
- **`LeanBwt/FirstReturn.lean`**: replaced custom inductions in `perm_iterate_symm_iterate` and `perm_symm_iterate_iterate` with Mathlib's `Function.RightInverse.iterate` / `Function.LeftInverse.iterate`.
- **`LeanBwt/Inversion.lean`**: extracted `tracked_removed_suffix_step` from `elimToPrefix_spec` and removed the private `flatten_replicate_length` helper in favour of Mathlib list lemmas.
- **Documentation**: added plain-prose module docstrings to all six files (`LeanBwt.lean` and the five submodules) and enriched main theorem docstrings with explicit cross-references to the mibz2 Rust functions they specify (`walk`/`TVector`/`Bwt::invert` in `src/bwt.rs`, `maximal`/`each_run`/`split`/`Kernel::walk`/`lanes::walk`/`walk_slices` in `src/open.rs`, `FlatSliceElim::eliminate`/`eliminate_narrow`/`FlatSlice::put`/`assign_bottom`/`induced_out_scratch_flat_with` in `src/open/endpoint/out_scratch_flat.rs`, `Elim::eliminate`/`induced_with` in `src/open/endpoint.rs`, and `Arena::try_walk`/`spell_direct_no_settle` in `src/open/out_tail_tour.rs`).

### 5.3 Mathlib reuse audit

Searching Mathlib (`v4.37.1`) for existing notions covering the three main concepts:

- **Splitting lists into runs**: `List.splitBy` (`Mathlib.Data.List.SplitBy`) is already used by `WordIET.ofColumn` and provides `List.flatten_splitBy`, `List.ne_nil_of_mem_splitBy`, and `List.isChain_of_mem_splitBy`.
- **First-return maps**: Mathlib has no discrete Poincaré first-return permutation `Equiv.Perm S` with excursion words. (`Mathlib.Dynamics.HittingTime` provides `Function.hittingAfter`/`hittingBtwn` returning `WithTop ι`, and `Mathlib.Dynamics.Ergodic.Conservative` treats measure-theoretic recurrence; neither yields the finite-permutation induced bijection or forward-order return words.) `Function.minimalPeriod` and `Function.IsPeriodicPt` are already used; this pass additionally reused:
  - `Function.LeftInverse.iterate` and `Function.RightInverse.iterate` (`Logic.Function.Iterate`) in `FirstReturn.lean` and `BWT.lean`.
- **Interval exchanges**: Mathlib has no interval exchange transformation or Rauzy–Veech induction library.
- **List/Finset helpers newly reused**:
  - `List.sum_toFinset` (`Algebra.BigOperators.Group.Finset.Basic`) replaced the custom private helper `list_map_sum_eq_toFinset_sum` in `IET.lean`.
  - `List.length_flatten`, `List.map_replicate`, and `List.sum_replicate` replaced the custom private helper `flatten_replicate_length` in `Inversion.lean`.

### 5.4 API hygiene findings and proposed statement changes (not edited)

Per the constraint not to alter any public definition or theorem statement in this pass, the following findings are recorded as proposals for a follow-up API cleanup:

1. **`WordIET.toPerm` (`IET.lean`) is unused**: `toPerm` is defined in `IET.lean` but never referenced anywhere in `Elimination.lean` or `Inversion.lean` (both work directly with `eval : ℕ → ℕ` and `flip.eval` to avoid dependent `Fin S.totalWidth` casts across steps where `totalWidth` shrinks). Proposal: either delete `WordIET.toPerm` as an unused wrapper, or keep it only if Layer 2 / downstream clients want a bundled `Equiv.Perm (Fin S.totalWidth)` view.
2. **`locate` and `startOf` (`IET.lean`) are both essential**: both are used throughout `IET.lean` and `Elimination.lean` (and `eval`/`wordAt` depend on them directly). Neither is redundant.
3. **Prefer `abbrev` for thin transparent definitions**:
   - `WordIET.totalWidth` and `WordIET.flip` are one-line transparent definitions; making them `abbrev` (instead of `def`) would eliminate repeated `change (S.top.map S.width).sum = ...` and `simpa [WordIET.flip]` boilerplate across `IET.lean`, `Elimination.lean`, and `Inversion.lean`.
   - `WordIET.WellFormed` is also a candidate for `abbrev` (or a `structure` with named fields `top_nodup`, `bot_nodup`, `perm`, `width_pos` instead of nested `.2.2.1` / `.2.2.2` projections).
   - Keep `startOf` and `locate` as `def` so `simp` does not unfold `List.takeWhile` prematurely.
4. **Unused `hw` hypothesis in `Inversion.lean`**: `tourReadout_eq_walk` takes `(hw : ∀ a ∈ S.top, 0 < (S.word a).length)` which is not used in its proof—`S.Represents π L` already implies `(S.wordAt x).length = firstReturnTime π _ x hx > 0` via `firstReturnTime_pos`. That unused parameter propagates into `tourReadout_startRow_eq_walk` and `tourReadout_bwt`. Proposal: drop `hw` from all three theorems (and drop the second conjunct from `elimToPrefix_spec` if nothing downstream requires it).
5. **Expose `StepSpec` publicly (optional)**: promoting the private `abbrev StepSpec` in `Elimination.lean` to a public `abbrev` would make `step_eval_wordAt`'s statement more concise and reusable if spiral-contraction lemmas later consume it.

