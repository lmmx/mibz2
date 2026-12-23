import Audit
import Synchronize
import LeanBwt.Observability.FrontRigidity
import LeanBwt.Observability.Pass1Induction
import LeanBwt.Observability.InductionWiring
import LeanBwt.Observability.WiringChase
import LeanBwt.Observability.ChaseSpelling

/- Adapters to the independent observability development. A conditional
   interface law is usable only in contexts that discharge its hypotheses. -/
namespace Decoder
open LeanBwt Observability

-- B1/B2. The non-run arm of step uses exactly this lookup and move.
-- Keep the rigidity and sharpness statements as negative controls.
theorem moveLookup (s : Mtf) (i : ℕ) :
    mtfLookup s.table i = (s.table[i]?).map (fun c => (c, c :: s.table.eraseIdx i)) := by
  unfold mtfLookup
  cases s.table[i]? <;> rfl

-- B3. Price CAP from the same list of maximal runs. The direct gap
-- accumulator may replace the domain scan, never both wiring inputs.
theorem packet_charge (rs : List Decoder.Run) (h : ∀ r ∈ rs, 0 < r.2) :
    (rs.map fun r => (packet r).2.length).sum = rs.length + w127ContinuationCount rs := by
  rw [← rawRunRecordCount_eq_merged_add_w127 rs h]
  unfold rawRunRecordCount
  congr 1
  apply List.map_congr_left
  intro r hr
  have := h r hr
  simp only [packet, chunk_length]
  split <;> omega

theorem domain_fold (rs : List Decoder.Run) :
    domFinish (rs.foldl (domStep 16) {}) = scanDom 16 rs ∧
      (rs.foldl (metered (domStep 16)) (0,{})).1 = rs.length := by
  exact ⟨mtfToDomGap_eq_scanDom 16 rs, by simp only [meter, Nat.zero_add]⟩

-- B4: the functional view suffices even in the checked sink.
theorem view_sink {a b : State} (wf : a.WellFormed) (h : SameFuncView a b)
    (p r n : ℕ) (hp : p < a.totalWidth) (crc : UInt32) :
    consume crc (tourReadout a p r n) = consume crc (tourReadout b p r n) :=
  congrArg _ (tourReadout_eq_of_sameFuncView wf h p r n hp)

theorem coalesce (bs : List (SealedBand ℕ)) :
    (∀ k dst w, listBandMaps (mergeCoherentBands bs) k dst w ↔ listBandMaps bs k dst w) ∧
    (mergeCoherentBands bs).length ≤ bs.length :=
  ⟨listBandMaps_mergeCoherentBands bs, mergeCoherentBands_length_le bs⟩

-- B6: prepend the initial partial word as a code with an explicit skip.
def tape (s : State) (p r k n : ℕ) : TourTape ℕ ℕ :=
  ⟨p :: chase (wire s) p k, s.wordAt, (s.wordAt p).length-r, n⟩

theorem tape_read (s : State) (p r k n : ℕ) :
    spellTape (tape s p r k n) = read s p r k n := by
  simp only [spellTape, tape, List.flatMap_cons, read, initial, spell]
  rw [List.drop_append_of_le_length (Nat.sub_le ..)]

theorem mergeCodes (pre suf : List ℕ) (a b ab : ℕ) (d : ℕ → List ℕ)
    (h : d ab = d a ++ d b) (skip n : ℕ) (crc : UInt32) :
    consume crc (spellTape ⟨pre ++ a :: b :: suf,d,skip,n⟩) =
      consume crc (spellTape ⟨pre ++ ab :: suf,d,skip,n⟩) ∧
    (pre ++ a :: b :: suf).length = (pre ++ ab :: suf).length + 1 :=
  ⟨congrArg _ (spellTape_merge_two pre suf a b ab d h skip n), by simp [Nat.add_assoc]⟩

-- B7: the independent fixed-length collision is not a license to
-- replace a subword in a nonempty streaming state.
#guard ([0,0,0,0,0,0,0,0,0,1].foldl settle {}).bytes ==
       ([0,0,0,0,1,0,0,0,0,0].foldl settle {}).bytes
#guard ([0,0,0,0,0,0,0,0,0,1].foldl settle {streak := 4, last := 1}).bytes !=
       ([0,0,0,0,1,0,0,0,0,0].foldl settle {streak := 4, last := 1}).bytes

-- Reuse the sibling observer interface, with the complete checked result.
def withContext (xs : List ℕ) (k : List ℕ × List ℕ × UInt32) :=
  consume k.2.2 (k.1 ++ xs ++ k.2.1)

theorem laneQuotient : IsCoarsestQuotient withContext Lane.act where
  sound := fun xs ys h k => (Lane.coarsest xs ys).mp h k.1 k.2.1 k.2.2
  complete := fun xs ys h => (Lane.coarsest xs ys).mpr (fun p s r => h (p,s,r))

end Decoder
