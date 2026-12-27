module

public import LeanBwt.BWT
public import LeanBwt.Inversion
public import LeanBwt.CellsLanes.MultiLaneStitch
public import LeanBwt.CellsLanes.OpenLanes
public import LeanBwt.CellsLanes.CellsSlp

/-!
# Cooperative Parallel Inversion (`src/coop.rs`, `src/bwt.rs::Cooperative`) and Calling-Thread Entry-Point Dispatch (`src/open.rs::SeqRouted`, `src/lib.rs`)

This module formalizes the cooperative multi-core inverse BWT engine and the calling-thread
entry-point routing layer in `mibz2`, composing them with `LeanBwt.CellsLanes.MultiLaneStitch`,
`LeanBwt.CellsLanes.OpenLanes`, and `LeanBwt.CellsLanes.CellsSlp`:

1. **Checkpoint-aligned share partitioning (`src/coop.rs:454-460`)**:
   - `coopEdge` monotonicity, checkpoint alignment (`stride ∣ edge ∨ edge = n`), and exact
     partition of `[0, n)` across `k` shares (`coopEdge_partition`).
2. **Self-certifying cooperative counting sort (`src/coop.rs::FusedBuild`, lines 488-705)**:
   - Pairwise disjointness of all share/byte destination windows `[ftab0 j b, lim j b)` inside
     `[0, n)` (`fusedWindow_disjoint`, formally verifying the `unsafe` slot-pointer write
     non-aliasing invariant at `src/coop.rs:639-642`).
   - Exact equivalence of the 16-equal-byte SWAR detector `a == b && a == a.rotate_left(8)`
     (`src/coop.rs:650-651`) with all 16 bytes being identical (`swar16_equal_iff`).
   - **Self-Certifying End-Check Theorem (`fusedBuild_allPassed_eq_psi`)**: whenever `check_inputs`
     accepts and every share finishes with `ftab == lim` (`finish = Ok`), the checkpoints and
     global counts are forced by telescoping to equal the true prefix histograms of `L`, and the
     schedule-independent union of all share writes equals `Ψ = Tuple.sort L` at every slot `s < n`.
3. **Cooperative LF-table run fill (`src/coop.rs::RunsBuild`, lines 728-880) and `RoomWalk`
   (`src/coop.rs:1058-1280`, `src/bwt.rs::Cooperative`)**:
   - Monotonic `cuts_tile` share tiling (`runsBuild_allPassed_eq_lf`), unique segment claims,
     and refusal/fallback composition (`cooperative_eq_walk`, `cooperative_bwt`).
4. **Calling-thread entry-point dispatch and malformed-input `BadOrigPtr` semantics
   (`src/open.rs::SeqRouted` lines 3013-3160, `src/lib.rs::decode_block` / `decode_block_compact`
   lines 585-726)**:
   - `symOpenCompact_eq_symOpen`, `openCellsCapAdmit`, `seqRoutedTakesOpen`, uniform
     `BadOrigPtr` detection (`n ≤ origPtr`, including `n = 0`), and total route soundness
     (`dispatchBlock_eq_canonical`, `dispatchBlock_bwt`).
-/

@[expose] public section

namespace LeanBwt.CellsLanes

open LeanBwt

section CoopEdgePartition

/-- Share boundary function matching `src/coop.rs:454-460` (`edge(n, k, stride, j)`):
`n * j / k` rounded to the nearest multiple of `stride` and clamped to `n`, with `j ≥ k ↦ n`. -/
def coopEdge (n k stride j : ℕ) : ℕ :=
  if k ≤ j then n else min ((n * j / k + stride / 2) / stride * stride) n

theorem coopEdge_ge {n k stride j : ℕ} (h : k ≤ j) :
    coopEdge n k stride j = n := by
  simp [coopEdge, h]

theorem coopEdge_le_n (n k stride j : ℕ) :
    coopEdge n k stride j ≤ n := by
  unfold coopEdge
  split_ifs
  · exact le_rfl
  · exact Nat.min_le_right _ _

theorem coopEdge_zero {n k stride : ℕ} (hk : 0 < k) (hs : 0 < stride) :
    coopEdge n k stride 0 = 0 := by
  have hnot : ¬ k ≤ 0 := by omega
  simp only [coopEdge, hnot, ↓reduceIte, Nat.mul_zero, Nat.zero_div, Nat.zero_add]
  have hlt : stride / 2 < stride := Nat.div_lt_self hs (by decide)
  rw [Nat.div_eq_of_lt hlt, Nat.zero_mul, Nat.min_eq_left (Nat.zero_le n)]

theorem coopEdge_mono {n k stride j₁ j₂ : ℕ} (hle : j₁ ≤ j₂) :
    coopEdge n k stride j₁ ≤ coopEdge n k stride j₂ := by
  unfold coopEdge
  split_ifs with h1 h2
  · exact le_rfl
  · omega
  · exact Nat.min_le_right _ _
  · exact min_le_min_right n
      (Nat.mul_le_mul_right stride
        (Nat.div_le_div_right
          (Nat.add_le_add_right
            (Nat.div_le_div_right (Nat.mul_le_mul_left n hle)) (stride / 2))))

/-- Every share boundary is either `n` or an exact multiple of `stride` (so `at(e)` reads either
`counts` or `checkpoints[e / stride]`, `src/coop.rs:617-623`). -/
theorem coopEdge_aligned (n k stride j : ℕ) :
    coopEdge n k stride j = n ∨ stride ∣ coopEdge n k stride j := by
  unfold coopEdge
  split_ifs with h
  · exact Or.inl rfl
  · by_cases hle : (n * j / k + stride / 2) / stride * stride ≤ n
    · rw [Nat.min_eq_left hle]
      exact Or.inr (Nat.dvd_mul_left stride _)
    · rw [Nat.min_eq_right (le_of_not_ge hle)]
      exact Or.inl rfl

