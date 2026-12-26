import CfeLanes

-- BitStream & shipped Reg equivalence
#print axioms CfeLanes.validBuf_peek_ext
#print axioms CfeLanes.validBuf_root10_eq
#print axioms CfeLanes.validBuf_sub_bit
#print axioms CfeLanes.lane_matches_shipped_peek
#print axioms CfeLanes.shippedRefill_spec
#print axioms CfeLanes.shippedSkip_spec

-- Packed 64-bit acc register identities
#print axioms CfeLanes.packAcc_and_63
#print axioms CfeLanes.packAcc_andn_neg1_low6
#print axioms CfeLanes.packAcc_rorx3_and7
#print axioms CfeLanes.packAcc_and_neg57
#print axioms CfeLanes.packAcc_sarx_6
#print axioms CfeLanes.packAcc_isNeg
#print axioms CfeLanes.packAcc_add
#print axioms CfeLanes.packAcc_add_carry_iff
#print axioms CfeLanes.packAcc_sub_syms
#print axioms CfeLanes.packAcc_runend_sub_k
#print axioms CfeLanes.packAcc_surplus_lt_64
#print axioms CfeLanes.packAcc_surplus_lt_128
#print axioms CfeLanes.packAcc_odd_256

-- Bit-reservoir transitions & tight k-budget proofs
#print axioms CfeLanes.laneGo_spec
#print axioms CfeLanes.laneShift_preserves
#print axioms CfeLanes.laneRefill_spec
#print axioms CfeLanes.laneRunEndReload_spec
#print axioms CfeLanes.batch_k_budget
#print axioms CfeLanes.go_k_within_batch_budget
#print axioms CfeLanes.odd_short_long_within_budget
#print axioms CfeLanes.odd_refill_within_63
#print axioms CfeLanes.odd_len17_no_refill_counterexample
#print axioms CfeLanes.header_ensures_inp_ge_8
#print axioms CfeLanes.runend_inp_sub_8_safe

-- RUNEND giveback & ODD safety
#print axioms CfeLanes.runEndGiveback_exact
#print axioms CfeLanes.odd_runend_giveback_zero
#print axioms CfeLanes.runend_len_lookup_in_bounds

-- Multi-lane execution, split/restore, equivalence & memory safety
#print axioms CfeLanes.split_restore_exact
#print axioms CfeLanes.mid_run_reentry_exact
#print axioms CfeLanes.disjoint_lane_commute
#print axioms CfeLanes.root_entry_equiv_seq
#print axioms CfeLanes.group_max_bytes_eq
#print axioms CfeLanes.assembly_guard_implies_go_bound
#print axioms CfeLanes.pos256_wrapping_sub_exact
#print axioms CfeLanes.store_u32_within_slack
#print axioms CfeLanes.three_lane2_recover_place
