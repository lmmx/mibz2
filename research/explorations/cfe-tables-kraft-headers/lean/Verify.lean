import Kraft
import Tables
import Headers

/-!
# Axiom Audit: zero `sorry`, zero custom axioms across all main theorems
-/

#print axioms CfeTables.Kraft.pastNext_mul_eq_kraftScaled
#print axioms CfeTables.Kraft.non_oversubscribed_iff_kraft
#print axioms CfeTables.Kraft.kraft_complete_iff_past_eq
#print axioms CfeTables.Kraft.canonical_prefix_free
#print axioms CfeTables.Kraft.canonical_same_len_disjoint
#print axioms CfeTables.Kraft.cut_never_oversubscribed
#print axioms CfeTables.Kraft.cut_saturates_suffix
#print axioms CfeTables.Kraft.shipped_eq_cut
#print axioms CfeTables.Kraft.cut_exact_interval_agreement
#print axioms CfeTables.Kraft.cut_preserves_prefix_places
#print axioms CfeTables.Kraft.cut_identity_when_valid

#print axioms CfeTables.Tables.wide_additive_eq
#print axioms CfeTables.Tables.lean_additive_eq
#print axioms CfeTables.Tables.flip_additive_eq
#print axioms CfeTables.Tables.leanOfWide_exact
#print axioms CfeTables.Tables.flipBare_literal_id
#print axioms CfeTables.Tables.flipBare_special_end
#print axioms CfeTables.Tables.flipBare_special_256
#print axioms CfeTables.Tables.flipBare_no_cell
#print axioms CfeTables.Tables.wide_cell_no_wrap
#print axioms CfeTables.Tables.lean_cell_no_wrap_lit
#print axioms CfeTables.Tables.lean_cell_wraps_special
#print axioms CfeTables.Tables.halve_preserves_struck_zero
#print axioms CfeTables.Tables.halve_exact_two
#print axioms CfeTables.Tables.validChain_telescope
#print axioms CfeTables.Tables.total_cells_le_alpha_plus_2036
#print axioms CfeTables.Tables.alpha_258_max_cells_le_2294
#print axioms CfeTables.Tables.sharpWitness_exact

#print axioms CfeTables.Headers.orig_ptr_rand_check_iff
#print axioms CfeTables.Headers.valid_len_mask_iff
#print axioms CfeTables.Headers.steps_both_neg100_always_rejected
#print axioms CfeTables.Headers.tail_no_mod64_alias_up
#print axioms CfeTables.Headers.tail_no_mod64_alias_down
#print axioms CfeTables.Headers.steps_borrow_cancel
#print axioms CfeTables.Headers.lengths_tail_live_underflow_witness
#print axioms CfeTables.Headers.farIter_spec
#print axioms CfeTables.Headers.selectors_far_guarantees_zero
#print axioms CfeTables.Headers.selectors_starts_spec
#print axioms CfeTables.Headers.selectors_ends_spec