/-- Any monotonic sequence `e : ℕ → ℕ` with `e 0 = 0` and `e k = n` partitions `[0, n)` into
`k` pairwise-disjoint half-open intervals `[e j, e (j + 1))`. -/
theorem mono_partition_exists_unique {k n : ℕ} (e : ℕ → ℕ)
    (h0 : e 0 = 0) (hk : e k = n) (hmono : ∀ j₁ j₂, j₁ ≤ j₂ → e j₁ ≤ e j₂)
    {i : ℕ} (hi : i < n) :
    ∃! j : Fin k, e j.val ≤ i ∧ i < e (j.val + 1) := by
  have hex : ∃ m, m < k ∧ e m ≤ i ∧ i < e (m + 1) := by
    induction k generalizing n with
    | zero => omega
    | succ k' ih =>
      by_cases hlt : i < e k'
      · obtain ⟨m, hm, hlo, hhi⟩ := ih (n := e k') rfl hlt
        exact ⟨m, by omega, hlo, hhi⟩
      · exact ⟨k', Nat.lt_succ_self k', not_lt.mp hlt, by rwa [hk]⟩
  obtain ⟨m, hmk, hlo, hhi⟩ := hex
  refine ⟨⟨m, hmk⟩, ⟨hlo, hhi⟩, ?_⟩
  intro j ⟨hjlo, hjhi⟩
  apply Fin.ext
  rcases lt_trichotomy j.val m with hlt | heq | hgt
  · have := hmono (j.val + 1) m hlt
    omega
  · exact heq
  · have := hmono (m + 1) j.val hgt
    omega

/-- **Share Partition Theorem**: for `0 < k` and `0 < stride`, the `k` ranges
`[coopEdge n k stride j, coopEdge n k stride (j + 1))` partition `[0, n)` uniquely. -/
theorem coopEdge_partition {n k stride : ℕ} (hk : 0 < k) (hs : 0 < stride)
    {i : ℕ} (hi : i < n) :
    ∃! j : Fin k, coopEdge n k stride j.val ≤ i ∧ i < coopEdge n k stride (j.val + 1) :=
  mono_partition_exists_unique (coopEdge n k stride)
    (coopEdge_zero hk hs) (coopEdge_ge le_rfl) (fun _ _ h => coopEdge_mono h) hi

end CoopEdgePartition

section FusedBuildParallelSort

/-- Bucket start prefix sum (`starts[b] = ∑_{a < b} counts[a]`, `src/coop.rs:581-586`). -/
def bucketStart {σ : ℕ} (counts : Fin σ → ℕ) (b : Fin σ) : ℕ :=
  (Finset.univ.filter (fun a : Fin σ => a < b)).sum counts

theorem bucketStart_add_le_total {σ : ℕ} (counts : Fin σ → ℕ) (b : Fin σ) :
    bucketStart counts b + counts b ≤ Finset.univ.sum counts := by
  have hsub : Finset.univ.filter (fun a : Fin σ => a ≤ b) ⊆ Finset.univ := Finset.subset_univ _
  have hsplit : Finset.univ.filter (fun a : Fin σ => a ≤ b) =
      insert b (Finset.univ.filter (fun a : Fin σ => a < b)) := by
    ext a
    simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_insert]
    exact le_iff_eq_or_lt
  have hnotmem : b ∉ Finset.univ.filter (fun a : Fin σ => a < b) := by simp
  have hsum : (Finset.univ.filter (fun a : Fin σ => a ≤ b)).sum counts =
      bucketStart counts b + counts b := by
    rw [hsplit, Finset.sum_insert hnotmem, bucketStart, Nat.add_comm]
  rw [← hsum, ← Finset.sum_sdiff hsub]
  exact Nat.le_add_left _ _

theorem bucketStart_add_le_bucketStart {σ : ℕ} (counts : Fin σ → ℕ) {b₁ b₂ : Fin σ}
    (hlt : b₁ < b₂) :
    bucketStart counts b₁ + counts b₁ ≤ bucketStart counts b₂ := by
  have hsub : insert b₁ (Finset.univ.filter (fun a : Fin σ => a < b₁)) ⊆
      Finset.univ.filter (fun a : Fin σ => a < b₂) := by
    intro a ha
    simp only [Finset.mem_insert, Finset.mem_filter, Finset.mem_univ, true_and] at ha ⊢
    rcases ha with rfl | h
    · exact hlt
    · exact lt_trans h hlt
  have hnotmem : b₁ ∉ Finset.univ.filter (fun a : Fin σ => a < b₁) := by simp
  have hsum : (insert b₁ (Finset.univ.filter (fun a : Fin σ => a < b₁))).sum counts ≤
      (Finset.univ.filter (fun a : Fin σ => a < b₂)).sum counts := by
    rw [← Finset.sum_sdiff hsub]
    exact Nat.le_add_left _ _
  rw [Finset.sum_insert hnotmem, Nat.add_comm] at hsum
  exact hsum

/-- Pre-scatter `check_inputs` invariant on a share-aligned prefix table `pref : ℕ → Fin σ → ℕ`
(abstracting `at(edge(j))` from `src/coop.rs:506-538` and `617-625`):
- `counts` sums to `n`;
- `pref 0 b = 0` and `pref k b = counts b`;
- `pref` is monotone non-decreasing across share boundaries `0 ≤ j₁ ≤ j₂ ≤ k`. -/
structure ValidFusedWindows {σ : ℕ} (n k : ℕ) (counts : Fin σ → ℕ)
    (pref : ℕ → Fin σ → ℕ) : Prop where
  sum_eq : Finset.univ.sum counts = n
  zero_eq : ∀ b, pref 0 b = 0
  end_eq : ∀ b, pref k b = counts b
  mono : ∀ j₁ j₂, j₁ ≤ j₂ → j₂ ≤ k → ∀ b, pref j₁ b ≤ pref j₂ b

/-- Start slot of share `j`'s window in bucket `b` (`ftab[b] = starts[b] + before[b]`). -/
def fusedLo {σ : ℕ} (counts : Fin σ → ℕ) (pref : ℕ → Fin σ → ℕ) (j : ℕ) (b : Fin σ) : ℕ :=
  bucketStart counts b + pref j b

/-- Exclusive end slot of share `j`'s window in bucket `b` (`lim[b] = starts[b] + after[b]`). -/
def fusedHi {σ : ℕ} (counts : Fin σ → ℕ) (pref : ℕ → Fin σ → ℕ) (j : ℕ) (b : Fin σ) : ℕ :=
  bucketStart counts b + pref (j + 1) b

/-- **In-Bounds Window Invariant (`src/coop.rs:479, 639`)**: every share window lies inside `[0, n)`. -/
theorem fusedWindow_le_n {σ n k : ℕ} {counts : Fin σ → ℕ} {pref : ℕ → Fin σ → ℕ}
    (hv : ValidFusedWindows n k counts pref) {j : ℕ} (hj : j < k) (b : Fin σ) :
    fusedLo counts pref j b ≤ fusedHi counts pref j b ∧ fusedHi counts pref j b ≤ n := by
  have h1 : pref j b ≤ pref (j + 1) b := hv.mono j (j + 1) (Nat.le_succ j) hj b
  have h2 : pref (j + 1) b ≤ counts b := by
    rw [← hv.end_eq b]; exact hv.mono (j + 1) k hj le_rfl b
  have h3 := bucketStart_add_le_total counts b
  rw [hv.sum_eq] at h3
  unfold fusedLo fusedHi
  omega

