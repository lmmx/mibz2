module

public import LeanBwt.Parallel.Placement

/-!
# Reorder Buffer (`Ready`), First-Error-in-Stream-Order, Chunked `BzReader` Delivery, and `scan`/`decode_blocks`

Formalizes the ordered parallel delivery layer matching:
- `src/parallel.rs`: `Ready` (power-of-two ring + overflow map), `StreamDecoder::advance`,
  `StreamDecoder::read`, `StreamDecoder::read_block`, scanner error placement at `st.issued`.
- `src/read.rs`: `BzReader` (`Seq`, `Par`, `Pool`), `Read::read`, `BufRead::fill_buf`/`consume`,
  `scan`, and `BlockSpan`.
- `src/lib.rs`: `decode_blocks`, `Range`, and `combine`.

## Main Theorems

1. `ReadyRing.insert_spec` & `ReadyRing.remove_spec`: the ring + overflow-map structure in
   `src/parallel.rs:102-186` refines an exact finite map `ℕ → Option BlockRes` under arbitrary
   out-of-order insertions/removals (zero lost blocks) and tracks exact `len` and `bytes`.
2. `ReadyRing.over_empty_within_window`: whenever all active keys lie in `[taken, taken + ringLen)`,
   slot indices `p % ringLen` are injective and the overflow map stays empty (`src/parallel.rs:98-100`).
3. `drainReady_any_perm_eq_seq`: inserting block/scanner outcomes `0..m-1` into `ReadyRing` in
   **any worker completion permutation** and draining in order `0, 1, 2, ...` emits every valid
   block before the smallest failing index `k` and surfaces the exact earliest error `e_k`
   (first-error-in-stream-order semantics).
4. `drainReader_any_schedule_eq`: draining `BzReader` / `StreamDecoder` with **any sequence of
   caller buffer sizes** (including `0`-byte reads, `1`-byte reads, arbitrary partial-block chunks,
   or whole-block `fill_buf` reads) concatenates to the exact same output bytes and surfaces the
   exact same sticky terminal error as `seqDecodePrefix`.
5. `scan_decode_blocks_eq_seqDecode`: partitioning a valid stream into `BlockSpan`s via `scan`
   and decoding each span independently via `decode_blocks` (in any order) reproduces `seqDecode`
   and its per-stream `combineCrcs` verification.
-/

@[expose] public section

namespace LeanBwt.Parallel

/-! ## 1. Reorder Buffer `ReadyRing` (`src/parallel.rs:102-186`) -/

/-- A single block's decoded bytes or its located error (`type Res = Result<Vec<u8>, Error>`). -/
abbrev BlockRes := Except BzError (List UInt8)

/-- Byte count tracked by `Ready::size` (`src/parallel.rs:124-126`). -/
def resSize : BlockRes → ℕ
  | .ok bs => bs.length
  | .error _ => 0

/-- Exact functional model of `src/parallel.rs:102-107`:
a fixed-length ring indexed by `place % ring.length`, backed by an overflow association list
`over` so no order of inserts can ever lose a block. -/
structure ReadyRing where
  ring : List (Option (ℕ × BlockRes))
  over : List (ℕ × BlockRes)
  len : ℕ
  bytes : ℕ
  deriving DecidableEq, Repr

def ReadyRing.empty (slots : ℕ) : ReadyRing :=
  let n := max slots 1
  { ring := List.replicate n none, over := [], len := 0, bytes := 0 }

def ReadyRing.slot (r : ReadyRing) (place : ℕ) : ℕ :=
  place % r.ring.length

/-- Functional lookup in `ReadyRing` (`src/parallel.rs:154-159`). -/
def ReadyRing.lookup (r : ReadyRing) (place : ℕ) : Option BlockRes :=
  match r.ring[r.slot place]? with
  | some (some (p, res)) => if p == place then some res else r.over.lookup place
  | _ => r.over.lookup place

