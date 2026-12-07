# Induction bands, derived-column runs, and what upstream can supply

- **Investigation:** `permutation-product-discovery--induction-band-correspondence` (mechanism
  `last-column-induction-context-section-correspondence`). Kind: **proof + obstruction**
  (diagnostics and mathematics; no timing, no constructor, no catalogue row).
- **Frozen registration:** `b1d36f981ea8e30dc3330ea40240eee7ed5dafda`,
  [`registration.md`](../../../research/permutation-product-probes/induction-band-correspondence/registration.md)
  (SHA-256 `75aaedf0131821afac6a7c15c9fb4930f2bfc9c310273120738755325380dda9`).
- **Record:** [`INVESTIGATION.md`](../../../research/permutation-product-probes/induction-band-correspondence/INVESTIGATION.md)
  (proofs, counterexamples, pricing); checker
  [`check.py`](../../../research/permutation-product-probes/induction-band-correspondence/check.py)
  (SHA-256 `16438475…f8f6`) using the unchanged Stage 1 endpoint-induction reference
  `endpoint_ref.py`; output `data/check.json` (SHA-256 `0f1d8cc3…cec`), manifest `data/SHA256SUMS`.
- **Draws on:** the `derived-column-rle-constructor` census at
  `d76065b846e0c958879b6e7207402c91e1686f56` (measured `741,512 = 741,399 + 111 + 2`), the
  [derived-column routing receipt](2026-12-06-derived-column-routing.md), the
  [v4 endpoint-induction receipt](../constructors/2026-12-02-top3gram-v4-endpoint-induction.md),
  and the derived-BWT theorem of
  [the context-sections spec](../../../docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md).

## Results

1. **Theorem 1 (any row interval of any column).** Endpoint induction from the maximal labelled
   bands of `FL` (one per run of `L`) yields exactly the maximal labelled slope-1 bands of the
   first-return map on an interval `A = [a, b)`. Their starts are `{a} ∪ π_A(Cut)`, where `Cut` is
   the `r` band starts plus `LF(a)`, `LF(b)`, and `π_A` projects a row back along its orbit to the
   last visit of `A`. The proof is a sandwich argument on sorted rows; it needs `FL` to be a
   standard permutation and `A` to be an interval.
2. **Theorem 2 (first-column context section `I(w)`).** These bands are in bijection with the runs
   of the derived column `L_D`, so the count is `r_D`. Moreover `r(L_D) ≤ r(L)`: each derived run
   boundary charges injectively to an `L`-run gap by lockstep backward walks, and the context
   property rules out the two boundary charges. General intervals reach `r + 2`.
3. **Theorem 3 (marked row `p ∉ I`, same cycle).** Maximal bands `= r_D + 1 + δ − μ`; induction
   bands `= r_D + 1 + δ − μ·[p row-adjacent to I]`. `δ ∈ {0,1,2}` counts same-band neighbours of
   the anchor whose excursion `p` splits; `μ ∈ {0,1}` is that anchor's shortened word joining the
   neighbour on `p`'s side. Held-out blocks: `δ = 0` in 110 blocks, `δ = 2` in one, `μ = 0`, giving
   `741,512 = 741,399 + 111 + 2`.
4. **Counterexamples.** Induction bands are not always maximal: text `bbaa`, `orig_ptr = 3`,
   `w = a`, gives 3 induction bands against 2 maximal (`μ = 1`, `p` separated). Dropping
   "interval" (359 of 5,536 random subsets), "standard permutation" (6,136 of 1,029,112 labelled
   permutations, smallest `FL = (1,0,3,2)`) or "context section" (`r + 2` attained) each breaks a
   part of the statement.
5. **Exhaustive check: 0 failures** over 187,797 + 17,088 context sections, 720,822 marked-row
   cases, 161,718 arbitrary intervals, 2,536 binary and 3,499 ternary primitive texts, 1,820
   multi-cycle columns and 2,000 seeded texts up to length 200.
6. **Upstream supply (scoped negative).** MTF/Huffman give the `L`-run cut points in `O(r + σ)` with
   no row access (nonzero MTF symbols are exactly the run starts), but the derived run boundaries
   are the cut points' orbit projections, which need orbit information. Open's bands reduce the
   projections to a traversal of Open's retained rows, so the derived column through Open costs at
   least Open's own decode. Endpoint induction already avoids a full walk (`8.70` rows per step on
   the held-out blocks). It would tie four-lane Open only at `11–15 ns` per elimination step all-in,
   against the measured `59–65 ns`. For the cyclic orders within *all* first-letter sections, one
   walk (last row per byte) beats `σ` separate inductions.

## Scope and next question

This is a proof and an accounting result in a stated model, not a lower bound for every
algorithm and not a priced product. Smallest distinct next question, for constructor golf: the
charging proof computes derived run boundaries from `L`-run gaps by lockstep backward walks; can
walks sharing an orbit segment be batched so that the projections cost fewer dependent operations
than `K` elimination steps?