/-- **Pairwise Disjointness of Parallel Write Windows (`src/coop.rs:479-480, 639-642`)**:
for any two distinct `(share, byte)` pairs `(j₁, b₁) ≠ (j₂, b₂)` with `j₁, j₂ < k`, no slot
index `s` can belong to both `[fusedLo j₁ b₁, fusedHi j₁ b₁)` and `[fusedLo j₂ b₂, fusedHi j₂ b₂)`.
This formally establishes data-race freedom of `FusedBuild::share`'s raw-pointer writes. -/
theorem fusedWindow_disjoint {σ n k : ℕ} {counts : Fin σ → ℕ} {pref : ℕ → Fin σ → ℕ}
    (hv : ValidFusedWindows n k counts pref)
    {j₁ j₂ : ℕ} (hj₁ : j₁ < k) (hj₂ : j₂ < k) {b₁ b₂ : Fin σ}
    (hne : (j₁, b₁) ≠ (j₂, b₂)) {s : ℕ}
    (hs₁ : fusedLo counts pref j₁ b₁ ≤ s ∧ s < fusedHi counts pref j₁ b₁)
    (hs₂ : fusedLo counts pref j₂ b₂ ≤ s ∧ s < fusedHi counts pref j₂ b₂) :
    False := by
  unfold fusedLo fusedHi at hs₁ hs₂
  rcases lt_trichotomy b₁ b₂ with hblt | rfl | hbgt
  · have hbound := bucketStart_add_le_bucketStart counts hblt
    have hp1 : pref (j₁ + 1) b₁ ≤ counts b₁ := by
      rw [← hv.end_eq b₁]; exact hv.mono (j₁ + 1) k hj₁ le_rfl b₁
    omega
  · have hjne : j₁ ≠ j₂ := fun h => hne (by simp [h])
    rcases lt_trichotomy j₁ j₂ with hjlt | heq | hjgt
    · have hmono := hv.mono (j₁ + 1) j₂ hjlt (le_of_lt hj₂) b₁
      omega
    · exact absurd heq hjne
    · have hmono := hv.mono (j₂ + 1) j₁ hjgt (le_of_lt hj₁) b₁
      omega
  · have hbound := bucketStart_add_le_bucketStart counts hbgt
    have hp2 : pref (j₂ + 1) b₂ ≤ counts b₂ := by
      rw [← hv.end_eq b₂]; exact hv.mono (j₂ + 1) k hj₂ le_rfl b₂
    omega

/-- Pack 8 bytes into a little-endian 64-bit word (`read_u64` in `src/bwt.rs`, `src/coop.rs:650`). -/
def packU64 (f : Fin 8 → UInt8) : BitVec 64 :=
  (f 7).toBitVec ++ (f 6).toBitVec ++ (f 5).toBitVec ++ (f 4).toBitVec ++
  (f 3).toBitVec ++ (f 2).toBitVec ++ (f 1).toBitVec ++ (f 0).toBitVec

private theorem append8_lt {w : ℕ} (x : BitVec w) (y : BitVec 8) {j : ℕ} (hj : j < 8) :
    (x ++ y).getLsbD j = y.getLsbD j := by
  simp [BitVec.getLsbD_append, hj]

private theorem append8_ge {w : ℕ} (x : BitVec w) (y : BitVec 8) {j : ℕ} (hj : ¬ j < 8) :
    (x ++ y).getLsbD j = x.getLsbD (j - 8) := by
  simp [BitVec.getLsbD_append, hj]

theorem packU64_getLsbD (f : Fin 8 → UInt8) (i : ℕ) (hi : i < 64) :
    (packU64 f).getLsbD i = (f ⟨i / 8, by omega⟩).toBitVec.getLsbD (i % 8) := by
  unfold packU64
  by_cases h0 : i < 8
  · rw [append8_lt _ _ h0]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h0]
  by_cases h1 : i - 8 < 8
  · rw [append8_lt _ _ h1]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h1]
  by_cases h2 : i - 8 - 8 < 8
  · rw [append8_lt _ _ h2]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h2]
  by_cases h3 : i - 8 - 8 - 8 < 8
  · rw [append8_lt _ _ h3]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h3]
  by_cases h4 : i - 8 - 8 - 8 - 8 < 8
  · rw [append8_lt _ _ h4]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h4]
  by_cases h5 : i - 8 - 8 - 8 - 8 - 8 < 8
  · rw [append8_lt _ _ h5]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h5]
  by_cases h6 : i - 8 - 8 - 8 - 8 - 8 - 8 < 8
  · rw [append8_lt _ _ h6]
    exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)
  rw [append8_ge _ _ h6]
  exact congrArg₂ BitVec.getLsbD (congrArg (fun j => (f j).toBitVec) (Fin.ext (by dsimp only; omega))) (by omega)

/-- **16-Equal-Byte SWAR Fast-Path Equivalence (`src/coop.rs:650-651`)**:
for any two 8-byte chunks `f, g : Fin 8 → UInt8` loaded as little-endian `u64` words `a, b`,
the single-instruction check `a == b && a == a.rotateLeft 8` holds IF AND ONLY IF all 16 bytes
in `f` and `g` are equal to `f 0`. -/
theorem swar16_equal_iff (f g : Fin 8 → UInt8) :
    (packU64 f = packU64 g ∧ packU64 f = (packU64 f).rotateLeft 8) ↔
      (∀ i : Fin 8, f i = f 0 ∧ g i = f 0) := by
  constructor
  · rintro ⟨hab, hrot⟩
    have hf_step : ∀ k : ℕ, (hk : k + 1 < 8) → f ⟨k + 1, hk⟩ = f ⟨k, by omega⟩ := by
      intro k hk
      apply UInt8.toBitVec_inj.mp
      apply BitVec.eq_of_getLsbD_eq
      intro b hb
      have hidx : (k + 1) * 8 + b < 64 := by omega
      have hbit := congrArg (fun v : BitVec 64 => v.getLsbD ((k + 1) * 8 + b)) hrot
      rw [packU64_getLsbD f _ hidx, BitVec.getLsbD_rotateLeft] at hbit
      have hnotlt : ¬ ((k + 1) * 8 + b < 8 % 64) := by omega
      simp only [hidx, decide_true, Bool.true_and, hnotlt, ↓reduceIte] at hbit
      have hsub : (k + 1) * 8 + b - 8 % 64 = k * 8 + b := by omega
      rw [hsub, packU64_getLsbD f _ (by omega)] at hbit
      have hd1 : ((k + 1) * 8 + b) / 8 = k + 1 := by omega
      have hm1 : ((k + 1) * 8 + b) % 8 = b := by omega
      have hd2 : (k * 8 + b) / 8 = k := by omega
      have hm2 : (k * 8 + b) % 8 = b := by omega
      simpa only [hd1, hm1, hd2, hm2] using hbit
    have hf_all : ∀ k : ℕ, (hk : k < 8) → f ⟨k, hk⟩ = f 0 := by
      intro k
      induction k with
      | zero => intro _; rfl
      | succ k' ih => intro hk; rw [hf_step k' hk, ih (by omega)]
    have hfg : ∀ i : Fin 8, g i = f i := by
      intro i
      apply UInt8.toBitVec_inj.mp
      apply BitVec.eq_of_getLsbD_eq
      intro b hb
      have hidx : i.val * 8 + b < 64 := by omega
      have hbit := congrArg (fun v : BitVec 64 => v.getLsbD (i.val * 8 + b)) hab.symm
      rw [packU64_getLsbD g _ hidx, packU64_getLsbD f _ hidx] at hbit
      have hd : (i.val * 8 + b) / 8 = i.val := by omega
      have hm : (i.val * 8 + b) % 8 = b := by omega
      simpa only [hd, hm, Fin.eta] using hbit
    intro i
    have hfi := hf_all i.val i.isLt
    exact ⟨hfi, by rw [hfg i, hfi]⟩
  · intro hall
    have hfg : packU64 f = packU64 g := by
      apply BitVec.eq_of_getLsbD_eq
      intro i hi
      rw [packU64_getLsbD f i hi, packU64_getLsbD g i hi]
      obtain ⟨h1, h2⟩ := hall ⟨i / 8, by omega⟩
      rw [h1, h2]
    refine ⟨hfg, ?_⟩
    apply BitVec.eq_of_getLsbD_eq
    intro i hi
    rw [packU64_getLsbD f i hi, BitVec.getLsbD_rotateLeft]
    simp only [hi, decide_true, Bool.true_and]
    split_ifs with hlt
    · rw [packU64_getLsbD f _ (by omega)]
      have h1 := (hall ⟨i / 8, by omega⟩).1
      have h2 := (hall ⟨(64 - 8 % 64 + i) / 8, by omega⟩).1
      have hrem : (64 - 8 % 64 + i) % 8 = i % 8 := by omega
      rw [h1, h2, hrem]
    · rw [packU64_getLsbD f _ (by omega)]
      have h1 := (hall ⟨i / 8, by omega⟩).1
      have h2 := (hall ⟨(i - 8 % 64) / 8, by omega⟩).1
      have hrem : (i - 8 % 64) % 8 = i % 8 := by omega
      rw [h1, h2, hrem]

