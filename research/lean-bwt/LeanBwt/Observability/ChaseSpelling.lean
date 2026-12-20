module

public import LeanBwt.Observability.Basic

/-!
# B6: Chase → Spelling Quotient & B7: RLE1 Sharpness

Formalizes the boundary between Chase and Spelling (B6) and the exact sharpness boundary
between pre-RLE1 bytes and post-RLE1 observability (B7), reusing
`research/synthesis/cut-cocycle-decoder/` for the cut-state monoid `tag × ℤ²` (not re-proved here).

Contents:
1. **`TourTape` & `spellTape` (B6):** `(codes, dict, r₀, n)` evaluated to the first `n`
   pre-RLE1 bytes. Proves `spellTape` is invariant under:
   - dictionary code-ID relabelling (`spellTape_relabel`),
   - unused dictionary mutations (`spellTape_unused_dict`),
   - word-boundary re-segmentation (`spellTape_merge_two`).
2. **`IsCoarsestQuotient` (B6):** `spellTape` is the coarsest pre-RLE1 quotient under trivial
   identity observation, and `lit1CodeCount` quantifies the 2B→1B literal-code overhead.
3. **B7 RLE1 sharpness (`unrleList`):** matches `src/rle.rs` `unrle_scalar` (returning `none`
   on `RunUnfinished`). Proves TWO fixed-length collisions showing pre-RLE1 bytes are strictly
   finer than post-RLE1 observability:
   - `rle1_collision_n10_valid`: `[a,a,a,a,0,a,a,a,a,1]` vs `[a,a,a,a,1,a,a,a,a,0]` → `some (replicate 9 a)`.
   - `rle1_collision_n5_unfinished`: `[0,1,1,1,1]` vs `[0,2,2,2,2]` → `none` (`RunUnfinished`).
-/

@[expose] public section

namespace LeanBwt.Observability

/-! ### B6: Chase → Spelling -/

/-- A chased tour tape handed from Chase to Spelling. -/
structure TourTape (code α : Type*) where
  codes : List code
  dict : code → List α
  startDrop : ℕ
  limit : ℕ

/-- Flattened pre-RLE1 byte output produced by Spelling from a `TourTape`. -/
def spellTape {code α : Type*} (t : TourTape code α) : List α :=
  ((t.codes.flatMap t.dict).drop t.startDrop).take t.limit

/-- Code-ID relabelling invariance: replacing codes by `f c` and dict by `d ∘ f⁻¹` leaves
`spellTape` identically unchanged. -/
theorem spellTape_relabel {c₁ c₂ α : Type*} (codes : List c₁) (d : c₂ → List α) (f : c₁ → c₂)
    (sd lim : ℕ) :
    spellTape ⟨codes.map f, d, sd, lim⟩ = spellTape ⟨codes, d ∘ f, sd, lim⟩ := by
  simp [spellTape, List.flatMap_map, Function.comp_def]

/-- Unused dictionary entries are unobservable to Spelling. -/
theorem spellTape_unused_dict {code α : Type*} (codes : List code) (d₁ d₂ : code → List α)
    (h : ∀ c ∈ codes, d₁ c = d₂ c) (sd lim : ℕ) :
    spellTape ⟨codes, d₁, sd, lim⟩ = spellTape ⟨codes, d₂, sd, lim⟩ := by
  simp only [spellTape]
  congr 2
  exact List.flatMap_congr h

/-- Word-boundary segmentation invariance: merging adjacent codes `c₁, c₂` into a combined
code `c₁₂` with `d c₁₂ = d c₁ ++ d c₂` preserves `spellTape` identically. -/
theorem spellTape_merge_two {code α : Type*} (pre suf : List code) (c₁ c₂ c₁₂ : code)
    (d : code → List α) (hmerge : d c₁₂ = d c₁ ++ d c₂) (sd lim : ℕ) :
    spellTape ⟨pre ++ c₁ :: c₂ :: suf, d, sd, lim⟩ =
      spellTape ⟨pre ++ c₁₂ :: suf, d, sd, lim⟩ := by
  simp [spellTape, List.flatMap_append, List.flatMap_cons, hmerge, List.append_assoc]

/-- Under pre-RLE1 exact-byte observation, `spellTape` is the coarsest quotient. -/
theorem spellTape_isCoarsest {code α : Type*} :
    IsCoarsestQuotient (fun (t : TourTape code α) (_ : Unit) => spellTape t) spellTape where
  sound := fun _ _ h _ => h
  complete := fun _ _ h => h ()

/-- Cost count: number of tour codes whose dictionary word has length `1` (2B code → 1B byte). -/
def lit1CodeCount {code α : Type*} (t : TourTape code α) : ℕ :=
  (t.codes.filter fun c => decide ((t.dict c).length = 1)).length

