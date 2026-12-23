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