/-- Exact count of occurrences of symbol `b` in column `L : Fin n → Fin σ` within row range `[lo, hi)`. -/
def rangeCount {n σ : ℕ} (L : Fin n → Fin σ) (lo hi : ℕ) (b : Fin σ) : ℕ :=
  (Finset.univ.filter (fun i : Fin n => lo ≤ i.val ∧ i.val < hi ∧ L i = b)).card

theorem rangeCount_zero {n σ : ℕ} (L : Fin n → Fin σ) (b : Fin σ) :
    rangeCount L 0 0 b = 0 := by
  simp [rangeCount]

theorem rangeCount_split {n σ : ℕ} (L : Fin n → Fin σ) {a m c : ℕ} (h1 : a ≤ m) (h2 : m ≤ c)
    (b : Fin σ) :
    rangeCount L a c b = rangeCount L a m b + rangeCount L m c b := by
  unfold rangeCount
  rw [← Finset.card_union_of_disjoint]
  · congr 1
    ext i
    simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_union]
    omega
  · rw [Finset.disjoint_left]
    intro i hi1 hi2
    simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hi1 hi2
    omega

/-- **Self-Certifying Telescoping Theorem (`src/coop.rs:481-486, 680-704`)**:
Suppose `counts` and `pref` pass `check_inputs` (`ValidFusedWindows n k counts pref`) on any
monotonic share boundaries `e 0 = 0 ≤ e 1 ≤ ... ≤ e k = n`. If every share `j < k` passes its
end-check `ftab == lim` — i.e., `pref (j + 1) b - pref j b = rangeCount L (e j) (e (j + 1)) b`
for every `j < k` and every symbol `b` — then WITHOUT assuming the checkpoints or counts were
honest a priori:
1. For every boundary `j ≤ k` and every `b`, `pref j b = rangeCount L 0 (e j) b`;
2. `counts b = rangeCount L 0 n b` (global counts are exact);
3. For every row `i : Fin n` in share `j` (`e j ≤ i < e (j + 1)`), the slot written by share `j`
   is `fusedLo counts pref j (L i) + rangeCount L (e j) i (L i) = (lf L i).val`! -/
