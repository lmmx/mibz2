import Synchronize

/- Price the post-wiring interface. A segment consumes return words
directly, without writing out row codes. Different anchors can execute
independently. Only their ordered joins depend on the preceding phase. -/
namespace Decoder.Lane
open LeanBwt

-- Remaining budget counts encoded input, not decompressed output. This
-- also covers a partial initial word and a lane ending inside a word.
abbrev Limited := ℕ → ℕ × Transfer
def offer (xs : List ℕ) : Limited := fun n => (n - xs.length, act (xs.take n))
def compose (a b : Limited) : Limited := fun n =>
  let l := a n
  let r := b l.1
  (r.1, thenDo l.2 r.2)

theorem compose_offer (xs ys : List ℕ) :
    compose (offer xs) (offer ys) = offer (xs ++ ys) := by
  funext n
  simp only [compose, offer, List.take_append, List.length_append, Nat.sub_sub, append]

section
def segment (s : State) (p : ℕ) : ℕ → Limited
  | 0 => offer []
  | k+1 =>
    let q := wire s p
    compose (offer (s.wordAt q)) (segment s q k)

theorem segment_eq (s : State) (p k : ℕ) :
    segment s p k = offer (spell s (chase (wire s) p k)) := by
  induction k generalizing p with
  | zero => rfl
  | succ k ih =>
    simp only [segment, chase, ih, compose_offer, spell, List.flatMap_cons]

theorem splitChase (f : ℕ → ℕ) (p j k : ℕ) :
    chase f p (j+k) = chase f p j ++ chase f (f^[j] p) k := by
  induction j generalizing p with
  | zero => simp [chase]
  | succ j ih =>
    rw [Nat.succ_add]
    simp only [chase, Function.iterate_succ_apply, ih, List.cons_append]

-- A specification witness. Each pair records the start anchor and number
-- of visits *observed* between that anchor and the next one. Production
-- discovers lengths and successors while chasing. No prescan is needed.
abbrev Cut := ℕ × ℕ
def itinerary (f : ℕ → ℕ) (p : ℕ) : List ℕ → List Cut
  | [] => []
  | n :: ns => (p,n) :: itinerary f (f^[n] p) ns

def ordered (s : State) (parts : List Cut) :=
  (parts.map (fun a => segment s a.1 a.2)).foldr compose (offer [])

theorem ordered_eq (s : State) (p : ℕ) (ns : List ℕ) :
    ordered s (itinerary (wire s) p ns) =
    offer (spell s (chase (wire s) p ns.sum)) := by
  induction ns generalizing p with
  | nil => rfl
  | cons n ns ih =>
    change compose (segment s p n) (ordered s (itinerary (wire s) ((wire s)^[n] p) ns)) =
      offer (spell s (chase (wire s) p (n + ns.sum)))
    rw [segment_eq, ih, compose_offer, splitChase]
    simp only [spell, List.flatMap_append]

-- The storage diagnostic appends many segments to a per-lane buffer.
-- A recorded slice is stable under arbitrary later appends. In particular
-- the order in which the slices were allocated need not be text order.
structure Slice where
  before : List ℕ
  data : List ℕ
  after : List ℕ

def Slice.fetch (p : Slice) :=
  ((p.before ++ p.data ++ p.after).drop p.before.length).take p.data.length

theorem slice_eq (p : Slice) : p.fetch = p.data := by
  rw [Slice.fetch, List.append_assoc, List.drop_left, List.take_left]

theorem pooled (summarize : List ℕ → Summary) (slots : List Slice) (q : Phase) (r : UInt32) :
    stitch (slots.map fun s => summarize s.fetch) q r =
    stitch (slots.map fun s => summarize s.data) q r ∧
    (slots.map (fun s => s.fetch.length)).sum =
      (slots.map (fun s => s.data.length)).sum := by
  simp [slice_eq]

-- Re-indexing physical slots is free of semantic effect when the same
-- successor chain is restored before folding. Order of join stays fixed.
theorem slot_order {m : ℕ} (records : Fin m → Cut) (σ : Equiv.Perm (Fin m))
    (order : List (Fin m)) (s : State) :
    ordered s ((order.map σ).map (records ∘ σ.symm)) = ordered s (order.map records) := by
  simp [List.map_map, Function.comp_def]

def run (s : State) (p r n : ℕ) (parts : List Cut) (crc : UInt32) : Result :=
  let result := compose (offer (initial s p r)) (ordered s parts) n
  check crc (observe (result.2 .idle))

theorem lane_law (s : State) (p r n k : ℕ) (crc : UInt32)
    (ns : List ℕ) (visits : ns.sum = k) :
    run s p r n (itinerary (wire s) p ns) crc = consume crc (read s p r k n) := by
  unfold run
  rw [ordered_eq, compose_offer, visits, consume_eq]
  rfl

-- The kernel obtains physical records out of order. It checks coverage
-- and joins in follower order. This certificate needs no prescan to
-- calculate anchors from their lengths.
variable {ι : Type}
def follow (next : ι → ι) (i : ι) : ℕ → List ι
  | 0 => []
  | m+1 => i :: follow next (next i) m

theorem follower_law (s : State) (slot : ι → Cut) (next : ι → ι) (root : ι)
    (m r n : ℕ) (crc : UInt32)
    (link : ∀ i, (wire s)^[(slot i).2] (slot i).1 = (slot (next i)).1) :
    let path := (follow next root m).map slot
    run s (slot root).1 r n path crc =
      consume crc (read s (slot root).1 r (path.map Prod.snd).sum n) := by
  have chain (i : ι) (k : ℕ) :
      let path := (follow next i k).map slot
      path = itinerary (wire s) (slot i).1 (path.map Prod.snd) := by
    induction k generalizing i with
    | zero => rfl
    | succ k ih =>
      simp only [follow, List.map_cons, itinerary, link]
      exact congrArg (List.cons (slot i)) (ih (next i))
  dsimp only
  exact (congrArg (fun path => run s (slot root).1 r n path crc) (chain root m)).trans
    (lane_law _ _ _ _ _ _ _ rfl)

-- Any lengths summing to k work, including empty slots. This balanced
-- witness is only for instantiating a total schedule in the finite grammar.
def cuts (k : ℕ) := List.replicate 95 (k / 96) ++ [k / 96 + k % 96]

theorem cuts_sum (k : ℕ) : (cuts k).sum = k := by
  rw [cuts, List.sum_append, List.sum_replicate, smul_eq_mul, List.sum_cons, List.sum_nil]
  omega

theorem joins (f : ℕ → ℕ) (p : ℕ) (ns : List ℕ) :
    (itinerary f p ns).length = ns.length := by
  induction ns generalizing p with
  | nil => rfl
  | cons n ns ih => simp only [itinerary, List.length_cons, ih]

theorem joins96 (f : ℕ → ℕ) (p k : ℕ) :
    (itinerary f p (cuts k)).length = 96 := by
  simp [joins, cuts]

def sink (s : State) (p r k n : ℕ) (crc : UInt32) :=
  run s p r n (itinerary (wire s) p (cuts k)) crc

theorem sink_eq (s : State) (p r k n : ℕ) (crc : UInt32) :
    sink s p r k n crc = consume crc (read s p r k n) :=
  lane_law s p r n k crc _ (cuts_sum k)
end
end Decoder.Lane
