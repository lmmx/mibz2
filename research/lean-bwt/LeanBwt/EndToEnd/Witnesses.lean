module

public import LeanBwt.EndToEnd.Theorem

/-!
# Kernel-Verified Non-Vacuity Audit & Real `bzip2` End-to-End Witnesses

Demonstrates in the Lean 4 kernel (pure kernel reduction `rfl` / `decide` + algebraic
step lemmas — **ZERO `native_decide`**, **ZERO `sorry`**, standard axioms only) that the
unified end-to-end decoder `mibz2Spec` (`BackEnd.decodeBzip2Streams parseFrontEndBody` =
`decodeStreamsExecutable` = `Parallel.seqDecode concreteBlockOracle`) and EVERY parallel
entry point are **strictly non-vacuous** on real `bz2.compress` byte streams:

1. **Real single-stream `bz2.compress` decodes** (`"hello"`, `"banana"`, `"aaaaaaabbbbbbb"`
   exercising real RLE1 quartet expansion, `"abracadabra"`, empty `""`).
2. **Real concatenated multi-stream decodes** (`bz2Hello ++ bz2Banana` → `"hellobanana"`,
   `bz2Empty ++ bz2Hello` → `"hello"`), plus explicit `ValidBzip2Trace` witnesses certifying
   exact bit consumption from bit `0` to `8 * data.length`.
3. **Real malformed-input witnesses** through the full end-to-end decoder (`empty`, `notBz2`,
   `trailingData`, `truncated`, `badBlockMagic`, `randomised`, `blockCrc`, `streamCrc`,
   `badOrigPtr`).
4. **Concrete `Parallel.SpecPool concreteBlockOracle` witnesses** on real `bz2Hello ++ bz2Banana`:
   - complete pool (using `Parallel.blockMagicsParallel` plus an injected adversarial
     false-positive candidate bit `100`) accepting directly with zero fallback;
   - partial pool forcing mid-stream speculative fallback, delivering exact prefix `["hello"]`,
     and recovering `"hellobanana"` identically via both `pooledRecover` and `streamFallback`.
5. **Full non-vacuity discharge of `mibz2_end_to_end_spec`** on real `bz2Hello ++ bz2Banana`,
   simultaneously instantiating `decode_parallel_direct` (reversed out-of-order placement writes),
   `decode_parallel_shaped` (reversed `ReadyRing` worker schedule + `wholeAssemble`),
   `decode_pooled` / `par_fused`, `BzReader::parallel_in_memory` (`caps = [3, 4, 4]`),
   and `Settlement.settleChunks` matching `BackEnd.finishBlock`.
-/

@[expose] public section

namespace LeanBwt.EndToEnd.Witnesses

open LeanBwt.Bzip2
open LeanBwt.FrontEnd.TestVectors

/-- Expected ASCII bytes for real `bz2.compress` test vectors. -/
def helloBytes : List UInt8 := bytes [104, 101, 108, 108, 111]
def bananaBytes : List UInt8 := bytes [98, 97, 110, 97, 110, 97]
def runsBytes : List UInt8 := bytes [97, 97, 97, 97, 97, 97, 97, 98, 98, 98, 98, 98, 98, 98]
def runsRle : List UInt8 := bytes [97, 97, 97, 97, 3, 98, 98, 98, 98, 3]
def abracadabraBytes : List UInt8 := bytes [97, 98, 114, 97, 99, 97, 100, 97, 98, 114, 97]

/-- Real concatenated two-stream bzip2 archive (`bz2.compress(b"hello") ++ bz2.compress(b"banana")`). -/
def bz2HelloBanana : List UInt8 := bz2Hello ++ bz2Banana

/-! ## 0. Kernel-Fast Certification Helpers for `Routes.walkPlain` and `BackEnd.crc32Bitwise` -/

/-- Certifies `Routes.walkPlain L origPtr` purely inside the Lean kernel from an `O(n)`
adjacent strict-lexicographic check on `ψ : Equiv.Perm (Fin L.length)` (zero `native_decide`). -/
private theorem walkPlain_eq_of_adj_perm (L : List UInt8) (origPtr : Nat) (h : origPtr < L.length)
    (ψ : Equiv.Perm (Fin L.length))
    (hadj : ∀ k : Fin (L.length - 1),
      Routes.colOfList L (ψ ⟨k.val, by omega⟩) < Routes.colOfList L (ψ ⟨k.val + 1, by omega⟩) ∨
      (Routes.colOfList L (ψ ⟨k.val, by omega⟩) = Routes.colOfList L (ψ ⟨k.val + 1, by omega⟩) ∧
        ψ ⟨k.val, by omega⟩ < ψ ⟨k.val + 1, by omega⟩)) :
    Routes.walkPlain L origPtr =
      .ok (List.ofFn fun j : Fin L.length => L[(ψ^[j.val + 1] ⟨origPtr, h⟩).val]) := by
  have hlex : ∀ a b : Fin L.length, a < b →
      Routes.colOfList L (ψ a) < Routes.colOfList L (ψ b) ∨
      (Routes.colOfList L (ψ a) = Routes.colOfList L (ψ b) ∧ ψ a < ψ b) := by
    have hstep : ∀ d (a : Fin L.length) (hb : a.val + d + 1 < L.length),
        Routes.colOfList L (ψ a) < Routes.colOfList L (ψ ⟨a.val + d + 1, hb⟩) ∨
        (Routes.colOfList L (ψ a) = Routes.colOfList L (ψ ⟨a.val + d + 1, hb⟩) ∧
          ψ a < ψ ⟨a.val + d + 1, hb⟩) := by
      intro d
      induction d with
      | zero => intro a hb; exact hadj ⟨a.val, by omega⟩
      | succ d ih =>
        intro a hb
        have h1 := ih a (by omega)
        have h2 := hadj ⟨a.val + d + 1, by omega⟩
        rcases h1 with hlt1 | ⟨heq1, hlt1⟩ <;> rcases h2 with hlt2 | ⟨heq2, hlt2⟩
        · exact Or.inl (lt_trans hlt1 hlt2)
        · exact Or.inl (heq2 ▸ hlt1)
        · exact Or.inl (heq1.symm ▸ hlt2)
        · exact Or.inr ⟨heq1.trans heq2, lt_trans hlt1 hlt2⟩
    intro a b hab
    have hba : a.val + (b.val - a.val - 1) + 1 = b.val := by omega
    have := hstep (b.val - a.val - 1) a (by omega)
    simpa only [Fin.mk.injEq, hba] using this
  have hψ : ψ = Tuple.sort (Routes.colOfList L) := by
    have hinv_eq : ψ.symm = LeanBwt.lf (Routes.colOfList L) := by
      ext i
      have hset : (Finset.univ.filter fun k : Fin L.length =>
            Routes.colOfList L k < Routes.colOfList L i ∨
            (Routes.colOfList L k = Routes.colOfList L i ∧ k < i)) =
          (Finset.univ.filter fun r : Fin L.length => r < ψ.symm i).image ψ := by
        ext k
        simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_image]
        constructor
        · intro hk
          refine ⟨ψ.symm k, ?_, ψ.apply_symm_apply k⟩
          rcases lt_trichotomy (ψ.symm k) (ψ.symm i) with hlt | heq | hgt
          · exact hlt
          · have hki : k = i := ψ.symm.injective heq
            subst hki
            rcases hk with hlt | ⟨_, hlt⟩ <;> exact absurd hlt (lt_irrefl _)
          · exfalso
            have hgt' := hlex (ψ.symm i) (ψ.symm k) hgt
            simp only [Equiv.apply_symm_apply] at hgt'
            rcases hk with hlt1 | ⟨heq1, hlt1⟩ <;> rcases hgt' with hlt2 | ⟨heq2, hlt2⟩
            · exact lt_asymm hlt1 hlt2
            · exact ne_of_lt hlt1 heq2.symm
            · exact ne_of_lt hlt2 heq1.symm
            · exact lt_asymm hlt1 hlt2
        · rintro ⟨r, hr, rfl⟩
          have := hlex r (ψ.symm i) hr
          simpa only [Equiv.apply_symm_apply] using this
      have hcard : (ψ.symm i).val =
          (Finset.univ.filter fun k : Fin L.length =>
            Routes.colOfList L k < Routes.colOfList L i ∨
            (Routes.colOfList L k = Routes.colOfList L i ∧ k < i)).card := by
        rw [hset, Finset.card_image_of_injective _ ψ.injective]
        have hsub : (Finset.univ.filter fun r : Fin L.length => r < ψ.symm i) =
            Finset.Iio (ψ.symm i) := by ext; simp
        rw [hsub, Fin.card_Iio]
      have hdisj : Disjoint
          (Finset.univ.filter fun k : Fin L.length => Routes.colOfList L k < Routes.colOfList L i)
          (Finset.univ.filter fun k : Fin L.length => Routes.colOfList L k = Routes.colOfList L i ∧ k < i) :=
        Finset.disjoint_filter.mpr fun _ _ hlt heq => ne_of_lt hlt heq.1
      rw [hcard, Finset.filter_or, Finset.card_union_of_disjoint hdisj,
        ← LeanBwt.lf_val_eq_count (Routes.colOfList L) i]
    exact Equiv.symm_bijective.injective (by rw [hinv_eq])
  rw [Routes.walkPlain_eq_refCheckedInvert, Routes.refCheckedInvert_eq_refForwardWalk L h]
  unfold Routes.refForwardWalk
  rw [← hψ]
  rfl

