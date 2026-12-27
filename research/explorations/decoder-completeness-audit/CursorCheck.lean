import LeanBwt.FrontEnd.BlockFrontEnd
import LeanBwt.Parallel.SpeculativeRecovery

/- Progress on successful items. This does not restore lost error offsets. -/
namespace Audit.Cursor
open LeanBwt LeanBwt.FrontEnd

theorem bits (d : List UInt8) (p k : ℕ) : Parallel.readBitsNat d p k = readBits d p k := by
  induction k with
  | zero => rfl
  | succ k ih =>
    rw [Parallel.readBitsNat, readBits, ih]
    congr 1
    simp [Parallel.getBit, bitAt, getByte, Nat.testBit_eq_decide_div_mod_eq, Nat.shiftRight_eq_div_pow]
    split <;> omega

private theorem map_le (d : List UInt8) (p : ℕ) (xs : List UInt8) (e : ℕ)
    (ok : decodeInUseBitmap d p = .ok (xs,e)) : p + 16 ≤ e := by
  have h (mask n q : ℕ) : q ≤ (decodeInUseGroups d mask n q).2 := by
    induction n generalizing q with
    | zero => exact le_rfl
    | succ n ih =>
      rw [decodeInUseGroups]
      dsimp only
      by_cases hit : mask.testBit (15 - (15 - n)) = true
      · rw [ite_eq_left hit]
        exact le_trans (Nat.le_add_right q 16) (ih (q+16))
      · rw [ite_eq_right hit]
        exact ih q
  simp only [decodeInUseBitmap] at ok
  have hm := h (readBits d p 16) 16 (p+16)
  cases he : decodeInUseGroups d (readBits d p 16) 16 (p+16) with
  | mk bs pos =>
    simp [he] at hm ok
    grind

private theorem selectors (d : List UInt8) (g count p : ℕ) (xs : List ℕ) (e : ℕ)
    (ok : decodeSelectorsRef d p g count = .ok (xs,e)) : p ≤ e := by
  suffices aux : ∀ k i q a b, decodeSelectorsLoop d g i k q a b = .ok (xs,e) → q ≤ e by
    unfold decodeSelectorsRef at ok
    split_ifs at ok
    exact aux _ _ _ _ _ ok
  intro k
  induction k with
  | zero =>
    intro i q a b h
    simp [decodeSelectorsLoop] at h
    exact h.2.le
  | succ k ih =>
    intro i q a b h
    rw [decodeSelectorsLoop] at h
    split at h
    · contradiction
    next j u hj =>
      have step := (decodeUnary_lt d q g 0 j u hj).2.2
      apply le_trans (show q ≤ u by omega)
      split_ifs at h <;> exact ih _ _ _ _ h

private theorem delta (d : List UInt8) (p c v e : ℕ)
    (ok : readOneLength d p c = .ok (v,e)) : p ≤ e := by
  unfold readOneLength at ok
  generalize 8 * d.length + 2 = k at ok
  induction k generalizing p c with
  | zero => contradiction
  | succ k ih =>
    rw [readOneLengthFuel] at ok
    split_ifs at ok
    · injection ok with eq
      have eq' : p + 1 = e := congrArg Prod.snd eq
      omega
    all_goals exact le_trans (Nat.le_add_right p 2) (ih _ _ ok)

