module

public import LeanBwt.Inversion

/-!
# Euclidean Spiral Acceleration and `FlatSlice` Compact Word Tape

Formalizes two shipped Open-kernel induction accelerations on top of the existing
`LeanBwt.WordIET` / `LeanBwt.Elimination` / `LeanBwt.Inversion` proofs:

1. **Euclidean spiral contraction** (`src/open/endpoint.rs::eliminate::<true>`,
   `src/open/spirals.rs`, `src/open/endpoint/out_scratch_flat.rs`):
   When the two rightmost active pieces `x ≠ y` are adjacent on the winning side
   (`S.bot` ends with `[..., x, y]` with `aw > bw`, or `S.top` ends with `[..., y, x]`
   with `aw < bw`), `q = (aw - 1) / bw` (or `(bw - 1) / aw`) consecutive right-end
   elimination steps leave both piece orders unchanged and reduce the winner's width by
   `q * loser_width` while prepending/appending `q` copies of the winner's word via binary
   exponentiation (`wordPower`). We prove exact state identity
   `(spiralStep S).1 = WordIET.step^[(spiralStep S).2] S`, which immediately transfers
   `WordIET.WellFormed`, `WordIET.Represents π L`, and `tourReadout_bwt`.

2. **`FlatSlice` escaped-length flat word tape** (`src/open/endpoint/out_scratch_flat.rs:37-134`):
   Models the compact 32-bit handle encoding `(min len 8191 << 19) | offset` with 4-byte
   little-endian length escape when `len ≥ 8191`, proving exact atom decoding,
   append-only handle preservation, concatenation soundness, and monotonic failure for
   fallback to `induced_inline_short`.
-/

@[expose] public section

namespace LeanBwt.Settlement

section WordPower

variable {α : Type*}

/-- Binary exponentiation of a word by repeated squaring, matching `Elim::power` in
`src/open/endpoint.rs`. -/
def wordPower (w : List α) : ℕ → List α
  | 0 => []
  | q + 1 =>
    let half := wordPower w ((q + 1) / 2)
    if (q + 1) % 2 = 0 then half ++ half else w ++ (half ++ half)
termination_by q => q

private theorem replicate_flatten_add (a b : ℕ) (w : List α) :
    (List.replicate a w).flatten ++ (List.replicate b w).flatten =
      (List.replicate (a + b) w).flatten := by
  rw [← List.flatten_append, ← List.replicate_add]

/-- Binary exponentiation `wordPower w q` produces identically `(List.replicate q w).flatten`. -/
theorem wordPower_eq_replicate_flatten (w : List α) (q : ℕ) :
    wordPower w q = (List.replicate q w).flatten := by
  induction q using Nat.strong_induction_on with
  | _ n ih =>
    cases n with
    | zero => simp [wordPower]
    | succ k =>
      unfold wordPower
      have hlt : (k + 1) / 2 < k + 1 := Nat.div_lt_self (Nat.succ_pos k) (by decide)
      rw [ih ((k + 1) / 2) hlt]
      dsimp only
      split_ifs with hmod
      · rw [replicate_flatten_add]
        have hsum : (k + 1) / 2 + (k + 1) / 2 = k + 1 := by omega
        rw [hsum]
      · rw [replicate_flatten_add]
        have hsum : (k + 1) / 2 + (k + 1) / 2 = k := by omega
        rw [hsum]
        simp [List.replicate_succ]

/-- Length of `wordPower w q` is `q * w.length`. -/
theorem wordPower_length (w : List α) (q : ℕ) :
    (wordPower w q).length = q * w.length := by
  rw [wordPower_eq_replicate_flatten]
  induction q with
  | zero => simp
  | succ k ih =>
    simp [List.replicate_succ, ih, Nat.succ_mul, Nat.add_comm]

end WordPower

section SpiralStep

/-- Return the second-to-last element of a list, or `none` if length `< 2`.
Models `L::prev(a, tail, side)` in `src/open/endpoint.rs:432,443`. -/
def secondToLast? {ι : Type*} : List ι → Option ι
  | [] => none
  | [_] => none
  | [a, _] => some a
  | _ :: b :: rest => secondToLast? (b :: rest)

/-- If `secondToLast? l = some a`, then `l` ends with `[a, b]` for some `b`. -/
theorem eq_append_pair_of_secondToLast?_eq_some {ι : Type*} :
    ∀ {l : List ι} {a : ι}, secondToLast? l = some a →
      ∃ pref b, l = pref ++ [a, b]
  | [], _, h => by simp [secondToLast?] at h
  | [_], _, h => by simp [secondToLast?] at h
  | [x, y], a, h => by
    simp only [secondToLast?, Option.some.injEq] at h
    subst h
    exact ⟨[], y, rfl⟩
  | u :: v :: w :: rest, a, h => by
    simp only [secondToLast?] at h
    obtain ⟨pref, b, hEq⟩ := eq_append_pair_of_secondToLast?_eq_some h
    exact ⟨u :: pref, b, by simp [hEq]⟩

/-- Conversely, `secondToLast? (pref ++ [a, b]) = some a`. -/
theorem secondToLast?_append_pair {ι : Type*} (pref : List ι) (a b : ι) :
    secondToLast? (pref ++ [a, b]) = some a := by
  induction pref with
  | nil => rfl
  | cons u us ih =>
    cases us with
    | nil => rfl
    | cons v vs =>
      simpa [List.cons_append, secondToLast?] using ih

private theorem insertAfter_append_singleton_of_notMem {ι : Type*} [DecidableEq ι]
    {pref : List ι} {a b : ι} (ha : a ∉ pref) :
    insertAfter (pref ++ [a]) a b = pref ++ [a, b] := by
  induction pref with
  | nil => simp [insertAfter]
  | cons u us ih =>
    have hua : u ≠ a := fun hEq => ha (by simp [hEq])
    have hus : a ∉ us := fun hmem => ha (List.mem_cons_of_mem u hmem)
    simp [List.cons_append, insertAfter, hua, ih hus]