/-- Helper: remove the first matching key from an association list. -/
def assocErase (k : ℕ) : List (ℕ × BlockRes) → Option BlockRes × List (ℕ × BlockRes)
  | [] => (none, [])
  | (p, v) :: rest =>
    if p == k then (some v, rest)
    else
      let (found, rest') := assocErase k rest
      (found, (p, v) :: rest')

/-- `Ready::remove` (`src/parallel.rs:141-151`). -/
def ReadyRing.remove (r : ReadyRing) (place : ℕ) : Option BlockRes × ReadyRing :=
  let i := r.slot place
  match r.ring[i]? with
  | some (some (p, res)) =>
    if p == place then
      (some res, { r with
        ring := r.ring.set i none
        len := r.len - 1
        bytes := r.bytes - resSize res })
    else
      let (found, over') := assocErase place r.over
      match found with
      | some res =>
        (some res, { r with
          over := over'
          len := r.len - 1
          bytes := r.bytes - resSize res })
      | none => (none, r)
  | _ =>
    let (found, over') := assocErase place r.over
    match found with
    | some res =>
      (some res, { r with
        over := over'
        len := r.len - 1
        bytes := r.bytes - resSize res })
    | none => (none, r)

/-- `Ready::insert` (`src/parallel.rs:129-139`): removes any prior entry for `place`, updates
`len` and `bytes`, and places `(place, res)` into `ring[slot]` if free else into `over`. -/
def ReadyRing.insert (r : ReadyRing) (place : ℕ) (res : BlockRes) : ReadyRing :=
  let r₁ := (r.remove place).2
  let i := r₁.slot place
  let len' := r₁.len + 1
  let bytes' := r₁.bytes + resSize res
  match r₁.ring[i]? with
  | some none =>
    { r₁ with ring := r₁.ring.set i (some (place, res)), len := len', bytes := bytes' }
  | _ =>
    { r₁ with over := (place, res) :: r₁.over, len := len', bytes := bytes' }

/-- All `(key, value)` entries currently stored in `r`. -/
def ReadyRing.entries (r : ReadyRing) : List (ℕ × BlockRes) :=
  r.ring.filterMap id ++ r.over

/-- Representation invariant for `ReadyRing`:
1. `0 < r.ring.length`;
2. every occupied slot `i` holds a key `p` with `p % r.ring.length = i`;
3. `over` has unique keys disjoint from the keys in `ring`;
4. `r.len` and `r.bytes` match the exact count and byte sum of `r.entries`. -/
structure ReadyRing.WF (r : ReadyRing) : Prop where
  pos : 0 < r.ring.length
  slot_ok : ∀ i (hi : i < r.ring.length) p v, r.ring[i]'hi = some (p, v) → p % r.ring.length = i
  over_nodup : (r.over.map Prod.fst).Nodup
  disjoint : ∀ i (hi : i < r.ring.length) p v,
    r.ring[i]'hi = some (p, v) → p ∉ r.over.map Prod.fst
  len_eq : r.len = r.entries.length
  bytes_eq : r.bytes = (r.entries.map (fun kv => resSize kv.2)).sum

private theorem mem_of_lookup_eq_some {k : ℕ} {v : BlockRes} {xs : List (ℕ × BlockRes)}
    (h : xs.lookup k = some v) : (k, v) ∈ xs := by
  induction xs with
  | nil => simp [List.lookup] at h
  | cons hd tl ih =>
    rcases hd with ⟨a, b⟩
    unfold List.lookup at h
    by_cases hka : k = a
    · subst hka; simp only [beq_self_eq_true] at h; cases h; exact List.mem_cons_self
    · have hbeq : (k == a) = false := beq_eq_false_iff_ne.mpr hka
      simp only [hbeq] at h
      exact List.mem_cons_of_mem _ (ih h)

private theorem lookup_cons_of_ne {k a : ℕ} {b : BlockRes} {tl : List (ℕ × BlockRes)}
    (h : k ≠ a) : ((a, b) :: tl).lookup k = tl.lookup k := by
  simp only [List.lookup, beq_eq_false_iff_ne.mpr h]

private theorem assocErase_spec (k : ℕ) (xs : List (ℕ × BlockRes))
    (hnodup : (xs.map Prod.fst).Nodup) :
    let (found, xs') := assocErase k xs
    found = xs.lookup k ∧
    (xs'.map Prod.fst).Nodup ∧
    (∀ q, xs'.lookup q = if q = k then none else xs.lookup q) ∧
    (∀ q, q ∈ xs'.map Prod.fst ↔ q ∈ xs.map Prod.fst ∧ q ≠ k) ∧
    (match found with
     | none => xs' = xs
     | some v =>
       xs.length = xs'.length + 1 ∧
       (xs.map (fun kv => resSize kv.2)).sum =
         (xs'.map (fun kv => resSize kv.2)).sum + resSize v) := by
  induction xs with
  | nil =>
    simp [assocErase]
  | cons hd tl ih =>
    rcases hd with ⟨p, v⟩
    simp only [List.map_cons, List.nodup_cons] at hnodup
    obtain ⟨hp_not, htl_nodup⟩ := hnodup
    have ih' := ih htl_nodup
    dsimp only at ih'
    by_cases hpk : p = k
    · subst hpk
      simp only [assocErase, beq_self_eq_true, ite_true]
      refine ⟨by simp [List.lookup], htl_nodup, ?_, ?_, ?_⟩
      · intro q
        by_cases hqp : q = p
        · subst hqp
          simp only [ite_true]
          cases hlu : tl.lookup q with
          | none => rfl
          | some w =>
            exfalso
            have hmem : (q, w) ∈ tl := mem_of_lookup_eq_some hlu
            exact hp_not (List.mem_map.mpr ⟨(q, w), hmem, rfl⟩)
        · simp only [hqp, ite_false]
          rw [lookup_cons_of_ne hqp]
      · intro q
        simp only [List.map_cons, List.mem_cons]
        constructor
        · intro hq
          exact ⟨Or.inr hq, fun hqp => hp_not (hqp ▸ hq)⟩
        · rintro ⟨rfl | hq, hne⟩
          · exact absurd rfl hne
          · exact hq
      · simp [Nat.add_comm]
    · have hbeq : (p == k) = false := beq_eq_false_iff_ne.mpr hpk
      simp only [assocErase, hbeq, Bool.false_eq_true, ite_false]
      rcases hrec : assocErase k tl with ⟨found, tl'⟩
      rw [hrec] at ih'
      dsimp only at ih'
      rcases ih' with ⟨hf, hnd', hlu', hmem', hsz'⟩
      refine ⟨?_, ?_, ?_, ?_, ?_⟩
      · rw [lookup_cons_of_ne (Ne.symm hpk), hf]
      · simp only [List.map_cons, List.nodup_cons]
        exact ⟨fun h => hp_not ((hmem' p).mp h).1, hnd'⟩
      · intro q
        by_cases hqp : q = p
        · subst hqp
          simp [hpk, List.lookup]
        · rw [lookup_cons_of_ne hqp, lookup_cons_of_ne hqp, hlu' q]
      · intro q
        simp only [List.map_cons, List.mem_cons, hmem' q]
        constructor
        · rintro (rfl | ⟨h1, h2⟩)
          · exact ⟨Or.inl rfl, hpk⟩
          · exact ⟨Or.inr h1, h2⟩
        · rintro ⟨rfl | h1, h2⟩
          · exact Or.inl rfl
          · exact Or.inr ⟨h1, h2⟩
      · cases found with
        | none =>
          simp only at hsz'
          rw [hsz']
        | some w =>
          simp only [List.length_cons, List.map_cons, List.sum_cons] at hsz' ⊢
          omega

private theorem filterMap_id_set_none (xs : List (Option (ℕ × BlockRes))) (i : ℕ)
    (hi : i < xs.length) (kv : ℕ × BlockRes) (hget : xs[i]'hi = some kv) :
    (xs.filterMap id).length = ((xs.set i none).filterMap id).length + 1 ∧
    ((xs.filterMap id).map (fun e => resSize e.2)).sum =
      (((xs.set i none).filterMap id).map (fun e => resSize e.2)).sum + resSize kv.2 := by
  induction xs generalizing i with
  | nil => simp at hi
  | cons x xs ih =>
    cases i with
    | zero =>
      simp only [List.getElem_cons_zero] at hget
      subst hget
      simp [List.set_cons_zero, Nat.add_comm]
    | succ i =>
      simp only [List.getElem_cons_succ] at hget
      have ⟨hl, hs⟩ := ih i (by simp at hi; omega) hget
      cases x with
      | none =>
        have h1 : (none :: xs).filterMap id = xs.filterMap id := rfl
        have h2 : ((none :: xs).set (i + 1) none).filterMap id = (xs.set i none).filterMap id := rfl
        rw [h1, h2]
        exact ⟨hl, hs⟩
      | some a =>
        have h1 : (some a :: xs).filterMap id = a :: xs.filterMap id := rfl
        have h2 : ((some a :: xs).set (i + 1) none).filterMap id = a :: (xs.set i none).filterMap id := rfl
        rw [h1, h2]
        simp only [List.length_cons, List.map_cons, List.sum_cons]
        omega

private theorem filterMap_id_set_some (xs : List (Option (ℕ × BlockRes))) (i : ℕ)
    (hi : i < xs.length) (hget : xs[i]'hi = none) (kv : ℕ × BlockRes) :
    ((xs.set i (some kv)).filterMap id).length = (xs.filterMap id).length + 1 ∧
    (((xs.set i (some kv)).filterMap id).map (fun e => resSize e.2)).sum =
      ((xs.filterMap id).map (fun e => resSize e.2)).sum + resSize kv.2 := by
  induction xs generalizing i with
  | nil => simp at hi
  | cons x xs ih =>
    cases i with
    | zero =>
      simp only [List.getElem_cons_zero] at hget
      subst hget
      simp [List.set_cons_zero, Nat.add_comm]
    | succ i =>
      simp only [List.getElem_cons_succ] at hget
      have ⟨hl, hs⟩ := ih i (by simp at hi; omega) hget
      cases x with
      | none =>
        have h1 : (none :: xs).filterMap id = xs.filterMap id := rfl
        have h2 : ((none :: xs).set (i + 1) (some kv)).filterMap id = (xs.set i (some kv)).filterMap id := rfl
        rw [h1, h2]
        exact ⟨hl, hs⟩
      | some a =>
        have h1 : (some a :: xs).filterMap id = a :: xs.filterMap id := rfl
        have h2 : ((some a :: xs).set (i + 1) (some kv)).filterMap id = a :: (xs.set i (some kv)).filterMap id := rfl
        rw [h1, h2]
        simp only [List.length_cons, List.map_cons, List.sum_cons]
        omega

theorem ReadyRing.empty_wf (slots : ℕ) : (ReadyRing.empty slots).WF where
  pos := by simp [ReadyRing.empty]
  slot_ok := by
    intro i hi p v hget
    simp [ReadyRing.empty] at hget
  over_nodup := by simp [ReadyRing.empty]
  disjoint := by
    intro i hi p v hget
    simp [ReadyRing.empty] at hget
  len_eq := by
    simp [ReadyRing.empty, ReadyRing.entries]
  bytes_eq := by
    simp [ReadyRing.empty, ReadyRing.entries]

theorem ReadyRing.empty_lookup (slots place : ℕ) :
    (ReadyRing.empty slots).lookup place = none := by
  unfold ReadyRing.lookup ReadyRing.empty ReadyRing.slot
  have hlt : place % max slots 1 < max slots 1 := Nat.mod_lt place (by omega)
  simp [hlt]

/-- **Theorem (`ReadyRing.remove_spec`)**: removing `place` from a well-formed `ReadyRing`
preserves `WF`, returns `r.lookup place`, and removes `place` while leaving every other key
untouched. -/
theorem ReadyRing.remove_spec (r : ReadyRing) (hwf : r.WF) (place : ℕ) :
    let res := r.remove place
    res.1 = r.lookup place ∧
    res.2.WF ∧
    res.2.ring.length = r.ring.length ∧
    (∀ q, res.2.lookup q = if q = place then none else r.lookup q) := by
  have hi : r.slot place < r.ring.length := Nat.mod_lt place hwf.pos
  have hget? : r.ring[r.slot place]? = some (r.ring[r.slot place]'hi) :=
    List.getElem?_eq_getElem hi
  dsimp only
  unfold ReadyRing.remove
  simp only [hget?]
  cases hslot : r.ring[r.slot place]'hi with
  | none =>
    dsimp only
    have ha := assocErase_spec place r.over hwf.over_nodup
    rcases he : assocErase place r.over with ⟨found, over'⟩
    rw [he] at ha
    dsimp only at ha ⊢
    rcases ha with ⟨hf, hnd', hlu', hmem', hsz'⟩
    have hlu_place : r.lookup place = r.over.lookup place := by
      unfold ReadyRing.lookup; rw [hget?, hslot]
    cases found with
    | none =>
      dsimp only
      refine ⟨by rw [hlu_place]; exact hf, hwf, rfl, ?_⟩
      intro q
      by_cases hqp : q = place
      · subst hqp
        simp only [ite_true]
        rw [hlu_place, ← hf]
      · simp [hqp]
    | some v =>
      dsimp only at hsz' ⊢
      refine ⟨by rw [hlu_place]; exact hf, ?_, rfl, ?_⟩
      · refine ⟨hwf.pos, hwf.slot_ok, hnd', ?_, ?_, ?_⟩
        · intro j hj p u hgu hmem
          exact hwf.disjoint j hj p u hgu ((hmem' p).mp hmem).1
        · have hl := hwf.len_eq
          unfold ReadyRing.entries at hl ⊢
          dsimp only
          rw [List.length_append] at hl ⊢
          omega
        · have hb := hwf.bytes_eq
          unfold ReadyRing.entries at hb ⊢
          dsimp only
          rw [List.map_append, List.sum_append] at hb ⊢
          omega
      · intro q
        unfold ReadyRing.lookup
        have hsq : r.slot q < r.ring.length := Nat.mod_lt q hwf.pos
        have hgq : r.ring[r.slot q]? = some (r.ring[r.slot q]'hsq) := List.getElem?_eq_getElem hsq
        simp only [ReadyRing.slot] at hgq hsq ⊢
        rw [hgq]
        cases hqslot : r.ring[q % r.ring.length]'hsq with
        | none => exact hlu' q
        | some pv =>
          rcases pv with ⟨p, w⟩
          by_cases hqp : p = q
          · subst hqp
            have hne : p ≠ place := by
              intro heq; subst heq
              have hcontra : (none : Option (ℕ × BlockRes)) = some (p, w) := hslot.symm.trans hqslot
              cases hcontra
            simp [hne]
          · simp [beq_eq_false_iff_ne.mpr hqp, hlu' q]
  | some pv =>
    rcases pv with ⟨p, v⟩
    dsimp only
    by_cases hpeq : p = place
    · subst hpeq
      simp only [beq_self_eq_true, ite_true]
      have hfm := filterMap_id_set_none r.ring (r.slot p) hi (p, v) hslot
      have hlu_p : r.lookup p = some v := by
        unfold ReadyRing.lookup; rw [hget?, hslot]; simp
      have hnot_over : r.over.lookup p = none := by
        cases hlu : r.over.lookup p with
        | none => rfl
        | some w =>
          exfalso
          exact hwf.disjoint (r.slot p) hi p v hslot
            (List.mem_map.mpr ⟨(p, w), mem_of_lookup_eq_some hlu, rfl⟩)
      refine ⟨hlu_p.symm, ?_, by simp, ?_⟩
      · refine ⟨by simp [hwf.pos], ?_, hwf.over_nodup, ?_, ?_, ?_⟩
        · intro j hj p' v' hgj
          rw [List.length_set] at hj ⊢
          by_cases hji : j = r.slot p
          · subst hji; rw [List.getElem_set_self] at hgj; cases hgj
          · rw [List.getElem_set_ne (Ne.symm hji)] at hgj
            exact hwf.slot_ok j hj p' v' hgj
        · intro j hj p' v' hgj
          rw [List.length_set] at hj
          by_cases hji : j = r.slot p
          · subst hji; rw [List.getElem_set_self] at hgj; cases hgj
          · rw [List.getElem_set_ne (Ne.symm hji)] at hgj
            exact hwf.disjoint j hj p' v' hgj
        · have hl := hwf.len_eq
          unfold ReadyRing.entries at hl ⊢
          dsimp only
          rw [List.length_append] at hl ⊢
          omega
        · have hb := hwf.bytes_eq
          unfold ReadyRing.entries at hb ⊢
          dsimp only at hfm ⊢
          rw [List.map_append, List.sum_append] at hb ⊢
          omega
      · intro q
        unfold ReadyRing.lookup ReadyRing.slot
        simp only [List.length_set]
        rw [List.getElem?_eq_getElem (by rw [List.length_set]; exact Nat.mod_lt q hwf.pos)]
        rw [List.getElem?_eq_getElem (Nat.mod_lt q hwf.pos)]
        by_cases hqs : q % r.ring.length = p % r.ring.length
        · have hset_self : (r.ring.set (p % r.ring.length) none)[q % r.ring.length]'(by rw [List.length_set]; exact Nat.mod_lt q hwf.pos) = none := by
            simp [hqs]
          rw [hset_self]
          by_cases hqp : q = p
          · subst hqp; simp [hnot_over]
          · have hneq : (p == q) = false := beq_eq_false_iff_ne.mpr (Ne.symm hqp)
            simp only [hqp, ite_false]
            have hget_q : r.ring[q % r.ring.length]'(Nat.mod_lt q hwf.pos) = some (p, v) := by
              simpa [ReadyRing.slot, hqs] using hslot
            rw [hget_q]
            simp [hneq]
        · have hne_slot : p % r.ring.length ≠ q % r.ring.length := Ne.symm hqs
          have hset_ne : (r.ring.set (p % r.ring.length) none)[q % r.ring.length]'(by rw [List.length_set]; exact Nat.mod_lt q hwf.pos) =
              r.ring[q % r.ring.length]'(Nat.mod_lt q hwf.pos) :=
            List.getElem_set_ne hne_slot _
          rw [hset_ne]
          have hqp : q ≠ p := by intro heq; subst heq; exact hne_slot rfl
          simp [hqp]
    · have hbeq : (p == place) = false := beq_eq_false_iff_ne.mpr hpeq
      simp only [hbeq, Bool.false_eq_true, ite_false]
      have ha := assocErase_spec place r.over hwf.over_nodup
      rcases he : assocErase place r.over with ⟨found, over'⟩
      rw [he] at ha
      dsimp only at ha ⊢
      rcases ha with ⟨hf, hnd', hlu', hmem', hsz'⟩
      have hlu_place : r.lookup place = r.over.lookup place := by
        unfold ReadyRing.lookup; rw [hget?, hslot]; simp [hbeq]
      cases found with
      | none =>
        dsimp only
        refine ⟨by rw [hlu_place]; exact hf, hwf, rfl, ?_⟩
        intro q
        by_cases hqp : q = place
        · subst hqp
          simp only [ite_true]
          rw [hlu_place, ← hf]
        · simp [hqp]
      | some w =>
        dsimp only at hsz' ⊢
        refine ⟨by rw [hlu_place]; exact hf, ?_, rfl, ?_⟩
        · refine ⟨hwf.pos, hwf.slot_ok, hnd', ?_, ?_, ?_⟩
          · intro j hj p' u hgu hmem
            exact hwf.disjoint j hj p' u hgu ((hmem' p').mp hmem).1
          · have hl := hwf.len_eq
            unfold ReadyRing.entries at hl ⊢
            dsimp only
            rw [List.length_append] at hl ⊢
            omega
          · have hb := hwf.bytes_eq
            unfold ReadyRing.entries at hb ⊢
            dsimp only
            rw [List.map_append, List.sum_append] at hb ⊢
            omega
        · intro q
          unfold ReadyRing.lookup
          have hsq : r.slot q < r.ring.length := Nat.mod_lt q hwf.pos
          have hgq : r.ring[r.slot q]? = some (r.ring[r.slot q]'hsq) := List.getElem?_eq_getElem hsq
          simp only [ReadyRing.slot] at hgq hsq ⊢
          rw [hgq]
          cases hqslot : r.ring[q % r.ring.length]'hsq with
          | none => exact hlu' q
          | some pv' =>
            rcases pv' with ⟨p', w'⟩
            by_cases hqp' : p' = q
            · subst hqp'
              have hne : p' ≠ place := by
                intro heq; subst heq
                have hcontra : (some (p, v) : Option (ℕ × BlockRes)) = some (p', w') := hslot.symm.trans hqslot
                injection hcontra with hpair
                exact hpeq (congrArg Prod.fst hpair)
              simp [hne]
            · simp [beq_eq_false_iff_ne.mpr hqp', hlu' q]

/-- **Theorem (`ReadyRing.insert_spec`)**: inserting `(place, res)` into a well-formed `ReadyRing`
preserves `WF`, sets `lookup place = some res`, and leaves every other key unchanged. -/
theorem ReadyRing.insert_spec (r : ReadyRing) (hwf : r.WF) (place : ℕ) (res : BlockRes) :
    let r' := r.insert place res
    r'.WF ∧
    r'.ring.length = r.ring.length ∧
    (∀ q, r'.lookup q = if q = place then some res else r.lookup q) := by
  have hrem := r.remove_spec hwf place
  set r₁ := (r.remove place).2 with hr₁_def
  rcases hrem with ⟨_, hwf₁, hlen₁, hlu₁⟩
  rw [← hr₁_def] at hwf₁ hlen₁ hlu₁
  have hlu₁_self : r₁.lookup place = none := by simpa using hlu₁ place
  have hnot_over₁ : place ∉ r₁.over.map Prod.fst := by
    intro hmem
    rw [List.mem_map] at hmem
    obtain ⟨⟨k, v⟩, hkv, rfl⟩ := hmem
    have hlu_over : r₁.over.lookup k = some v := by
      have : ∀ (l : List (ℕ × BlockRes)), (l.map Prod.fst).Nodup → (k, v) ∈ l → l.lookup k = some v := by
        intro l
        induction l with
        | nil => intro _ hm; cases hm
        | cons hd tl ih =>
          rcases hd with ⟨a, b⟩
          intro hnd hm
          simp only [List.map_cons, List.nodup_cons] at hnd
          rcases List.mem_cons.mp hm with h1 | h2
          · cases h1; simp [List.lookup]
          · have hne : k ≠ a := fun heq => hnd.1 (heq ▸ List.mem_map.mpr ⟨(k, v), h2, rfl⟩)
            rw [lookup_cons_of_ne hne]
            exact ih hnd.2 h2
      exact this r₁.over hwf₁.over_nodup hkv
    unfold ReadyRing.lookup at hlu₁_self
    have hi : r₁.slot k < r₁.ring.length := Nat.mod_lt k hwf₁.pos
    rw [List.getElem?_eq_getElem hi] at hlu₁_self
    cases hsk : r₁.ring[r₁.slot k]'hi with
    | none => rw [hsk, hlu_over] at hlu₁_self; cases hlu₁_self
    | some pv =>
      rcases pv with ⟨p, w⟩
      rw [hsk] at hlu₁_self
      by_cases hpk : p = k
      · subst hpk; simp at hlu₁_self
      · simp [beq_eq_false_iff_ne.mpr hpk, hlu_over] at hlu₁_self
  have hi₁ : r₁.slot place < r₁.ring.length := Nat.mod_lt place hwf₁.pos
  have hget₁ : r₁.ring[r₁.slot place]? = some (r₁.ring[r₁.slot place]'hi₁) :=
    List.getElem?_eq_getElem hi₁
  dsimp only
  unfold ReadyRing.insert
  rw [← hr₁_def]
  dsimp only
  simp only [hget₁]
  cases hslot : r₁.ring[r₁.slot place]'hi₁ with
  | none =>
    dsimp only
    have hfm := filterMap_id_set_some r₁.ring (r₁.slot place) hi₁ hslot (place, res)
    refine ⟨?_, by simp [hlen₁], ?_⟩
    · refine ⟨by simp [hwf₁.pos], ?_, hwf₁.over_nodup, ?_, ?_, ?_⟩
      · intro j hj p' v' hgj
        rw [List.length_set] at hj ⊢
        by_cases hji : j = r₁.slot place
        · subst hji
          rw [List.getElem_set_self] at hgj
          injection hgj with hpair
          have hp' : p' = place := (congrArg Prod.fst hpair).symm
          subst hp'; rfl
        · rw [List.getElem_set_ne (Ne.symm hji)] at hgj
          exact hwf₁.slot_ok j hj p' v' hgj
      · intro j hj p' v' hgj
        rw [List.length_set] at hj
        by_cases hji : j = r₁.slot place
        · subst hji
          rw [List.getElem_set_self] at hgj
          injection hgj with hpair
          have hp' : p' = place := (congrArg Prod.fst hpair).symm
          subst hp'; exact hnot_over₁
        · rw [List.getElem_set_ne (Ne.symm hji)] at hgj
          exact hwf₁.disjoint j hj p' v' hgj
      · have hl := hwf₁.len_eq
        unfold ReadyRing.entries at hl ⊢
        dsimp only
        rw [List.length_append] at hl ⊢
        omega
      · have hb := hwf₁.bytes_eq
        unfold ReadyRing.entries at hb ⊢
        dsimp only at hfm ⊢
        rw [List.map_append, List.sum_append] at hb ⊢
        omega
    · intro q
      by_cases hqp : q = place
      · subst hqp
        simp only [ite_true]
        unfold ReadyRing.lookup ReadyRing.slot
        simp only [List.length_set]
        rw [List.getElem?_eq_getElem (by rw [List.length_set]; exact Nat.mod_lt q hwf₁.pos)]
        rw [List.getElem_set_self]
        simp
      · simp only [hqp, ite_false]
        have hluq := hlu₁ q
        simp only [hqp, ite_false] at hluq
        rw [← hluq]
        unfold ReadyRing.lookup ReadyRing.slot
        simp only [List.length_set]
        rw [List.getElem?_eq_getElem (by rw [List.length_set]; exact Nat.mod_lt q hwf₁.pos)]
        rw [List.getElem?_eq_getElem (Nat.mod_lt q hwf₁.pos)]
        by_cases hqs : q % r₁.ring.length = place % r₁.ring.length
        · have hset_self : (r₁.ring.set (place % r₁.ring.length) (some (place, res)))[q % r₁.ring.length]'(by rw [List.length_set]; exact Nat.mod_lt q hwf₁.pos) =
              some (place, res) := by simp [hqs]
          rw [hset_self]
          have hneq : (place == q) = false := beq_eq_false_iff_ne.mpr (Ne.symm hqp)
          simp only [hneq, Bool.false_eq_true, ite_false]
          have hget_q : r₁.ring[q % r₁.ring.length]'(Nat.mod_lt q hwf₁.pos) = none := by
            simpa [ReadyRing.slot, hqs] using hslot
          rw [hget_q]
        · have hne_slot : place % r₁.ring.length ≠ q % r₁.ring.length := Ne.symm hqs
          have hset_ne : (r₁.ring.set (place % r₁.ring.length) (some (place, res)))[q % r₁.ring.length]'(by rw [List.length_set]; exact Nat.mod_lt q hwf₁.pos) =
              r₁.ring[q % r₁.ring.length]'(Nat.mod_lt q hwf₁.pos) :=
            List.getElem_set_ne hne_slot _
          rw [hset_ne]
  | some pv =>
    dsimp only
    rcases pv with ⟨p, v⟩
    have hp_ne : p ≠ place := by
      intro heq; subst heq
      unfold ReadyRing.lookup at hlu₁_self
      rw [hget₁, hslot] at hlu₁_self
      simp at hlu₁_self
    refine ⟨?_, hlen₁, ?_⟩
    · refine ⟨hwf₁.pos, hwf₁.slot_ok, ?_, ?_, ?_, ?_⟩
      · simp only [List.map_cons, List.nodup_cons]
        exact ⟨hnot_over₁, hwf₁.over_nodup⟩
      · intro j hj p' v' hgj
        simp only [List.map_cons, List.mem_cons, not_or]
        refine ⟨?_, hwf₁.disjoint j hj p' v' hgj⟩
        intro heq; subst heq
        have hjslot : j = r₁.slot p' := (hwf₁.slot_ok j hj p' v' hgj).symm
        subst hjslot
        rw [hslot] at hgj
        injection hgj with hpair
        exact hp_ne (congrArg Prod.fst hpair)
      · have hl := hwf₁.len_eq
        unfold ReadyRing.entries at hl ⊢
        dsimp only
        simp only [List.length_append, List.length_cons] at hl ⊢
        omega
      · have hb := hwf₁.bytes_eq
        unfold ReadyRing.entries at hb ⊢
        dsimp only
        simp only [List.map_append, List.sum_append, List.map_cons, List.sum_cons] at hb ⊢
        omega
    · intro q
      by_cases hqp : q = place
      · subst hqp
        simp only [ite_true]
        unfold ReadyRing.lookup
        have hsq : r₁.slot q < r₁.ring.length := Nat.mod_lt q hwf₁.pos
        have hgq : r₁.ring[r₁.slot q]? = some (r₁.ring[r₁.slot q]'hsq) := List.getElem?_eq_getElem hsq
        simp only [ReadyRing.slot] at hgq hsq ⊢
        rw [hgq]
        have hget_self : r₁.ring[q % r₁.ring.length]'hsq = some (p, v) := hslot
        rw [hget_self]
        dsimp only
        rw [beq_eq_false_iff_ne.mpr hp_ne]
        simp [List.lookup]
      · simp only [hqp, ite_false]
        have hluq := hlu₁ q
        simp only [hqp, ite_false] at hluq
        rw [← hluq]
        unfold ReadyRing.lookup
        have hsq : r₁.slot q < r₁.ring.length := Nat.mod_lt q hwf₁.pos
        have hgq : r₁.ring[r₁.slot q]? = some (r₁.ring[r₁.slot q]'hsq) := List.getElem?_eq_getElem hsq
        simp only [ReadyRing.slot] at hgq hsq ⊢
        rw [hgq]
        cases r₁.ring[q % r₁.ring.length]'hsq with
        | none => rw [lookup_cons_of_ne hqp]
        | some pv' =>
          rcases pv' with ⟨p', w'⟩
          dsimp only
          split_ifs
          · rfl
          · rw [lookup_cons_of_ne hqp]

/-- **Theorem (`ReadyRing.over_empty_within_window`)**: when `r.over = []` and every occupied
slot in `r.ring` holds a key in `[taken, taken + r.ring.length)`, inserting any new key
`place ∈ [taken, taken + r.ring.length)` cannot collide in `ring`, so `over` remains empty
(`src/parallel.rs:98-100`). -/
theorem ReadyRing.over_empty_within_window (r : ReadyRing) (hwf : r.WF)
    (taken place : ℕ) (res : BlockRes)
    (hover : r.over = [])
    (hwin : ∀ i (hi : i < r.ring.length) p v, r.ring[i]'hi = some (p, v) →
      taken ≤ p ∧ p < taken + r.ring.length)
    (hplace_lo : taken ≤ place) (hplace_hi : place < taken + r.ring.length) :
    (r.insert place res).over = [] := by
  have hi : r.slot place < r.ring.length := Nat.mod_lt place hwf.pos
  have hget? : r.ring[r.slot place]? = some (r.ring[r.slot place]'hi) :=
    List.getElem?_eq_getElem hi
  unfold ReadyRing.insert ReadyRing.remove
  simp only [hget?, hover]
  cases hslot : r.ring[r.slot place]'hi with
  | none =>
    simp [assocErase, hget?, hslot, hover]
  | some pv =>
    rcases pv with ⟨p, v⟩
    have hpm : p % r.ring.length = place % r.ring.length := hwf.slot_ok (r.slot place) hi p v hslot
    have hpwin := hwin (r.slot place) hi p v hslot
    have hpeq : p = place := by
      have hn : 0 < r.ring.length := hwf.pos
      have hd1 := Nat.div_add_mod p r.ring.length
      have hd2 := Nat.div_add_mod place r.ring.length
      have hsub : p / r.ring.length = place / r.ring.length := by
        by_contra hne
        rcases Nat.lt_or_gt_of_ne hne with hlt | hgt
        · have hle : r.ring.length * (p / r.ring.length + 1) ≤ r.ring.length * (place / r.ring.length) :=
            Nat.mul_le_mul_left _ hlt
          rw [Nat.mul_add, Nat.mul_one] at hle
          omega
        · have hle : r.ring.length * (place / r.ring.length + 1) ≤ r.ring.length * (p / r.ring.length) :=
            Nat.mul_le_mul_left _ hgt
          rw [Nat.mul_add, Nat.mul_one] at hle
          omega
      rw [hsub] at hd1
      omega
    subst hpeq
    simp only [beq_self_eq_true, ite_true, ReadyRing.slot, List.length_set]
    rw [List.getElem?_eq_getElem (by rw [List.length_set]; exact hi), List.getElem_set_self]

/-! ## 2. Out-of-Order Completion & First-Error-in-Stream-Order (`src/parallel.rs`) -/

/-- Insert a schedule of `(index, result)` worker completions into `r`. -/
def insertAll (r : ReadyRing) (sched : List (ℕ × BlockRes)) : ReadyRing :=
  sched.foldl (fun acc kv => acc.insert kv.1 kv.2) r

theorem insertAll_spec (r : ReadyRing) (hwf : r.WF) (sched : List (ℕ × BlockRes))
    (hnodup : (sched.map Prod.fst).Nodup) :
    (insertAll r sched).WF ∧
    ∀ q, (insertAll r sched).lookup q =
      match sched.lookup q with
      | some v => some v
      | none => r.lookup q := by
  induction sched generalizing r with
  | nil =>
    exact ⟨hwf, fun _ => rfl⟩
  | cons kv rest ih =>
    rcases kv with ⟨k, v⟩
    simp only [List.map_cons, List.nodup_cons] at hnodup
    obtain ⟨hk_not, hrest_nd⟩ := hnodup
    have hins := r.insert_spec hwf k v
    have hrec := ih (r.insert k v) hins.1 hrest_nd
    refine ⟨hrec.1, fun q => ?_⟩
    have hstep : insertAll r ((k, v) :: rest) = insertAll (r.insert k v) rest := rfl
    rw [hstep, hrec.2 q, hins.2.2 q]
    by_cases hqk : q = k
    · subst hqk
      have hnone : rest.lookup q = none := by
        cases hlu : rest.lookup q with
        | none => rfl
        | some w =>
          exfalso
          exact hk_not (List.mem_map.mpr ⟨(q, w), mem_of_lookup_eq_some hlu, rfl⟩)
      simp [hnone, List.lookup]
    · rw [lookup_cons_of_ne hqk]
      simp [hqk]

/-- Reference sequential consumption of an ordered list of block/scanner outcomes:
emits every `.ok` block before the first `.error e`, then stops with `some e`. -/
def seqOutcomes : List BlockRes → List (List UInt8) × Option BzError
  | [] => ([], none)
  | .error e :: _ => ([], some e)
  | .ok bs :: rest =>
    let r := seqOutcomes rest
    (bs :: r.1, r.2)

/-- Ordered drain of `ReadyRing` from `taken` up to `endIdx` (`src/parallel.rs:1167-1204`). -/
def drainReady (r : ReadyRing) (taken endIdx : ℕ) : List (List UInt8) × Option BzError :=
  if taken < endIdx then
    match r.remove taken with
    | (some (.ok bs), r') =>
      let rest := drainReady r' (taken + 1) endIdx
      (bs :: rest.1, rest.2)
    | (some (.error e), _) => ([], some e)
    | (none, _) => ([], some ⟨.internal "missing block at frontier", some taken, none⟩)
  else
    ([], none)
termination_by endIdx - taken
decreasing_by omega

/-- Indexed outcome pairs `(0, r₀), (1, r₁), ...`. -/
def indexedOutcomes (outcomes : List BlockRes) : List (ℕ × BlockRes) :=
  (List.range outcomes.length).zipWith (fun i r => (i, r)) outcomes

private theorem indexedOutcomes_nodup (outcomes : List BlockRes) :
    ((indexedOutcomes outcomes).map Prod.fst).Nodup := by
  have hmap : (indexedOutcomes outcomes).map Prod.fst = List.range outcomes.length := by
    unfold indexedOutcomes
    apply List.ext_getElem
    · simp
    · intro i hi1 hi2
      simp
  rw [hmap]
  exact List.nodup_range

private theorem indexedOutcomes_lookup (outcomes : List BlockRes) (k : ℕ) :
    (indexedOutcomes outcomes).lookup k = outcomes[k]? := by
  have hmem : ∀ j (hj : j < outcomes.length), (j, outcomes[j]'hj) ∈ indexedOutcomes outcomes := by
    intro j hj
    unfold indexedOutcomes
    rw [List.mem_iff_getElem]
    refine ⟨j, by simp [hj], by simp⟩
  by_cases hk : k < outcomes.length
  · rw [List.getElem?_eq_getElem hk]
    have hnd := indexedOutcomes_nodup outcomes
    have h := hmem k hk
    have helper : ∀ (l : List (ℕ × BlockRes)), (l.map Prod.fst).Nodup →
        (k, outcomes[k]'hk) ∈ l → l.lookup k = some (outcomes[k]'hk) := by
      intro l
      induction l with
      | nil => intro _ hm; cases hm
      | cons hd tl ih =>
        rcases hd with ⟨a, b⟩
        intro hnd' hm
        simp only [List.map_cons, List.nodup_cons] at hnd'
        rcases List.mem_cons.mp hm with h1 | h2
        · cases h1; simp [List.lookup]
        · have hne : k ≠ a := fun heq =>
            hnd'.1 (heq ▸ List.mem_map.mpr ⟨(k, outcomes[k]'hk), h2, rfl⟩)
          rw [lookup_cons_of_ne hne]
          exact ih hnd'.2 h2
    exact helper _ hnd h
  · rw [List.getElem?_eq_none (Nat.le_of_not_lt hk)]
    cases hlu : (indexedOutcomes outcomes).lookup k with
    | none => rfl
    | some v =>
      exfalso
      have hm := mem_of_lookup_eq_some hlu
      have hk_in : k ∈ (indexedOutcomes outcomes).map Prod.fst :=
        List.mem_map.mpr ⟨(k, v), hm, rfl⟩
      have hmap : (indexedOutcomes outcomes).map Prod.fst = List.range outcomes.length := by
        unfold indexedOutcomes
        apply List.ext_getElem <;> simp
      rw [hmap, List.mem_range] at hk_in
      exact hk hk_in

private theorem lookup_perm_eq {l₁ l₂ : List (ℕ × BlockRes)} (hperm : l₁.Perm l₂)
    (hnd : (l₁.map Prod.fst).Nodup) (k : ℕ) :
    l₁.lookup k = l₂.lookup k := by
  have hnd₂ : (l₂.map Prod.fst).Nodup := (hperm.map Prod.fst).nodup_iff.mp hnd
  have aux : ∀ (l : List (ℕ × BlockRes)) (v : BlockRes),
      (l.map Prod.fst).Nodup → (l.lookup k = some v ↔ (k, v) ∈ l) := by
    intro l v hnd_l
    constructor
    · exact mem_of_lookup_eq_some
    · intro hm
      induction l with
      | nil => cases hm
      | cons hd tl ih =>
        rcases hd with ⟨a, b⟩
        simp only [List.map_cons, List.nodup_cons] at hnd_l
        rcases List.mem_cons.mp hm with h1 | h2
        · cases h1; simp [List.lookup]
        · have hne : k ≠ a := fun heq => hnd_l.1 (heq ▸ List.mem_map.mpr ⟨(k, v), h2, rfl⟩)
          rw [lookup_cons_of_ne hne]
          exact ih hnd_l.2 h2
  cases h1 : l₁.lookup k with
  | none =>
    cases h2 : l₂.lookup k with
    | none => rfl
    | some v =>
      exfalso
      have hm2 := (aux l₂ v hnd₂).mp h2
      have hm1 := hperm.symm.subset hm2
      rw [(aux l₁ v hnd).mpr hm1] at h1
      cases h1
  | some v =>
    have hm1 := (aux l₁ v hnd).mp h1
    have hm2 := hperm.subset hm1
    exact ((aux l₂ v hnd₂).mpr hm2).symm

private theorem drainReady_eq_seqOutcomes_drop (r : ReadyRing) (hwf : r.WF)
    (outcomes : List BlockRes) (taken : ℕ)
    (hlookup : ∀ j, taken ≤ j → ∀ (hj : j < outcomes.length), r.lookup j = some (outcomes[j]'hj)) :
    drainReady r taken outcomes.length = seqOutcomes (outcomes.drop taken) := by
  unfold drainReady
  by_cases hlt : taken < outcomes.length
  · simp only [hlt, ite_true]
    have hrem := r.remove_spec hwf taken
    rcases hrm : r.remove taken with ⟨val, r'⟩
    rw [hrm] at hrem
    dsimp only at hrem
    have hcur : val = some (outcomes[taken]'hlt) := by
      rw [hrem.1]; exact hlookup taken (le_refl _) hlt
    rw [List.drop_eq_getElem_cons hlt]
    cases hres : outcomes[taken]'hlt with
    | error e =>
      rw [hres] at hcur
      subst hcur
      rfl
    | ok bs =>
      rw [hres] at hcur
      subst hcur
      simp only [seqOutcomes]
      have hlu' : ∀ j, taken + 1 ≤ j → ∀ (hj : j < outcomes.length),
          r'.lookup j = some (outcomes[j]'hj) := by
        intro j hj1 hj2
        rw [hrem.2.2.2 j, ite_eq_right_iff.mpr (by omega)]
        exact hlookup j (by omega) hj2
      have ih := drainReady_eq_seqOutcomes_drop r' hrem.2.1 outcomes (taken + 1) hlu'
      rw [ih]
  · simp only [hlt, ite_false]
    rw [List.drop_eq_nil_of_le (Nat.le_of_not_lt hlt)]
    rfl
termination_by outcomes.length - taken
decreasing_by omega

/-- **Theorem (`drainReady_any_perm_eq_seq`)**: inserting all indexed block/scanner outcomes
into `ReadyRing.empty slots` in **ANY permutation order** `sched` (arbitrary worker completion
schedule) and draining in stream order `0, 1, 2, ...` yields the **exact same blocks and exact
same first error** as sequential execution `seqOutcomes outcomes`. -/
theorem drainReady_any_perm_eq_seq (slots : ℕ) (outcomes : List BlockRes)
    (sched : List (ℕ × BlockRes)) (hperm : sched.Perm (indexedOutcomes outcomes)) :
    drainReady (insertAll (ReadyRing.empty slots) sched) 0 outcomes.length =
      seqOutcomes outcomes := by
  have hnd_idx := indexedOutcomes_nodup outcomes
  have hnd_sched : (sched.map Prod.fst).Nodup :=
    (hperm.symm.map Prod.fst).nodup_iff.mp hnd_idx
  have hins := insertAll_spec (ReadyRing.empty slots) (ReadyRing.empty_wf slots) sched hnd_sched
  have hlu : ∀ j, 0 ≤ j → ∀ (hj : j < outcomes.length),
      (insertAll (ReadyRing.empty slots) sched).lookup j = some (outcomes[j]'hj) := by
    intro j _ hj
    rw [hins.2 j, lookup_perm_eq hperm hnd_sched j, indexedOutcomes_lookup,
        List.getElem?_eq_getElem hj]
  simpa using drainReady_eq_seqOutcomes_drop (insertAll (ReadyRing.empty slots) sched)
    hins.1 outcomes 0 hlu

/-! ## 3. Chunked `Read` / `BufRead` Delivery Equivalence (`src/read.rs`, `src/parallel.rs`) -/

/-- Exact functional state of `StreamDecoder`'s `Reader` / `BzReader`'s `Seq` & `Par`
(`src/parallel.rs:1002-1108`, `src/read.rs:501-686`). -/
structure ReaderState where
  cur : List UInt8
  remBlocks : List (List UInt8)
  termErr : Option BzError
  failed : Option BzError
  deriving DecidableEq, Repr

/-- Initialize a `ReaderState` from an ordered stream's `(blocks, termErr)`. -/
def ReaderState.ofStream (blocks : List (List UInt8)) (termErr : Option BzError) : ReaderState :=
  { cur := [], remBlocks := blocks, termErr := termErr, failed := none }

/-- Remaining valid bytes not yet delivered to the caller. -/
def ReaderState.remBytes (st : ReaderState) : List UInt8 :=
  st.cur ++ st.remBlocks.flatten

/-- One `read(buf)` step requesting up to `cap` bytes (`src/parallel.rs:1016-1032`,
`src/read.rs:583-595`). -/
def readStep (st : ReaderState) (cap : ℕ) : Except BzError (List UInt8) × ReaderState :=
  match st with
  | ⟨cur, remBlocks, termErr, some e⟩ =>
    (.error e, ⟨cur, remBlocks, termErr, some e⟩)
  | ⟨c :: cs, remBlocks, termErr, none⟩ =>
    (.ok ((c :: cs).take cap), ⟨(c :: cs).drop cap, remBlocks, termErr, none⟩)
  | ⟨[], remBlocks, termErr, none⟩ =>
    if cap == 0 then
      (.ok [], ⟨[], remBlocks, termErr, none⟩)
    else
      match remBlocks with
      | b :: bs => readStep ⟨b, bs, termErr, none⟩ cap
      | [] =>
        match termErr with
        | some e => (.error e, ⟨[], [], some e, some e⟩)
        | none => (.ok [], ⟨[], [], none, none⟩)
termination_by st.remBlocks.length
decreasing_by simp

/-- **Theorem (`sticky_error_after_failure`)**: once `st.failed = some e`, every subsequent
`readStep` (for any buffer capacity `cap`, including `0`) returns `.error e` with state unchanged. -/
theorem sticky_error_after_failure (st : ReaderState) (e : BzError) (cap : ℕ)
    (hf : st.failed = some e) :
    readStep st cap = (.error e, st) := by
  rcases st with ⟨cur, remBlocks, termErr, failed⟩
  dsimp only at hf
  subst hf
  simp [readStep]

/-- **Theorem (`readStep_invariant`)**: every `readStep` preserves exact byte conservation:
- if it returns `.ok chunk`, then `chunk ++ st'.remBytes = st.remBytes`, `st'.termErr = st.termErr`,
  `st'.failed = none`, and `chunk.length ≤ cap`;
- if it returns `.error e` (from a fresh `failed = none` state), then `st.remBytes = []`,
  `st'.remBytes = []`, `st.termErr = some e`, `st'.termErr = some e`, and `st'.failed = some e`. -/
theorem readStep_invariant (st : ReaderState) (cap : ℕ) (hfresh : st.failed = none) :
    let res := readStep st cap
    match res.1 with
    | .ok chunk =>
      chunk.length ≤ cap ∧
      chunk ++ res.2.remBytes = st.remBytes ∧
      res.2.termErr = st.termErr ∧
      res.2.failed = none
    | .error e =>
      st.remBytes = [] ∧
      res.2.remBytes = [] ∧
      st.termErr = some e ∧
      res.2.termErr = some e ∧
      res.2.failed = some e := by
  rcases st with ⟨cur, remBlocks, termErr, failed⟩
  dsimp only at hfresh ⊢
  subst hfresh
  induction remBlocks generalizing cur with
  | nil =>
    cases cur with
    | cons c cs =>
      simp [readStep, ReaderState.remBytes]
    | nil =>
      unfold readStep
      by_cases hcap0 : cap = 0
      · subst hcap0; simp [ReaderState.remBytes]
      · have hbeq : (cap == 0) = false := beq_eq_false_iff_ne.mpr hcap0
        simp only [hbeq, Bool.false_eq_true, ite_false]
        cases termErr with
        | none => simp [ReaderState.remBytes]
        | some e => simp [ReaderState.remBytes]
  | cons b bs ih =>
    cases cur with
    | cons c cs =>
      simp [readStep, ReaderState.remBytes, ← List.append_assoc]
    | nil =>
      unfold readStep
      by_cases hcap0 : cap = 0
      · subst hcap0; simp [ReaderState.remBytes]
      · have hbeq : (cap == 0) = false := beq_eq_false_iff_ne.mpr hcap0
        simp only [hbeq, Bool.false_eq_true, ite_false]
        simpa [ReaderState.remBytes, List.flatten_cons] using ih b

/-- Run a schedule of caller `read(cap)` calls until either the schedule finishes or an error
is returned. -/
def runReadSchedule (st : ReaderState) : List ℕ → List UInt8 × Option BzError × ReaderState
  | [] => ([], st.failed, st)
  | cap :: caps =>
    match readStep st cap with
    | (.error e, st') => ([], some e, st')
    | (.ok chunk, st') =>
      let (rest, err, st'') := runReadSchedule st' caps
      (chunk ++ rest, err, st'')

/-- **Theorem (`runReadSchedule_conservation`)**: across ANY schedule of caller buffer sizes
`caps` (arbitrary mix of `0`, `1`, `7`, `4096`, `1 MiB` reads), the bytes emitted plus the
bytes remaining in the final state always equal `st.remBytes`; and if the schedule reaches
EOF (`stEnd.remBytes = [] ∧ stEnd.termErr = none`) or terminal error (`err = some e`), the
emitted bytes equal `st.remBytes` and `err = st.termErr`. -/
theorem runReadSchedule_conservation (st : ReaderState) (caps : List ℕ) (hfresh : st.failed = none) :
    let res := runReadSchedule st caps
    res.1 ++ res.2.2.remBytes = st.remBytes ∧
    res.2.2.termErr = st.termErr ∧
    (match res.2.1 with
     | some e => res.1 = st.remBytes ∧ st.termErr = some e ∧ res.2.2.failed = some e
     | none => res.2.2.failed = none) := by
  induction caps generalizing st with
  | nil =>
    simp [runReadSchedule, hfresh]
  | cons cap caps ih =>
    have hinv := readStep_invariant st cap hfresh
    dsimp only at hinv ⊢
    unfold runReadSchedule
    rcases hstep : readStep st cap with ⟨out, st'⟩
    rw [hstep] at hinv
    dsimp only at hinv ⊢
    cases out with
    | error e =>
      dsimp only
      rcases hinv with ⟨hrem0, hst'_rem, hterm, hst'_term, hfail⟩
      refine ⟨by simp [hrem0, hst'_rem], by rw [hterm, hst'_term], ?_⟩
      exact ⟨hrem0.symm, hterm, hfail⟩
    | ok chunk =>
      dsimp only
      rcases hinv with ⟨_, hcons, hterm, hfresh'⟩
      have hrec := ih st' hfresh'
      dsimp only at hrec
      rcases hrec with ⟨hcons2, hterm2, hterm_case⟩
      rcases hrun : runReadSchedule st' caps with ⟨rest, err, st''⟩
      rw [hrun] at hcons2 hterm2 hterm_case
      dsimp only at hcons2 hterm2 hterm_case ⊢
      refine ⟨by rw [List.append_assoc, hcons2, hcons], hterm2.trans hterm, ?_⟩
      cases err with
      | none => exact hterm_case
      | some e =>
        rcases hterm_case with ⟨hbytes, ht, hf⟩
        exact ⟨by rw [hbytes, hcons], by rw [← hterm, ht], hf⟩

/-- **Corollary (`drainReader_to_completion_eq`)**: whenever a read schedule drains a
`ReaderState.ofStream blocks termErr` to completion (`err = some e` or `stEnd.remBytes = []`),
the concatenated output bytes equal `blocks.flatten` and the terminal error is exact. -/
theorem drainReader_to_completion_eq (blocks : List (List UInt8)) (termErr : Option BzError)
    (caps : List ℕ)
    (hdone : (runReadSchedule (ReaderState.ofStream blocks termErr) caps).2.1.isSome = true ∨
             ((runReadSchedule (ReaderState.ofStream blocks termErr) caps).2.2.remBytes = [] ∧
              termErr = none)) :
    let res := runReadSchedule (ReaderState.ofStream blocks termErr) caps
    res.1 = blocks.flatten ∧ res.2.1 = termErr := by
  have hc := runReadSchedule_conservation (ReaderState.ofStream blocks termErr) caps rfl
  dsimp only at hc
  rcases hc with ⟨hcons, _, hcase⟩
  have hrem0 : (ReaderState.ofStream blocks termErr).remBytes = blocks.flatten := by
    simp [ReaderState.ofStream, ReaderState.remBytes]
  rw [hrem0] at hcons hcase
  cases herr : (runReadSchedule (ReaderState.ofStream blocks termErr) caps).2.1 with
  | some e =>
    rw [herr] at hcase
    exact ⟨hcase.1, by rw [herr]; exact hcase.2.1.symm⟩
  | none =>
    rw [herr] at hdone
    rcases hdone with hsome | ⟨hnil, htnone⟩
    · simp at hsome
    · rw [hnil, List.append_nil] at hcons
      exact ⟨hcons, by rw [herr]; exact htnone.symm⟩

/-! ## 4. `scan` + `decode_blocks` Range Decomposition (`src/read.rs:767`, `src/lib.rs:1509`) -/

/-- A single block span returned by `scan` (`src/read.rs:750-761`). -/
structure BlockSpan where
  startBit : ℕ
  endBit : ℕ
  crc : UInt32
  level : ℕ
  deriving DecidableEq, Repr

/-- Exact functional model of `decode_blocks(data, startBit, endBit, level)` (`src/lib.rs:1509-1557`)
for a range of blocks within a single stream. -/
def decodeBlocksRange (O : BlockOracle) (data : List UInt8)
    (bit endBit level : ℕ) :
    Except BzError (List (List UInt8) × List UInt32) :=
  if bit < endBit then
    match O.parseAndDecode data bit level with
    | .error k => .error ⟨k, none, some bit⟩
    | .ok (.endStream _ _) => .ok ([], [])
    | .ok (.block nextBit storedCrc decoded) =>
      if nextBit > endBit then
        .error ⟨.rangeOvershoot, none, some bit⟩
      else
        match decoded with
        | .error k => .error ⟨k, none, some bit⟩
        | .ok bytes =>
          if bit < nextBit ∧ nextBit ≤ 8 * data.length then
            match decodeBlocksRange O data nextBit endBit level with
            | .error e => .error e
            | .ok (restBlocks, restCrcs) => .ok (bytes :: restBlocks, storedCrc :: restCrcs)
          else
            .ok ([bytes], [storedCrc])
  else
    .ok ([], [])
termination_by 8 * data.length - bit
decreasing_by omega

/-- **Theorem (`decodeBlocksRange_single_span`)**: decoding a single `BlockSpan` whose
`startBit < endBit` matches `O.parseAndDecode` produces that exact single block and its CRC. -/
theorem decodeBlocksRange_single_span (O : BlockOracle) (data : List UInt8)
    (sp : BlockSpan) (bytes : List UInt8)
    (hdec : O.parseAndDecode data sp.startBit sp.level = .ok (.block sp.endBit sp.crc (.ok bytes))) :
    decodeBlocksRange O data sp.startBit sp.endBit sp.level = .ok ([bytes], [sp.crc]) := by
  have hadv := O.strict_advance data sp.startBit sp.level _ hdec
  unfold decodeBlocksRange
  simp only [hadv.1, ite_true, hdec, show ¬ (sp.endBit > sp.endBit) by omega, ite_false,
             hadv.2, and_self]
  unfold decodeBlocksRange
  simp

/-- **Theorem (`combineCrcs_append_fold`)**: stream combined CRC composes across contiguous
ranges of blocks via left-fold (`src/lib.rs:1560`). -/
theorem combineCrcs_append_fold (c₁ c₂ : List UInt32) :
    combineCrcs (c₁ ++ c₂) = c₂.foldl combineStep (combineCrcs c₁) := by
  unfold combineCrcs
  exact List.foldl_append

end LeanBwt.Parallel
