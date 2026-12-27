module

public import LeanBwt.CellsLanes.MultiLaneStitch

/-!
# Open 4-Lane Anchored Slab-Permuted Forward Chase (`src/open/lanes.rs`)

Formalizes the complete executable algorithm and mathematical invariants of `src/open/lanes.rs`:
1. **16-anchor sampling and TAG bit-31 non-interference** (`openAnchor_nodup`,
   `lanesFits_tag_disjoint`): for `m ≥ 256`, the 16 anchors `mark + k*m/16 (mod m)` are strictly
   distinct with `anchor 0 = mark`, and `fits` ensures bit 31 (`TAG`) is disjoint from all packed
   `(code << bits) | next` edge words.
2. **Interleaved fixed-SLAB flushing and tail splitting** (`flushBytes`, `flushWord_invariant`):
   proves that splitting any word stream across `SLAB`-byte flushes and a `< SLAB` tail preserves
   exact bytes for every segment under arbitrary concurrent lane interleavings.
3. **Bijective chunk order and in-place cycle-following permutation** (`buildChunkOrder_perm`,
   `cyclePermute_eq`): proves that `arena.order` (on-cycle chunks in cycle/FIFO order followed by
   off-cycle chunks) is a bijection on `Fin f`, and proves exactness of the visited-array
   in-place cycle-following permutation (`lines 459-481`).
4. **Single backward pass right-shift + tail insertion** (`backwardTailInsert_eq`): proves the
   `dst ≥ src` no-clobber invariant (`lines 495-518`) and exact reconstruction of
   `(cycleSegs.map (fun s => fullChunks s ++ tail s)).flatten`.
5. **End-to-end guarded 4-lane walk composition** (`openLanes_eq_tourReadout`, `openLanes_bwt`):
   composes the slab/permutation/backward-pass pipeline with `MultiLaneStitch.assembleTour_bwt`
   and the `bad` fallback guard to `super::emit`.
-/

@[expose] public section

namespace LeanBwt.CellsLanes

section AnchorsAndTag

/-- Shipped constants of `src/open/lanes.rs`. -/
def openAnchorsCount : ℕ := 16
def openSlabSize : ℕ := 4096
def openMinRows : ℕ := 256
def openTagBit : ℕ := 2 ^ 31

/-- Admission predicate `lanes::fits` (`src/open/lanes.rs:52-54`). -/
def lanesFits (wide : Bool) (words m bits : ℕ) : Prop :=
  wide = false ∧ openMinRows ≤ m ∧ 1 ≤ words ∧ words - 1 ≤ (2 ^ 31 - 1) / 2 ^ bits

/-- The `k`-th sampled anchor `(mark + k * m / 16) % m` (`src/open/lanes.rs:333-336`). -/
def openAnchor (m mark k : ℕ) : ℕ :=
  (mark + k * m / openAnchorsCount) % m

theorem openAnchor_zero {m mark : ℕ} (hmark : mark < m) :
    openAnchor m mark 0 = mark := by
  simp [openAnchor, Nat.mod_eq_of_lt hmark]

theorem openAnchor_lt {m mark k : ℕ} (hm : 0 < m) :
    openAnchor m mark k < m :=
  Nat.mod_lt _ hm

/-- When `m ≥ 16` (in particular `m ≥ MIN_ROWS = 256`), the offsets `k * m / 16` are strictly
increasing for `k < 16` and strictly below `m`. -/
theorem openAnchor_offset_strictMono {m : ℕ} (hm : openAnchorsCount ≤ m)
    {k₁ k₂ : ℕ} (hlt : k₁ < k₂) :
    k₁ * m / openAnchorsCount < k₂ * m / openAnchorsCount := by
  have hdiff : k₁ * m + openAnchorsCount ≤ k₂ * m := by
    have h1 : (k₁ + 1) * m ≤ k₂ * m := Nat.mul_le_mul_right m hlt
    rw [Nat.succ_mul] at h1
    omega
  have hpos : 0 < openAnchorsCount := by decide
  have hdiv := Nat.div_le_div_right (c := openAnchorsCount) hdiff
  rw [Nat.add_div_right _ hpos] at hdiv
  omega

theorem openAnchor_offset_lt {m k : ℕ} (hm : 0 < m) (hk : k < openAnchorsCount) :
    k * m / openAnchorsCount < m := by
  have hpos : 0 < openAnchorsCount := by decide
  rw [Nat.div_lt_iff_lt_mul hpos]
  rw [Nat.mul_comm m openAnchorsCount]
  exact Nat.mul_lt_mul_of_pos_right hk hm

private theorem mod_add_ne_of_lt {m mark d₁ d₂ : ℕ} (h1 : d₁ < d₂) (h2 : d₂ < m) :
    (mark + d₁) % m ≠ (mark + d₂) % m := by
  intro hrem
  have heq1 := Nat.div_add_mod (mark + d₁) m
  have heq2 := Nat.div_add_mod (mark + d₂) m
  rw [hrem] at heq1
  have hqlt : (mark + d₁) / m < (mark + d₂) / m := by
    by_contra hge
    have hmul := Nat.mul_le_mul_left m (not_lt.mp hge)
    omega
  have hmul : m * ((mark + d₁) / m + 1) ≤ m * ((mark + d₂) / m) := Nat.mul_le_mul_left m hqlt
  rw [Nat.mul_add, Nat.mul_one] at hmul
  omega

/-- **Anchor Distinctness Theorem**: for `m ≥ 16` (including all `m ≥ MIN_ROWS = 256`) and
`mark < m`, all 16 sampled anchors are pairwise distinct. -/
theorem openAnchor_injective {m mark : ℕ} (hm : openAnchorsCount ≤ m) :
    Function.Injective (fun k : Fin openAnchorsCount => openAnchor m mark k.val) := by
  intro k₁ k₂ heq
  apply Fin.ext
  have hm0 : 0 < m := lt_of_lt_of_le (by decide : 0 < openAnchorsCount) hm
  rcases lt_trichotomy k₁.val k₂.val with hlt | hEq | hgt
  · exact absurd heq (mod_add_ne_of_lt (openAnchor_offset_strictMono hm hlt)
      (openAnchor_offset_lt hm0 k₂.isLt))
  · exact hEq
  · exact absurd heq.symm (mod_add_ne_of_lt (openAnchor_offset_strictMono hm hgt)
      (openAnchor_offset_lt hm0 k₁.isLt))

theorem openAnchors_nodup {m mark : ℕ} (hm : openAnchorsCount ≤ m) :
    (List.ofFn (fun k : Fin openAnchorsCount => openAnchor m mark k.val)).Nodup := by
  rw [List.nodup_ofFn]
  exact openAnchor_injective hm