private theorem dropLast_append_pair {ι : Type*} (pref : List ι) (a b : ι) :
    (pref ++ [a, b]).dropLast = pref ++ [a] := by
  induction pref with
  | nil => rfl
  | cons u us ih =>
    simp [List.cons_append, List.dropLast_cons_of_ne_nil, ih]

private theorem getLast_append_pair {ι : Type*} (pref : List ι) (a b : ι) :
    (pref ++ [a, b]).getLast (by simp) = b := by
  induction pref with
  | nil => rfl
  | cons u us _ =>
    simp [List.cons_append]

private theorem notMem_of_nodup_append_pair {ι : Type*} {pref : List ι} {a b : ι}
    (hnd : (pref ++ [a, b]).Nodup) : a ∉ pref := by
  intro hmem
  have := (List.nodup_append.mp hnd).2.2
  exact this a hmem a (by simp) rfl

variable {α ι : Type*} [DecidableEq ι]

private theorem step_of_lt_aux {S : WordIET α ι} (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hlt : S.width (S.top.getLast htop) < S.width (S.bot.getLast hbot)) :
    S.step =
      { S with
        top := insertAfter S.top.dropLast (S.bot.getLast hbot) (S.top.getLast htop)
        width := Function.update S.width (S.bot.getLast hbot)
          (S.width (S.bot.getLast hbot) - S.width (S.top.getLast htop))
        word := Function.update S.word (S.top.getLast htop)
          (S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)) } := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons t ts =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs =>
      unfold WordIET.step
      simp only [hxy, ↓reduceIte, hlt]

private theorem step_of_gt_aux {S : WordIET α ι} (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hgt : S.width (S.bot.getLast hbot) < S.width (S.top.getLast htop)) :
    S.step =
      { S with
        bot := insertAfter S.bot.dropLast (S.top.getLast htop) (S.bot.getLast hbot)
        width := Function.update S.width (S.top.getLast htop)
          (S.width (S.top.getLast htop) - S.width (S.bot.getLast hbot))
        word := Function.update S.word (S.bot.getLast hbot)
          (S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)) } := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons t ts =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs =>
      have hnotlt : ¬ width ((t :: ts).getLast htop) < width ((b :: bs).getLast hbot) :=
        Nat.not_lt.mpr (le_of_lt hgt)
      unfold WordIET.step
      simp only [hxy, ↓reduceIte, hnotlt, hgt]

/-- One top-wins spiral step: when `S.bot = pref ++ [x, y]` with `x = S.top.getLast ≠ y`
and `S.width y < S.width x`, `WordIET.step` leaves both `top` and `bot` identical,
decrements `width x` by `width y`, and prepends `word x` to `word y`. -/
theorem topSpiral_one_step {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) {pref : List ι} {x y : ι}
    (hx : S.top.getLast htop = x) (hbot : S.bot = pref ++ [x, y])
    (hxy : x ≠ y) (hgt : S.width y < S.width x) :
    S.step =
      { S with
        width := Function.update S.width x (S.width x - S.width y)
        word := Function.update S.word y (S.word x ++ S.word y) } := by
  have hbot_ne : S.bot ≠ [] := by simp [hbot]
  have hy : S.bot.getLast hbot_ne = y := by
    simp only [hbot]
    exact getLast_append_pair pref x y
  have hstep := step_of_gt_aux htop hbot_ne (by rw [hx, hy]; exact hxy) (by rw [hx, hy]; exact hgt)
  rw [hstep, hx, hy]
  have hnd_bot : (pref ++ [x, y]).Nodup := hbot ▸ hS.2.1
  have hx_not : x ∉ pref := notMem_of_nodup_append_pair hnd_bot
  have hins : insertAfter S.bot.dropLast x y = S.bot := by
    rw [hbot, dropLast_append_pair, insertAfter_append_singleton_of_notMem hx_not]
  rw [hins]

