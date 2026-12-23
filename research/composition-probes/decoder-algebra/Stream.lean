import Program

namespace Decoder
open LeanBwt

-- Two folds per input agree with a product fold. In particular the MTF
-- producer need not traverse the sequence again to compute a histogram.
variable {A B X : Type}
def pairStep (f : A → X → A) (g : B → X → B) (s : A × B) (x : X) :=
  (f s.1 x, g s.2 x)

theorem sharedFold (f : A → X → A) (g : B → X → B)
    (xs : List X) (a : A) (b : B) :
    (xs.foldl f a, xs.foldl g b) = xs.foldl (pairStep f g) (a,b) := by
  induction xs generalizing a b with
  | nil => rfl
  | cons x xs ih => exact ih _ _

def histogram (h : ℕ → ℕ) (p : RankGaps.Piece) : ℕ → ℕ :=
  fun c => if p.keep && p.byte == c then h c + p.width else h c

def cursor (x : ℕ × ℕ) (p : RankGaps.Piece) :=
  if p.keep then advanceThin p.width x else advanceStrip x

theorem shareThin (ps : List RankGaps.Piece) :
    (ps.foldl cursor (0,0), ps.foldl histogram (fun _ => 0)) =
      ps.foldl (pairStep cursor histogram) ((0,0), fun _ => 0) := sharedFold ..

-- Charge one visit per consumed input. Pairing does not drop either update.
def metered (f : A → X → A) (s : ℕ × A) (x : X) := (s.1+1, f s.2 x)
theorem meter (f : A → X → A) (a : A) (i : ℕ) (xs : List X) :
    xs.foldl (metered f) (i,a) = (i+xs.length, xs.foldl f a) := by
  induction xs generalizing i a with
  | nil => rfl
  | cons x xs ih =>
    simp only [List.foldl_cons, metered, ih, List.length_cons]
    rw [Nat.add_right_comm i 1, Nat.add_assoc]

theorem share_visits (f : A → X → A) (g : B → X → B) (xs : List X) (a : A) (b : B) :
    (xs.foldl (metered f) (0,a)).1 + (xs.foldl (metered g) (0,b)).1 =
      (xs.foldl (metered (pairStep f g)) (0,(a,b))).1 + xs.length := by
  simp only [meter, Nat.zero_add]

-- Within a stream, return the first error in block order. Independent
-- evaluation does not make the stream checksum commutative.
def combine (s r : Result) : Result := do
  let (bytes,crc) ← s
  let (ys,c) ← r
  return (bytes ++ ys, ((crc <<< 1) ||| (crc >>> 31)) ^^^ c)

def verifyStream (expected : UInt32) (rs : List Result) : Result := do
  let (bytes,c) ← rs.foldl combine (.ok ([],0))
  if c = expected then return (bytes,c) else throw .crc

structure Job where
  useOpen : Bool
  target : ℕ
  block : Block

noncomputable def worker (d : Producer) (c : Consumer) (j : Job) :=
  program d c j.useOpen j.target j.block

noncomputable def reference (j : Job) := decode false 0 j.block

theorem worker_eq (d : Producer) (c : Consumer) : worker d c = reference := by
  funext j
  exact (correct ..).trans (decode_eq ..)

theorem stream_split (d : Producer) (c : Consumer) (expected : UInt32)
    (left right : List Job) :
    verifyStream expected (left.map (worker d c) ++ right.map (worker d c)) =
      verifyStream expected ((left ++ right).map reference) := by
  rw [worker_eq, blocks]

theorem split_cost (price : Job → ℕ) (left right : List Job) :
    ((left ++ right).map price).sum = (left.map price).sum + (right.map price).sum := by
  rw [blocks, List.sum_append]

-- Executable independent examples. CRC-32/BZIP2 check value for "123456789".
#guard ((~~~("123456789".toList.map Char.toNat).foldl crcByte 0xffffffff) : UInt32) == 0xfc891918
#guard (match consume 0 [65,65,65,65] with | .error .unfinished => true | _ => false)
#guard ([65,65,65,65,2,65].foldl settle {}).bytes == List.replicate 7 65
#guard (match mtf ⟨[65,66], [0,1,2,0,3], 7, 0, 0⟩ with
  | .ok rs => rs == [(65,5),(66,2)] | _ => false)
#guard (match mtf ⟨[65,66], [0,1,2,0,3], 6, 0, 0⟩ with
  | .error .tooLong => true | _ => false)
#guard (match mtf ⟨[65], List.replicate 22 0 ++ [2], 900000, 0, 0⟩ with
  | .error .weight => true | _ => false)
#guard (match verifyStream 7 [.ok ([65], 2), .ok ([66], 3)] with
  | .ok (xs, _) => xs == [65,66] | _ => false)
#guard (match verifyStream 7 [.ok ([66], 3), .ok ([65], 2)] with
  | .error .crc => true | _ => false)
end Decoder