theorem fusedBuild_allPassed_telescoping {n σ k : ℕ}
    (L : Fin n → Fin σ) (counts : Fin σ → ℕ) (pref : ℕ → Fin σ → ℕ) (e : ℕ → ℕ)
    (hv : ValidFusedWindows n k counts pref)
    (he0 : e 0 = 0) (hek : e k = n) (hemono : ∀ j₁ j₂, j₁ ≤ j₂ → e j₁ ≤ e j₂)
    (hpass : ∀ j < k, ∀ b : Fin σ,
      pref j b + rangeCount L (e j) (e (j + 1)) b = pref (j + 1) b) :
    (∀ j ≤ k, ∀ b : Fin σ, pref j b = rangeCount L 0 (e j) b) ∧
    (∀ b : Fin σ, counts b = rangeCount L 0 n b) := by
  have htel : ∀ j ≤ k, ∀ b : Fin σ, pref j b = rangeCount L 0 (e j) b := by
    intro j
    induction j with
    | zero =>
      intro _ b
      rw [hv.zero_eq b, he0, rangeCount_zero]
    | succ j' ih =>
      intro hj b
      have hj' : j' < k := hj
      rw [← hpass j' hj' b, ih (le_of_lt hj') b]
      rw [← rangeCount_split L (Nat.zero_le (e j')) (hemono j' (j' + 1) (Nat.le_succ j')) b]
  refine ⟨htel, fun b => ?_⟩
  rw [← hv.end_eq b, htel k le_rfl b, hek]

/-- Explicit characterization of `(lf L i).val` as `bucketStart (trueCounts L) (L i) + rangeCount L 0 i (L i)`:
mirrors `LeanBwt.lf` (`Tuple.sort L` inverse) directly via `LeanBwt.lf_val_eq_count`. -/
theorem lf_val_eq_bucketStart_add_rangeCount {n σ : ℕ} (L : Fin n → Fin σ) (i : Fin n) :
    (lf L i).val =
      bucketStart (fun b => rangeCount L 0 n b) (L i) + rangeCount L 0 i.val (L i) := by
  rw [lf_val_eq_count L i]
  congr 1
  · unfold bucketStart rangeCount
    rw [← Finset.card_biUnion]
    · congr 1
      ext x
      simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_biUnion]
      constructor
      · intro hlt
        exact ⟨L x, hlt, Nat.zero_le _, x.isLt, rfl⟩
      · rintro ⟨a, ha, _, _, rfl⟩
        exact ha
    · intro a _ b _ hab
      change Disjoint _ _
      rw [Finset.disjoint_left]
      intro x hx1 hx2
      simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hx1 hx2
      exact hab (hx1.2.2.symm.trans hx2.2.2)
  · unfold rangeCount
    congr 1
    ext x
    simp only [Finset.mem_filter, Finset.mem_univ, true_and, Fin.lt_def]
    exact ⟨fun ⟨h1, h2⟩ => ⟨Nat.zero_le _, h2, h1⟩, fun ⟨_, h2, h1⟩ => ⟨h1, h2⟩⟩

/-- **Schedule-Independent Parallel `FusedBuild` Correctness Theorem (`src/coop.rs:488-705`)**:
under `ValidFusedWindows` and share end-check acceptance (`ftab == lim` on all `k` shares),
every row `i : Fin n` is written by its unique share `j` into slot `(lf L i).val`, so the
resulting `TVector` maps every slot `s : Fin n` to `Tuple.sort L s = Ψ(s)` regardless of the
order or interleaving in which shares execute! -/
theorem fusedBuild_allPassed_eq_psi {n σ k : ℕ}
    (L : Fin n → Fin σ) (counts : Fin σ → ℕ) (pref : ℕ → Fin σ → ℕ) (e : ℕ → ℕ)
    (hv : ValidFusedWindows n k counts pref)
    (he0 : e 0 = 0) (hek : e k = n) (hemono : ∀ j₁ j₂, j₁ ≤ j₂ → e j₁ ≤ e j₂)
    (hpass : ∀ j < k, ∀ b : Fin σ,
      pref j b + rangeCount L (e j) (e (j + 1)) b = pref (j + 1) b)
    (table : Fin n → Fin n)
    (hwrites : ∀ (j : Fin k) (i : Fin n), e j.val ≤ i.val → i.val < e (j.val + 1) →
      let slot := fusedLo counts pref j.val (L i) + rangeCount L (e j.val) i.val (L i)
      ∃ hs : slot < n, table ⟨slot, hs⟩ = i) :
    ∀ s : Fin n, table s = Tuple.sort L s := by
  obtain ⟨htel, hcnt⟩ := fusedBuild_allPassed_telescoping L counts pref e hv he0 hek hemono hpass
  have hslot_eq : ∀ (j : Fin k) (i : Fin n), e j.val ≤ i.val → i.val < e (j.val + 1) →
      fusedLo counts pref j.val (L i) + rangeCount L (e j.val) i.val (L i) = (lf L i).val := by
    intro j i hlo _
    rw [lf_val_eq_bucketStart_add_rangeCount L i]
    unfold fusedLo
    have hcnt_fun : counts = fun b => rangeCount L 0 n b := funext hcnt
    rw [hcnt_fun, htel j.val (le_of_lt j.isLt) (L i), Nat.add_assoc,
      ← rangeCount_split L (Nat.zero_le _) hlo (L i)]
  intro s
  set i := Tuple.sort L s
  have hlf_i : lf L i = s := (Tuple.sort L).symm_apply_apply s
  obtain ⟨j, ⟨hlo, hhi⟩, _⟩ := mono_partition_exists_unique e he0 hek hemono i.isLt
  obtain ⟨hs, htab⟩ := hwrites j i hlo hhi
  have hseq : (⟨fusedLo counts pref j.val (L i) + rangeCount L (e j.val) i.val (L i), hs⟩ : Fin n) = s := by
    apply Fin.ext
    dsimp only
    rw [hslot_eq j i hlo hhi, hlf_i]
  rw [← hseq]
  exact htab

end FusedBuildParallelSort

section RunsBuildAndCooperative

/-- Pre-fill `runs::cuts_tile` invariant (`src/coop.rs:717, 755`):
`P` run pieces grouped into `shares` ranges via `pieceEdge P shares j = P * j / shares`, with
monotone row starts `row : ℕ → ℕ` (`row 0 = 0`, `row P = n`) and monotone bucket cursors
`cur : ℕ → Fin σ → ℕ` (`cur 0 b = bucketStart counts b`, `cur P b = bucketStart counts b + counts b`). -/
def pieceEdge (P shares j : ℕ) : ℕ :=
  if shares ≤ j then P else P * j / shares

theorem pieceEdge_zero (P shares : ℕ) (hs : 0 < shares) :
    pieceEdge P shares 0 = 0 := by
  have hnot : ¬ shares ≤ 0 := by omega
  simp [pieceEdge, hnot]

theorem pieceEdge_ge {P shares j : ℕ} (h : shares ≤ j) :
    pieceEdge P shares j = P := by
  simp [pieceEdge, h]

theorem pieceEdge_mono {P shares j₁ j₂ : ℕ} (hle : j₁ ≤ j₂) :
    pieceEdge P shares j₁ ≤ pieceEdge P shares j₂ := by
  unfold pieceEdge
  split_ifs with h1 h2
  · exact le_rfl
  · omega
  · have hlt : P * j₁ < P * shares ∨ P = 0 := by
      by_cases hP : P = 0
      · exact Or.inr hP
      · exact Or.inl (Nat.mul_lt_mul_of_pos_left (not_le.mp h1) (Nat.pos_of_ne_zero hP))
    rcases hlt with hmul | rfl
    · exact le_of_lt (Nat.div_lt_of_lt_mul (by rwa [Nat.mul_comm shares P]))
    · simp
  · exact Nat.div_le_div_right (Nat.mul_le_mul_left P hle)

/-- **Self-Certifying Parallel `RunsBuild` LF-Table Theorem (`src/coop.rs:707-880`)**:
if `row` tiles `[0, n)` across `k` shares and every share `j < k` fills its own disjoint row
slice `[row(pieceEdge j), row(pieceEdge (j+1)))` using cursor start `cur(pieceEdge j)` and
passes its end check `cur(pieceEdge j, b) + rangeCount L lo hi b = cur(pieceEdge (j+1), b)`,
then every share writes `LF(i)` at row `i` (disjointly across shares), so the completed table
equals `lf L` everywhere! -/
theorem runsBuild_allPassed_eq_lf {n σ k : ℕ}
    (L : Fin n → Fin σ) (counts : Fin σ → ℕ)
    (e : ℕ → ℕ) (cur : ℕ → Fin σ → ℕ)
    (he0 : e 0 = 0) (hek : e k = n) (hemono : ∀ j₁ j₂, j₁ ≤ j₂ → e j₁ ≤ e j₂)
    (hcur0 : ∀ b, cur 0 b = bucketStart counts b)
    (hcurk : ∀ b, cur k b = bucketStart counts b + counts b)
    (hpass : ∀ j < k, ∀ b : Fin σ,
      cur j b + rangeCount L (e j) (e (j + 1)) b = cur (j + 1) b)
    (table : Fin n → Fin n)
    (hwrites : ∀ (j : Fin k) (i : Fin n), e j.val ≤ i.val → i.val < e (j.val + 1) →
      (table i).val = cur j.val (L i) + rangeCount L (e j.val) i.val (L i)) :
    ∀ i : Fin n, table i = lf L i := by
  have htel : ∀ j ≤ k, ∀ b : Fin σ, cur j b = bucketStart counts b + rangeCount L 0 (e j) b := by
    intro j
    induction j with
    | zero =>
      intro _ b
      rw [hcur0 b, he0, rangeCount_zero, Nat.add_zero]
    | succ j' ih =>
      intro hj b
      have hj' : j' < k := hj
      rw [← hpass j' hj' b, ih (le_of_lt hj') b, Nat.add_assoc,
        ← rangeCount_split L (Nat.zero_le (e j')) (hemono j' (j' + 1) (Nat.le_succ j')) b]
  have hcnt : ∀ b : Fin σ, counts b = rangeCount L 0 n b := by
    intro b
    have h1 := htel k le_rfl b
    rw [hcurk b, hek] at h1
    omega
  intro i
  obtain ⟨j, ⟨hlo, hhi⟩, _⟩ := mono_partition_exists_unique e he0 hek hemono i.isLt
  apply Fin.ext
  rw [hwrites j i hlo hhi, htel j.val (le_of_lt j.isLt) (L i), Nat.add_assoc,
    ← rangeCount_split L (Nat.zero_le _) hlo (L i), lf_val_eq_bucketStart_add_rangeCount L i]
  have hcnt_fun : counts = fun b => rangeCount L 0 n b := funext hcnt
  rw [hcnt_fun]

/-- Mode chosen by `bwt::Cooperative<K>` (`src/bwt.rs`, `src/coop.rs`):
- `fwdCoop`: `FusedBuild` (`Ψ`) + `RoomWalk::new` + `assemble`
- `backRunsCoop`: `RunsBuild` (`LF`) + `RoomWalk::new_back` + `assemble_reversed` (with `repeat_cycle`)
- `fallbackSegmented`: single-thread `Segmented` fallback (when `K < 2 ∨ n < MIN_COOP ∨ build_err ∨ pool_err`). -/
inductive CoopRoute where
  | fwdCoop
  | backRunsCoop
  | fallbackSegmented
  deriving DecidableEq, Repr

/-- Unified execution of `bwt::Cooperative<K>` across all three internal paths, using the
verified multi-lane first-return stitching theorems from `MultiLaneStitch.lean`. -/
noncomputable def runCooperative {n : ℕ} {α : Type*} [LinearOrder α]
    (route : CoopRoute) (L : Fin n → α) (origPtr : Fin n)
    (Afwd : Set (Fin n)) [DecidablePred (· ∈ Afwd)] (hAfwd : Tuple.sort L origPtr ∈ Afwd)
    (Aback : Set (Fin n)) [DecidablePred (· ∈ Aback)] (hAback : origPtr ∈ Aback) : List α :=
  match route with
  | .fwdCoop | .fallbackSegmented =>
    let ψ := Tuple.sort L
    let r0 := ψ origPtr
    let q := Function.minimalPeriod (firstReturn ψ Afwd) ⟨r0, hAfwd⟩
    repeatDoubling n (cycleSegWords ψ (fun r => [L r]) Afwd r0 hAfwd q)
  | .backRunsCoop =>
    let f := lf L
    let q := Function.minimalPeriod (firstReturn f Aback) ⟨origPtr, hAback⟩
    repeatDoubling n (cycleSegWords f (fun r => [L r]) Aback origPtr hAback q).reverse

/-- **Cooperative Engine Equivalence Theorem (Arbitrary Columns)**:
on EVERY column `(L, origPtr)` — including non-BWT / corrupt multi-cycle columns — all three
paths of `bwt::Cooperative<K>` (`FusedBuild` forward walk, `RunsBuild` backward walk with
`repeat_cycle`, and `Segmented` fallback) produce the EXACT same `n`-byte output as the
reference `Ψ`-walk! -/
theorem cooperative_eq_walk {n : ℕ} {α : Type*} [LinearOrder α]
    (route : CoopRoute) (L : Fin n → α) (origPtr : Fin n)
    (Afwd : Set (Fin n)) [DecidablePred (· ∈ Afwd)] (hAfwd : Tuple.sort L origPtr ∈ Afwd)
    (Aback : Set (Fin n)) [DecidablePred (· ∈ Aback)] (hAback : origPtr ∈ Aback) :
    runCooperative route L origPtr Afwd hAfwd Aback hAback =
      List.ofFn (fun j : Fin n => L ((Tuple.sort L)^[j.val + 1] origPtr)) := by
  cases route with
  | fwdCoop => exact assembleForward_eq_walk L origPtr Afwd hAfwd
  | fallbackSegmented => exact assembleForward_eq_walk L origPtr Afwd hAfwd
  | backRunsCoop => exact assembleReversed_eq_walk L origPtr Aback hAback

/-- **Cooperative Engine BWT Inversion Theorem**: on every non-empty BWT block `t : Fin n → α`,
all paths of `bwt::Cooperative<K>` recover `List.ofFn t` exactly. -/
theorem cooperative_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α]
    (route : CoopRoute) (t : Fin n → α)
    (Afwd : Set (Fin n)) [DecidablePred (· ∈ Afwd)]
    (hAfwd : Tuple.sort (bwtLast t) (bwtOrigPtr t) ∈ Afwd)
    (Aback : Set (Fin n)) [DecidablePred (· ∈ Aback)] (hAback : bwtOrigPtr t ∈ Aback) :
    runCooperative route (bwtLast t) (bwtOrigPtr t) Afwd hAfwd Aback hAback = List.ofFn t := by
  rw [cooperative_eq_walk route (bwtLast t) (bwtOrigPtr t) Afwd hAfwd Aback hAback]
  congr 1
  funext j
  exact bwtLast_iterate_psi_origPtr t j

end RunsBuildAndCooperative

section SeqRoutedAndEntryDispatch

/-- Explicit BWT-entry malformed-input error matching `ErrorKind::BadOrigPtr`
(`src/lib.rs:382, 596-598, 632-634, 688-690, 722-724`). -/
inductive BwtEntryError where
  | badOrigPtr
  deriving DecidableEq, Repr

/-- Canonical reference BWT inverse on an arbitrary byte list `L` and raw `origPtr : ℕ`, with
explicit malformed-input semantics (`origPtr ≥ L.length`, including empty `L = []`). -/
noncomputable def canonicalBwtInverse {α : Type*} [LinearOrder α] (L : List α) (origPtr : ℕ) :
    Except BwtEntryError (List α) :=
  if h : origPtr < L.length then
    .ok (List.ofFn (invertBWT (fun i : Fin L.length => L[i]) ⟨origPtr, h⟩))
  else
    .error .badOrigPtr

/-- `open::sym_open` (`src/open.rs:3009-3011`): `syms.len() * 100 < max_len * 32`. -/
def symOpen (symsLen maxLen : ℕ) : Bool :=
  decide (symsLen * 100 < maxLen * 32)

/-- `open::sym_open_compact` (`src/open.rs:3016-3018`): `(compactBytes.len() + 1) * 100 < max_len * 32`. -/
def symOpenCompact (compactBytesLen maxLen : ℕ) : Bool :=
  decide ((compactBytesLen + 1) * 100 < maxLen * 32)

/-- Exact equivalence of `sym_open` and `sym_open_compact` when `syms.len() = compactBytes.len() + 1`
(compact symbols omit the implicit end-of-block symbol, `src/open.rs:3013-3018`). -/
theorem symOpenCompact_eq_symOpen (compactBytesLen maxLen : ℕ) :
    symOpenCompact compactBytesLen maxLen = symOpen (compactBytesLen + 1) maxLen := rfl

/-- `OpenCells::cap` admission predicate (`src/open.rs:2700-2735, 3020-3022`):
`0 < n ≤ 900_000`, `origPtr < n`, `1/64 ≤ r/n < 0.21`. -/
def openCellsCapAdmit (records n origPtr : ℕ) : Bool :=
  decide (0 < n ∧ n ≤ 900000 ∧ origPtr < n ∧ records * 64 ≥ n ∧ records * 100 < n * 21)

/-- `SeqRouted::takes_open` (`src/open.rs:3054-3056`): routes to `OpenCells` iff both
`sym_open` and `OpenCells::cap` hold; otherwise routes to `Cells`. -/
def seqRoutedTakesOpen (symOpenFlag : Bool) (records n origPtr : ℕ) : Bool :=
  symOpenFlag && openCellsCapAdmit records n origPtr

/-- Every shipped BWT engine reachable through `decode`, `decode_with`, `decode_blocks`,
`decode_block`, `decode_block_compact`, `decode_routed_block_compact`, and `BzReader`
(`src/lib.rs:585-726`, `src/open.rs:3025-3160`). -/
inductive ShippedEngine where
  | seqRouted (symOpenFlag : Bool) (records : ℕ)
  | openCells
  | cells
  | lazyCells
  | cooperative (route : CoopRoute)
  | segmented
  deriving DecidableEq, Repr

/-- Abstract oracle bundle representing the fast-path attempts for an engine (`OpenCells` /
`Cells` / `LazyCells` may return `.ok out` when sound or refuse and fall back). -/
structure EngineFastPaths (α : Type*) where
  openAttempt : Option (List α)
  cellsAttempt : Except CellsRefusal (List α)
  lazyAttempt : Except CellsRefusal (List α)

/-- Soundness condition on fast-path attempts for a valid block `(L, origPtr < L.length)`:
whenever any fast path succeeds without refusing, it returns the canonical inverse BWT
(established for `OpenLanes` by `openLanesPipeline_eq_tourReadout` and for `Cells`/`LazyCells`
by `cellsStep_commutes_wordIET` + `lazyStep_eq_eagerStep` + `cellsStart_eq_readout` +
`runCopyQueue_eq_target`). -/
def EngineFastPaths.Sound {α : Type*} [LinearOrder α]
    (fp : EngineFastPaths α) (L : List α) {origPtr : ℕ} (h : origPtr < L.length) : Prop :=
  let canon := List.ofFn (invertBWT (fun i : Fin L.length => L[i]) ⟨origPtr, h⟩)
  (∀ out, fp.openAttempt = some out → out = canon) ∧
  (∀ out, fp.cellsAttempt = .ok out → out = canon) ∧
  (∀ out, fp.lazyAttempt = .ok out → out = canon)

/-- Full calling-thread block-entry dispatcher (`src/lib.rs:585-726`, `src/open.rs:3109-3160`):
checks `origPtr < L.length` FIRST (returning `BadOrigPtr` uniformly on both run-route and
column-route), then dispatches through `SeqRouted`, `OpenCells`, `Cells`, `LazyCells`,
`Cooperative`, or `Segmented`, falling back safely on any fast-path refusal. -/
noncomputable def dispatchBlock {α : Type*} [LinearOrder α]
    (engine : ShippedEngine) (fp : EngineFastPaths α)
    (L : List α) (origPtr : ℕ) : Except BwtEntryError (List α) :=
  if h : origPtr < L.length then
    let Lfn : Fin L.length → α := fun i => L[i]
    let op : Fin L.length := ⟨origPtr, h⟩
    let r0 := Tuple.sort Lfn op
    let Afwd : Set (Fin L.length) := {r0}
    let Aback : Set (Fin L.length) := {op}
    let segFallback :=
      let ψ := Tuple.sort Lfn
      let q := Function.minimalPeriod (firstReturn ψ Afwd) ⟨r0, Set.mem_singleton r0⟩
      repeatDoubling L.length (cycleSegWords ψ (fun r => [Lfn r]) Afwd r0 (Set.mem_singleton r0) q)
    let runCells := cellsWithFallback fp.cellsAttempt segFallback
    let runOpen :=
      match fp.openAttempt with
      | some out => out
      | none => segFallback
    .ok <| match engine with
      | .seqRouted symFlag recs =>
        if seqRoutedTakesOpen symFlag recs L.length origPtr then runOpen else runCells
      | .openCells => runOpen
      | .cells => runCells
      | .lazyCells => cellsWithFallback fp.lazyAttempt segFallback
      | .cooperative route =>
        runCooperative route Lfn op Afwd (Set.mem_singleton r0) Aback (Set.mem_singleton op)
      | .segmented => segFallback
  else
    .error .badOrigPtr

/-- **Uniform Malformed-Input `BadOrigPtr` Theorem (`src/lib.rs:596, 632, 688, 722`)**:
for EVERY shipped engine and calling-thread entry point, `dispatchBlock` fails with
`.error .badOrigPtr` IF AND ONLY IF `L.length ≤ origPtr` (including `L = []`). -/
theorem dispatchBlock_badOrigPtr_iff {α : Type*} [LinearOrder α]
    (engine : ShippedEngine) (fp : EngineFastPaths α) (L : List α) (origPtr : ℕ) :
    dispatchBlock engine fp L origPtr = .error .badOrigPtr ↔ L.length ≤ origPtr := by
  unfold dispatchBlock
  split_ifs with h
  · constructor
    · intro heq; cases heq
    · intro hle; omega
  · constructor
    · intro _; omega
    · intro _; rfl

/-- **Total Calling-Thread Dispatch Equivalence Theorem (Arbitrary Columns)**:
for EVERY shipped engine (`SeqRouted`, `OpenCells`, `Cells`, `LazyCells`, `Cooperative`,
`Segmented`), EVERY `sym_open` / `OpenCells::cap` / refusal combination, EVERY arbitrary column
`L : List α`, and EVERY raw `origPtr : ℕ`, `dispatchBlock` returns the EXACT same
`Except BwtEntryError (List α)` as `canonicalBwtInverse L origPtr`! -/
theorem dispatchBlock_eq_canonical {α : Type*} [LinearOrder α]
    (engine : ShippedEngine) (fp : EngineFastPaths α) (L : List α) (origPtr : ℕ)
    (hsound : ∀ h : origPtr < L.length, fp.Sound L h) :
    dispatchBlock engine fp L origPtr = canonicalBwtInverse L origPtr := by
  unfold dispatchBlock canonicalBwtInverse
  split_ifs with h
  · obtain ⟨hopen, hcells, hlazy⟩ := hsound h
    let Lfn : Fin L.length → α := fun i => L[i]
    let op : Fin L.length := ⟨origPtr, h⟩
    have hcanon_eq :
        List.ofFn (fun j : Fin L.length => Lfn ((Tuple.sort Lfn)^[j.val + 1] op)) =
        List.ofFn (invertBWT Lfn op) := by
      congr 1; funext j; exact (invertBWT_eq_walk Lfn op j).symm
    have hseg :
        repeatDoubling L.length
          (cycleSegWords (Tuple.sort Lfn) (fun r => [Lfn r]) {Tuple.sort Lfn op}
            (Tuple.sort Lfn op) (Set.mem_singleton _)
            (Function.minimalPeriod (firstReturn (Tuple.sort Lfn) {Tuple.sort Lfn op})
              ⟨Tuple.sort Lfn op, Set.mem_singleton _⟩)) =
        List.ofFn (invertBWT Lfn op) := by
      rw [assembleForward_eq_walk Lfn op {Tuple.sort Lfn op} (Set.mem_singleton _), hcanon_eq]
    have hrunOpen : (match fp.openAttempt with
        | some out => out
        | none => repeatDoubling L.length
          (cycleSegWords (Tuple.sort Lfn) (fun r => [Lfn r]) {Tuple.sort Lfn op}
            (Tuple.sort Lfn op) (Set.mem_singleton _)
            (Function.minimalPeriod (firstReturn (Tuple.sort Lfn) {Tuple.sort Lfn op})
              ⟨Tuple.sort Lfn op, Set.mem_singleton _⟩))) =
        List.ofFn (invertBWT Lfn op) := by
      cases ho : fp.openAttempt with
      | some out => exact hopen out ho
      | none => exact hseg
    have hrunCells : cellsWithFallback fp.cellsAttempt
        (repeatDoubling L.length
          (cycleSegWords (Tuple.sort Lfn) (fun r => [Lfn r]) {Tuple.sort Lfn op}
            (Tuple.sort Lfn op) (Set.mem_singleton _)
            (Function.minimalPeriod (firstReturn (Tuple.sort Lfn) {Tuple.sort Lfn op})
              ⟨Tuple.sort Lfn op, Set.mem_singleton _⟩))) =
        List.ofFn (invertBWT Lfn op) := by
      rw [cellsWithFallback_eq_walk Lfn op {Tuple.sort Lfn op} (Set.mem_singleton _)
        fp.cellsAttempt hcells, hcanon_eq]
    dsimp only
    congr 1
    cases engine with
    | seqRouted symFlag recs =>
      dsimp only
      split_ifs
      · exact hrunOpen
      · exact hrunCells
    | openCells => exact hrunOpen
    | cells => exact hrunCells
    | lazyCells =>
      dsimp only
      rw [cellsWithFallback_eq_walk Lfn op {Tuple.sort Lfn op} (Set.mem_singleton _)
        fp.lazyAttempt hlazy, hcanon_eq]
    | cooperative route =>
      dsimp only
      rw [cooperative_eq_walk route Lfn op {Tuple.sort Lfn op} (Set.mem_singleton _)
        {op} (Set.mem_singleton _), hcanon_eq]
    | segmented => exact hseg
  · rfl

/-- **End-to-End BWT Recovery Across All Shipped Engines**: on every non-empty BWT block
`t : Fin n → α`, every shipped engine and entry route recovers `.ok (List.ofFn t)`. -/
theorem dispatchBlock_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α]
    (engine : ShippedEngine) (fp : EngineFastPaths α) (t : Fin n → α)
    (hsound : ∀ h : (bwtOrigPtr t).val < (List.ofFn (bwtLast t)).length,
      fp.Sound (List.ofFn (bwtLast t)) h) :
    dispatchBlock engine fp (List.ofFn (bwtLast t)) (bwtOrigPtr t).val = .ok (List.ofFn t) := by
  rw [dispatchBlock_eq_canonical engine fp (List.ofFn (bwtLast t)) (bwtOrigPtr t).val hsound]
  unfold canonicalBwtInverse
  have hlt : (bwtOrigPtr t).val < (List.ofFn (bwtLast t)).length := by
    rw [List.length_ofFn]; exact (bwtOrigPtr t).isLt
  simp only [hlt, ↓reduceDIte]
  congr 1
  have hlen : (List.ofFn (bwtLast t)).length = n := List.length_ofFn
  apply List.ext_getElem
  · simp [hlen]
  · intro i hi1 hi2
    simp only [List.getElem_ofFn]
    have hi_n : i < n := by simpa using hi2
    have hi_l : i < (List.ofFn (bwtLast t)).length := by omega
    change invertBWT (fun j : Fin (List.ofFn (bwtLast t)).length => (List.ofFn (bwtLast t))[j])
      ⟨(bwtOrigPtr t).val, hlt⟩ ⟨i, hi_l⟩ = t ⟨i, hi_n⟩
    have hfun : (fun j : Fin (List.ofFn (bwtLast t)).length => (List.ofFn (bwtLast t))[j]) =
        fun j => bwtLast t (Fin.cast hlen j) := by
      funext j
      simp [Fin.cast]
    have hinv : ∀ (L₁ : Fin n → α) (p₁ : Fin n) (m : ℕ) (hm : m = n) (j : Fin m),
        invertBWT (fun r : Fin m => L₁ (Fin.cast hm r)) (Fin.cast hm.symm p₁) j =
          invertBWT L₁ p₁ (Fin.cast hm j) := by
      intro L₁ p₁ m hm j
      subst hm
      rfl
    have heq_p : (⟨(bwtOrigPtr t).val, hlt⟩ : Fin (List.ofFn (bwtLast t)).length) =
        Fin.cast hlen.symm (bwtOrigPtr t) := by
      apply Fin.ext; rfl
    rw [hfun, heq_p, hinv (bwtLast t) (bwtOrigPtr t) _ hlen ⟨i, hi_l⟩]
    simpa [Fin.cast] using congrFun (invertBWT_bwt t) ⟨i, hi_n⟩

end SeqRoutedAndEntryDispatch

end LeanBwt.CellsLanes
