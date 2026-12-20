import Stream
namespace Decoder
open LeanBwt RankGaps

-- Close the pipeline at a valid Huffman payload. The only encoder
-- hypothesis is the actual alphabet/run decoder's last-column result.
theorem payload {n : ℕ} [NeZero n] (t : Fin n → ℕ) (d : Producer) (c : Consumer)
    (o : Bool) (target : ℕ) (b : Block) (rs : List Run)
    (hm : mtf b = .ok rs) (hl : expand rs = List.ofFn (bwtLast t))
    (hq : b.primary = (bwtOrigPtr t).val) :
    program d c o target b = consume b.expected (List.ofFn t) := by
  rw [correct]
  unfold decode
  rw [hm]
  change downstream o target b (expand rs) = _
  rw [hl]
  unfold downstream
  have valid : b.primary < (List.ofFn (bwtLast t)).length := by
    rw [hq, List.length_ofFn]
    exact (bwtOrigPtr t).isLt
  rw [dite_eq_left valid]
  congr 1
  have bridge {m : ℕ} (h : m = n) (f : Fin m → ℕ) (q : Fin m)
      (hf : ∀ i, f i = bwtLast t (Fin.cast h i)) (hp : q.val = (bwtOrigPtr t).val) :
      route o target f q = List.ofFn t := by
    subst m
    rw [show f = bwtLast t from funext hf, Fin.ext hp, roundtrip]
  apply bridge (List.length_ofFn) _ _ _ hq
  intro i
  simp only [List.get_eq_getElem, List.getElem_ofFn]
  rfl

theorem code_count (next : ℕ → ℕ) (p k : ℕ) : (chase next p k).length = k := by
  induction k generalizing p with
  | zero => rfl
  | succ k ih => simp only [chase, List.length_cons, ih]

theorem staging_count (s : State) (wf : s.WellFormed)
    (hw : ∀ a ∈ s.top, 0 < (s.word a).length)
    (p r n : ℕ) (hp : p < s.totalWidth) (hr : r ≤ (s.wordAt p).length) :
    (read s p r (readoutTourLength s wf hw p hp r n) n).length =
      spelledLength s p r n := by
  unfold read initial spelledLength
  rw [spell_chase, ← tourReadout_eq_take_tourLength _ wf hw hp hr]

theorem packet_count (xs : List ℕ) (q : ℕ) :
    ((runs xs).map fun r => (packet r).2.length).sum = (count 16 q xs).cap127 := by
  simp only [packet, chunk_length]
  rfl

theorem strip_count (xs : List ℕ) (q : ℕ) :
    ((split 16 q 0 (runs xs)).filter fun p => !p.keep).length = (count 16 q xs).strips := rfl

-- The strong sink equality includes the state of an unfinished run.
theorem fused_state (s : State) (p r k n : ℕ) :
    (read s p r k n).foldl settle {} = (tiled s p r k n).2 := by
  unfold read tiled
  rw [← clip, join, stream_spell]
end Decoder