/-- Exact byte-length bound: `lit1CodeCount` contributes at most `1` byte each, so the
flattened stream length satisfies `flattened.length ≥ lit1CodeCount`. -/
theorem lit1CodeCount_le_flat_len {code α : Type*} (codes : List code) (d : code → List α) :
    (codes.filter fun c => decide ((d c).length = 1)).length ≤ (codes.flatMap d).length := by
  induction codes with
  | nil => simp
  | cons c cs ih =>
    simp only [List.flatMap_cons, List.length_append]
    by_cases h : (d c).length = 1
    · simp only [h, decide_true, List.filter_cons_of_pos, List.length_cons]
      omega
    · simp only [h, decide_false, List.filter_cons_of_neg, Bool.false_eq_true, not_false_eq_true]
      omega

/-- Concrete byte overhead law: if every code in `t` is a 1-byte literal (`2B` code → `1B` byte),
then the `2 * m` tour-code bytes are strictly twice the spelled output bytes. -/
theorem tourCodeBytes_eq_two_mul_of_all_lit {code α : Type*} (codes : List code)
    (d : code → List α) (hall : ∀ c ∈ codes, (d c).length = 1) :
    2 * codes.length = 2 * (codes.flatMap d).length := by
  have hlen : (codes.flatMap d).length = codes.length := by
    induction codes with
    | nil => simp
    | cons c cs ih =>
      simp only [List.flatMap_cons, List.length_append, List.length_cons]
      rw [hall c (List.mem_cons_self ..), ih (fun x hx => hall x (List.mem_cons_of_mem _ hx))]
      omega
  rw [hlen]

/-! ### B7: RLE1 Sharpness Witnesses (reusing `cut-cocycle-decoder` for cut monoid) -/

/-- Exact list transcription of `src/rle.rs` `unrle_scalar`, returning `none` on `RunUnfinished`. -/
def unrleList : List ℕ → Option (List ℕ)
  | [] => some []
  | a :: b :: c :: d :: k :: rest =>
    if b = a && c = a && d = a then
      (unrleList rest).map (List.replicate (4 + k) a ++ ·)
    else
      (unrleList (b :: c :: d :: k :: rest)).map (a :: ·)
  | a :: b :: c :: d :: [] =>
    if b = a && c = a && d = a then none else some [a, b, c, d]
  | a :: rest =>
    (unrleList rest).map (a :: ·)

/-- **B7 Fixed-`n = 10` valid collision:** for every byte `a`, two distinct 10-byte pre-RLE1
strings yield the exact same 9-byte post-RLE1 output `a^9` (hence identical block CRC). -/
theorem rle1_collision_n10_valid (a : ℕ) :
    [a, a, a, a, 0, a, a, a, a, 1] ≠ [a, a, a, a, 1, a, a, a, a, 0] ∧
    unrleList [a, a, a, a, 0, a, a, a, a, 1] = some (List.replicate 9 a) ∧
    unrleList [a, a, a, a, 1, a, a, a, a, 0] = some (List.replicate 9 a) := by
  refine ⟨by simp, ?_, ?_⟩
  · simp [unrleList, List.replicate]
  · simp [unrleList, List.replicate]

/-- **B7 Fixed-`n = 5` `RunUnfinished` collision:** `[0,1,1,1,1]` and `[0,2,2,2,2]` differ at
four positions yet both produce `none` (`RunUnfinished`) — the pending quartet byte is unobservable
on error. -/
theorem rle1_collision_n5_unfinished :
    ([0, 1, 1, 1, 1] : List ℕ) ≠ [0, 2, 2, 2, 2] ∧
    unrleList [0, 1, 1, 1, 1] = none ∧
    unrleList [0, 2, 2, 2, 2] = none := by
  decide

/-- Corollary: `spellTape` (pre-RLE1 bytes) is strictly finer than post-RLE1 observability
(`unrleList`), because `unrleList` identifies distinct 10-byte strings. -/
theorem preRLE1_strictly_finer_than_postRLE1 :
    ∃ s₁ s₂ : List ℕ, s₁.length = 10 ∧ s₂.length = 10 ∧ s₁ ≠ s₂ ∧ unrleList s₁ = unrleList s₂ := by
  refine ⟨[0, 0, 0, 0, 0, 0, 0, 0, 0, 1], [0, 0, 0, 0, 1, 0, 0, 0, 0, 0], rfl, rfl, ?_, ?_⟩
  · decide
  · have h := rle1_collision_n10_valid 0
    exact h.2.1.trans h.2.2.symm

end LeanBwt.Observability