private theorem lengths (d : List UInt8) (p n : ℕ) (xs : List ℕ) (e : ℕ)
    (ok : readLengthsRef d p n = .ok (xs,e)) : p ≤ e := by
  have aux (k q c : ℕ) (ys : List ℕ) (u v : ℕ)
      (h : readLengthsLoop d k q c = .ok (ys,u,v)) : q ≤ u := by
    induction k generalizing q c ys u v with
    | zero =>
      simp [readLengthsLoop] at h
      exact h.2.1.le
    | succ k ih =>
      rw [readLengthsLoop] at h
      split at h
      · contradiction
      next w z hw =>
        split at h
        · contradiction
        next zs j t hz =>
          injection h with eq
          have ej : j = u := congrArg (fun x => x.2.1) eq
          exact (delta _ _ _ _ _ hw).trans ((ih _ _ _ _ _ hz).trans_eq ej)
  simp only [readLengthsRef] at ok
  split at ok
  · contradiction
  next ys u v h =>
    injection ok with eq
    have he : u = e := congrArg Prod.snd eq
    exact (Nat.le_add_right p 5).trans ((aux _ _ _ _ _ _ h).trans_eq he)

private theorem tables (d : List UInt8) (alpha k p : ℕ) (a ts : List HuffTable) (e : ℕ)
    (ok : readAllTables d alpha k p a = .ok (ts,e)) : p ≤ e := by
  induction k generalizing p a with
  | zero =>
    simp [readAllTables] at ok
    exact ok.2.le
  | succ k ih =>
    rw [readAllTables] at ok
    split at ok
    · contradiction
    next lens q h => exact (lengths _ _ _ _ _ h).trans (ih _ _ ok)

private theorem slow (d : List UInt8) (t : HuffTable) (p s e : ℕ)
    (ok : t.decodeSlow d p = .ok (s,e)) : p ≤ e := by
  unfold HuffTable.decodeSlow at ok
  generalize maxCodeLen + 1 = k, t.minLen = z at ok
  induction k generalizing z with
  | zero => contradiction
  | succ k ih =>
    rw [HuffTable.decodeSlowLoop] at ok
    dsimp only at ok
    split_ifs at ok
    · split at ok <;> grind
    · exact ih _ ok

private theorem group_le (d : List UInt8) (t : HuffTable) (k p : ℕ) (a : List ℕ)
    (hit : Bool) (xs : List ℕ) (e : ℕ)
    (ok : decodeTableCount t d k p a = .ok (hit,xs,e)) : p ≤ e := by
  induction k generalizing p a with
  | zero =>
    simp [decodeTableCount] at ok
    exact ok.2.2.le
  | succ k ih =>
    rw [decodeTableCount] at ok
    split at ok
    · contradiction
    next s q h =>
      have pq := slow _ _ _ _ _ h
      split at ok
      · grind
      · exact pq.trans (ih q _ ok)

private theorem groups (ts : List HuffTable) (d : List UInt8)
    (ss : List ℕ) (p : ℕ) (a xs : List ℕ) (e : ℕ)
    (ok : decodeGroupsRef ts d ss p a = .ok (xs,e)) : p ≤ e := by
  induction ss generalizing p a with
  | nil => contradiction
  | cons g rest ih =>
    rw [decodeGroupsRef] at ok
    split at ok
    · contradiction
    next t _ =>
      split at ok
      · contradiction
      next ys q h =>
        have pq := group_le _ _ _ _ _ _ _ _ h
        split_ifs at ok
        grind
      next ys q h =>
        have pq := group_le _ _ _ _ _ _ _ _ h
        split_ifs at ok
        exact pq.trans (ih q _ ok)

private theorem header (d : List UInt8) (p lev : ℕ)
    (v : (ℕ × ℕ) ⊕ (BlockHeader × ℕ)) (z : ℕ)
    (ok : parseBlockHeaderRaw d p lev = (.ok v, z)) :
    match (generalizing := false) v with
    | .inl (_,e) => readBits d p 48 = endMagic ∧ p + 80 = e ∧ z = e
    | .inr (_,s) => readBits d p 48 = blockMagic ∧ p + 139 ≤ s ∧ z = s := by
  simp only [parseBlockHeaderRaw] at ok
  split_ifs at ok <;> try simp only [Prod.mk.injEq, reduceCtorEq, false_and, Except.ok.injEq] at ok
  · obtain ⟨rfl,rfl⟩ := ok
    exact ⟨by assumption,rfl,rfl⟩
  split at ok
  · simp at ok
  next xs p₅ hm =>
    split_ifs at ok <;> try simp only [Prod.mk.injEq, reduceCtorEq, false_and] at ok
    split at ok
    · simp at ok
    next sels p₈ hs =>
      split at ok
      · simp at ok
      next ts p₉ ht =>
        have h₅ := map_le _ _ _ _ hm
        have h₈ := selectors _ _ _ _ _ _ hs
        have h₉ := tables _ _ _ _ _ _ _ ht
        simp only [Prod.mk.injEq, Except.ok.injEq] at ok
        obtain ⟨rfl,rfl⟩ := ok
        exact ⟨by grind, by omega, rfl⟩

