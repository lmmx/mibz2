import Decoder
namespace Decoder
open LeanBwt RankGaps

variable {A B C D : Type}

-- Fold fusion, product sharing, commutation with a side condition,
-- ordered splitting and data refinement. No commutation of CRCs.
theorem fuse (f : A → B → A) (g : C → B → C) (h : A → C)
    (law : ∀ a b, h (f a b) = g (h a) b) (a : A) (xs : List B) :
    h (xs.foldl f a) = xs.foldl g (h a) := by
  induction xs generalizing a with
  | nil => rfl
  | cons x xs ih => simp only [List.foldl_cons, ih, law]

theorem share (f : A → B) (g : B → C) (h : B → D) (a : A) :
    (g (f a), h (f a)) = (let t := f a; (g t, h t)) := rfl

theorem commute (f g : A → A) (h : Function.Commute f g) (a : A) :
    f (g a) = g (f a) := h a

theorem join (f : A → B → A) (a : A) (xs ys : List B) :
    (xs ++ ys).foldl f a = ys.foldl f (xs.foldl f a) := List.foldl_append

theorem blocks (f : A → B) (xs ys : List A) :
    (xs ++ ys).map f = xs.map f ++ ys.map f := List.map_append

theorem refineData (impl : A → B) (abs : B → C) (spec : A → C)
    (law : ∀ a, abs (impl a) = spec a) (k : C → D) (a : A) :
    k (abs (impl a)) = k (spec a) := congrArg k (law a)

-- Split on production. The position is global, including across the primary.
def unpack (ps : List Piece) := ps.flatMap fun p => List.replicate p.width p.byte

theorem unpack_split (l q x : ℕ) (rs : List Run) :
    unpack (split l q x rs) = expand rs := by
  induction rs generalizing x with
  | nil => rfl
  | cons r rs ih =>
    obtain ⟨c,w⟩ := r
    simp only [split, unpack, expand, List.flatMap_cons] at *
    split
    · simp only [List.flatMap_cons, ih]
    · split
      · rename_i h
        have rep (a b : ℕ) : List.replicate a c ++ List.replicate b c =
            List.replicate (a+b) c := (List.replicate_add ..).symm
        split <;> split <;>
          simp only [List.flatMap_append, List.flatMap_cons, List.flatMap_nil, ih,
            List.nil_append, List.append_nil, ← List.append_assoc, rep] <;>
          congr 2 <;> omega
      · simp only [List.flatMap_cons, ih]

def issue (b : Block) (s : Mtf) := split 16 b.primary s.pos (flush s)

theorem issue_append (b : Block) (s : Mtf) (rs : List Run) :
    split 16 b.primary s.pos (flush s ++ rs) =
      issue b s ++ split 16 b.primary (s.pos + s.width) rs := by
  unfold issue flush
  split
  · rename_i h
    simp [h, split]
  · simp only [List.cons_append, List.nil_append, split]
    split_ifs <;> simp

def direct (b : Block) (s : Mtf) : List ℕ → Except Error (List Piece)
  | [] => .error .missingEnd
  | i :: is => match step b s i with
    | .fail e => .error e
    | .stop => .ok (issue b s)
    | .more t => direct b t is
    | .move t => (direct b t is).map (issue b s ++ ·)

private theorem step_pos (b : Block) (s t : Mtf) (i : ℕ) :
    (step b s i = .more t → t.pos = s.pos) ∧
    (step b s i = .move t → t.pos = s.pos + s.width) := by
  unfold step
  split_ifs <;> try simp
  · rintro rfl; rfl
  split <;> simp
  rintro rfl
  rfl

theorem splitMTF (b : Block) (s : Mtf) (xs : List ℕ) :
    direct b s xs = (front b s xs).map (split 16 b.primary s.pos) := by
  induction xs generalizing s with
  | nil => rfl
  | cons i is ih =>
    simp only [direct, front]
    cases e : step b s i with
    | fail => rfl
    | stop => rfl
    | more t => dsimp only; rw [ih, (step_pos b s t i).1 e]
    | move t =>
      dsimp only
      rw [ih, (step_pos b s t i).2 e]
      cases front b t is with
      | error => rfl
      | ok rs => exact congrArg Except.ok (issue_append b s rs).symm

-- The thin prefix and the strip cursor may be computed in either order.
def advanceThin (w : ℕ) (p : ℕ × ℕ) := (p.1+w, p.2)
def advanceStrip (p : ℕ × ℕ) := (p.1, p.2+1)
theorem reorder (w : ℕ) (p : ℕ × ℕ) :
    advanceThin w (advanceStrip p) = advanceStrip (advanceThin w p) :=
  commute (advanceThin w) advanceStrip (fun _ => rfl) p

abbrev Arena := List Node × List Node
theorem retained (ps : List Piece) (next : Arena → A) :
    next (arena false ps) = next (arena true ps) := congrArg next (arena_eq ps)

-- Fuse spell with settlement without crossing a block boundary or
-- settling padding. Remaining capacity travels with the RLE1/CRC state.
abbrev Budget := ℕ × Sink
def limited (z : Budget) (x : ℕ) : Budget :=
  if z.1 = 0 then z else (z.1 - 1, settle z.2 x)

theorem clip (xs : List ℕ) (n : ℕ) (s : Sink) :
    (xs.foldl limited (n,s)).2 = (xs.take n).foldl settle s := by
  induction xs generalizing n s with
  | nil => simp
  | cons x xs ih =>
    cases n with
    | zero => exact (ih 0 s).trans (by simp)
    | succ n => exact ih n (settle s x)

def streamWord (s : State) (z : Budget) (p : ℕ) :=
  (s.wordAt p).foldl limited z

theorem stream_spell (s : State) (ps : List ℕ) (z : Budget) :
    (spell s ps).foldl limited z = ps.foldl (streamWord s) z := by
  induction ps generalizing z with
  | nil => rfl
  | cons p ps ih =>
    change (s.wordAt p ++ spell s ps).foldl limited z = _
    rw [join, ih]
    rfl

def tiled (s : State) (p r k n : ℕ) :=
  (chase (wire s) p k).foldl (streamWord s) ((initial s p r).foldl limited (n,{}))

theorem par_fused (s : State) (p r k n : ℕ) (crc : UInt32) :
    consume crc (read s p r k n) = finish crc (tiled s p r k n).2 := by
  unfold consume read tiled
  rw [← clip, join, stream_spell]

-- Remove the list of chased rows as well. Price the lost lane parallelism.
def inlineChase (s : State) (p : ℕ) (z : Budget) : ℕ → Budget
  | 0 => z
  | k+1 => inlineChase s (wire s p) (streamWord s z (wire s p)) k

theorem inline_eq (s : State) (p : ℕ) (z : Budget) (k : ℕ) :
    (chase (wire s) p k).foldl (streamWord s) z = inlineChase s p z k := by
  induction k generalizing p z with
  | zero => rfl
  | succ k ih => exact ih _ _

end Decoder
