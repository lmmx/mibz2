import LeanBwt.Parallel

/- Independent checks for the pinned Parallel checkpoint. -/
open LeanBwt.Parallel
namespace Audit.Parallel

/-- The quantifier over *all* successful levels is stronger than
    completeness along the unique stream chain. -/
theorem level_unique {O : BlockOracle} {data : List UInt8} {p : SpecPool O data}
    (h : p.IsCompleteFor) {b i j e₁ e₂ : ℕ} {c₁ c₂ : UInt32} {xs ys : List UInt8}
    (a : O.parseAndDecode data b i = .ok (.block e₁ c₁ (.ok xs)))
    (z : O.parseAndDecode data b j = .ok (.block e₂ c₂ (.ok ys))) : i = j := by
  have eq := (h.2 b i e₁ c₁ xs a).symm.trans (h.2 b j e₂ c₂ ys z)
  exact congrArg SpecDone.level (Option.some.inj eq)

/-- Even the published acceptance witness admits no complete pool. -/
theorem accepted_but_never_complete :
    walkChain toyOracle concatFpStream (mkToyPool concatFpStream 3) =
      .accepted [fpPayload0, fpPayload1, fpPayload2] ∧
    ∀ pool : SpecPool toyOracle concatFpStream, ¬ pool.IsCompleteFor := by
  refine ⟨witness_concat_false_positive.2.1, ?_⟩
  intro pool h
  have a : toyOracle.parseAndDecode concatFpStream 32 1 =
      .ok (.block 184 (toyCrc fpPayload0) (.ok fpPayload0)) := by decide +kernel
  have z : toyOracle.parseAndDecode concatFpStream 32 2 =
      .ok (.block 184 (toyCrc fpPayload0) (.ok fpPayload0)) := by decide +kernel
  exact (by decide : (1 : ℕ) ≠ 2) (level_unique h a z)

/-- Changing only the claimed expanded length does not affect the gate. -/
theorem blind_length :
    let data := encodeToyStream 1 [[65]]
    let test := fun n => contiguousValid toyOracle data [32] [some ⟨128,1,n,toyCrc [65]⟩]
    toyOracle.parseAndDecode data 32 1 = .ok (.block 128 (toyCrc [65]) (.ok [65])) ∧
    test 1 = true ∧ test 0 = true := by
  decide +kernel

/-- A total length and page-local bounds do not give distinct addresses. -/
theorem page_alias :
    ringPieces 1 1 0 2 (by decide) = [(0,0,1),(0,0,1)] := by decide +kernel

/-- Nothing about the choice of oracle can restore the error index. -/
theorem range_index (O : BlockOracle) (data : List UInt8) (bit endBit level : ℕ)
    (h : bit < endBit) (k : ErrorKind) (bad : O.parseAndDecode data bit level = .error k) :
    decodeBlocksRange O data bit endBit level = .error ⟨k, none, some bit⟩ := by
  rw [decodeBlocksRange, ite_eq_left h, bad]

theorem empty_range_input :
    decodeBlocksRange toyOracle [] 0 1 1 = .error ⟨.truncated, none, some 0⟩ := by
  exact range_index _ _ _ _ _ (by decide) _ (by decide +kernel)

end Audit.Parallel
#print axioms LeanBwt.Parallel.blockMagicsParallel_eq_reference
#print axioms LeanBwt.Parallel.routedInvertBWT_eq_fallback
#print axioms LeanBwt.Parallel.decode_parallel_direct_eq_sequential
#print axioms LeanBwt.Parallel.decode_parallel_shaped_eq_sequential
#print axioms LeanBwt.Parallel.decode_pooled_and_par_fused_eq_sequential
#print axioms LeanBwt.Parallel.bzreader_parallel_in_memory_eq_sequential
#print axioms LeanBwt.Parallel.contiguousValid_sound
#print axioms LeanBwt.Parallel.deferred_placement_any_order_eq_concat
#print axioms LeanBwt.Parallel.runEpochs_eq_concat
#print axioms LeanBwt.Parallel.decodeBlocksRange_single_span
#print axioms Audit.Parallel.accepted_but_never_complete
#print axioms Audit.Parallel.blind_length
#print axioms Audit.Parallel.page_alias
#print axioms Audit.Parallel.empty_range_input