private theorem item (d : List UInt8) (p lev : ℕ) (r : BlockItem)
    (ok : decodeBlockItemRef d p lev = .ok r) :
    match (generalizing := false) r with
    | .endOfStream _ e => e = p+80 ∧ e ≤ 8*d.length ∧ Parallel.read48 d p = some Parallel.END_MAGIC
    | .block _ _ e => p+139 ≤ e ∧ e ≤ 8*d.length ∧ Parallel.read48 d p = some Parallel.BLOCK_MAGIC := by
  unfold decodeBlockItemRef at ok
  cases hh : parseBlockHeaderRaw d p lev with
  | mk res z =>
    rw [hh] at ok
    dsimp only at ok
    split_ifs at ok
    cases res with
    | error => contradiction
    | ok v =>
      have hv := header _ _ _ _ _ hh
      rcases v with ⟨c,e⟩ | ⟨hdr,s⟩
      · obtain ⟨hm,he,hz⟩ := hv
        simp at ok
        subst r
        refine ⟨he.symm, by omega, ?_⟩
        rw [Parallel.read48, ite_eq_left (by omega), bits, hm]
        rfl
      · obtain ⟨hm,hs,hz⟩ := hv
        dsimp only at ok
        split at ok
        · contradiction
        next xs e h =>
          have se := groups _ _ _ _ _ _ _ h
          split_ifs at ok
          injection ok with eq
          subst r
          refine ⟨hs.trans se, by omega, ?_⟩
          rw [Parallel.read48, ite_eq_left (by omega), bits, hm]
          rfl


theorem progress (d : List UInt8) (p lev : ℕ) (r : BwtStreamItem)
    (ok : decodeBlockToBwtInput d p lev = .ok r) :
    match (generalizing := false) r with
    | .endOfStream _ e => e = p+80 ∧ e ≤ 8*d.length ∧ Parallel.read48 d p = some Parallel.END_MAGIC
    | .block b => p+139 ≤ b.nextBitPos ∧ b.nextBitPos ≤ 8*d.length ∧
        Parallel.read48 d p = some Parallel.BLOCK_MAGIC := by
  unfold decodeBlockToBwtInput at ok
  cases h : decodeBlockItemRef d p lev with
  | error => rw [h] at ok; cases ok
  | ok v =>
    have hv := item d p lev v h
    rw [h] at ok
    cases v with
    | endOfStream c e =>
      dsimp only at ok
      injection ok with eq
      subst r
      exact hv
    | block hdr ys e =>
      dsimp only at ok
      cases hc : decodeMtfRle2 hdr.seqToUnseq hdr.maxLen hdr.eob ys with
      | error => rw [hc] at ok; cases ok
      | ok l =>
        rw [hc] at ok
        dsimp only at ok
        split_ifs at ok
        cases hr : decodeMtfRuns hdr.seqToUnseq hdr.maxLen hdr.eob ys with
        | error => rw [hr] at ok; cases ok
        | ok rs =>
          rw [hr] at ok
          dsimp only at ok
          injection ok with eq
          subst r
          exact hv

end Audit.Cursor
#print axioms Audit.Cursor.progress