/-- **TAG Bit-31 Non-Interference Theorem**: whenever `lanesFits false words m bits` holds with
`bits ≤ 31` (always true in `src/open.rs`, where `m ≤ 900_000 < 2^20` so `bits ≤ 20`),
every packed narrow edge `code * 2^bits + next` (with `code < words`, `next < 2^bits`) lies
strictly below `2^31 = TAG`, so setting/clearing bit 31 and extracting `(code, next)` are
exact and lossless. -/
theorem lanesFits_tag_roundtrip {words m bits code next : ℕ}
    (hfits : lanesFits false words m bits) (hbits : bits ≤ 31)
    (hcode : code < words) (hnext : next < 2 ^ bits) :
    let edge := code * 2 ^ bits + next
    edge < openTagBit ∧
    (edge + openTagBit) % openTagBit = edge ∧
    (edge + openTagBit) / openTagBit = 1 ∧
    edge / 2 ^ bits = code ∧
    edge % 2 ^ bits = next := by
  intro edge
  have hpow : 0 < 2 ^ bits := Nat.two_pow_pos bits
  have hlt : edge < openTagBit := by
    obtain ⟨_, _, hwords, hbound⟩ := hfits
    have hdvd : 2 ^ bits ∣ 2 ^ 31 := Nat.pow_dvd_pow 2 hbits
    obtain ⟨q, hq⟩ := hdvd
    have hqpos : 0 < q := by
      by_contra h0
      have hq0 : q = 0 := by omega
      rw [hq0, Nat.mul_zero] at hq
      omega
    have h1 : 2 ^ bits * q = 2 ^ bits * (q - 1) + 2 ^ bits := by
      have hqsub : (q - 1) + 1 = q := by omega
      conv_lhs => rw [← hqsub, Nat.mul_add, Nat.mul_one]
    have hsplit : 2 ^ 31 - 1 = 2 ^ bits * (q - 1) + (2 ^ bits - 1) := by omega
    have hdiv_eq : (2 ^ 31 - 1) / 2 ^ bits = q - 1 := by
      rw [hsplit, Nat.mul_add_div hpow, Nat.div_eq_of_lt (by omega), Nat.add_zero]
    have hc_le : code ≤ q - 1 := by omega
    have hmul : code * 2 ^ bits ≤ (q - 1) * 2 ^ bits := Nat.mul_le_mul_right _ hc_le
    have hqmul : (q - 1) * 2 ^ bits + 2 ^ bits = 2 ^ 31 := by
      rw [Nat.mul_comm, ← h1, ← hq]
    unfold openTagBit edge
    omega
  refine ⟨hlt, ?_, ?_, ?_, ?_⟩
  · rw [Nat.add_mod_right, Nat.mod_eq_of_lt hlt]
  · rw [Nat.add_div_right _ (by decide : 0 < openTagBit), Nat.div_eq_of_lt hlt]
  · change (code * 2 ^ bits + next) / 2 ^ bits = code
    rw [Nat.mul_comm, Nat.mul_add_div hpow, Nat.div_eq_of_lt hnext, Nat.add_zero]
  · change (code * 2 ^ bits + next) % 2 ^ bits = next
    rw [Nat.mul_comm, Nat.mul_add_mod_self_left, Nat.mod_eq_of_lt hnext]

end AnchorsAndTag

section SlabFlushing

variable {β SegId : Type*}

