# `SpiFoundations.lean`

Standalone, zero-Mathlib Lean 4.37.1 formalization of Separator-Parse Inverse BWT (SPI) semantics,
equivalence laws, counterexamples, and interval-partition event lower bounds.

## Verification

```sh
cd research/explorations/spi-foundations/lean
lean SpiFoundations.lean
```

Verified on Lean `4.37.1` (matching `research/lean-bwt/lean-toolchain`) with:
- Exit code `0`, zero errors, zero warnings.
- `#print axioms` confirms zero `sorryAx` and zero `Lean.ofReduceBool` across all 13 theorems:
  only standard axioms (`propext`, `Classical.choice`, `Quot.sound`).
- `#eval runAllChecks` passes 16/16 reference-vs-full-`Ψ` equivalence and malformed-refusal cases
  plus counterexamples `CE3` (`p_extra` breaks prefix-freeness) and `CE4` (domain contiguity vs
  image-side interleaving gap).

## Correspondence with `research/lean-bwt`

| `SpiFoundations.lean` (Mathlib-free) | `research/lean-bwt` (Mathlib `v4.37.1`) | Role |
|---|---|---|
| `FinPerm`, `firstReturnTime`, `firstReturnPerm`, `firstReturnInv` | `LeanBwt.FirstReturn.firstReturnTime`, `firstReturn` | First-return bijection on retained set `X` |
| `returnWord`, `returnWord_length`, `returnWord_getElem` | `LeanBwt.FirstReturn.returnWord`, `returnWord_length`, `returnWord_getElem` | Forward-order return word ending at `L(x)` |
| `spi_tour_eq_psi_walk` | `LeanBwt.Inversion.tourReadout_eq_walk` | Exact byte-for-byte tour equivalence |
| `spi_covers_all_of_single_cycle` | — (new) | Single-cycle reachability on `Ψ_X` |
| `returnWord_sep_structure`, `sep_returnWords_prefix_free` | — (new) | Separator-terminated words are prefix-free |
| `lfCount_strict_mono_same_byte`, `lfCount_step_eq_add_one`, `returnWord_lf_mono` | `LeanBwt.BWT.lf_step_eq_add_one` | `LF` run translation and word-level monotonicity |
| `refines_card_ge`, `common_refinement_card_eq`, `bwd_cells_ge_max`, `mixed_cover_width_lb` | — (new) | Partition-refinement and mixed-cover lower bounds |
| `run_byte_mutation_distinct` | `LeanBwt.Observability.FrontRigidity.column_distinct_separable` | `Ω(r)` input-read lower bound |
| `ce1_two_3cycles_sum_eq_n`, `ce2_hidden_cycle_witness`, `CE3`, `CE4` | — (new) | Exact counterexamples separating naive claims |
| `fullPsiDecodeRef`, `spiDecodeRef` | — (new) | Executable generic semantics with safe refusals |