/-- `k` consecutive top-wins spiral steps: whenever `k * S.width y < S.width x`,
`WordIET.step^[k] S` keeps both piece orders intact, subtracts `k * S.width y` from
`S.width x`, and prepends `(List.replicate k (S.word x)).flatten` to `S.word y`. -/
theorem topSpiral_iterate_eq {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) {pref : List ι} {x y : ι}
    (hx : S.top.getLast htop = x) (hbot : S.bot = pref ++ [x, y])
    (hxy : x ≠ y) (k : ℕ) (hk : k * S.width y < S.width x) :
    WordIET.step^[k] S =
      { S with
        width := Function.update S.width x (S.width x - k * S.width y)
        word := Function.update S.word y ((List.replicate k (S.word x)).flatten ++ S.word y) } := by
  induction k with
  | zero =>
    cases S with | mk top bot width word =>
    simp only [Function.iterate_zero, id_eq, zero_mul, Nat.sub_zero, List.replicate_zero,
      List.flatten_nil, List.nil_append, Function.update_eq_self]
  | succ k ih =>
    have hbw_pos : 0 < S.width y := by
      have hy_mem_bot : y ∈ S.bot := by simp [hbot]
      exact hS.2.2.2 y (hS.2.2.1.mem_iff.mpr hy_mem_bot)
    have hk_lt : k * S.width y < S.width x := by
      have : k * S.width y + S.width y = (k + 1) * S.width y := by rw [Nat.succ_mul]
      omega
    have hprev := ih hk_lt
    have hwf_k : (WordIET.step^[k] S).WellFormed := by
      clear ih hprev hk hk_lt
      induction k with
      | zero => exact hS
      | succ m ihm =>
        rw [Function.iterate_succ_apply']
        exact WordIET.step_wellFormed ihm
    rw [Function.iterate_succ_apply', hprev]
    set Sk : WordIET α ι :=
      { S with
        width := Function.update S.width x (S.width x - k * S.width y)
        word := Function.update S.word y ((List.replicate k (S.word x)).flatten ++ S.word y) }
    have hwf_Sk : Sk.WellFormed := hprev ▸ hwf_k
    have hSk_wx : Sk.width x = S.width x - k * S.width y := by simp [Sk]
    have hSk_wy : Sk.width y = S.width y := by simp [Sk, Ne.symm hxy]
    have hSk_gt : Sk.width y < Sk.width x := by
      rw [hSk_wx, hSk_wy]
      have : (k + 1) * S.width y = k * S.width y + S.width y := Nat.succ_mul k (S.width y)
      omega
    have hone := topSpiral_one_step hwf_Sk (htop := htop) (hx := hx) (hbot := hbot) hxy hSk_gt
    rw [hone]
    have hSk_word_x : Sk.word x = S.word x := by simp [Sk, hxy]
    have hSk_word_y : Sk.word y = (List.replicate k (S.word x)).flatten ++ S.word y := by
      simp [Sk]
    have hsub : S.width x - k * S.width y - S.width y = S.width x - (k + 1) * S.width y := by
      rw [Nat.succ_mul, Nat.sub_sub]
    have hcons : S.word x ++ ((List.replicate k (S.word x)).flatten ++ S.word y) =
        (List.replicate (k + 1) (S.word x)).flatten ++ S.word y := by
      simp [List.replicate_succ, List.append_assoc]
    rw [hSk_wx, hSk_wy, hSk_word_x, hSk_word_y, hsub, hcons]
    simp only [Sk, Function.update_idem]

/-- One bottom-wins spiral step: when `S.top = pref ++ [y, x]` with `x ≠ y = S.bot.getLast`
and `S.width x < S.width y`, `WordIET.step` leaves both `top` and `bot` identical,
decrements `width y` by `width x`, and appends `word y` to `word x`. -/
theorem botSpiral_one_step {S : WordIET α ι} (hS : S.WellFormed)
    (hbot : S.bot ≠ []) {pref : List ι} {x y : ι}
    (htop : S.top = pref ++ [y, x]) (hy : S.bot.getLast hbot = y)
    (hxy : x ≠ y) (hlt : S.width x < S.width y) :
    S.step =
      { S with
        width := Function.update S.width y (S.width y - S.width x)
        word := Function.update S.word x (S.word x ++ S.word y) } := by
  have htop_ne : S.top ≠ [] := by simp [htop]
  have hx : S.top.getLast htop_ne = x := by
    simp only [htop]
    exact getLast_append_pair pref y x
  have hstep := step_of_lt_aux htop_ne hbot (by rw [hx, hy]; exact hxy) (by rw [hx, hy]; exact hlt)
  rw [hstep, hx, hy]
  have hnd_top : (pref ++ [y, x]).Nodup := htop ▸ hS.1
  have hy_not : y ∉ pref := notMem_of_nodup_append_pair hnd_top
  have hins : insertAfter S.top.dropLast y x = S.top := by
    rw [htop, dropLast_append_pair, insertAfter_append_singleton_of_notMem hy_not]
  rw [hins]

/-- `k` consecutive bottom-wins spiral steps: whenever `k * S.width x < S.width y`,
`WordIET.step^[k] S` keeps both piece orders intact, subtracts `k * S.width x` from
`S.width y`, and appends `(List.replicate k (S.word y)).flatten` to `S.word x`. -/
theorem botSpiral_iterate_eq {S : WordIET α ι} (hS : S.WellFormed)
    (hbot : S.bot ≠ []) {pref : List ι} {x y : ι}
    (htop : S.top = pref ++ [y, x]) (hy : S.bot.getLast hbot = y)
    (hxy : x ≠ y) (k : ℕ) (hk : k * S.width x < S.width y) :
    WordIET.step^[k] S =
      { S with
        width := Function.update S.width y (S.width y - k * S.width x)
        word := Function.update S.word x (S.word x ++ (List.replicate k (S.word y)).flatten) } := by
  induction k with
  | zero =>
    cases S with | mk top bot width word =>
    simp only [Function.iterate_zero, id_eq, zero_mul, Nat.sub_zero, List.replicate_zero,
      List.flatten_nil, List.append_nil, Function.update_eq_self]
  | succ k ih =>
    have haw_pos : 0 < S.width x := by
      have hx_mem_top : x ∈ S.top := by simp [htop]
      exact hS.2.2.2 x hx_mem_top
    have hk_lt : k * S.width x < S.width y := by
      have : k * S.width x + S.width x = (k + 1) * S.width x := by rw [Nat.succ_mul]
      omega
    have hprev := ih hk_lt
    have hwf_k : (WordIET.step^[k] S).WellFormed := by
      clear ih hprev hk hk_lt
      induction k with
      | zero => exact hS
      | succ m ihm =>
        rw [Function.iterate_succ_apply']
        exact WordIET.step_wellFormed ihm
    rw [Function.iterate_succ_apply', hprev]
    set Sk : WordIET α ι :=
      { S with
        width := Function.update S.width y (S.width y - k * S.width x)
        word := Function.update S.word x (S.word x ++ (List.replicate k (S.word y)).flatten) }
    have hwf_Sk : Sk.WellFormed := hprev ▸ hwf_k
    have hSk_wx : Sk.width x = S.width x := by simp [Sk, hxy]
    have hSk_wy : Sk.width y = S.width y - k * S.width x := by simp [Sk]
    have hSk_lt : Sk.width x < Sk.width y := by
      rw [hSk_wx, hSk_wy]
      have : (k + 1) * S.width x = k * S.width x + S.width x := Nat.succ_mul k (S.width x)
      omega
    have hone := botSpiral_one_step hwf_Sk (hbot := hbot) (htop := htop) (hy := hy) hxy hSk_lt
    rw [hone]
    have hSk_word_x : Sk.word x = S.word x ++ (List.replicate k (S.word y)).flatten := by
      simp [Sk]
    have hSk_word_y : Sk.word y = S.word y := by simp [Sk, Ne.symm hxy]
    have hsub : S.width y - k * S.width x - S.width x = S.width y - (k + 1) * S.width x := by
      rw [Nat.succ_mul, Nat.sub_sub]
    have hrep_append :
        (S.word x ++ (List.replicate k (S.word y)).flatten) ++ S.word y =
          S.word x ++ (List.replicate (k + 1) (S.word y)).flatten := by
      rw [List.append_assoc]
      congr 1
      have h1 : S.word y = (List.replicate 1 (S.word y)).flatten := by simp
      conv_lhs => rhs; rw [h1]
      exact replicate_flatten_add k 1 (S.word y)
    rw [hSk_wx, hSk_wy, hSk_word_x, hSk_word_y, hsub, hrep_append]
    simp only [Sk, Function.update_idem]

/-- Contracted spiral elimination step matching `Elim::eliminate::<true>` in
`src/open/endpoint.rs:431-454`. Returns `(S', steps_taken)`. -/
def spiralStep (S : WordIET α ι) : WordIET α ι × ℕ :=
  match htop : S.top, hbot : S.bot with
  | [], _ => (S, 0)
  | _, [] => (S, 0)
  | _ :: _, _ :: _ =>
    let x := S.top.getLast (by simp [htop])
    let y := S.bot.getLast (by simp [hbot])
    let aw := S.width x
    let bw := S.width y
    if x ≠ y ∧ bw < aw ∧ secondToLast? S.bot = some x ∧ 2 ≤ (aw - 1) / bw then
      let q := (aw - 1) / bw
      ({ S with
          width := Function.update S.width x (aw - q * bw)
          word := Function.update S.word y (wordPower (S.word x) q ++ S.word y) }, q)
    else if x ≠ y ∧ aw < bw ∧ secondToLast? S.top = some y ∧ 2 ≤ (bw - 1) / aw then
      let q := (bw - 1) / aw
      ({ S with
          width := Function.update S.width y (bw - q * aw)
          word := Function.update S.word x (S.word x ++ wordPower (S.word y) q) }, q)
    else
      (S.step, 1)

/-- Main spiral contraction theorem: for every well-formed `WordIET`, `spiralStep S` produces
the **exact same state** as iterating the plain single step `WordIET.step` `(spiralStep S).2`
times. -/
theorem spiralStep_eq_iterate_step {S : WordIET α ι} (hS : S.WellFormed) :
    (spiralStep S).1 = WordIET.step^[(spiralStep S).2] S := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => simp [spiralStep]
  | cons t ts =>
    cases bot with
    | nil => simp [spiralStep]
    | cons b bs =>
      let S0 : WordIET α ι := ⟨t :: ts, b :: bs, width, word⟩
      have htop_ne : S0.top ≠ [] := by simp [S0]
      have hbot_ne : S0.bot ≠ [] := by simp [S0]
      change (spiralStep S0).1 = WordIET.step^[(spiralStep S0).2] S0
      unfold spiralStep
      dsimp only [S0]
      set x := (t :: ts).getLast (by simp)
      set y := (b :: bs).getLast (by simp)
      split_ifs with h1 h2
      · rcases h1 with ⟨hxy, hlt, hprev, _⟩
        obtain ⟨pref, y', hbot_pair⟩ := eq_append_pair_of_secondToLast?_eq_some hprev
        have hy' : y' = y := by
          simp only [y, hbot_pair, getLast_append_pair]
        subst hy'
        have hbw_pos : 0 < width y := by
          have hy_mem : y ∈ S0.bot := by simp [S0, hbot_pair]
          exact hS.2.2.2 y (hS.2.2.1.mem_iff.mpr hy_mem)
        have hq_mul : ((width x - 1) / width y) * width y < width x := by
          have hle := Nat.div_mul_le_self (width x - 1) (width y)
          omega
        have hiter := topSpiral_iterate_eq (S := S0) hS htop_ne rfl hbot_pair hxy
          ((width x - 1) / width y) hq_mul
        simpa [S0, wordPower_eq_replicate_flatten] using hiter.symm
      · rcases h2 with ⟨hxy, hlt, hprev, _⟩
        obtain ⟨pref, x', htop_pair⟩ := eq_append_pair_of_secondToLast?_eq_some hprev
        have hx' : x' = x := by
          simp only [x, htop_pair, getLast_append_pair]
        subst hx'
        have haw_pos : 0 < width x := by
          have hx_mem : x ∈ S0.top := by simp [S0, htop_pair]
          exact hS.2.2.2 x hx_mem
        have hq_mul : ((width y - 1) / width x) * width x < width y := by
          have hle := Nat.div_mul_le_self (width y - 1) (width x)
          omega
        have hiter := botSpiral_iterate_eq (S := S0) hS hbot_ne htop_pair rfl hxy
          ((width y - 1) / width x) hq_mul
        simpa [S0, wordPower_eq_replicate_flatten] using hiter.symm
      · simp

/-- `spiralStep` preserves `WordIET.WellFormed`. -/
theorem spiralStep_wellFormed {S : WordIET α ι} (hS : S.WellFormed) :
    (spiralStep S).1.WellFormed := by
  rw [spiralStep_eq_iterate_step hS]
  generalize (spiralStep S).2 = k
  induction k with
  | zero => exact hS
  | succ k ih =>
    rw [Function.iterate_succ_apply']
    exact WordIET.step_wellFormed ih

/-- `spiralStep` preserves `WordIET.Represents π L` (direct composition with `WordIET.step_represents`). -/
theorem spiralStep_represents {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {S : WordIET α ι} (h : S.Represents π L) :
    (spiralStep S).1.Represents π L := by
  rw [spiralStep_eq_iterate_step h.wf]
  generalize (spiralStep S).2 = k
  induction k with
  | zero => exact h
  | succ k ih =>
    rw [Function.iterate_succ_apply']
    exact WordIET.step_represents ih

/-- `spiralStep` preserves positive piece-word lengths. -/
theorem spiralStep_word_pos {S : WordIET α ι} (hS : S.WellFormed)
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length) :
    ∀ a ∈ (spiralStep S).1.top, 0 < ((spiralStep S).1.word a).length := by
  rw [spiralStep_eq_iterate_step hS]
  generalize (spiralStep S).2 = k
  induction k with
  | zero => exact hw
  | succ k ih =>
    have hwf_k : (WordIET.step^[k] S).WellFormed := by
      clear ih
      induction k with
      | zero => exact hS
      | succ m ihm =>
        rw [Function.iterate_succ_apply']
        exact WordIET.step_wellFormed ihm
    rw [Function.iterate_succ_apply']
    exact WordIET.step_word_pos hwf_k ih

/-- Every non-empty `spiralStep` strictly decreases `totalWidth` (giving termination for
spiral-accelerated elimination loops). -/
theorem spiralStep_totalWidth_lt {S : WordIET α ι} (hS : S.WellFormed) (htop : S.top ≠ []) :
    (spiralStep S).1.totalWidth < S.totalWidth := by
  have hbot : S.bot ≠ [] := fun h =>
    htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))
  have hpos : 0 < (spiralStep S).2 := by
    cases S with | mk top bot width word =>
    cases top with
    | nil => exact absurd rfl htop
    | cons t ts =>
      cases bot with
      | nil => exact absurd rfl hbot
      | cons b bs =>
        unfold spiralStep
        dsimp only
        split_ifs with h1 h2
        · exact Nat.lt_of_lt_of_le (by decide : 0 < 2) h1.2.2.2
        · exact Nat.lt_of_lt_of_le (by decide : 0 < 2) h2.2.2.2
        · exact Nat.zero_lt_one
  rw [spiralStep_eq_iterate_step hS]
  obtain ⟨k, hk⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.pos_iff_ne_zero.mp hpos)
  rw [hk]
  clear hk hpos
  induction k generalizing S with
  | zero =>
    simpa using (WordIET.step_totalWidth hS htop hbot).2
  | succ m ih =>
    have hdec1 : S.step.totalWidth < S.totalWidth := (WordIET.step_totalWidth hS htop hbot).2
    have hwf1 : S.step.WellFormed := WordIET.step_wellFormed hS
    by_cases htop1 : S.step.top = []
    · have hfix : ∀ r, (WordIET.step^[r] S.step).top = [] := by
        intro r
        induction r with
        | zero => exact htop1
        | succ r ihr =>
          rw [Function.iterate_succ_apply']
          cases hst : (WordIET.step^[r] S.step) with
          | mk top bot width word =>
            rw [hst] at ihr
            dsimp only at ihr
            subst ihr
            simp [WordIET.step]
      have hzero : (WordIET.step^[m + 1] S.step).totalWidth = 0 := by
        unfold WordIET.totalWidth
        rw [hfix (m + 1)]
        rfl
      rw [Function.iterate_succ_apply, hzero]
      omega
    · rw [Function.iterate_succ_apply]
      exact lt_trans (ih hwf1 htop1 (fun hb1 =>
        htop1 (List.eq_nil_of_length_eq_zero (by rw [hwf1.2.2.1.length_eq, hb1]; rfl)))) hdec1

/-- Spiral-accelerated partial elimination down to `totalWidth ≤ target`. -/
def spiralElimToWidth (target : ℕ) (S : WordIET α ι) (hS : S.WellFormed) : WordIET α ι :=
  if hstop : S.totalWidth ≤ target then
    S
  else
    have htop : S.top ≠ [] := fun h => by
      have : S.totalWidth = 0 := by simp [WordIET.totalWidth, h]
      omega
    spiralElimToWidth target (spiralStep S).1 (spiralStep_wellFormed hS)
termination_by S.totalWidth
decreasing_by
  exact spiralStep_totalWidth_lt hS htop

/-- `spiralElimToWidth` preserves `WordIET.Represents π L`, positive piece words, and achieves
`totalWidth ≤ target`. -/
theorem spiralElimToWidth_spec {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    (target : ℕ) {S : WordIET α ι} (h : S.Represents π L)
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length) :
    let S' := spiralElimToWidth target S h.wf
    S'.Represents π L ∧
    (∀ a ∈ S'.top, 0 < (S'.word a).length) ∧
    S'.totalWidth ≤ target := by
  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S with
  | _ m ih =>
    subst hm
    dsimp only
    unfold spiralElimToWidth
    split_ifs with hstop
    · exact ⟨h, hw, hstop⟩
    · have htop : S.top ≠ [] := fun h0 => by
        have : S.totalWidth = 0 := by simp [WordIET.totalWidth, h0]
        omega
      exact ih (spiralStep S).1.totalWidth (spiralStep_totalWidth_lt h.wf htop)
        (spiralStep_represents h) (spiralStep_word_pos h.wf hw) rfl

/-- End-to-end BWT composition for spiral-accelerated elimination: running `spiralElimToWidth`
from `WordIET.ofColumn (bwtLast t)` to any prefix width `target` whose retained prefix meets
`bwtOrigPtr t`'s orbit recovers `List.ofFn t` via `tourReadout`. -/
theorem spiralElimToWidth_tourReadout_bwt {n : ℕ} [NeZero n] [LinearOrder α]
    (t : Fin n → α) (target : ℕ)
    (hmeet : ∃ k : ℕ, ((Tuple.sort (bwtLast t))^[k] (bwtOrigPtr t)).val <
      (spiralElimToWidth target (WordIET.ofColumn (bwtLast t))
        (WordIET.ofColumn_wellFormed (bwtLast t))).totalWidth) :
    let S' := spiralElimToWidth target (WordIET.ofColumn (bwtLast t))
      (WordIET.ofColumn_wellFormed (bwtLast t))
    tourReadout S' (startRow (lf (bwtLast t)) S'.totalWidth (bwtOrigPtr t) hmeet).val
      (startOffset (lf (bwtLast t)) S'.totalWidth (bwtOrigPtr t) hmeet) n =
      List.ofFn t := by
  have ⟨hrep, hw, _⟩ := spiralElimToWidth_spec target (WordIET.ofColumn_represents (bwtLast t))
    (fun _ => WordIET.ofColumn_word_pos (bwtLast t))
  exact tourReadout_bwt hrep hw hmeet

end SpiralStep

section FlatSliceTape

/-- Capacity ceiling of `FlatSlice` (`512 KiB`, `src/open/endpoint/out_scratch_flat.rs:37`). -/
def FLAT_SPACE : ℕ := 524288
/-- Offset mask (`2^19 - 1`, `out_scratch_flat.rs:38`). -/
def FLAT_MASK : ℕ := 524287
/-- Length escape threshold (`2^13 - 1 = 8191`, `out_scratch_flat.rs:39`). -/
def FLAT_ESC : ℕ := 8191

/-- Encode a 4-byte little-endian `ℕ` (mod `2^32`). -/
def u32ToLeBytes (n : ℕ) : List UInt8 :=
  [ UInt8.ofNat (n % 256),
    UInt8.ofNat ((n / 256) % 256),
    UInt8.ofNat ((n / 65536) % 256),
    UInt8.ofNat ((n / 16777216) % 256) ]

/-- Decode 4 little-endian bytes to `ℕ`. -/
def u32FromLeBytes (b0 b1 b2 b3 : UInt8) : ℕ :=
  b0.toNat + 256 * b1.toNat + 65536 * b2.toNat + 16777216 * b3.toNat

private theorem uint8_toNat_ofNat_lt {x : ℕ} (hx : x < 256) : (UInt8.ofNat x).toNat = x := by
  rw [UInt8.toNat_ofNat']
  exact Nat.mod_eq_of_lt hx

theorem u32FromLeBytes_u32ToLeBytes (n : ℕ) (hn : n < 2 ^ 32) :
    u32FromLeBytes
      (UInt8.ofNat (n % 256))
      (UInt8.ofNat ((n / 256) % 256))
      (UInt8.ofNat ((n / 65536) % 256))
      (UInt8.ofNat ((n / 16777216) % 256)) = n := by
  unfold u32FromLeBytes
  rw [uint8_toNat_ofNat_lt (Nat.mod_lt _ (by decide)),
      uint8_toNat_ofNat_lt (Nat.mod_lt _ (by decide)),
      uint8_toNat_ofNat_lt (Nat.mod_lt _ (by decide)),
      uint8_toNat_ofNat_lt (Nat.mod_lt _ (by decide))]
  omega

/-- Compact 32-bit `FlatSlice` handle: upper 13 bits store `min len FLAT_ESC`, lower 19 bits
store byte offset `p`. Matches `((len.min(FLAT_ESC) as u32) << 19) | (p as u32)`. -/
def flatHandle (p len : ℕ) : ℕ :=
  (min len FLAT_ESC) * FLAT_SPACE + p

/-- Single-byte atom handle `flat_atom(c) = FLAT_SPACE | c` (`out_scratch_flat.rs:42`). -/
def flatAtom (c : UInt8) : ℕ :=
  flatHandle c.toNat 1

theorem flatAtom_eq (c : UInt8) : flatAtom c = FLAT_SPACE + c.toNat := by
  simp [flatAtom, flatHandle, FLAT_ESC, FLAT_SPACE]

/-- Pure functional model of `FlatSlice` (`src/open/endpoint/out_scratch_flat.rs:50-134`):
an append-only byte tape `mem` capped at `limit ≤ FLAT_SPACE`, initialized with bytes `0..255`. -/
structure FlatSlice where
  mem : List UInt8
  limit : ℕ
  failed : Bool
  hlim : limit ≤ FLAT_SPACE
  hmem_le : mem.length ≤ limit

/-- Construct a fresh `FlatSlice` initialized with all 256 single-byte atoms `[0..255]`. -/
def FlatSlice.create (bufLen : ℕ) : Option FlatSlice :=
  let limit := min (bufLen - 32) FLAT_SPACE
  if h : 4096 ≤ limit then
    some {
      mem := List.ofFn (fun i : Fin 256 => UInt8.ofNat i.val)
      limit := limit
      failed := false
      hlim := Nat.min_le_right _ _
      hmem_le := by rw [List.length_ofFn]; omega
    }
  else
    none

/-- Extract offset and length from a `FlatSlice` handle, reading the 4-byte LE escape prefix
when the 13-bit length field equals `FLAT_ESC` (`out_scratch_flat.rs:75-84`). -/
def FlatSlice.get (t : FlatSlice) (h : ℕ) : ℕ × ℕ :=
  let p := h % FLAT_SPACE
  let tag := h / FLAT_SPACE
  if tag ≥ FLAT_ESC then
    let b0 := t.mem.getD (p - 4) 0
    let b1 := t.mem.getD (p - 3) 0
    let b2 := t.mem.getD (p - 2) 0
    let b3 := t.mem.getD (p - 1) 0
    (p, u32FromLeBytes b0 b1 b2 b3)
  else
    (p, tag)

theorem FlatSlice.get_fst (t : FlatSlice) (h : ℕ) : (t.get h).1 = h % FLAT_SPACE := by
  unfold FlatSlice.get
  dsimp only
  split_ifs <;> rfl

/-- Decode the word slice referenced by handle `h`. -/
def FlatSlice.decode (t : FlatSlice) (h : ℕ) : List UInt8 :=
  let (p, len) := t.get h
  (t.mem.drop p).take len

/-- Validity predicate for a handle `h` in `t`: its offset and decoded length fit strictly
within `t.mem` (and its 4-byte LE length prefix fits below `p` if escaped). -/
def FlatSlice.ValidHandle (t : FlatSlice) (h : ℕ) : Prop :=
  (h / FLAT_SPACE ≥ FLAT_ESC → 4 ≤ h % FLAT_SPACE) ∧
  (t.get h).1 + (t.get h).2 ≤ t.mem.length

/-- Append the concatenation of handles `x` and `y` onto `FlatSlice`, returning `(t', handle)`.
Matches `FlatSlice::put` (`out_scratch_flat.rs:93-123`). -/
def FlatSlice.put (t : FlatSlice) (x y : ℕ) : FlatSlice × ℕ :=
  if t.failed then
    (t, 0)
  else if x = 0 then
    (t, y)
  else if y = 0 then
    (t, x)
  else
    let (_, m) := t.get x
    let (_, n) := t.get y
    let len := m + n
    let prefixBytes := if len ≥ FLAT_ESC then u32ToLeBytes len else []
    let wx := t.decode x
    let wy := t.decode y
    let added := prefixBytes ++ wx ++ wy
    if hfit : t.mem.length + added.length ≤ t.limit then
      let p := t.mem.length + prefixBytes.length
      let t' : FlatSlice :=
        { t with
          mem := t.mem ++ added
          hmem_le := by rw [List.length_append]; exact hfit }
      (t', flatHandle p len)
    else
      ({ t with failed := true }, 0)

/-- `FlatSlice.put` never clears a `failed = true` flag (monotonic rollback guarantee). -/
theorem FlatSlice.put_failed_mono (t : FlatSlice) (x y : ℕ) (hf : t.failed = true) :
    (t.put x y).1.failed = true := by
  simp [FlatSlice.put, hf]

private theorem getD_append_left {l₁ l₂ : List UInt8} {i : ℕ} (hi : i < l₁.length) :
    (l₁ ++ l₂).getD i 0 = l₁.getD i 0 := by
  simp [List.getD, List.getElem?_append_left hi]

private theorem drop_take_append_left {l₁ l₂ : List UInt8} {p len : ℕ}
    (h : p + len ≤ l₁.length) :
    ((l₁ ++ l₂).drop p).take len = (l₁.drop p).take len := by
  rw [List.drop_append_of_le_length (by omega), List.take_append_of_le_length]
  rw [List.length_drop]; omega

/-- Appending bytes to a `FlatSlice` preserves `get`, `decode`, and `ValidHandle` for every
previously valid handle. -/
theorem FlatSlice.append_preserves_valid (t : FlatSlice) (extra : List UInt8)
    (hfit : t.mem.length + extra.length ≤ t.limit) {h : ℕ} (hv : t.ValidHandle h) :
    let t' : FlatSlice := { t with mem := t.mem ++ extra, hmem_le := by rw [List.length_append]; exact hfit }
    t'.get h = t.get h ∧ t'.decode h = t.decode h ∧ t'.ValidHandle h := by
  intro t'
  rcases hv with ⟨hesc, hbound⟩
  have hget : t'.get h = t.get h := by
    unfold FlatSlice.get
    dsimp only
    split_ifs with htag
    · have hp4 := hesc htag
      have hp_le : h % FLAT_SPACE ≤ t.mem.length := by
        have := hbound
        rw [FlatSlice.get_fst] at this
        omega
      simp only [t',
        getD_append_left (by omega : h % FLAT_SPACE - 4 < t.mem.length),
        getD_append_left (by omega : h % FLAT_SPACE - 3 < t.mem.length),
        getD_append_left (by omega : h % FLAT_SPACE - 2 < t.mem.length),
        getD_append_left (by omega : h % FLAT_SPACE - 1 < t.mem.length)]
    · rfl
  have hdec : t'.decode h = t.decode h := by
    unfold FlatSlice.decode
    rw [hget]
    exact drop_take_append_left hbound
  refine ⟨hget, hdec, hesc, ?_⟩
  rw [hget]
  simp only [t', List.length_append]
  omega

/-- Every single-byte atom handle `flatAtom c` is valid in a freshly created `FlatSlice` and
decodes to `[c]`. -/
theorem FlatSlice.create_atom_spec {bufLen : ℕ} {t : FlatSlice}
    (hcr : FlatSlice.create bufLen = some t) (c : UInt8) :
    t.ValidHandle (flatAtom c) ∧ t.decode (flatAtom c) = [c] := by
  unfold FlatSlice.create at hcr
  dsimp only at hcr
  split_ifs at hcr with h4096
  simp only [Option.some.injEq] at hcr
  subst hcr
  have hc_lt : c.toNat < 256 := c.toNat_lt
  have hmod : flatAtom c % FLAT_SPACE = c.toNat := by
    rw [flatAtom_eq, Nat.add_mod_left, Nat.mod_eq_of_lt (by unfold FLAT_SPACE; omega)]
  have hdiv : flatAtom c / FLAT_SPACE = 1 := by
    rw [flatAtom_eq, Nat.add_div_left _ (by unfold FLAT_SPACE; omega),
      Nat.div_eq_of_lt (by unfold FLAT_SPACE; omega)]
  set t0 : FlatSlice :=
    { mem := List.ofFn (fun i : Fin 256 => UInt8.ofNat i.val),
      limit := min (bufLen - 32) FLAT_SPACE, failed := false,
      hlim := Nat.min_le_right _ _, hmem_le := by rw [List.length_ofFn]; omega }
  have hget : t0.get (flatAtom c) = (c.toNat, 1) := by
    unfold FlatSlice.get
    dsimp only
    rw [hmod, hdiv]
    have hnot : ¬ (1 ≥ FLAT_ESC) := by unfold FLAT_ESC; omega
    simp only [hnot, ↓reduceIte]
  refine ⟨?_, ?_⟩
  · unfold FlatSlice.ValidHandle
    rw [hdiv, hget]
    refine ⟨fun h => by unfold FLAT_ESC at h; omega, ?_⟩
    simp only [t0, List.length_ofFn]
    omega
  · unfold FlatSlice.decode
    rw [hget]
    have hdrop : (t0.mem.drop c.toNat).take 1 = [UInt8.ofNat c.toNat] := by
      apply List.ext_getElem
      · simp only [t0, List.length_take, List.length_drop, List.length_ofFn, List.length_singleton]
        omega
      · intro i hi1 hi2
        have hi0 : i = 0 := by simp at hi2; omega
        subst hi0
        simp only [t0, List.getElem_take, List.getElem_drop, List.getElem_ofFn, Nat.add_zero,
          List.getElem_singleton]
    simpa [UInt8.ofNat_toNat] using hdrop

/-- Main `FlatSlice.put` soundness theorem: when `t.put x y` succeeds (`t'.failed = false`)
on valid nonzero handles `x, y` with non-empty combined word (`0 < (t.get x).2 + (t.get y).2`),
the returned handle `h'` is valid in `t'`, decodes to `t.decode x ++ t.decode y`, and all
previously valid handles decode identically in `t'`. -/
theorem FlatSlice.put_spec {t : FlatSlice} {x y : ℕ}
    (hf : t.failed = false) (hx0 : x ≠ 0) (hy0 : y ≠ 0)
    (hvx : t.ValidHandle x) (hvy : t.ValidHandle y)
    (hpos : 0 < (t.get x).2 + (t.get y).2)
    (hsuc : (t.put x y).1.failed = false) :
    let (t', h') := t.put x y
    t'.ValidHandle h' ∧
    t'.decode h' = t.decode x ++ t.decode y ∧
    (∀ h, t.ValidHandle h → t'.ValidHandle h ∧ t'.decode h = t.decode h) := by
  unfold FlatSlice.put at hsuc ⊢
  simp only [hf, Bool.false_eq_true, ↓reduceIte, hx0, hy0] at hsuc ⊢
  set m := (t.get x).2
  set n := (t.get y).2
  set len := m + n
  set prefixBytes := if len ≥ FLAT_ESC then u32ToLeBytes len else []
  set wx := t.decode x
  set wy := t.decode y
  set added := prefixBytes ++ wx ++ wy
  by_cases hfit : t.mem.length + added.length ≤ t.limit
  · rw [dite_eq_left_of_eq_true (eq_true hfit)]
    have hwx_len : wx.length = m := by
      simp only [wx, FlatSlice.decode, List.length_take, List.length_drop]
      have := hvx.2
      omega
    have hwy_len : wy.length = n := by
      simp only [wy, FlatSlice.decode, List.length_take, List.length_drop]
      have := hvy.2
      omega
    have hadded_len : added.length = prefixBytes.length + m + n := by
      simp [added, hwx_len, hwy_len, Nat.add_assoc]
    set p := t.mem.length + prefixBytes.length
    have hlim := t.hlim
    have hp_lt : p < FLAT_SPACE := by omega
    have hlen_lt32 : len < 2 ^ 32 := by unfold FLAT_SPACE at hlim; omega
    set t' : FlatSlice :=
      { t with
        mem := t.mem ++ added
        hmem_le := by rw [List.length_append]; exact hfit }
    set h' := flatHandle p len
    have hmod : h' % FLAT_SPACE = p := by
      simp only [h', flatHandle]
      rw [Nat.mul_add_mod_self_right, Nat.mod_eq_of_lt hp_lt]
    have hdiv : h' / FLAT_SPACE = min len FLAT_ESC := by
      simp only [h', flatHandle]
      rw [Nat.mul_comm, Nat.mul_add_div (by unfold FLAT_SPACE; omega),
        Nat.div_eq_of_lt hp_lt, Nat.add_zero]
    have hget' : t'.get h' = (p, len) := by
      unfold FlatSlice.get
      dsimp only
      rw [hmod, hdiv]
      by_cases hesc : len ≥ FLAT_ESC
      · have hmin : min len FLAT_ESC = FLAT_ESC := Nat.min_eq_right hesc
        simp only [hmin, le_refl, ↓reduceIte]
        have hpref : prefixBytes = u32ToLeBytes len := by simp [prefixBytes, hesc]
        have hpref_len : prefixBytes.length = 4 := by simp [hpref, u32ToLeBytes]
        have hmem_eq : t'.mem = t.mem ++ u32ToLeBytes len ++ (wx ++ wy) := by
          simp [t', added, hpref, List.append_assoc]
        have hp_eq : p = t.mem.length + 4 := by omega
        have hgetD_byte : ∀ k (hk : k < 4),
            t'.mem.getD (t.mem.length + k) 0 = (u32ToLeBytes len)[k]'(by simp [u32ToLeBytes]; omega) := by
          intro k hk
          rw [hmem_eq, List.append_assoc, List.getD_eq_getElem?_getD,
            List.getElem?_append_right (by omega), Nat.add_sub_cancel_left,
            List.getElem?_append_left (by simp [u32ToLeBytes]; omega),
            List.getElem?_eq_getElem (by simp [u32ToLeBytes]; omega)]
          rfl
        have hb0 : t'.mem.getD (p - 4) 0 = UInt8.ofNat (len % 256) := by
          rw [show p - 4 = t.mem.length + 0 by omega, hgetD_byte 0 (by omega)]; rfl
        have hb1 : t'.mem.getD (p - 3) 0 = UInt8.ofNat ((len / 256) % 256) := by
          rw [show p - 3 = t.mem.length + 1 by omega, hgetD_byte 1 (by omega)]; rfl
        have hb2 : t'.mem.getD (p - 2) 0 = UInt8.ofNat ((len / 65536) % 256) := by
          rw [show p - 2 = t.mem.length + 2 by omega, hgetD_byte 2 (by omega)]; rfl
        have hb3 : t'.mem.getD (p - 1) 0 = UInt8.ofNat ((len / 16777216) % 256) := by
          rw [show p - 1 = t.mem.length + 3 by omega, hgetD_byte 3 (by omega)]; rfl
        rw [hb0, hb1, hb2, hb3, u32FromLeBytes_u32ToLeBytes len hlen_lt32]
      · have hmin : min len FLAT_ESC = len := Nat.min_eq_left (by omega)
        simp only [hmin, hesc, ↓reduceIte]
    have hvalid' : t'.ValidHandle h' := by
      unfold FlatSlice.ValidHandle
      rw [hmod, hdiv, hget']
      refine ⟨fun hge => ?_, ?_⟩
      · have hesc : len ≥ FLAT_ESC := by omega
        have hpref_len : prefixBytes.length = 4 := by simp [prefixBytes, hesc, u32ToLeBytes]
        omega
      · simp only [t', List.length_append]
        omega
    have hdec' : t'.decode h' = wx ++ wy := by
      unfold FlatSlice.decode
      rw [hget']
      dsimp only
      have hmem_eq : t'.mem = (t.mem ++ prefixBytes) ++ (wx ++ wy) := by
        simp [t', added, List.append_assoc]
      have hp_eq : p = (t.mem ++ prefixBytes).length := by simp [p]
      rw [hmem_eq, hp_eq, List.drop_left, List.take_of_length_le (by simp [hwx_len, hwy_len, len])]
    refine ⟨hvalid', hdec', fun h hv => ?_⟩
    have hpres := FlatSlice.append_preserves_valid t added hfit hv
    exact ⟨hpres.2.2, hpres.2.1⟩
  · rw [dite_eq_right_of_eq_false (eq_false hfit)] at hsuc
    cases hsuc

end FlatSliceTape

end LeanBwt.Settlement