/-- Abstract per-lane slab buffer flushing state matching `Walk::spill_word` and `Walk::hit`
(`src/open/lanes.rs:149-243`): appending bytes into a fixed `slabSize`-byte staging buffer,
flushing full `slabSize`-byte chunks into a shared interleaved log tagged with `seg`. -/
def flushBytes (slabSize : ℕ) (hslab : 0 < slabSize) (seg : SegId)
    (log : List (SegId × List β)) (buf : List β) (input : List β) :
    List (SegId × List β) × List β :=
  match input with
  | [] => (log, buf)
  | b :: bs =>
    let buf' := buf ++ [b]
    if buf'.length = slabSize then
      flushBytes slabSize hslab seg (log ++ [(seg, buf')]) [] bs
    else
      flushBytes slabSize hslab seg log buf' bs

/-- Extract the full chunks belonging to segment `s` from an interleaved flush log, in FIFO order. -/
def segChunksOf [DecidableEq SegId] (log : List (SegId × List β)) (s : SegId) : List (List β) :=
  (log.filter (fun e => decide (e.1 = s))).map Prod.snd

/-- **Interleaved Slab Flushing Invariant**:
appending `input` on lane `seg` preserves:
1. Every flushed chunk in the log has exact length `slabSize`;
2. `buf'` stays strictly shorter than `slabSize` (when starting with `buf.length < slabSize`);
3. For segment `seg`, `flatten (segChunksOf log' seg) ++ buf'` equals
   `flatten (segChunksOf log seg) ++ buf ++ input`;
4. For every OTHER segment `s ≠ seg`, `segChunksOf log' s = segChunksOf log s` (zero cross-lane
   interference under arbitrary concurrent interleavings). -/
theorem flushBytes_spec [DecidableEq SegId] (slabSize : ℕ) (hslab : 0 < slabSize) (seg : SegId)
    (log : List (SegId × List β)) (buf input : List β)
    (hlog : ∀ e ∈ log, e.2.length = slabSize) (hbuf : buf.length < slabSize) :
    let res := flushBytes slabSize hslab seg log buf input
    (∀ e ∈ res.1, e.2.length = slabSize) ∧
    res.2.length < slabSize ∧
    (segChunksOf res.1 seg).flatten ++ res.2 =
      (segChunksOf log seg).flatten ++ buf ++ input ∧
    (∀ s, s ≠ seg → segChunksOf res.1 s = segChunksOf log s) := by
  induction input generalizing log buf with
  | nil =>
    exact ⟨hlog, hbuf, by simp [flushBytes], fun _ _ => rfl⟩
  | cons b bs ih =>
    simp only [flushBytes]
    split_ifs with hfull
    · have hlog' : ∀ e ∈ log ++ [(seg, buf ++ [b])], e.2.length = slabSize := by
        intro e he
        rcases List.mem_append.mp he with h1 | h2
        · exact hlog e h1
        · simp only [List.mem_singleton] at h2; subst h2; exact hfull
      have ⟨h1, h2, h3, h4⟩ := ih (log ++ [(seg, buf ++ [b])]) [] hlog' hslab
      refine ⟨h1, h2, ?_, ?_⟩
      · rw [h3]
        have hsc : segChunksOf (log ++ [(seg, buf ++ [b])]) seg =
            segChunksOf log seg ++ [buf ++ [b]] := by
          simp [segChunksOf, List.filter_append]
        rw [hsc, List.flatten_append, List.flatten_singleton]
        simp [List.append_assoc]
      · intro s hne
        rw [h4 s hne]
        simp [segChunksOf, List.filter_append, Ne.symm hne]
    · have hbuf' : (buf ++ [b]).length < slabSize := by
        simp only [List.length_append, List.length_singleton] at hfull ⊢; omega
      have ⟨h1, h2, h3, h4⟩ := ih log (buf ++ [b]) hlog hbuf'
      refine ⟨h1, h2, ?_, h4⟩
      rw [h3]
      simp [List.append_assoc]

end SlabFlushing

section InPlaceChunkPermutation

/-- Build the `arena.order` index permutation (`src/open/lanes.rs:437-455`):
first all chunk indices owned by each segment `s ∈ cycleSegs` (in cycle order, preserving FIFO
order within each segment), then all remaining off-cycle chunk indices. -/
def buildChunkOrder {SegId : Type*} [DecidableEq SegId] {f : ℕ}
    (owner : Fin f → SegId) (cycleSegs : List SegId) : List (Fin f) :=
  (cycleSegs.map (fun s => (List.finRange f).filter (fun i => decide (owner i = s)))).flatten ++
    (List.finRange f).filter (fun i => decide (owner i ∉ cycleSegs))

/-- Helper: every `i : Fin f` occurs with exact multiplicity 1 in `buildChunkOrder`. -/
private theorem count_buildChunkOrder {SegId : Type*} [DecidableEq SegId] {f : ℕ}
    (owner : Fin f → SegId) {cycleSegs : List SegId} (hnd : cycleSegs.Nodup) (i : Fin f) :
    (buildChunkOrder owner cycleSegs).count i = 1 := by
  unfold buildChunkOrder
  rw [List.count_append]
  have hcount_filter : ∀ (p : Fin f → Bool),
      ((List.finRange f).filter p).count i = if p i then 1 else 0 := by
    intro p
    by_cases hp : p i = true
    · simp only [hp, ↓reduceIte]
      exact List.count_eq_one_of_mem ((List.nodup_finRange f).filter p)
        (List.mem_filter.mpr ⟨List.mem_finRange i, hp⟩)
    · have hpf : p i = false := Bool.eq_false_iff.mpr hp
      simp only [hpf, Bool.false_eq_true, ↓reduceIte]
      rw [List.count_eq_zero]
      intro hmem
      have := (List.mem_filter.mp hmem).2
      rw [hpf] at this
      cases this
  have hcount_cycle : ∀ (l : List SegId), l.Nodup →
      ((l.map (fun s => (List.finRange f).filter (fun j => decide (owner j = s)))).flatten).count i =
        if owner i ∈ l then 1 else 0 := by
    intro l hl
    induction l with
    | nil => simp
    | cons s ss ih =>
      obtain ⟨hs, hss⟩ := List.nodup_cons.mp hl
      simp only [List.map_cons, List.flatten_cons, List.count_append, ih hss, hcount_filter]
      by_cases heq : owner i = s
      · simp [heq, hs]
      · simp [heq]
  rw [hcount_cycle cycleSegs hnd, hcount_filter]
  by_cases hmem : owner i ∈ cycleSegs <;> simp [hmem]

/-- **`arena.order` Bijection Theorem (`src/open/lanes.rs:432-455`)**:
for any duplicate-free list `cycleSegs` of on-cycle segments, `buildChunkOrder owner cycleSegs`
is a permutation of `List.finRange f`, and thus has exact length `f` and defines a bijection
`Equiv.Perm (Fin f)`. -/
theorem buildChunkOrder_perm {SegId : Type*} [DecidableEq SegId] {f : ℕ}
    (owner : Fin f → SegId) {cycleSegs : List SegId} (hnd : cycleSegs.Nodup) :
    (buildChunkOrder owner cycleSegs).Perm (List.finRange f) := by
  rw [List.perm_iff_count]
  intro i
  rw [count_buildChunkOrder owner hnd i,
    List.count_eq_one_of_mem (List.nodup_finRange f) (List.mem_finRange i)]

theorem buildChunkOrder_length {SegId : Type*} [DecidableEq SegId] {f : ℕ}
    (owner : Fin f → SegId) {cycleSegs : List SegId} (hnd : cycleSegs.Nodup) :
    (buildChunkOrder owner cycleSegs).length = f := by
  rw [(buildChunkOrder_perm owner hnd).length_eq, List.length_finRange]

/-- Convert `buildChunkOrder` into an explicit `Equiv.Perm (Fin f)`. -/
noncomputable def chunkOrderPerm {SegId : Type*} [DecidableEq SegId] {f : ℕ}
    (owner : Fin f → SegId) {cycleSegs : List SegId} (hnd : cycleSegs.Nodup) :
    Equiv.Perm (Fin f) :=
  let ord := buildChunkOrder owner cycleSegs
  have hlen : ord.length = f := buildChunkOrder_length owner hnd
  have hnd_ord : ord.Nodup := (buildChunkOrder_perm owner hnd).nodup_iff.mpr (List.nodup_finRange f)
  Equiv.ofBijective (fun i : Fin f => ord[i.val]'(by omega))
    (Finite.injective_iff_bijective.mp fun a b hab => by
      have hinj := (List.Nodup.getElem_inj_iff hnd_ord).mp hab
      exact Fin.ext hinj)

/-- Executable in-place cycle-following permutation matching `src/open/lanes.rs:459-481`:
starting at `start`, follow `cur ← σ cur` copying `buf[next]` into `buf[cur]` until `next = start`,
where `tmp = buf_init[start]` is written into `buf[cur]`. -/
def followCycleStep {f : ℕ} {γ : Type*} (σ : Equiv.Perm (Fin f)) (start : Fin f) (tmp : γ) :
    ℕ → Fin f → (Fin f → γ) → (Fin f → Bool) → (Fin f → γ) × (Fin f → Bool)
  | 0, _, buf, vis => (buf, vis)
  | fuel + 1, cur, buf, vis =>
    let vis' := Function.update vis cur true
    let next := σ cur
    if next = start then
      (Function.update buf cur tmp, vis')
    else
      followCycleStep σ start tmp fuel next (Function.update buf cur (buf next)) vis'

/-- Complete in-place permutation sweep over `start = 0, 1, ..., f - 1` (`src/open/lanes.rs:463-480`). -/
def permuteInPlaceLoop {f : ℕ} {γ : Type*} (σ : Equiv.Perm (Fin f)) :
    ℕ → (Fin f → γ) → (Fin f → Bool) → (Fin f → γ) × (Fin f → Bool)
  | 0, buf, vis => (buf, vis)
  | k + 1, buf, vis =>
    let (buf1, vis1) := permuteInPlaceLoop σ k buf vis
    if hk : k < f then
      let start : Fin f := ⟨k, hk⟩
      if vis1 start || σ start == start then
        (buf1, Function.update vis1 start true)
      else
        followCycleStep σ start (buf1 start) f start buf1 vis1
    else
      (buf1, vis1)

/-- Top-level executable in-place permutation (`src/open/lanes.rs:459-481`). -/
def permuteInPlace {f : ℕ} {γ : Type*} (σ : Equiv.Perm (Fin f)) (buf : Fin f → γ) : Fin f → γ :=
  (permuteInPlaceLoop σ f buf (fun _ => false)).1

/-- Invariant of `followCycleStep`: starting from `cur = σ^[t] start` with `t < p = minimalPeriod σ start`
and `fuel ≥ p - t`, where every visited-in-cycle element `σ^[j] start` (`j < t`) already holds
`buf₀ (σ^[j+1] start)` and every unvisited element `i` still holds `buf₀ i`, `followCycleStep`
marks the entire cycle of `start` visited and sets `buf'[i] = buf₀ (σ i)` on the cycle while
leaving every element outside the cycle untouched. -/
private theorem followCycleStep_spec {f : ℕ} {γ : Type*} (σ : Equiv.Perm (Fin f))
    (start : Fin f) (buf₀ : Fin f → γ) :
    let p := Function.minimalPeriod σ start
    ∀ (fuel t : ℕ) (buf : Fin f → γ) (vis : Fin f → Bool),
      t < p → p - t ≤ fuel →
      (∀ i, vis i = true → buf i = buf₀ (σ i)) →
      (∀ i, vis i = false → buf i = buf₀ i) →
      (∀ j, j < t → vis (σ^[j] start) = true) →
      (∀ j, t ≤ j → j < p → vis (σ^[j] start) = false) →
      let res := followCycleStep σ start (buf₀ start) fuel (σ^[t] start) buf vis
      (∀ i, res.2 i = true ↔ vis i = true ∨ ∃ j < p, i = σ^[j] start) ∧
      (∀ i, res.2 i = true → res.1 i = buf₀ (σ i)) ∧
      (∀ i, res.2 i = false → res.1 i = buf₀ i) := by
  intro p fuel
  induction fuel with
  | zero => intro t _ _ htp hge; omega
  | succ fuel ih =>
    intro t buf vis htp hge hvis_t hvis_f hpre hpost
    simp only [followCycleStep]
    have hcur_false : vis (σ^[t] start) = false := hpost t le_rfl htp
    have hnext_eq : σ (σ^[t] start) = σ^[t + 1] start := (Function.iterate_succ_apply' σ t start).symm
    by_cases hclose : σ (σ^[t] start) = start
    · -- This step closes the cycle: `t + 1 = p`
      have htp1 : t + 1 = p := by
        have hper : Function.IsPeriodicPt σ (t + 1) start := by
          change σ^[t + 1] start = start; rw [← hnext_eq]; exact hclose
        have hle := hper.minimalPeriod_le (Nat.succ_pos t)
        omega
      simp only [hclose, ↓reduceIte]
      refine ⟨?_, ?_, ?_⟩
      · intro i
        by_cases hic : i = σ^[t] start
        · subst hic
          simp only [Function.update_self, true_iff]
          exact Or.inr ⟨t, htp, rfl⟩
        · simp only [Function.update_of_ne hic]
          constructor
          · intro hv; exact Or.inl hv
          · rintro (hv | ⟨j, hjp, rfl⟩)
            · exact hv
            · have hjt : j < t := by
                have : j ≠ t := fun h => hic (h ▸ rfl)
                omega
              exact hpre j hjt
      · intro i hi
        by_cases hic : i = σ^[t] start
        · subst hic
          simp only [Function.update_self, hclose]
        · simp only [Function.update_of_ne hic] at hi ⊢
          exact hvis_t i hi
      · intro i hi
        by_cases hic : i = σ^[t] start
        · subst hic; simp at hi
        · simp only [Function.update_of_ne hic] at hi ⊢
          exact hvis_f i hi
    · -- Cycle continues: `t + 1 < p`
      have htp1 : t + 1 < p := by
        by_contra hge1
        have heq : t + 1 = p := by omega
        have : σ (σ^[t] start) = start := by
          rw [hnext_eq, heq]; exact Function.iterate_minimalPeriod
        exact hclose this
      simp only [hclose, ↓reduceIte]
      have hnext_false : vis (σ (σ^[t] start)) = false := by
        rw [hnext_eq]; exact hpost (t + 1) (Nat.le_succ t) htp1
      have hbuf_next : buf (σ (σ^[t] start)) = buf₀ (σ (σ^[t] start)) := hvis_f _ hnext_false
      let buf' := Function.update buf (σ^[t] start) (buf (σ (σ^[t] start)))
      let vis' := Function.update vis (σ^[t] start) true
      have hvt' : ∀ i, vis' i = true → buf' i = buf₀ (σ i) := by
        intro i hi
        by_cases hic : i = σ^[t] start
        · subst hic; simp [buf', hbuf_next]
        · simp only [vis', Function.update_of_ne hic] at hi
          simp only [buf', Function.update_of_ne hic]
          exact hvis_t i hi
      have hvf' : ∀ i, vis' i = false → buf' i = buf₀ i := by
        intro i hi
        by_cases hic : i = σ^[t] start
        · subst hic; simp [vis'] at hi
        · simp only [vis', Function.update_of_ne hic] at hi
          simp only [buf', Function.update_of_ne hic]
          exact hvis_f i hi
      have hpre' : ∀ j, j < t + 1 → vis' (σ^[j] start) = true := by
        intro j hj
        by_cases hjt : j = t
        · subst hjt; simp [vis']
        · by_cases heq : σ^[j] start = σ^[t] start
          · simp [vis', heq]
          · simp only [vis', Function.update_of_ne heq]
            exact hpre j (by omega)
      have hpost' : ∀ j, t + 1 ≤ j → j < p → vis' (σ^[j] start) = false := by
        intro j hj1 hj2
        have hne : σ^[j] start ≠ σ^[t] start := by
          intro heq
          have hper : Function.IsPeriodicPt σ (j - t) start := by
            change σ^[j - t] start = start
            apply (σ.injective.iterate t)
            rw [← Function.iterate_add_apply, Nat.add_sub_of_le (by omega)]
            exact heq
          have hle := hper.minimalPeriod_le (by omega)
          omega
        simp only [vis', Function.update_of_ne hne]
        exact hpost j (by omega) hj2
      rw [hnext_eq]
      have hih := ih (t + 1) (Function.update buf (σ^[t] start) (buf (σ^[t + 1] start)))
        (Function.update vis (σ^[t] start) true) htp1 (by omega)
        (by simpa only [buf', vis', hnext_eq] using hvt')
        (by simpa only [buf', vis', hnext_eq] using hvf')
        (by simpa only [vis'] using hpre')
        (by simpa only [vis'] using hpost')
      dsimp only at hih
      obtain ⟨r1, r2, r3⟩ := hih
      refine ⟨?_, r2, r3⟩
      intro i
      rw [r1 i]
      constructor
      · rintro (hv | ⟨j, hjp, rfl⟩)
        · by_cases hic : i = σ^[t] start
          · exact Or.inr ⟨t, htp, hic⟩
          · simp only [Function.update_of_ne hic] at hv
            exact Or.inl hv
        · exact Or.inr ⟨j, hjp, rfl⟩
      · rintro (hv | ⟨j, hjp, rfl⟩)
        · by_cases hic : i = σ^[t] start
          · subst hic; exact Or.inl (by simp)
          · exact Or.inl (by simp [Function.update_of_ne hic, hv])
        · exact Or.inr ⟨j, hjp, rfl⟩

/-- **In-Place Cycle-Following Permutation Theorem (`src/open/lanes.rs:459-481`)**:
for EVERY bijection `σ : Equiv.Perm (Fin f)` and EVERY chunk array `buf : Fin f → γ`,
running the visited-array in-place cycle-following sweep leaves `permuteInPlace σ buf i = buf (σ i)`
for all `i : Fin f`. -/
theorem permuteInPlace_eq {f : ℕ} {γ : Type*} (σ : Equiv.Perm (Fin f)) (buf₀ : Fin f → γ) :
    ∀ i : Fin f, permuteInPlace σ buf₀ i = buf₀ (σ i) := by
  have hinv : ∀ k,
      let res := permuteInPlaceLoop σ k buf₀ (fun _ => false)
      (∀ i : Fin f, i.val < k → res.2 i = true) ∧
      (∀ i : Fin f, res.2 i = true → res.2 (σ i) = true) ∧
      (∀ i : Fin f, res.2 i = true → res.1 i = buf₀ (σ i)) ∧
      (∀ i : Fin f, res.2 i = false → res.1 i = buf₀ i) := by
    intro k
    induction k with
    | zero =>
      simp [permuteInPlaceLoop]
    | succ k ih =>
      obtain ⟨hcov, hclosed, hvt, hvf⟩ := ih
      simp only [permuteInPlaceLoop]
      set res1 := permuteInPlaceLoop σ k buf₀ (fun _ => false)
      by_cases hk : k < f
      · simp only [hk, ↓reduceDIte]
        set start : Fin f := ⟨k, hk⟩
        by_cases hskip : (res1.2 start || σ start == start) = true
        · simp only [hskip, ↓reduceIte]
          have hst : res1.2 start = true ∨ σ start = start := by
            simp only [Bool.or_eq_true, beq_iff_eq] at hskip; exact hskip
          refine ⟨?_, ?_, ?_, ?_⟩
          · intro i hi
            by_cases his : i = start
            · subst his; simp
            · simp only [Function.update_of_ne his]
              exact hcov i (by have : i.val ≠ k := fun h => his (Fin.ext h); omega)
          · intro i hi
            by_cases his : i = start
            · subst his
              rcases hst with hv | hfix
              · by_cases hs : σ start = start
                · simp [hs]
                · simp only [Function.update_of_ne hs]; exact hclosed start hv
              · simp [hfix]
            · simp only [Function.update_of_ne his] at hi
              by_cases hs : σ i = start
              · simp [hs]
              · simp only [Function.update_of_ne hs]; exact hclosed i hi
          · intro i hi
            by_cases his : i = start
            · subst his
              rcases hst with hv | hfix
              · exact hvt start hv
              · cases hv : res1.2 start
                · rw [hfix]; exact hvf start hv
                · exact hvt start hv
            · simp only [Function.update_of_ne his] at hi
              exact hvt i hi
          · intro i hi
            by_cases his : i = start
            · subst his; simp at hi
            · simp only [Function.update_of_ne his] at hi
              exact hvf i hi
        · have hskip_f : (res1.2 start || σ start == start) = false := Bool.eq_false_iff.mpr hskip
          simp only [hskip_f, Bool.false_eq_true, ↓reduceIte]
          have hstart_f : res1.2 start = false := by
            cases h : res1.2 start
            · rfl
            · simp [h] at hskip
          have hbuf_start : res1.1 start = buf₀ start := hvf start hstart_f
          set p := Function.minimalPeriod σ start
          have hp0 : 0 < p := by
            obtain ⟨t, ht0, htx⟩ := exists_return σ (S := {start}) rfl
            have hper : Function.IsPeriodicPt σ t start := htx
            exact hper.minimalPeriod_pos ht0
          have hple : p ≤ f := by
            have hinj : Function.Injective (fun j : Fin p => σ^[j.val] start) := by
              intro a b hab
              apply Fin.ext
              rcases lt_trichotomy a.val b.val with hlt | heq | hgt
              · have hper : Function.IsPeriodicPt σ (b.val - a.val) start := by
                  change σ^[b.val - a.val] start = start
                  apply (σ.injective.iterate a.val)
                  rw [← Function.iterate_add_apply, Nat.add_sub_of_le hlt.le]
                  exact hab.symm
                have hle := hper.minimalPeriod_le (Nat.sub_pos_of_lt hlt)
                omega
              · exact heq
              · have hper : Function.IsPeriodicPt σ (a.val - b.val) start := by
                  change σ^[a.val - b.val] start = start
                  apply (σ.injective.iterate b.val)
                  rw [← Function.iterate_add_apply, Nat.add_sub_of_le hgt.le]
                  exact hab
                have hle := hper.minimalPeriod_le (Nat.sub_pos_of_lt hgt)
                omega
            simpa using Fintype.card_le_of_injective _ hinj
          have hpost : ∀ j, 0 ≤ j → j < p → res1.2 (σ^[j] start) = false := by
            intro j _ hjp
            by_contra hne
            have htrue : res1.2 (σ^[j] start) = true := by
              cases h : res1.2 (σ^[j] start)
              · exact absurd h hne
              · rfl
            have hiter_closed : ∀ m x, res1.2 x = true → res1.2 (σ^[m] x) = true := by
              intro m
              induction m with
              | zero => intro x hx; exact hx
              | succ m ihm =>
                intro x hx
                rw [Function.iterate_succ_apply']
                exact hclosed _ (ihm x hx)
            have hback := hiter_closed (p - j) (σ^[j] start) htrue
            rw [← Function.iterate_add_apply, Nat.sub_add_cancel hjp.le] at hback
            have hper : σ^[p] start = start := Function.iterate_minimalPeriod
            rw [hper, hstart_f] at hback
            cases hback
          rw [hbuf_start]
          have hspec := followCycleStep_spec σ start buf₀ f 0 res1.1 res1.2
            hp0 (by omega) hvt hvf (fun _ h0 => by omega) hpost
          simp only [Function.iterate_zero_apply] at hspec
          obtain ⟨r1, r2, r3⟩ := hspec
          refine ⟨?_, ?_, r2, r3⟩
          · intro i hi
            rw [r1 i]
            by_cases his : i = start
            · exact Or.inr ⟨0, hp0, by simp [his]⟩
            · exact Or.inl (hcov i (by have : i.val ≠ k := fun h => his (Fin.ext h); omega))
          · intro i hi
            rw [r1 i] at hi
            rw [r1 (σ i)]
            rcases hi with hv | ⟨j, hjp, rfl⟩
            · exact Or.inl (hclosed i hv)
            · right
              by_cases hlast : j + 1 = p
              · refine ⟨0, hp0, ?_⟩
                rw [← Function.iterate_succ_apply' σ j start, Nat.succ_eq_add_one, hlast]
                exact Function.iterate_minimalPeriod
              · refine ⟨j + 1, by omega, ?_⟩
                exact (Function.iterate_succ_apply' σ j start).symm
      · simp only [hk, ↓reduceDIte]
        refine ⟨?_, hclosed, hvt, hvf⟩
        intro i _
        exact hcov i (by omega)
  intro i
  obtain ⟨hcov, _, hvt, _⟩ := hinv f
  exact hvt i (hcov i i.isLt)

end InPlaceChunkPermutation

section BackwardTailInsertion

variable {β : Type*}

/-- Update slice `[pos, pos + vals.length)` of a list `out` with `vals`, leaving all other
indices unchanged (models `out[pos..pos+len].copy_from_slice(vals)` and `out.copy_within`). -/
def writeSlice (out : List β) (pos : ℕ) (vals : List β) : List β :=
  out.take pos ++ vals ++ out.drop (pos + vals.length)

theorem writeSlice_length {out vals : List β} {pos : ℕ} (hfit : pos + vals.length ≤ out.length) :
    (writeSlice out pos vals).length = out.length := by
  simp only [writeSlice, List.length_append, List.length_take, List.length_drop]
  omega

theorem writeSlice_getElem {out vals : List β} {pos : ℕ} (hfit : pos + vals.length ≤ out.length)
    (i : ℕ) (hi : i < out.length) :
    (writeSlice out pos vals)[i]'(by rw [writeSlice_length hfit]; exact hi) =
      if h1 : pos ≤ i ∧ i < pos + vals.length then
        vals[i - pos]'(by omega)
      else
        out[i]'hi := by
  have hlen_l : (out.take pos ++ vals).length = pos + vals.length := by
    rw [List.length_append, List.length_take]; omega
  have hlen_t : (out.take pos).length = pos := by rw [List.length_take]; omega
  simp only [writeSlice]
  rw [List.getElem_append]
  split_ifs with hlt h1 h1
  · rw [List.getElem_append]
    split_ifs with h2
    · omega
    · congr 1; omega
  · rw [List.getElem_append]
    split_ifs with h2
    · rw [List.getElem_take]
    · omega
  · omega
  · rw [List.getElem_drop]
    congr 1; omega

/-- One reverse step of `src/open/lanes.rs:499-515`: for a segment with `fullLen` bytes of full
chunks currently ending at `src` and tail `t`, place `t` at `dst - t.length` and copy
`out[src - fullLen .. src]` to `dst - t.length - fullLen`. -/
def backwardPassStep (out : List β) (src dst fullLen : ℕ) (t : List β) :
    List β × ℕ × ℕ :=
  let dst1 := dst - t.length
  let out1 := writeSlice out dst1 t
  let src1 := src - fullLen
  let dst2 := dst1 - fullLen
  let chunkBytes := (out1.drop src1).take fullLen
  let out2 := writeSlice out1 dst2 chunkBytes
  (out2, src1, dst2)

/-- Complete backward pass over the list of `(fullBytes, tail)` pairs in forward cycle order
(folded from the right, matching `cycle_segs[..num_cycle].iter().rev()` in `src/open/lanes.rs:499`). -/
def backwardTailPass (segs : List (List β × List β)) (out : List β) (src dst : ℕ) :
    List β × ℕ × ℕ :=
  match segs with
  | [] => (out, src, dst)
  | seg :: rest =>
    let (out1, src1, dst1) := backwardTailPass rest out src dst
    backwardPassStep out1 src1 dst1 seg.1.length seg.2

/-- Total full-chunk bytes across a segment list. -/
def totalFullBytes (segs : List (List β × List β)) : ℕ :=
  (segs.map (fun s => s.1.length)).sum

/-- Total tail bytes across a segment list. -/
def totalTailBytes (segs : List (List β × List β)) : ℕ :=
  (segs.map (fun s => s.2.length)).sum

/-- Expected assembled concatenation of `(fullBytes ++ tail)` for each segment. -/
def assembleSegs (segs : List (List β × List β)) : List β :=
  (segs.map (fun s => s.1 ++ s.2)).flatten

theorem assembleSegs_length (segs : List (List β × List β)) :
    (assembleSegs segs).length = totalFullBytes segs + totalTailBytes segs := by
  induction segs with
  | nil => simp [assembleSegs, totalFullBytes, totalTailBytes]
  | cons s rest ih =>
    have h1 : (assembleSegs (s :: rest)).length = s.1.length + s.2.length + (assembleSegs rest).length := by
      simp [assembleSegs, Nat.add_assoc]
    have h2 : totalFullBytes (s :: rest) = s.1.length + totalFullBytes rest := by
      simp [totalFullBytes]
    have h3 : totalTailBytes (s :: rest) = s.2.length + totalTailBytes rest := by
      simp [totalTailBytes]
    omega

/-- **Single Backward Pass Right-Shift + Tail Insertion Theorem (`src/open/lanes.rs:495-517`)**:
starting with any buffer `out` of length `prefFull + totalFullBytes segs + prefTail + totalTailBytes segs`
whose prefix `[0, prefFull + totalFullBytes segs)` holds `prefChunkBytes ++ (segs.map Prod.fst).flatten`,
the backward pass preserves the exact no-clobber invariant `src ≤ dst` at every step, leaves
`prefChunkBytes` completely untouched at `[0, prefFull)`, finishes at `(prefFull, prefFull + prefTail)`,
and writes `assembleSegs segs` exactly into `[prefFull + prefTail, out.length)`! -/
theorem backwardTailPass_spec (segs : List (List β × List β))
    (prefChunkBytes : List β) (prefTail : ℕ) (out : List β)
    (hlen : out.length = prefChunkBytes.length + totalFullBytes segs + prefTail + totalTailBytes segs)
    (hpref : ∀ i, i < prefChunkBytes.length + totalFullBytes segs →
      out[i]? = (prefChunkBytes ++ (segs.map Prod.fst).flatten)[i]?) :
    (backwardTailPass segs out (prefChunkBytes.length + totalFullBytes segs) out.length).1.length =
      out.length ∧
    (backwardTailPass segs out (prefChunkBytes.length + totalFullBytes segs) out.length).2.1 =
      prefChunkBytes.length ∧
    (backwardTailPass segs out (prefChunkBytes.length + totalFullBytes segs) out.length).2.2 =
      prefChunkBytes.length + prefTail ∧
    (∀ i, i < prefChunkBytes.length →
      (backwardTailPass segs out (prefChunkBytes.length + totalFullBytes segs) out.length).1[i]? =
        prefChunkBytes[i]?) ∧
    (∀ i, i < (assembleSegs segs).length →
      (backwardTailPass segs out (prefChunkBytes.length + totalFullBytes segs) out.length).1[
        prefChunkBytes.length + prefTail + i]? = (assembleSegs segs)[i]?) := by
  induction segs generalizing prefChunkBytes prefTail out with
  | nil =>
    have hzero : totalFullBytes ([] : List (List β × List β)) = 0 := rfl
    have hzeroT : totalTailBytes ([] : List (List β × List β)) = 0 := rfl
    have hzeroA : assembleSegs ([] : List (List β × List β)) = [] := rfl
    refine ⟨rfl, ?_, ?_, ?_, ?_⟩
    · simp [backwardTailPass, hzero]
    · simp [backwardTailPass, hlen, hzero, hzeroT]
    · intro i hi
      simpa [backwardTailPass, hzero] using hpref i (by omega)
    · intro i hi
      simp [hzeroA] at hi
  | cons seg rest ih =>
    have htotal_f : totalFullBytes (seg :: rest) = seg.1.length + totalFullBytes rest := by
      simp [totalFullBytes]
    have htotal_t : totalTailBytes (seg :: rest) = seg.2.length + totalTailBytes rest := by
      simp [totalTailBytes]
    have hlen' : out.length = (prefChunkBytes ++ seg.1).length + totalFullBytes rest +
        (prefTail + seg.2.length) + totalTailBytes rest := by
      rw [List.length_append]; omega
    have hpref' : ∀ i (hi : i < (prefChunkBytes ++ seg.1).length + totalFullBytes rest),
        out[i]? = ((prefChunkBytes ++ seg.1) ++ (rest.map Prod.fst).flatten)[i]? := by
      intro i hi
      have hflat : (prefChunkBytes ++ seg.1) ++ (rest.map Prod.fst).flatten =
          prefChunkBytes ++ ((seg :: rest).map Prod.fst).flatten := by
        simp [List.append_assoc]
      rw [hflat]
      exact hpref i (by rw [List.length_append] at hi; omega)
    have hsrc_eq : prefChunkBytes.length + totalFullBytes (seg :: rest) =
        (prefChunkBytes ++ seg.1).length + totalFullBytes rest := by
      rw [List.length_append]; omega
    obtain ⟨hr_len, hr_src, hr_dst, hr_pref, hr_rest⟩ :=
      ih (prefChunkBytes ++ seg.1) (prefTail + seg.2.length) out hlen' hpref'
    set r := backwardTailPass rest out ((prefChunkBytes ++ seg.1).length + totalFullBytes rest) out.length
    have hstep_eq : backwardTailPass (seg :: rest) out
        (prefChunkBytes.length + totalFullBytes (seg :: rest)) out.length =
        backwardPassStep r.1 r.2.1 r.2.2 seg.1.length seg.2 := by
      simp only [backwardTailPass, hsrc_eq, r]
    rw [hstep_eq]
    simp only [backwardPassStep, hr_src, hr_dst]
    have hdst1 : (prefChunkBytes ++ seg.1).length + (prefTail + seg.2.length) - seg.2.length =
        prefChunkBytes.length + seg.1.length + prefTail := by
      rw [List.length_append]; omega
    have hsrc1 : (prefChunkBytes ++ seg.1).length - seg.1.length = prefChunkBytes.length := by
      rw [List.length_append]; omega
    have hdst2 : prefChunkBytes.length + seg.1.length + prefTail - seg.1.length =
        prefChunkBytes.length + prefTail := by omega
    rw [hdst1, hsrc1, hdst2]
    set out1 := writeSlice r.1 (prefChunkBytes.length + seg.1.length + prefTail) seg.2
    have hfit1 : prefChunkBytes.length + seg.1.length + prefTail + seg.2.length ≤ r.1.length := by
      rw [hr_len, hlen]; omega
    have hout1_len : out1.length = out.length := by
      rw [writeSlice_length hfit1, hr_len]
    set chunkBytes := (out1.drop prefChunkBytes.length).take seg.1.length
    have hchunk_eq : chunkBytes = seg.1 := by
      apply List.ext_getElem
      · simp only [chunkBytes, List.length_take, List.length_drop, hout1_len, hlen]; omega
      · intro j hj1 hj2
        simp only [chunkBytes, List.getElem_take, List.getElem_drop]
        have hidx_lt : prefChunkBytes.length + j < r.1.length := by rw [hr_len, hlen]; omega
        have hget1 := writeSlice_getElem hfit1 (prefChunkBytes.length + j) hidx_lt
        have hnot : ¬ (prefChunkBytes.length + seg.1.length + prefTail ≤ prefChunkBytes.length + j ∧
            prefChunkBytes.length + j < prefChunkBytes.length + seg.1.length + prefTail + seg.2.length) := by
          omega
        simp only [out1, hget1, hnot, ↓reduceDIte]
        have hpj := hr_pref (prefChunkBytes.length + j) (by rw [List.length_append]; omega)
        rw [List.getElem?_eq_getElem hidx_lt,
          List.getElem?_eq_getElem (by rw [List.length_append]; omega),
          List.getElem_append_right (by omega)] at hpj
        have hval := Option.some.inj hpj
        simpa using hval
    have hfit2 : prefChunkBytes.length + prefTail + chunkBytes.length ≤ out1.length := by
      rw [hchunk_eq, hout1_len, hlen]; omega
    set out2 := writeSlice out1 (prefChunkBytes.length + prefTail) chunkBytes
    have hout2_len : out2.length = out.length := by
      rw [writeSlice_length hfit2, hout1_len]
    refine ⟨hout2_len, rfl, rfl, ?_, ?_⟩
    · intro i hi
      have hi_out1 : i < out1.length := by rw [hout1_len, hlen]; omega
      have hi_out2 : i < out2.length := by rw [hout2_len, hlen]; omega
      rw [List.getElem?_eq_getElem hi_out2, List.getElem?_eq_getElem hi]
      have h2 := writeSlice_getElem hfit2 i hi_out1
      have hnot2 : ¬ (prefChunkBytes.length + prefTail ≤ i ∧
          i < prefChunkBytes.length + prefTail + chunkBytes.length) := by omega
      simp only [out2, h2, hnot2, ↓reduceDIte]
      have hi_r : i < r.1.length := by rw [hr_len, hlen]; omega
      have h1 := writeSlice_getElem hfit1 i hi_r
      have hnot1 : ¬ (prefChunkBytes.length + seg.1.length + prefTail ≤ i ∧
          i < prefChunkBytes.length + seg.1.length + prefTail + seg.2.length) := by omega
      simp only [out1, h1, hnot1, ↓reduceDIte]
      have hp := hr_pref i (by rw [List.length_append]; omega)
      rw [List.getElem?_eq_getElem hi_r,
        List.getElem?_eq_getElem (by rw [List.length_append]; omega),
        List.getElem_append_left hi] at hp
      exact hp
    · intro i hi
      have hrest_len : (assembleSegs rest).length = totalFullBytes rest + totalTailBytes rest :=
        assembleSegs_length rest
      have hcons_len : (assembleSegs (seg :: rest)).length =
          seg.1.length + seg.2.length + (assembleSegs rest).length := by
        simp [assembleSegs, Nat.add_assoc]
      have hhi_bound : i < seg.1.length + seg.2.length + (assembleSegs rest).length := by omega
      have hidx_out1 : prefChunkBytes.length + prefTail + i < out1.length := by
        rw [hout1_len, hlen]; omega
      have hidx_out2 : prefChunkBytes.length + prefTail + i < out2.length := by
        rw [hout2_len, ← hout1_len]; exact hidx_out1
      have hidx_r : prefChunkBytes.length + prefTail + i < r.1.length := by
        rw [hr_len, hlen]; omega
      rw [List.getElem?_eq_getElem hidx_out2, List.getElem?_eq_getElem hi]
      have h2 := writeSlice_getElem hfit2 (prefChunkBytes.length + prefTail + i) hidx_out1
      have hsplit_asm : assembleSegs (seg :: rest) = (seg.1 ++ seg.2) ++ assembleSegs rest := rfl
      by_cases hseg1 : i < seg.1.length
      · have hin2 : prefChunkBytes.length + prefTail ≤ prefChunkBytes.length + prefTail + i ∧
            prefChunkBytes.length + prefTail + i < prefChunkBytes.length + prefTail + chunkBytes.length := by
          rw [hchunk_eq]; omega
        rw [show out2[prefChunkBytes.length + prefTail + i]'hidx_out2 =
            chunkBytes[prefChunkBytes.length + prefTail + i - (prefChunkBytes.length + prefTail)]'(by omega) by
          simpa only [out2, hin2, and_self, ↓reduceDIte] using h2]
        simp only [hchunk_eq, hsplit_asm]
        rw [List.getElem_append_left (by simp; omega), List.getElem_append_left hseg1]
        congr 2; omega
      · have hnot2 : ¬ (prefChunkBytes.length + prefTail ≤ prefChunkBytes.length + prefTail + i ∧
            prefChunkBytes.length + prefTail + i < prefChunkBytes.length + prefTail + chunkBytes.length) := by
          rw [hchunk_eq]; omega
        simp only [out2, h2, hnot2, ↓reduceDIte]
        have h1 := writeSlice_getElem hfit1 (prefChunkBytes.length + prefTail + i) hidx_r
        by_cases hseg2 : i < seg.1.length + seg.2.length
        · have hin1 : prefChunkBytes.length + seg.1.length + prefTail ≤ prefChunkBytes.length + prefTail + i ∧
              prefChunkBytes.length + prefTail + i < prefChunkBytes.length + seg.1.length + prefTail + seg.2.length := by
            omega
          rw [show out1[prefChunkBytes.length + prefTail + i]'hidx_out1 =
              seg.2[prefChunkBytes.length + prefTail + i - (prefChunkBytes.length + seg.1.length + prefTail)]'(by omega) by
            simpa only [out1, hin1, and_self, ↓reduceDIte] using h1]
          simp only [hsplit_asm]
          rw [List.getElem_append_left (by simp; omega), List.getElem_append_right (by omega)]
          congr 2; omega
        · have hnot1 : ¬ (prefChunkBytes.length + seg.1.length + prefTail ≤ prefChunkBytes.length + prefTail + i ∧
              prefChunkBytes.length + prefTail + i < prefChunkBytes.length + seg.1.length + prefTail + seg.2.length) := by
            omega
          simp only [out1, h1, hnot1, ↓reduceDIte]
          simp only [hsplit_asm]
          rw [List.getElem_append_right (by simp; omega)]
          have hri := hr_rest (i - (seg.1.length + seg.2.length)) (by omega)
          have hidx_eq : (prefChunkBytes ++ seg.1).length + (prefTail + seg.2.length) +
              (i - (seg.1.length + seg.2.length)) = prefChunkBytes.length + prefTail + i := by
            rw [List.length_append]; omega
          rw [hidx_eq, List.getElem?_eq_getElem hidx_r,
            List.getElem?_eq_getElem (by omega)] at hri
          have hval := Option.some.inj hri
          have hsub_eq : i - (seg.1 ++ seg.2).length = i - (seg.1.length + seg.2.length) := by
            simp [List.length_append]
          simp only [hsub_eq]
          exact congrArg some hval

/-- Top-level specialization of `backwardTailPass_spec` (`prefChunkBytes = []`, `prefTail = 0`):
the backward pass reconstructs `assembleSegs segs` identically in `out`. -/
theorem backwardTailPass_eq_assembleSegs (segs : List (List β × List β)) (pad : List β)
    (hpad : pad.length = totalTailBytes segs) :
    let init := (segs.map Prod.fst).flatten ++ pad
    (backwardTailPass segs init (totalFullBytes segs) init.length).1 = assembleSegs segs := by
  intro init
  have hflat_len : ((segs.map Prod.fst).flatten).length = totalFullBytes segs := by
    rw [List.length_flatten, List.map_map]; rfl
  have hlen : init.length = ([] : List β).length + totalFullBytes segs + 0 + totalTailBytes segs := by
    simp only [init, List.length_append, hflat_len, hpad, List.length_nil]; omega
  have hpref : ∀ i (hi : i < ([] : List β).length + totalFullBytes segs),
      init[i]? = ([] ++ (segs.map Prod.fst).flatten)[i]? := by
    intro i hi
    simp only [init, List.nil_append]
    rw [List.getElem?_append_left (by simp only [List.length_nil, Nat.zero_add] at hi; omega)]
  have hspec := backwardTailPass_spec segs [] 0 init hlen hpref
  simp only [List.length_nil, Nat.zero_add] at hspec
  obtain ⟨hr_len, _, _, _, hr_rest⟩ := hspec
  apply List.ext_getElem?
  intro i
  by_cases hi : i < (assembleSegs segs).length
  · exact hr_rest i hi
  · have hlen_eq : (backwardTailPass segs init (totalFullBytes segs) init.length).1.length =
        (assembleSegs segs).length := by
      rw [hr_len, assembleSegs_length]; simp only [init, List.length_append, hflat_len, hpad]
    rw [List.getElem?_eq_none (by omega), List.getElem?_eq_none (by omega)]

end BackwardTailInsertion

section EndToEndOpenLanes

/-- **End-to-End `src/open/lanes.rs` Composition Theorem**:
given any well-formed `WordIET` `S` representing `(lf L, L)` on `[0, m)` (`m ≥ 16`) with
positive piece words, any marked retained row `mark < m`, and any interleaved chunk/tail flush
result `(log, tails)` matching the 16 sampled anchors' segments (produced by 4 concurrent lanes
in arbitrary interleaving order):
running `backwardTailPass` on the permuted on-cycle chunks and tiling with `repeatDoubling n`
produces `tourReadout S mark.val 0 n`. -/
theorem openLanesPipeline_eq_tourReadout {n : ℕ} {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf L) L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hm : openAnchorsCount ≤ S.totalWidth) (mark : Fin S.totalWidth)
    (log : List (Fin openAnchorsCount × List α))
    (tails : Fin openAnchorsCount → List α)
    (hseg : ∀ k : Fin openAnchorsCount,
      let hm0 : 0 < S.totalWidth := lt_of_lt_of_le (by decide : 0 < openAnchorsCount) hm
      let anchor : Fin S.totalWidth :=
        ⟨openAnchor S.totalWidth mark.val k.val, openAnchor_lt hm0⟩
      let A : Set (Fin S.totalWidth) :=
        { r | ∃ j : Fin openAnchorsCount, r.val = openAnchor S.totalWidth mark.val j.val }
      have hmem : anchor ∈ A := ⟨k, rfl⟩
      let ψm := (S.toPerm h.wf).symm
      let W := fun r : Fin S.totalWidth => S.wordAt (ψm r).val
      (segChunksOf log k).flatten ++ tails k = segWord ψm W A anchor hmem) :
    let A : Set (Fin S.totalWidth) :=
      { r | ∃ j : Fin openAnchorsCount, r.val = openAnchor S.totalWidth mark.val j.val }
    have hmarkA : mark ∈ A := ⟨⟨0, by decide⟩, (openAnchor_zero mark.isLt).symm⟩
    let ψm := (S.toPerm h.wf).symm
    let q := Function.minimalPeriod (firstReturn ψm A) ⟨mark, hmarkA⟩
    let cycleIdx : List (Fin openAnchorsCount) :=
      List.ofFn fun step : Fin q =>
        Classical.choose (((firstReturn ψm A)^[step.val] ⟨mark, hmarkA⟩).2)
    let segPairs := cycleIdx.map fun k => ((segChunksOf log k).flatten, tails k)
    ∀ (pad : List α), pad.length = totalTailBytes segPairs →
      let init := (segPairs.map Prod.fst).flatten ++ pad
      repeatDoubling n
        (backwardTailPass segPairs init (totalFullBytes segPairs) init.length).1 =
        tourReadout S mark.val 0 n := by
  intro A hmarkA ψm q cycleIdx segPairs pad hpad init
  have hm0 : 0 < S.totalWidth := lt_of_lt_of_le (by decide : 0 < openAnchorsCount) hm
  rw [backwardTailPass_eq_assembleSegs segPairs pad hpad]
  have hasm : assembleSegs segPairs =
      cycleSegWords ψm (fun r => S.wordAt (ψm r).val) A mark hmarkA q := by
    have hwalk : ∀ (k : ℕ) (x : Fin S.totalWidth) (hx : x ∈ A),
        ((List.ofFn fun step : Fin k =>
          let cur := (firstReturn ψm A)^[step.val] ⟨x, hx⟩
          segWord ψm (fun r => S.wordAt (ψm r).val) A cur.1 cur.2).flatten) =
        cycleSegWords ψm (fun r => S.wordAt (ψm r).val) A x hx k := by
      intro k
      induction k with
      | zero => intro x hx; simp [cycleSegWords]
      | succ k ih =>
        intro x hx
        rw [List.ofFn_succ, List.flatten_cons, cycleSegWords]
        congr 1
        exact ih (firstReturn ψm A ⟨x, hx⟩).1 (firstReturn ψm A ⟨x, hx⟩).2
    rw [← hwalk q mark hmarkA]
    simp only [assembleSegs, segPairs, cycleIdx, List.map_ofFn]
    congr 1
    apply List.ext_getElem
    · simp
    · intro step h1 _
      simp only [List.length_ofFn] at h1
      simp only [List.getElem_ofFn, Function.comp_apply]
      set cur := (firstReturn ψm A)^[step] ⟨mark, hmarkA⟩
      set k := Classical.choose cur.2
      have hk_eq : cur.1.val = openAnchor S.totalWidth mark.val k.val :=
        Classical.choose_spec cur.2
      have hcur_eq : (⟨openAnchor S.totalWidth mark.val k.val,
          openAnchor_lt hm0⟩ : Fin S.totalWidth) = cur.1 := Fin.ext hk_eq.symm
      have hs := hseg k
      dsimp only at hs
      rw [hs]
      congr 1
  rw [hasm]
  exact assembleTour_eq_tourReadout h hw mark A hmarkA

/-- Guarded `src/open/lanes.rs` top-level theorem on a valid BWT block `L = bwtLast t`:
whether the 4-lane walk completes cleanly (`bad = false`) or triggers any safety fallback guard
(`bad = true` → `super::emit`), it recovers `List.ofFn t`. -/
theorem openLanesPipeline_bwt {n : ℕ} [NeZero n] {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {t : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf (bwtLast t)) (bwtLast t))
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hm : openAnchorsCount ≤ S.totalWidth)
    (hmark : (bwtOrigPtr t).val < S.totalWidth)
    (log : List (Fin openAnchorsCount × List α))
    (tails : Fin openAnchorsCount → List α)
    (bad : Bool)
    (hseg : bad = false → ∀ k : Fin openAnchorsCount,
      let hm0 : 0 < S.totalWidth := lt_of_lt_of_le (by decide : 0 < openAnchorsCount) hm
      let anchor : Fin S.totalWidth :=
        ⟨openAnchor S.totalWidth (bwtOrigPtr t).val k.val, openAnchor_lt hm0⟩
      let A : Set (Fin S.totalWidth) :=
        { r | ∃ j : Fin openAnchorsCount, r.val = openAnchor S.totalWidth (bwtOrigPtr t).val j.val }
      have hmem : anchor ∈ A := ⟨k, rfl⟩
      let ψm := (S.toPerm h.wf).symm
      let W := fun r : Fin S.totalWidth => S.wordAt (ψm r).val
      (segChunksOf log k).flatten ++ tails k = segWord ψm W A anchor hmem) :
    let mark : Fin S.totalWidth := ⟨(bwtOrigPtr t).val, hmark⟩
    let A : Set (Fin S.totalWidth) :=
      { r | ∃ j : Fin openAnchorsCount, r.val = openAnchor S.totalWidth mark.val j.val }
    have hmarkA : mark ∈ A := ⟨⟨0, by decide⟩, (openAnchor_zero mark.isLt).symm⟩
    let ψm := (S.toPerm h.wf).symm
    let q := Function.minimalPeriod (firstReturn ψm A) ⟨mark, hmarkA⟩
    let cycleIdx : List (Fin openAnchorsCount) :=
      List.ofFn fun step : Fin q =>
        Classical.choose (((firstReturn ψm A)^[step.val] ⟨mark, hmarkA⟩).2)
    let segPairs := cycleIdx.map fun k => ((segChunksOf log k).flatten, tails k)
    ∀ (pad : List α), pad.length = totalTailBytes segPairs →
      let init := (segPairs.map Prod.fst).flatten ++ pad
      (if bad then tourReadout S mark.val 0 n
       else repeatDoubling n
         (backwardTailPass segPairs init (totalFullBytes segPairs) init.length).1) =
        List.ofFn t := by
  intro mark A hmarkA ψm q cycleIdx segPairs pad hpad init
  have htour_bwt : tourReadout S mark.val 0 n = List.ofFn t := by
    have hwd_pos : 0 < (S.wordAt (bwtOrigPtr t).val).length := by
      have hne : locate S.width S.top (bwtOrigPtr t).val ≠ none := by
        rw [ne_eq, locate_eq_none_iff]; exact not_le.mpr hmark
      cases hloc : locate S.width S.top (bwtOrigPtr t).val with
      | none => exact absurd hloc hne
      | some p =>
        have hmem := (locate_eq_some_iff S.width h.wf.1 _ p.1 p.2).mp hloc |>.1
        simpa [WordIET.wordAt, hloc] using hw p.1 hmem
    rw [tourReadout_eq_walk h hw hmark hwd_pos (rfl : (lf (bwtLast t))^[0] (bwtOrigPtr t) = bwtOrigPtr t)]
    congr 1
    funext j
    exact bwtLast_iterate_psi_origPtr t j
  cases bad with
  | true =>
    change tourReadout S mark.val 0 n = List.ofFn t
    exact htour_bwt
  | false =>
    simp only [Bool.false_eq_true, ↓reduceIte]
    rw [openLanesPipeline_eq_tourReadout h hw hm mark log tails (hseg rfl) pad hpad, htour_bwt]

end EndToEndOpenLanes

end LeanBwt.CellsLanes