/-- Step-by-step kernel CRC-32/BZIP2 verifier avoiding deep nested bitwise recursion. -/
private theorem crcUpdate_step_ok {s s' : UInt32} {b : UInt8} {tl : List UInt8} {res : UInt32}
    (hstep : BackEnd.crcByteBitwise s b = s')
    (htail : BackEnd.crcUpdateBitwise s' tl = res) :
    BackEnd.crcUpdateBitwise s (b :: tl) = res := by
  simp only [BackEnd.crcUpdateBitwise, List.foldl_cons, hstep]
  exact htail

private theorem crc32_of_update {bs : List UInt8} {u res : UInt32}
    (hu : BackEnd.crcUpdateBitwise BackEnd.crcInit bs = u)
    (hf : BackEnd.crcFinalize u = res) :
    BackEnd.crc32Bitwise bs = res := by
  unfold BackEnd.crc32Bitwise
  rw [hu, hf]

/-- Explicit `Ψ` permutations for the four real `bz2.compress` blocks (`hello`, `banana`,
`aaaaaaabbbbbbb`, `abracadabra`). -/
private def helloL : List UInt8 := bytes [104, 111, 101, 108, 108]
private def helloPsi : Equiv.Perm (Fin helloL.length) where
  toFun i := match i.val with
    | 0 => ⟨2, by decide⟩ | 1 => ⟨0, by decide⟩ | 2 => ⟨3, by decide⟩
    | 3 => ⟨4, by decide⟩ | _ => ⟨1, by decide⟩
  invFun i := match i.val with
    | 0 => ⟨1, by decide⟩ | 1 => ⟨4, by decide⟩ | 2 => ⟨0, by decide⟩
    | 3 => ⟨2, by decide⟩ | _ => ⟨3, by decide⟩
  left_inv := by decide
  right_inv := by decide

private theorem walkPlain_hello : Routes.walkPlain helloL 1 = .ok helloBytes := by
  rw [walkPlain_eq_of_adj_perm helloL 1 (by decide) helloPsi (by decide)]
  congr 1

private theorem crc32_hello : BackEnd.crc32Bitwise helloBytes = 0x1931653d := by
  apply crc32_of_update (u := 0xe6ce9ac2) _ (by decide)
  apply crcUpdate_step_ok (s' := 0xc4a5949b) (by decide)
  apply crcUpdate_step_ok (s' := 0x507ad0b9) (by decide)
  apply crcUpdate_step_ok (s' := 0x9bee4ff4) (by decide)
  apply crcUpdate_step_ok (s' := 0x79b0590c) (by decide)
  apply crcUpdate_step_ok (s' := 0xe6ce9ac2) (by decide)
  rfl

private def bananaL : List UInt8 := bytes [110, 110, 98, 97, 97, 97]
private def bananaPsi : Equiv.Perm (Fin bananaL.length) where
  toFun i := match i.val with
    | 0 => ⟨3, by decide⟩ | 1 => ⟨4, by decide⟩ | 2 => ⟨5, by decide⟩
    | 3 => ⟨2, by decide⟩ | 4 => ⟨0, by decide⟩ | _ => ⟨1, by decide⟩
  invFun i := match i.val with
    | 0 => ⟨4, by decide⟩ | 1 => ⟨5, by decide⟩ | 2 => ⟨3, by decide⟩
    | 3 => ⟨0, by decide⟩ | 4 => ⟨1, by decide⟩ | _ => ⟨2, by decide⟩
  left_inv := by decide
  right_inv := by decide

private theorem walkPlain_banana : Routes.walkPlain bananaL 3 = .ok bananaBytes := by
  rw [walkPlain_eq_of_adj_perm bananaL 3 (by decide) bananaPsi (by decide)]
  congr 1

private theorem crc32_banana : BackEnd.crc32Bitwise bananaBytes = 0xefb6ec01 := by
  apply crc32_of_update (u := 0x104913fe) _ (by decide)
  apply crcUpdate_step_ok (s' := 0xeb2f424d) (by decide)
  apply crcUpdate_step_ok (s' := 0x69c47b38) (by decide)
  apply crcUpdate_step_ok (s' := 0xda3c6805) (by decide)
  apply crcUpdate_step_ok (s' := 0xaa1d431f) (by decide)
  apply crcUpdate_step_ok (s' := 0x53cdf945) (by decide)
  apply crcUpdate_step_ok (s' := 0x104913fe) (by decide)
  rfl

private def runsL : List UInt8 := bytes [98, 97, 97, 97, 97, 3, 98, 98, 98, 3]
private def runsPsi : Equiv.Perm (Fin runsL.length) where
  toFun i := match i.val with
    | 0 => ⟨5, by decide⟩ | 1 => ⟨9, by decide⟩ | 2 => ⟨1, by decide⟩
    | 3 => ⟨2, by decide⟩ | 4 => ⟨3, by decide⟩ | 5 => ⟨4, by decide⟩
    | 6 => ⟨0, by decide⟩ | 7 => ⟨6, by decide⟩ | 8 => ⟨7, by decide⟩
    | _ => ⟨8, by decide⟩
  invFun i := match i.val with
    | 0 => ⟨6, by decide⟩ | 1 => ⟨2, by decide⟩ | 2 => ⟨3, by decide⟩
    | 3 => ⟨4, by decide⟩ | 4 => ⟨5, by decide⟩ | 5 => ⟨0, by decide⟩
    | 6 => ⟨7, by decide⟩ | 7 => ⟨8, by decide⟩ | 8 => ⟨9, by decide⟩
    | _ => ⟨1, by decide⟩
  left_inv := by decide
  right_inv := by decide

private theorem walkPlain_runs : Routes.walkPlain runsL 5 = .ok runsRle := by
  rw [walkPlain_eq_of_adj_perm runsL 5 (by decide) runsPsi (by decide)]
  congr 1

private theorem unrle_runs : BackEnd.unrle runsRle = .ok runsBytes := by
  change BackEnd.unrle [97, 97, 97, 97, 3, 98, 98, 98, 98, 3] = .ok runsBytes
  rw [BackEnd.unrle_quartet_cons, BackEnd.unrle_quartet_cons, BackEnd.unrle_nil]
  rfl

private theorem crc32_runs : BackEnd.crc32Bitwise runsBytes = 0xac066dd0 := by
  apply crc32_of_update (u := 0x53f9922f) _ (by decide)
  apply crcUpdate_step_ok (s' := 0xe66c6494) (by decide)
  apply crcUpdate_step_ok (s' := 0x1b2f24eb) (by decide)
  apply crcUpdate_step_ok (s' := 0xe01a2031) (by decide)
  apply crcUpdate_step_ok (s' := 0x77edcc59) (by decide)
  apply crcUpdate_step_ok (s' := 0xbb5bcfc2) (by decide)
  apply crcUpdate_step_ok (s' := 0x65de5f3f) (by decide)
  apply crcUpdate_step_ok (s' := 0xcd5b49dc) (by decide)
  apply crcUpdate_step_ok (s' := 0x922937b3) (by decide)
  apply crcUpdate_step_ok (s' := 0xa08f4e09) (by decide)
  apply crcUpdate_step_ok (s' := 0xdb46a2f7) (by decide)
  apply crcUpdate_step_ok (s' := 0xd9558a71) (by decide)
  apply crcUpdate_step_ok (s' := 0xc3ff371f) (by decide)
  apply crcUpdate_step_ok (s' := 0x0ad954b9) (by decide)
  apply crcUpdate_step_ok (s' := 0x53f9922f) (by decide)
  rfl

private def abraL : List UInt8 := bytes [114, 100, 97, 114, 99, 97, 97, 97, 97, 98, 98]
private def abraPsi : Equiv.Perm (Fin abraL.length) where
  toFun i := match i.val with
    | 0 => ⟨2, by decide⟩ | 1 => ⟨5, by decide⟩ | 2 => ⟨6, by decide⟩
    | 3 => ⟨7, by decide⟩ | 4 => ⟨8, by decide⟩ | 5 => ⟨9, by decide⟩
    | 6 => ⟨10, by decide⟩ | 7 => ⟨4, by decide⟩ | 8 => ⟨1, by decide⟩
    | 9 => ⟨0, by decide⟩ | _ => ⟨3, by decide⟩
  invFun i := match i.val with
    | 0 => ⟨9, by decide⟩ | 1 => ⟨8, by decide⟩ | 2 => ⟨0, by decide⟩
    | 3 => ⟨10, by decide⟩ | 4 => ⟨7, by decide⟩ | 5 => ⟨1, by decide⟩
    | 6 => ⟨2, by decide⟩ | 7 => ⟨3, by decide⟩ | 8 => ⟨4, by decide⟩
    | 9 => ⟨5, by decide⟩ | _ => ⟨6, by decide⟩
  left_inv := by decide
  right_inv := by decide

private theorem walkPlain_abra : Routes.walkPlain abraL 2 = .ok abracadabraBytes := by
  rw [walkPlain_eq_of_adj_perm abraL 2 (by decide) abraPsi (by decide)]
  congr 1

private theorem crc32_abra : BackEnd.crc32Bitwise abracadabraBytes = 0x236d4bd8 := by
  apply crc32_of_update (u := 0xdc92b427) _ (by decide)
  apply crcUpdate_step_ok (s' := 0xe66c6494) (by decide)
  apply crcUpdate_step_ok (s' := 0x166c0232) (by decide)
  apply crcUpdate_step_ok (s' := 0xd3a3824b) (by decide)
  apply crcUpdate_step_ok (s' := 0x173efd10) (by decide)
  apply crcUpdate_step_ok (s' := 0xcd4d7b3b) (by decide)
  apply crcUpdate_step_ok (s' := 0x8958f66a) (by decide)
  apply crcUpdate_step_ok (s' := 0xac92caaa) (by decide)
  apply crcUpdate_step_ok (s' := 0xfe8dbc4a) (by decide)
  apply crcUpdate_step_ok (s' := 0x9dadeafa) (by decide)
  apply crcUpdate_step_ok (s' := 0x500c61c4) (by decide)
  apply crcUpdate_step_ok (s' := 0xdc92b427) (by decide)
  rfl

/-! ## 1. Certified Single-Block & Single-Stream Decodes on Real `bz2.compress` Bytes -/

private def helloBlk : BackEnd.BlockInput :=
  { level := 1, storedCrc := 0x1931653d, randomised := false, origPtr := 1, bwtColumn := helloL }

private def bananaBlk : BackEnd.BlockInput :=
  { level := 1, storedCrc := 0xefb6ec01, randomised := false, origPtr := 3, bwtColumn := bananaL }

private def runsBlk : BackEnd.BlockInput :=
  { level := 1, storedCrc := 0xac066dd0, randomised := false, origPtr := 5, bwtColumn := runsL }

private def abraBlk : BackEnd.BlockInput :=
  { level := 1, storedCrc := 0x236d4bd8, randomised := false, origPtr := 2, bwtColumn := abraL }

private theorem decodeBlock_hello : decodeBlockExecutable helloBlk = .ok helloBytes := by
  unfold decodeBlockExecutable helloBlk
  simp only [Bool.false_eq_true, ↓reduceIte, show ¬(1 > 10 + BackEnd.maxBlockLen 1) by decide]
  rw [walkPlain_hello]; dsimp only
  unfold BackEnd.finishBlock
  rw [BackEnd.unrle_of_not_hasRle1Quartet helloBytes (by decide)]
  dsimp only
  rw [crc32_hello]; rfl

private theorem decodeBlock_banana : decodeBlockExecutable bananaBlk = .ok bananaBytes := by
  unfold decodeBlockExecutable bananaBlk
  simp only [Bool.false_eq_true, ↓reduceIte, show ¬(3 > 10 + BackEnd.maxBlockLen 1) by decide]
  rw [walkPlain_banana]; dsimp only
  unfold BackEnd.finishBlock
  rw [BackEnd.unrle_of_not_hasRle1Quartet bananaBytes (by decide)]
  dsimp only
  rw [crc32_banana]; rfl

private theorem decodeBlock_runs : decodeBlockExecutable runsBlk = .ok runsBytes := by
  unfold decodeBlockExecutable runsBlk
  simp only [Bool.false_eq_true, ↓reduceIte, show ¬(5 > 10 + BackEnd.maxBlockLen 1) by decide]
  rw [walkPlain_runs]; dsimp only
  unfold BackEnd.finishBlock
  rw [unrle_runs]
  dsimp only
  rw [crc32_runs]; rfl

private theorem decodeBlock_abra : decodeBlockExecutable abraBlk = .ok abracadabraBytes := by
  unfold decodeBlockExecutable abraBlk
  simp only [Bool.false_eq_true, ↓reduceIte, show ¬(2 > 10 + BackEnd.maxBlockLen 1) by decide]
  rw [walkPlain_abra]; dsimp only
  unfold BackEnd.finishBlock
  rw [BackEnd.unrle_of_not_hasRle1Quartet abracadabraBytes (by decide)]
  dsimp only
  rw [crc32_abra]; rfl

/-- Real `bz2.compress(b"hello")` end-to-end witness across `mibz2Spec`, `decodeStreamsExecutable`,
`Parallel.seqDecode concreteBlockOracle`, and exact bit consumption `ValidBzip2Trace`. -/
theorem witness_hello_spec :
    mibz2Spec bz2Hello = .ok helloBytes ∧
    decodeStreamsExecutable bz2Hello = .ok helloBytes ∧
    Parallel.seqDecode concreteBlockOracle bz2Hello = .ok helloBytes ∧
    ValidBzip2Trace bz2Hello 0 true none (8 * bz2Hello.length) helloBytes := by
  have htr : ValidBzip2Trace bz2Hello 0 true none (8 * bz2Hello.length) helloBytes := by
    apply ValidBzip2Trace.header 0 1 (8 * bz2Hello.length) true helloBytes ⟨0, rfl⟩ rfl (by decide)
    have hblk := ValidBzip2Trace.block 32 1 209 (8 * bz2Hello.length) 0 helloBlk helloBytes []
      rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull helloBlk).symm.trans decodeBlock_hello)
      (ValidBzip2Trace.eos 241 1 (8 * bz2Hello.length) 0x1931653d [] rfl (by decide)
        (ValidBzip2Trace.eof (8 * bz2Hello.length) ⟨41, rfl⟩ rfl))
    simpa [List.append_nil] using hblk
  have hm : mibz2Spec bz2Hello = .ok helloBytes :=
    (decodeBzip2Streams_ok_iff_exact_consumption bz2Hello helloBytes).mpr htr
  have ⟨h1, h2⟩ := backEnd_decodeStreams_eq_parallel_seqDecode bz2Hello
  exact ⟨hm, h2.trans (h1.symm.trans hm), h1.symm.trans hm, htr⟩

/-- Real `bz2.compress(b"banana")` end-to-end witness. -/
theorem witness_banana_spec :
    mibz2Spec bz2Banana = .ok bananaBytes := by
  apply (decodeBzip2Streams_ok_iff_exact_consumption bz2Banana bananaBytes).mpr
  apply ValidBzip2Trace.header 0 1 (8 * bz2Banana.length) true bananaBytes ⟨0, rfl⟩ rfl (by decide)
  have hblk := ValidBzip2Trace.block 32 1 199 (8 * bz2Banana.length) 0 bananaBlk bananaBytes []
    rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull bananaBlk).symm.trans decodeBlock_banana)
    (ValidBzip2Trace.eos 231 1 (8 * bz2Banana.length) 0xefb6ec01 [] rfl (by decide)
      (ValidBzip2Trace.eof (8 * bz2Banana.length) ⟨39, rfl⟩ rfl))
  simpa [List.append_nil] using hblk

/-- Real RLE1 quartet-expansion end-to-end witness (`bz2.compress(b"aaaaaaabbbbbbb")`). -/
theorem witness_runs_spec :
    mibz2Spec bz2Runs = .ok runsBytes := by
  apply (decodeBzip2Streams_ok_iff_exact_consumption bz2Runs runsBytes).mpr
  apply ValidBzip2Trace.header 0 1 (8 * bz2Runs.length) true runsBytes ⟨0, rfl⟩ rfl (by decide)
  have hblk := ValidBzip2Trace.block 32 1 221 (8 * bz2Runs.length) 0 runsBlk runsBytes []
    rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull runsBlk).symm.trans decodeBlock_runs)
    (ValidBzip2Trace.eos 253 1 (8 * bz2Runs.length) 0xac066dd0 [] rfl (by decide)
      (ValidBzip2Trace.eof (8 * bz2Runs.length) ⟨42, rfl⟩ rfl))
  simpa [List.append_nil] using hblk

/-- Real `bz2.compress(b"abracadabra")` end-to-end witness. -/
theorem witness_abracadabra_spec :
    mibz2Spec bz2Abracadabra = .ok abracadabraBytes := by
  apply (decodeBzip2Streams_ok_iff_exact_consumption bz2Abracadabra abracadabraBytes).mpr
  apply ValidBzip2Trace.header 0 1 (8 * bz2Abracadabra.length) true abracadabraBytes ⟨0, rfl⟩ rfl (by decide)
  have hblk := ValidBzip2Trace.block 32 1 245 (8 * bz2Abracadabra.length) 0 abraBlk abracadabraBytes []
    rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull abraBlk).symm.trans decodeBlock_abra)
    (ValidBzip2Trace.eos 277 1 (8 * bz2Abracadabra.length) 0x236d4bd8 [] rfl (by decide)
      (ValidBzip2Trace.eof (8 * bz2Abracadabra.length) ⟨45, rfl⟩ rfl))
  simpa [List.append_nil] using hblk

/-- Real empty bzip2 stream `bz2.compress(b"")` end-to-end witness. -/
theorem witness_empty_stream_spec :
    mibz2Spec bz2Empty = .ok [] :=
  BackEnd.decodeStreams_emptyBzip2Stream parseFrontEndBody BackEnd.decodeBlockFull 1 (by omega) (by omega)

/-- Real concatenated two-stream archive (`bz2Hello ++ bz2Banana` → `"hellobanana"`) with
exact bit consumption (`0 → 32 → 241 → 328 → 360 → 559 → 640 = 8 * 80`). -/
theorem witness_concat_hello_banana_spec :
    mibz2Spec bz2HelloBanana = .ok (helloBytes ++ bananaBytes) ∧
    decodeStreamsExecutable bz2HelloBanana = .ok (helloBytes ++ bananaBytes) ∧
    Parallel.seqDecode concreteBlockOracle bz2HelloBanana = .ok (helloBytes ++ bananaBytes) ∧
    ValidBzip2Trace bz2HelloBanana 0 true none (8 * bz2HelloBanana.length)
      (helloBytes ++ bananaBytes) := by
  have htr : ValidBzip2Trace bz2HelloBanana 0 true none (8 * bz2HelloBanana.length)
      (helloBytes ++ bananaBytes) := by
    apply ValidBzip2Trace.header 0 1 (8 * bz2HelloBanana.length) true (helloBytes ++ bananaBytes) ⟨0, rfl⟩ rfl (by decide)
    apply ValidBzip2Trace.block 32 1 209 (8 * bz2HelloBanana.length) 0 helloBlk helloBytes bananaBytes
      rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull helloBlk).symm.trans decodeBlock_hello)
    apply ValidBzip2Trace.eos 241 1 (8 * bz2HelloBanana.length) 0x1931653d bananaBytes rfl (by decide)
    apply ValidBzip2Trace.header 328 1 (8 * bz2HelloBanana.length) false bananaBytes ⟨41, rfl⟩ rfl (by decide)
    have hblk2 := ValidBzip2Trace.block 360 1 199 (8 * bz2HelloBanana.length) 0 bananaBlk bananaBytes []
      rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull bananaBlk).symm.trans decodeBlock_banana)
      (ValidBzip2Trace.eos 559 1 (8 * bz2HelloBanana.length) 0xefb6ec01 [] rfl (by decide)
        (ValidBzip2Trace.eof (8 * bz2HelloBanana.length) ⟨80, rfl⟩ rfl))
    simpa [List.append_nil] using hblk2
  have hm : mibz2Spec bz2HelloBanana = .ok (helloBytes ++ bananaBytes) :=
    (decodeBzip2Streams_ok_iff_exact_consumption bz2HelloBanana _).mpr htr
  have ⟨h1, h2⟩ := backEnd_decodeStreams_eq_parallel_seqDecode bz2HelloBanana
  exact ⟨hm, h2.trans (h1.symm.trans hm), h1.symm.trans hm, htr⟩

/-- Real concatenated empty + non-empty archive (`bz2Empty ++ bz2Hello` → `"hello"`). -/
theorem witness_concat_empty_hello_spec :
    mibz2Spec (bz2Empty ++ bz2Hello) = .ok helloBytes := by
  apply (decodeBzip2Streams_ok_iff_exact_consumption (bz2Empty ++ bz2Hello) helloBytes).mpr
  apply ValidBzip2Trace.header 0 1 (8 * (bz2Empty ++ bz2Hello).length) true helloBytes ⟨0, rfl⟩ rfl (by decide)
  apply ValidBzip2Trace.eos 32 1 (8 * (bz2Empty ++ bz2Hello).length) 0 helloBytes rfl (by decide)
  apply ValidBzip2Trace.header 112 1 (8 * (bz2Empty ++ bz2Hello).length) false helloBytes ⟨14, rfl⟩ rfl (by decide)
  have hblk := ValidBzip2Trace.block 144 1 209 (8 * (bz2Empty ++ bz2Hello).length) 0 helloBlk helloBytes []
    rfl (by decide) ((decodeBlockExecutable_eq_decodeBlockFull helloBlk).symm.trans decodeBlock_hello)
    (ValidBzip2Trace.eos 353 1 (8 * (bz2Empty ++ bz2Hello).length) 0x1931653d [] rfl (by decide)
      (ValidBzip2Trace.eof (8 * (bz2Empty ++ bz2Hello).length) ⟨55, rfl⟩ rfl))
  simpa [List.append_nil] using hblk

/-! ## 2. Real Malformed-Input Kernel Witnesses Through `mibz2Spec` -/

/-- Symbolic-fuel single-step helpers for `BackEnd.decodeStreamsAux` (avoids unary fuel expansion). -/
private theorem step_header_ok (data : List UInt8) (fuel bit blocks streams level : Nat)
    (first : Bool) (acc : List UInt8)
    (hhdr : BackEnd.parseStreamHeaderAt data (bit / 8) first = .ok (some level)) :
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data (fuel + 1) (.header first) bit blocks streams acc =
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data fuel (.stream level 0) (bit + 32) blocks streams acc := by
  conv_lhs => unfold BackEnd.decodeStreamsAux
  simp [hhdr]

private theorem step_stream_err (data : List UInt8) (fuel level bit blocks streams used : Nat)
    (combined : UInt32) (acc : List UInt8) (k : ErrorKind)
    (herr : BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .err k used) :
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data (fuel + 1) (.stream level combined) bit blocks streams acc =
    .error { kind := k, block := some blocks, bit := some bit } := by
  conv_lhs => unfold BackEnd.decodeStreamsAux
  simp [herr]

private theorem step_stream_block_err (data : List UInt8) (fuel level bit blocks streams used : Nat)
    (combined : UInt32) (blk : BackEnd.BlockInput) (acc : List UInt8) (k : ErrorKind)
    (hitem : BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .ok (.block blk used))
    (hfit : bit + used ≤ 8 * data.length)
    (hdec : decodeBlockExecutable blk = .error k) :
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data (fuel + 1) (.stream level combined) bit blocks streams acc =
    .error { kind := k, block := some blocks, bit := some bit } := by
  conv_lhs => unfold BackEnd.decodeStreamsAux
  dsimp only
  rw [hitem]
  have hnotgt : ¬(bit + used > 8 * data.length) := by omega
  simp [hnotgt, hdec]

private theorem step_stream_block_ok (data : List UInt8) (fuel level bit blocks streams used : Nat)
    (combined : UInt32) (blk : BackEnd.BlockInput) (raw acc : List UInt8)
    (hitem : BackEnd.parseBitstreamItem parseFrontEndBody data bit level = .ok (.block blk used))
    (hfit : bit + used ≤ 8 * data.length)
    (hdec : decodeBlockExecutable blk = .ok raw) :
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data (fuel + 1) (.stream level combined) bit blocks streams acc =
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data fuel (.stream level (BackEnd.combineStep combined blk.storedCrc))
      (bit + used) (blocks + 1) streams (acc ++ raw) := by
  conv_lhs => unfold BackEnd.decodeStreamsAux
  dsimp only
  rw [hitem]
  have hnotgt : ¬(bit + used > 8 * data.length) := by omega
  simp [hnotgt, hdec]

private theorem step_stream_eos_ok (data : List UInt8) (fuel level bit blocks streams used : Nat)
    (combined : UInt32) (acc : List UInt8)
    (hitem : BackEnd.parseBitstreamItem parseFrontEndBody data bit level =
      .ok (.endOfStream combined used))
    (hfit : bit + used ≤ 8 * data.length) :
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data (fuel + 1) (.stream level combined) bit blocks streams acc =
    BackEnd.decodeStreamsAux (BackEnd.parseBitstreamItem parseFrontEndBody) decodeBlockExecutable
      data fuel (.header false) (BackEnd.alignToByte (bit + used)) blocks (streams + 1) acc := by
  conv_lhs => unfold BackEnd.decodeStreamsAux
  dsimp only
  rw [hitem]
  have hnotgt : ¬(bit + used > 8 * data.length) := by omega
  simp [hnotgt]

theorem witness_err_empty :
    mibz2Spec [] = .error { kind := .empty, block := none, bit := some 0 } :=
  mibz2_malformed_input_spec.1

theorem witness_err_notBz2 :
    mibz2Spec (bytes [0x00, 0x01, 0x02, 0x03]) =
      .error { kind := .notBz2, block := none, bit := some 0 } :=
  mibz2_malformed_input_spec.2.1 _ (by decide) rfl

theorem witness_err_truncated :
    mibz2Spec (bz2Hello.take 20) =
      .error { kind := .truncated, block := some 0, bit := some 32 } := by
  have hp : BackEnd.parseBitstreamItem parseFrontEndBody (bz2Hello.take 20) 32 1 =
      .overran 140 := rfl
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bz2Hello.take 20
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  exact BackEnd.decodeStreamsAux_overran_truncated _ _ d _ 1 0 32 0 0 [] 140 hp

theorem witness_err_badBlockMagic :
    mibz2Spec (bytes [66, 90, 104, 49, 0, 0, 0, 0, 0, 0, 0, 0]) =
      .error { kind := .badBlockMagic, block := some 0, bit := some 32 } := by
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bytes [66, 90, 104, 49, 0, 0, 0, 0, 0, 0, 0, 0]
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  exact step_stream_err d _ 1 32 0 0 48 0 [] .badBlockMagic rfl

theorem witness_err_randomised :
    mibz2Spec (bytes [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0x80, 0, 0, 0]) =
      .error { kind := .randomised, block := some 0, bit := some 32 } := by
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bytes [66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 0, 0, 0, 0, 0x80, 0, 0, 0]
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  exact step_stream_err d _ 1 32 0 0 105 0 [] .randomised rfl

theorem witness_err_streamCrc :
    mibz2Spec (bz2Empty.set 13 1) =
      .error { kind := .streamCrc 1 0, block := some 0, bit := some 32 } := by
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bz2Empty.set 13 1
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  exact BackEnd.decodeStreamsAux_streamCrc_mismatch _ _ d _ 1 0 1 32 0 0 80 [] rfl (by decide) (by decide)

theorem witness_err_trailingData :
    mibz2Spec (bz2Hello ++ [0xFF]) =
      .error { kind := .trailingData, block := none, bit := some (8 * bz2Hello.length) } := by
  have hp : BackEnd.parseBitstreamItem parseFrontEndBody (bz2Hello ++ [0xFF]) 32 1 =
      .ok (.block helloBlk 209) := rfl
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bz2Hello ++ [0xFF]
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  rw [step_stream_block_ok d _ 1 32 0 0 209 0 helloBlk helloBytes [] hp (by decide) decodeBlock_hello]
  rw [show 8 * d.length = (8 * d.length - 1) + 1 by decide]
  rw [show BackEnd.combineStep 0 helloBlk.storedCrc = 0x1931653d by decide]
  rw [step_stream_eos_ok d _ 1 241 1 0 80 0x1931653d ([] ++ helloBytes) rfl (by decide)]
  rw [show BackEnd.alignToByte (241 + 80) = 8 * 41 by decide]
  rw [show 8 * d.length - 1 = (8 * d.length - 2) + 1 by decide]
  exact BackEnd.decodeStreamsAux_trailingData _ _ d _ 41 1 1 ([] ++ helloBytes) (by decide) rfl

theorem witness_err_blockCrc :
    mibz2Spec (bz2Hello.set 10 26) =
      .error { kind := .blockCrc 0x1a31653d 0x1931653d, block := some 0, bit := some 32 } := by
  have hp : BackEnd.parseBitstreamItem parseFrontEndBody (bz2Hello.set 10 26) 32 1 =
      .ok (.block { level := 1, storedCrc := 0x1a31653d, randomised := false, origPtr := 1, bwtColumn := helloL } 209) := rfl
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bz2Hello.set 10 26
  let badBlk : BackEnd.BlockInput :=
    { level := 1, storedCrc := 0x1a31653d, randomised := false, origPtr := 1, bwtColumn := helloL }
  have hdec : decodeBlockExecutable badBlk = .error (.blockCrc 0x1a31653d 0x1931653d) := by
    unfold decodeBlockExecutable badBlk
    simp only [Bool.false_eq_true, ↓reduceIte, show ¬(1 > 10 + BackEnd.maxBlockLen 1) by decide]
    rw [walkPlain_hello]; dsimp only
    unfold BackEnd.finishBlock
    rw [BackEnd.unrle_of_not_hasRle1Quartet helloBytes (by decide)]
    dsimp only
    rw [crc32_hello]; rfl
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  exact step_stream_block_err d _ 1 32 0 0 209 0 badBlk [] (.blockCrc 0x1a31653d 0x1931653d)
    hp (by decide) hdec

theorem witness_err_badOrigPtr_postMtf :
    mibz2Spec (bz2Hello.set 16 2) =
      .error { kind := .badOrigPtr, block := some 0, bit := some 32 } := by
  have hp : BackEnd.parseBitstreamItem parseFrontEndBody (bz2Hello.set 16 2) 32 1 =
      .ok (.block { level := 1, storedCrc := 0x1931653d, randomised := false, origPtr := 5, bwtColumn := helloL } 209) := rfl
  unfold mibz2Spec
  rw [← decodeStreamsExecutable_eq_decodeBzip2Streams]
  unfold decodeStreamsExecutable BackEnd.decodeStreams
  set d := bz2Hello.set 16 2
  let badOpBlk : BackEnd.BlockInput :=
    { level := 1, storedCrc := 0x1931653d, randomised := false, origPtr := 5, bwtColumn := helloL }
  have hdec : decodeBlockExecutable badOpBlk = .error .badOrigPtr := by
    unfold decodeBlockExecutable badOpBlk
    simp only [Bool.false_eq_true, ↓reduceIte, show ¬(5 > 10 + BackEnd.maxBlockLen 1) by decide]
    rw [Routes.walkPlain_eq_refCheckedInvert]
    unfold Routes.refCheckedInvert
    simp [helloL, bytes]
  rw [show 8 * d.length + 2 = (8 * d.length + 1) + 1 by omega]
  rw [step_header_ok d _ 0 0 0 1 true [] rfl]
  rw [show 8 * d.length + 1 = (8 * d.length) + 1 by omega]
  exact step_stream_block_err d _ 1 32 0 0 209 0 badOpBlk [] .badOrigPtr hp (by decide) hdec

/-! ## 3. Concrete Speculative Pool, False-Positive Magic & Parallel Entry-Point Witnesses -/

private theorem oracle_helloBanana_blk0 :
    concreteBlockOracle.parseAndDecode bz2HelloBanana 32 1 =
      .ok (.block 241 0x1931653d (.ok helloBytes)) := by
  change concreteParseAndDecode bz2HelloBanana 32 1 = _
  unfold concreteParseAndDecode
  have h0 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 32 1 =
      .ok (.block helloBlk 209) := rfl
  rw [h0]
  dsimp only
  rw [decodeBlock_hello]
  rfl

private theorem oracle_helloBanana_eos0 :
    concreteBlockOracle.parseAndDecode bz2HelloBanana 241 1 =
      .ok (.endStream 0x1931653d 321) := rfl

private theorem oracle_helloBanana_blk1 :
    concreteBlockOracle.parseAndDecode bz2HelloBanana 360 1 =
      .ok (.block 559 0xefb6ec01 (.ok bananaBytes)) := by
  change concreteParseAndDecode bz2HelloBanana 360 1 = _
  unfold concreteParseAndDecode
  have h1 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 360 1 =
      .ok (.block bananaBlk 199) := rfl
  rw [h1]
  dsimp only
  rw [decodeBlock_banana]
  rfl

private theorem oracle_helloBanana_eos1 :
    concreteBlockOracle.parseAndDecode bz2HelloBanana 559 1 =
      .ok (.endStream 0xefb6ec01 639) := rfl

/-- Construct a sound worker result table for `concreteBlockOracle` at speculative level `lvl`. -/
def runConcreteWorker (data : List UInt8) (lvl bit : Nat) : Option Parallel.SpecDone :=
  match concreteBlockOracle.parseAndDecode data bit lvl with
  | .ok (.block endBit crc (.ok out)) => some ⟨endBit, lvl, out, crc⟩
  | _ => none

theorem runConcreteWorker_sound (data : List UInt8) (lvl bit : Nat) (d : Parallel.SpecDone)
    (h : runConcreteWorker data lvl bit = some d) :
    concreteBlockOracle.parseAndDecode data bit d.level =
      .ok (.block d.endBit d.crc (.ok d.bytes)) := by
  unfold runConcreteWorker at h
  cases hp : concreteBlockOracle.parseAndDecode data bit lvl with
  | error _ => rw [hp] at h; cases h
  | ok item =>
    rw [hp] at h
    cases item with
    | endStream _ _ => cases h
    | block endBit crc dec =>
      cases dec with
      | error _ => cases h
      | ok out =>
        simp only [Option.some.injEq] at h
        subst h
        exact hp

/-- Concrete complete speculative pool on `bz2HelloBanana` using `Parallel.blockMagicsParallel`
plus an injected adversarial false-positive candidate bit (`100`) inside block 0's payload. -/
def concreteCompletePool : Parallel.SpecPool concreteBlockOracle bz2HelloBanana where
  cands := 100 :: Parallel.blockMagicsParallel bz2HelloBanana 2
  results := runConcreteWorker bz2HelloBanana 1
  pool_sound := fun bit d h => runConcreteWorker_sound bz2HelloBanana 1 bit d h

/-- Concrete partial speculative pool on `bz2HelloBanana` that intentionally omits the second
stream's block candidate, forcing mid-stream fallback after delivering block 0 (`"hello"`). -/
def concretePartialPool : Parallel.SpecPool concreteBlockOracle bz2HelloBanana where
  cands := [32, 100]
  results := runConcreteWorker bz2HelloBanana 1
  pool_sound := fun bit d h => runConcreteWorker_sound bz2HelloBanana 1 bit d h

/-- Kernel witness: `Parallel.blockMagicsParallel` finds the exact two true block starts (`32`, `360`)
of `bz2HelloBanana`. -/
theorem witness_magicScan_helloBanana :
    Parallel.blockMagicsParallel bz2HelloBanana 2 = [32, 360] := rfl

private theorem worker_helloBanana_32 :
    runConcreteWorker bz2HelloBanana 1 32 = some ⟨241, 1, helloBytes, 0x1931653d⟩ := by
  unfold runConcreteWorker
  rw [oracle_helloBanana_blk0]

private theorem worker_helloBanana_360 :
    runConcreteWorker bz2HelloBanana 1 360 = some ⟨559, 1, bananaBytes, 0xefb6ec01⟩ := by
  unfold runConcreteWorker
  rw [oracle_helloBanana_blk1]

/-- Clean symbolic single-step lemmas for `Parallel.walkChainAux` (prevents `simp` from unfolding
concrete byte lists or pool closures inside recursive calls). -/
private theorem walk_step_eof (O : Parallel.BlockOracle) (data : List UInt8)
    (pool : Parallel.SpecPool O data) (bit : Nat) (heof : bit / 8 = data.length) :
    Parallel.walkChainAux O data pool bit false none = .accepted [] := by
  rw [Parallel.walkChainAux.eq_def]
  have hb : (bit / 8 == data.length) = true := beq_iff_eq.mpr heof
  simp [hb]

private theorem walk_step_hdr (O : Parallel.BlockOracle) (data : List UInt8)
    (pool : Parallel.SpecPool O data) (bit level : Nat) (first : Bool)
    (hne : (bit / 8 == data.length && !first) = false)
    (hhdr : Parallel.parseStreamHeader data (bit / 8) = some level)
    (h32 : bit + 32 ≤ 8 * data.length) :
    Parallel.walkChainAux O data pool bit first none =
      Parallel.walkChainAux O data pool (bit + 32) false (some (level, 0)) := by
  conv_lhs => rw [Parallel.walkChainAux.eq_def]
  simp [hne, hhdr, h32]

private theorem walk_step_eos (O : Parallel.BlockOracle) (data : List UInt8)
    (pool : Parallel.SpecPool O data) (bit level endBit : Nat) (combined : UInt32)
    (hr : Parallel.read48 data bit = some Parallel.END_MAGIC)
    (ho : O.parseAndDecode data bit level = .ok (.endStream combined endBit))
    (hadv : bit < Parallel.alignByte endBit ∧ Parallel.alignByte endBit ≤ 8 * data.length) :
    Parallel.walkChainAux O data pool bit false (some (level, combined)) =
      Parallel.walkChainAux O data pool (Parallel.alignByte endBit) false none := by
  conv_lhs => rw [Parallel.walkChainAux.eq_def]
  simp [hr, ho, hadv]

private theorem walk_step_blk (O : Parallel.BlockOracle) (data : List UInt8)
    (pool : Parallel.SpecPool O data) (bit level : Nat) (combined : UInt32)
    (d : Parallel.SpecDone)
    (hr : Parallel.read48 data bit = some Parallel.BLOCK_MAGIC)
    (hmem : bit ∈ pool.cands)
    (hres : pool.results bit = some d)
    (hlvl : d.level = level)
    (hadv : bit < d.endBit ∧ d.endBit ≤ 8 * data.length) :
    Parallel.walkChainAux O data pool bit false (some (level, combined)) =
      match Parallel.walkChainAux O data pool d.endBit false
          (some (level, Parallel.combineStep combined d.crc)) with
      | .accepted rest => .accepted (d.bytes :: rest)
      | .fellBack rest => .fellBack (d.bytes :: rest) := by
  conv_lhs => rw [Parallel.walkChainAux.eq_def]
  have hne : (Parallel.BLOCK_MAGIC == Parallel.END_MAGIC) = false := by decide
  simp [hr, hne, hmem, hres, hlvl, hadv]
  rfl

private theorem walk_step_blk_miss (O : Parallel.BlockOracle) (data : List UInt8)
    (pool : Parallel.SpecPool O data) (bit level : Nat) (combined : UInt32)
    (hr : Parallel.read48 data bit = some Parallel.BLOCK_MAGIC)
    (hmiss : bit ∉ pool.cands) :
    Parallel.walkChainAux O data pool bit false (some (level, combined)) = .fellBack [] := by
  conv_lhs => rw [Parallel.walkChainAux.eq_def]
  have hne : (Parallel.BLOCK_MAGIC == Parallel.END_MAGIC) = false := by decide
  simp [hr, hne, hmiss]

/-- Kernel witness: complete speculative pool (even with injected false-positive candidate `100`)
accepts `bz2HelloBanana` directly with ZERO fallback! -/
theorem witness_pooled_accept_no_fallback :
    Parallel.walkChain concreteBlockOracle bz2HelloBanana concreteCompletePool =
      .accepted [helloBytes, bananaBytes] ∧
    Parallel.pooledRecover concreteBlockOracle bz2HelloBanana concreteCompletePool =
      .ok (helloBytes ++ bananaBytes) := by
  have hm32 : 32 ∈ concreteCompletePool.cands := by
    change 32 ∈ 100 :: Parallel.blockMagicsParallel bz2HelloBanana 2
    rw [witness_magicScan_helloBanana]; decide
  have hm360 : 360 ∈ concreteCompletePool.cands := by
    change 360 ∈ 100 :: Parallel.blockMagicsParallel bz2HelloBanana 2
    rw [witness_magicScan_helloBanana]; decide
  have hwalk : Parallel.walkChain concreteBlockOracle bz2HelloBanana concreteCompletePool =
      .accepted [helloBytes, bananaBytes] := by
    unfold Parallel.walkChain
    rw [walk_step_hdr _ _ _ 0 1 true (by decide) rfl (by decide)]
    rw [walk_step_blk _ _ _ 32 1 0 ⟨241, 1, helloBytes, 0x1931653d⟩ rfl hm32
      worker_helloBanana_32 rfl (by decide)]
    rw [show Parallel.combineStep 0 0x1931653d = 0x1931653d by decide]
    rw [walk_step_eos _ _ _ 241 1 321 0x1931653d rfl oracle_helloBanana_eos0 (by decide)]
    rw [show Parallel.alignByte 321 = 328 by decide]
    rw [walk_step_hdr _ _ _ 328 1 false (by decide) rfl (by decide)]
    rw [walk_step_blk _ _ _ 360 1 0 ⟨559, 1, bananaBytes, 0xefb6ec01⟩ rfl hm360
      worker_helloBanana_360 rfl (by decide)]
    rw [show Parallel.combineStep 0 0xefb6ec01 = 0xefb6ec01 by decide]
    rw [walk_step_eos _ _ _ 559 1 639 0xefb6ec01 rfl oracle_helloBanana_eos1 (by decide)]
    rw [show Parallel.alignByte 639 = 640 by decide]
    rw [walk_step_eof _ _ _ 640 (by decide)]
  exact ⟨hwalk, by
    rw [Parallel.pooledRecover_eq_seqDecode]
    exact witness_concat_hello_banana_spec.2.2.1⟩

/-- Kernel witness: partial speculative pool delivers exact prefix `[helloBytes]`, falls back,
and recovers `"hellobanana"` identically via both `pooledRecover` and `streamFallback`! -/
theorem witness_pooled_partial_fallback_recovery :
    Parallel.walkChain concreteBlockOracle bz2HelloBanana concretePartialPool =
      .fellBack [helloBytes] ∧
    Parallel.pooledRecover concreteBlockOracle bz2HelloBanana concretePartialPool =
      .ok (helloBytes ++ bananaBytes) ∧
    Parallel.streamFallback concreteBlockOracle bz2HelloBanana concretePartialPool =
      (helloBytes ++ bananaBytes, none) := by
  have hm32 : 32 ∈ concretePartialPool.cands := by change 32 ∈ [32, 100]; decide
  have hm360 : 360 ∉ concretePartialPool.cands := by change 360 ∉ [32, 100]; decide
  have hwalk : Parallel.walkChain concreteBlockOracle bz2HelloBanana concretePartialPool =
      .fellBack [helloBytes] := by
    unfold Parallel.walkChain
    rw [walk_step_hdr _ _ _ 0 1 true (by decide) rfl (by decide)]
    rw [walk_step_blk _ _ _ 32 1 0 ⟨241, 1, helloBytes, 0x1931653d⟩ rfl hm32
      worker_helloBanana_32 rfl (by decide)]
    rw [show Parallel.combineStep 0 0x1931653d = 0x1931653d by decide]
    rw [walk_step_eos _ _ _ 241 1 321 0x1931653d rfl oracle_helloBanana_eos0 (by decide)]
    rw [show Parallel.alignByte 321 = 328 by decide]
    rw [walk_step_hdr _ _ _ 328 1 false (by decide) rfl (by decide)]
    rw [walk_step_blk_miss _ _ _ 360 1 0 rfl hm360]
  have hpref : Parallel.seqDecodePrefix concreteBlockOracle bz2HelloBanana =
      ([helloBytes, bananaBytes], none) :=
    (Parallel.walkChain_accepted_eq_seq concreteBlockOracle bz2HelloBanana
      concreteCompletePool [helloBytes, bananaBytes] witness_pooled_accept_no_fallback.1).1
  refine ⟨hwalk, ?_, ?_⟩
  · rw [Parallel.pooledRecover_eq_seqDecode]
    exact witness_concat_hello_banana_spec.2.2.1
  · rw [Parallel.streamFallback_eq_seqDecodePrefix, hpref]
    rfl

private theorem readStep_cons (c : UInt8) (cs : List UInt8) (rem : List (List UInt8))
    (termErr : Option DecodeError) (cap : Nat) :
    Parallel.readStep ⟨c :: cs, rem, termErr, none⟩ cap =
      (.ok ((c :: cs).take cap), ⟨(c :: cs).drop cap, rem, termErr, none⟩) := by
  rw [Parallel.readStep.eq_def]

private theorem readStep_nil_cons (b : List UInt8) (bs : List (List UInt8))
    (termErr : Option DecodeError) (cap : Nat) (hne : (cap == 0) = false) :
    Parallel.readStep ⟨[], b :: bs, termErr, none⟩ cap =
      Parallel.readStep ⟨b, bs, termErr, none⟩ cap := by
  conv_lhs => rw [Parallel.readStep.eq_def]
  simp [hne]

private theorem runReadSchedule_helloBanana_344 :
    let res := Parallel.runReadSchedule
      (Parallel.ReaderState.ofStream [helloBytes ++ bananaBytes] none) [3, 4, 4]
    res.1 = helloBytes ++ bananaBytes ∧ res.2.1 = none ∧ res.2.2.remBytes = [] := by
  have hb : helloBytes ++ bananaBytes =
      [(104 : UInt8), 101, 108, 108, 111, 98, 97, 110, 97, 110, 97] := rfl
  dsimp only
  rw [hb]
  simp only [Parallel.ReaderState.ofStream, Parallel.runReadSchedule]
  rw [readStep_nil_cons _ _ _ 3 rfl]
  rw [readStep_cons]
  simp only [List.take_succ_cons, List.take_zero, List.drop_succ_cons, List.drop_zero]
  rw [readStep_cons]
  simp only [List.take_succ_cons, List.take_zero, List.drop_succ_cons, List.drop_zero]
  rw [readStep_cons]
  simp only [List.take_succ_cons, List.take_zero, List.drop_succ_cons, List.drop_zero,
    Parallel.ReaderState.remBytes]
  exact ⟨rfl, trivial, rfl⟩

/-- Kernel witness: `BzReader::parallel_in_memory` draining `bz2HelloBanana` under chunked
caller read caps `[3, 4, 4]` emits exact bytes `"hellobanana"` and `none` error. -/
theorem witness_bzreader_chunked_schedule :
    let sf := Parallel.streamFallback concreteBlockOracle bz2HelloBanana concretePartialPool
    let res := Parallel.runReadSchedule (Parallel.ReaderState.ofStream [sf.1] sf.2) [3, 4, 4]
    res.1 = helloBytes ++ bananaBytes ∧ res.2.1 = none := by
  dsimp only
  rw [witness_pooled_partial_fallback_recovery.2.2]
  exact ⟨runReadSchedule_helloBanana_344.1, runReadSchedule_helloBanana_344.2.1⟩

/-- Kernel witness: `decode_parallel_shaped` (`ReadyRing` with reversed out-of-order worker
completions `[(1, .ok bananaBytes), (0, .ok helloBytes)]` + `wholeAssemble`) produces exact
concatenated bytes `"hellobanana"`. -/
theorem witness_shaped_out_of_order :
    let sched : List (Nat × Parallel.BlockRes) := [(1, .ok bananaBytes), (0, .ok helloBytes)]
    let drained := Parallel.drainReady (Parallel.insertAll (Parallel.ReadyRing.empty 4) sched) 0 2
    (match drained.2 with
     | none => (Except.ok (Parallel.wholeAssemble 4 4 ⟨[], drained.1⟩ []) : Except DecodeError (List UInt8))
     | some e => Except.error e) = .ok (helloBytes ++ bananaBytes) := by
  dsimp only
  have h := Parallel.decode_parallel_shaped_eq_sequential 4 4 4
    [.ok helloBytes, .ok bananaBytes] [(1, .ok bananaBytes), (0, .ok helloBytes)]
    (by
      change [(1, (Except.ok bananaBytes : Parallel.BlockRes)),
              (0, (Except.ok helloBytes : Parallel.BlockRes))].Perm
        [(0, (Except.ok helloBytes : Parallel.BlockRes)),
         (1, (Except.ok bananaBytes : Parallel.BlockRes))]
      exact List.Perm.swap _ _ [])
  exact h.trans rfl

/-- Symbolic single-step lemmas for `Parallel.contiguousValidAux`. -/
private theorem cv_step_eof (O : Parallel.BlockOracle) (data : List UInt8)
    (bits : List Nat) (plans : List (Option Parallel.BlockPlan)) (bit next : Nat)
    (heof : bit / 8 = data.length) (hne : data.isEmpty = false) (hn : next = bits.length) :
    Parallel.contiguousValidAux O data bits plans bit none next = true := by
  rw [Parallel.contiguousValidAux.eq_def]
  simp [beq_iff_eq.mpr heof, hne, beq_iff_eq.mpr hn]

private theorem cv_step_hdr (O : Parallel.BlockOracle) (data : List UInt8)
    (bits : List Nat) (plans : List (Option Parallel.BlockPlan)) (bit next level : Nat)
    (hne : (bit / 8 == data.length) = false)
    (hhdr : Parallel.parseStreamHeader data (bit / 8) = some level)
    (h32 : bit + 32 ≤ 8 * data.length) :
    Parallel.contiguousValidAux O data bits plans bit none next =
      Parallel.contiguousValidAux O data bits plans (bit + 32) (some (level, 0)) next := by
  conv_lhs => rw [Parallel.contiguousValidAux.eq_def]
  simp [hne, hhdr, h32]

private theorem cv_step_eos (O : Parallel.BlockOracle) (data : List UInt8)
    (bits : List Nat) (plans : List (Option Parallel.BlockPlan))
    (bit level endBit next : Nat) (combined : UInt32)
    (hr : Parallel.read48 data bit = some Parallel.END_MAGIC)
    (ho : O.parseAndDecode data bit level = .ok (.endStream combined endBit))
    (hadv : bit < Parallel.alignByte endBit ∧ Parallel.alignByte endBit ≤ 8 * data.length) :
    Parallel.contiguousValidAux O data bits plans bit (some (level, combined)) next =
      Parallel.contiguousValidAux O data bits plans (Parallel.alignByte endBit) none next := by
  conv_lhs => rw [Parallel.contiguousValidAux.eq_def]
  simp [hr, ho, hadv]

private theorem cv_step_blk (O : Parallel.BlockOracle) (data : List UInt8)
    (bits : List Nat) (plans : List (Option Parallel.BlockPlan))
    (bit level next : Nat) (combined : UInt32) (p : Parallel.BlockPlan)
    (hr : Parallel.read48 data bit = some Parallel.BLOCK_MAGIC)
    (hb : bits[next]? = some bit) (hp : plans[next]? = some (some p))
    (hlvl : p.level = level)
    (hadv : bit < p.endBit ∧ p.endBit ≤ 8 * data.length) :
    Parallel.contiguousValidAux O data bits plans bit (some (level, combined)) next =
      Parallel.contiguousValidAux O data bits plans p.endBit
        (some (level, Parallel.combineStep combined p.crc)) (next + 1) := by
  conv_lhs => rw [Parallel.contiguousValidAux.eq_def]
  have hne : (Parallel.BLOCK_MAGIC == Parallel.END_MAGIC) = false := by decide
  simp [hr, hne, hb, hp, hlvl, hadv]

/-- Concrete `ValidBzip2Trace` witnessing exact bit-by-bit consumption of `bz2HelloBanana`
(`0 → 32 → 241 → 328 → 360 → 559 → 640 = 8 * bz2HelloBanana.length`). -/
theorem trace_helloBanana :
    ValidBzip2Trace bz2HelloBanana 0 true none (8 * bz2HelloBanana.length) (helloBytes ++ bananaBytes) := by
  have hb0 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 32 1 =
      .ok (.block helloBlk 209) := rfl
  have he0 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 241 1 =
      .ok (.endOfStream 0x1931653d 80) := rfl
  have hb1 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 360 1 =
      .ok (.block bananaBlk 199) := rfl
  have he1 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 559 1 =
      .ok (.endOfStream 0xefb6ec01 80) := rfl
  have hd0 : BackEnd.decodeBlockFull helloBlk = .ok helloBytes :=
    (decodeBlockExecutable_eq_decodeBlockFull helloBlk).symm.trans decodeBlock_hello
  have hd1 : BackEnd.decodeBlockFull bananaBlk = .ok bananaBytes :=
    (decodeBlockExecutable_eq_decodeBlockFull bananaBlk).symm.trans decodeBlock_banana
  have htr : ValidBzip2Trace bz2HelloBanana 0 true none (8 * bz2HelloBanana.length)
      (helloBytes ++ (bananaBytes ++ [])) :=
    .header 0 1 (8 * bz2HelloBanana.length) true _ ⟨0, rfl⟩ rfl (by decide)
      (.block 32 1 209 (8 * bz2HelloBanana.length) 0 helloBlk helloBytes _ hb0 (by decide) hd0
        (.eos 241 1 (8 * bz2HelloBanana.length) 0x1931653d _ he0 (by decide)
          (.header 328 1 (8 * bz2HelloBanana.length) false _ ⟨41, rfl⟩ rfl (by decide)
            (.block 360 1 199 (8 * bz2HelloBanana.length) 0 bananaBlk bananaBytes [] hb1 (by decide) hd1
              (.eos 559 1 (8 * bz2HelloBanana.length) 0xefb6ec01 [] he1 (by decide)
                (.eof 640 ⟨80, rfl⟩ (by decide)))))))
  simpa using htr

/-- **Full Master Theorem Non-Vacuity Discharge**:
instantiates `mibz2_end_to_end_spec` directly on the real concatenated bzip2 archive
`bz2HelloBanana`, proving EVERY hypothesis — including `PoolCoversTrace` for zero-fallback
speculative acceptance (clause 5c) and coupled `outcomes` for `decode_parallel_shaped` (clause 4) —
is simultaneously inhabited and yields exact output `"hellobanana"` across all 7 entry-point
clauses: `decode`, exact consumption, `decode_parallel_direct`, `decode_parallel_shaped`,
`decode_pooled`/`par_fused` (with zero-fallback acceptance), `BzReader::parallel_in_memory`,
and `decode_blocks`/`scan`. -/
theorem witness_master_theorem_nonvacuous :
    mibz2Spec bz2HelloBanana = .ok (helloBytes ++ bananaBytes) ∧
    Parallel.contiguousRecover concreteBlockOracle bz2HelloBanana (some (helloBytes ++ bananaBytes)) =
      .ok (helloBytes ++ bananaBytes) ∧
    (let drained := Parallel.drainReady
       (Parallel.insertAll (Parallel.ReadyRing.empty 4) [(1, .ok bananaBytes), (0, .ok helloBytes)]) 0 2
     (match drained.2 with
      | none => (Except.ok (Parallel.wholeAssemble 4 4 ⟨[], drained.1⟩ []) : Except DecodeError (List UInt8))
      | some e => Except.error e) = .ok (helloBytes ++ bananaBytes)) ∧
    Parallel.pooledRecover concreteBlockOracle bz2HelloBanana concreteCompletePool =
      .ok (helloBytes ++ bananaBytes) ∧
    (∃ blocks, Parallel.walkChain concreteBlockOracle bz2HelloBanana concreteCompletePool = .accepted blocks ∧
      blocks.flatten = helloBytes ++ bananaBytes) ∧
    (let sf := Parallel.streamFallback concreteBlockOracle bz2HelloBanana concreteCompletePool
     let res := Parallel.runReadSchedule (Parallel.ReaderState.ofStream [sf.1] sf.2) [3, 4, 4]
     res.1 = helloBytes ++ bananaBytes ∧ res.2.1 = none) ∧
    (Parallel.decodeBlocksRange concreteBlockOracle bz2HelloBanana 32 241 1 =
        .ok ([helloBytes], [0x1931653d]) ∧
     Parallel.decodeBlocksRange concreteBlockOracle bz2HelloBanana 360 559 1 =
        .ok ([bananaBytes], [0xefb6ec01])) := by
  let p0 : Parallel.BlockPlan := { endBit := 241, level := 1, len := 5, crc := 0x1931653d }
  let p1 : Parallel.BlockPlan := { endBit := 559, level := 1, len := 6, crc := 0xefb6ec01 }
  let plans : List (Option Parallel.BlockPlan) := [some p0, some p1]
  let blks : List (List UInt8) := [helloBytes, bananaBytes]
  let ws : List (Nat × List UInt8) := [(5, bananaBytes), (0, helloBytes)]
  let buf : List UInt8 := List.replicate 16 0
  let outcomes : List Parallel.BlockRes := [.ok helloBytes, .ok bananaBytes]
  let sched : List (Nat × Parallel.BlockRes) := [(1, .ok bananaBytes), (0, .ok helloBytes)]
  have hcv : Parallel.contiguousValid concreteBlockOracle bz2HelloBanana [32, 360] plans = true := by
    unfold Parallel.contiguousValid
    rw [cv_step_hdr _ _ _ _ 0 0 1 (by decide) rfl (by decide)]
    rw [cv_step_blk _ _ _ _ 32 1 0 0 p0 rfl rfl rfl rfl (by decide)]
    rw [show Parallel.combineStep 0 p0.crc = 0x1931653d by decide]
    rw [cv_step_eos _ _ _ _ 241 1 321 1 0x1931653d rfl oracle_helloBanana_eos0 (by decide)]
    rw [show Parallel.alignByte 321 = 328 by decide]
    rw [cv_step_hdr _ _ _ _ 328 1 1 (by decide) rfl (by decide)]
    rw [cv_step_blk _ _ _ _ 360 1 1 0 p1 rfl rfl rfl rfl (by decide)]
    rw [show Parallel.combineStep 0 p1.crc = 0xefb6ec01 by decide]
    rw [cv_step_eos _ _ _ _ 559 1 639 2 0xefb6ec01 rfl oracle_helloBanana_eos1 (by decide)]
    rw [show Parallel.alignByte 639 = 640 by decide]
    exact cv_step_eof _ _ _ _ 640 2 (by decide) (by decide) rfl
  have hpref : Parallel.seqDecodePrefix concreteBlockOracle bz2HelloBanana =
      ([helloBytes, bananaBytes], none) :=
    (Parallel.walkChain_accepted_eq_seq concreteBlockOracle bz2HelloBanana
      concreteCompletePool [helloBytes, bananaBytes] witness_pooled_accept_no_fallback.1).1
  have hsf : Parallel.streamFallback concreteBlockOracle bz2HelloBanana concreteCompletePool =
      (helloBytes ++ bananaBytes, none) := by
    rw [Parallel.streamFallback_eq_seqDecodePrefix, hpref]
    rfl
  have houtcomes : Parallel.seqOutcomes outcomes =
      Parallel.seqDecodePrefix concreteBlockOracle bz2HelloBanana := by
    rw [hpref]; rfl
  have hmaster := mibz2_end_to_end_spec bz2HelloBanana
    2 16 plans blks ws buf (some (helloBytes ++ bananaBytes))
    (by
      intro out hout
      cases hout
      refine ⟨[32, 360], rfl, rfl, rfl, ?_, hcv, ?_, by decide, rfl⟩
      · intro i hi p hp
        match i with
        | 0 =>
          simp only [plans, p0, List.getElem_cons_zero, Option.some.injEq] at hp
          subst hp; exact oracle_helloBanana_blk0
        | 1 =>
          simp only [plans, p1, List.getElem_cons_succ, List.getElem_cons_zero, Option.some.injEq] at hp
          subst hp; exact oracle_helloBanana_blk1
        | _ + 2 =>
          simp only [List.length_cons, List.length_nil] at hi; omega
      · change [(5, bananaBytes), (0, helloBytes)].Perm [(0, helloBytes), (5, bananaBytes)]
        exact List.Perm.swap _ _ [])
    4 4 4 outcomes sched
    (by
      change [(1, (Except.ok bananaBytes : Parallel.BlockRes)),
              (0, (Except.ok helloBytes : Parallel.BlockRes))].Perm
        [(0, (Except.ok helloBytes : Parallel.BlockRes)),
         (1, (Except.ok bananaBytes : Parallel.BlockRes))]
      exact List.Perm.swap _ _ [])
    houtcomes
    concreteCompletePool [3, 4, 4]
    (by
      dsimp only
      rw [hsf]
      right
      exact ⟨runReadSchedule_helloBanana_344.2.2, rfl⟩)
  have hm : mibz2Spec bz2HelloBanana = .ok (helloBytes ++ bananaBytes) :=
    witness_concat_hello_banana_spec.1
  have hm32 : 32 ∈ concreteCompletePool.cands := by
    change 32 ∈ 100 :: Parallel.blockMagicsParallel bz2HelloBanana 2
    rw [witness_magicScan_helloBanana]; decide
  have hm360 : 360 ∈ concreteCompletePool.cands := by
    change 360 ∈ 100 :: Parallel.blockMagicsParallel bz2HelloBanana 2
    rw [witness_magicScan_helloBanana]; decide
  have hcov_res : ∃ blocks, Parallel.walkChain concreteBlockOracle bz2HelloBanana concreteCompletePool =
      .accepted blocks ∧ blocks.flatten = helloBytes ++ bananaBytes := by
    have hb0 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 32 1 =
        .ok (.block helloBlk 209) := rfl
    have he0 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 241 1 =
        .ok (.endOfStream 0x1931653d 80) := rfl
    have hb1 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 360 1 =
        .ok (.block bananaBlk 199) := rfl
    have he1 : BackEnd.parseBitstreamItem parseFrontEndBody bz2HelloBanana 559 1 =
        .ok (.endOfStream 0xefb6ec01 80) := rfl
    have hd0 : BackEnd.decodeBlockFull helloBlk = .ok helloBytes :=
      (decodeBlockExecutable_eq_decodeBlockFull helloBlk).symm.trans decodeBlock_hello
    have hd1 : BackEnd.decodeBlockFull bananaBlk = .ok bananaBytes :=
      (decodeBlockExecutable_eq_decodeBlockFull bananaBlk).symm.trans decodeBlock_banana
    have hcov : PoolCoversValidTrace bz2HelloBanana concreteCompletePool
        0 true none (8 * bz2HelloBanana.length) (helloBytes ++ (bananaBytes ++ [])) :=
      .header 0 1 (8 * bz2HelloBanana.length) true _ ⟨0, rfl⟩ rfl (by decide)
        (.block 32 1 209 (8 * bz2HelloBanana.length) 0 helloBlk helloBytes _ hb0 (by decide) hd0
          hm32 worker_helloBanana_32
          (.eos 241 1 (8 * bz2HelloBanana.length) 0x1931653d _ he0 (by decide)
            (.header 328 1 (8 * bz2HelloBanana.length) false _ ⟨41, rfl⟩ rfl (by decide)
              (.block 360 1 199 (8 * bz2HelloBanana.length) 0 bananaBlk bananaBytes [] hb1 (by decide) hd1
                hm360 worker_helloBanana_360
                (.eos 559 1 (8 * bz2HelloBanana.length) 0xefb6ec01 [] he1 (by decide)
                  (.eof 640 ⟨80, rfl⟩ (by decide)))))))
    simpa using hmaster.2.2.2.2.1.2.2 (helloBytes ++ (bananaBytes ++ [])) hcov
  have h5c := hcov_res
  have h6 : let sf := Parallel.streamFallback concreteBlockOracle bz2HelloBanana concreteCompletePool
            let res := Parallel.runReadSchedule (Parallel.ReaderState.ofStream [sf.1] sf.2) [3, 4, 4]
            res.1 = helloBytes ++ bananaBytes ∧ res.2.1 = none := by
    have hr := hmaster.2.2.2.2.2.1
    rw [hpref] at hr
    simpa using hr
  have h7a := hmaster.2.2.2.2.2.2.1 ⟨32, 241, 0x1931653d, 1⟩ helloBytes oracle_helloBanana_blk0
  have h7b := hmaster.2.2.2.2.2.2.1 ⟨360, 559, 0xefb6ec01, 1⟩ bananaBytes oracle_helloBanana_blk1
  exact ⟨hm, hmaster.2.2.1.trans hm, hmaster.2.2.2.1.trans hm,
    hmaster.2.2.2.2.1.1.trans hm, h5c, h6, ⟨h7a, h7b⟩⟩

/-- Kernel witness: `Settlement.settleChunks` on real RLE1-encoded `"aaaaaaabbbbbbb"`
(`"aaaa\x03bbbb\x03"`) split across arbitrary page chunks produces the exact same bytes and
CRC-32/BZIP2 as `BackEnd.finishBlock` (`0xac066dd0`). -/
theorem witness_settlement_runs_eq_backEnd :
    let chunks : List (List UInt8) := [runsRle.take 3, runsRle.drop 3]
    finishViaSettlement (Settlement.settleChunks chunks) runsRle 0xac066dd0 = .ok runsBytes ∧
    BackEnd.finishBlock runsRle 0xac066dd0 = .ok runsBytes := by
  dsimp only
  have h2 : BackEnd.finishBlock runsRle 0xac066dd0 = .ok runsBytes := by
    unfold BackEnd.finishBlock
    rw [unrle_runs]
    dsimp only
    rw [crc32_runs]
    rfl
  have h1 : finishViaSettlement
      (Settlement.settleChunks [runsRle.take 3, runsRle.drop 3])
      runsRle 0xac066dd0 = .ok runsBytes := by
    rw [finishViaSettlement_eq_finishBlock]
    · exact h2
    · intro out crc hfin
      have hinv := Settlement.settleChunks_foldl_inv Settlement.SettleState.init
        [runsRle.take 3, runsRle.drop 3] [] runsRle
        (by
          simp only [Settlement.SettleState.Inv, Settlement.SettleState.init,
            List.nil_append, List.append_nil, List.flatten_cons, List.flatten_nil,
            List.take_append_drop]
          exact ⟨by cases Settlement.unrleRef _ <;> rfl, rfl⟩)
      have hcomp := Settlement.SettleState.complete_sound hinv
      change (match Settlement.settleChunks [runsRle.take 3, runsRle.drop 3] with
        | .finished out crc => Settlement.unrleRef runsRle = .ok out ∧ crc = Settlement.crc32 out
        | .retryFromRuns => Settlement.unrleRef runsRle = .error .runUnfinished
        | .notApplied => False) at hcomp
      rw [hfin] at hcomp
      exact hcomp
  exact ⟨h1, h2⟩

end LeanBwt.EndToEnd.Witnesses
