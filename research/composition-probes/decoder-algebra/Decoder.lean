import LeanBwt.RankGaps

/- Specification of a non-randomized block after Huffman decoding.
   Byte values are naturals from the block alphabet. EOB is explicit.
   The cost model prices the data paths, not evaluation of this specification. -/
namespace Decoder
open LeanBwt
abbrev Run := ℕ × ℕ
inductive Error where
  | weight | tooLong | symbol | missingEnd | primary | unfinished | crc
  deriving DecidableEq, Repr

structure Block where
  alphabet : List ℕ
  symbols : List ℕ
  limit : ℕ
  primary : ℕ
  expected : UInt32

structure Mtf where
  table : List ℕ
  pos : ℕ := 0
  width : ℕ := 0
  weight : ℕ := 1

-- One pending maximal run. A move starts the next run with one literal.
inductive Action where
  | more (s : Mtf)
  | move (s : Mtf)
  | stop
  | fail (e : Error)

def step (b : Block) (s : Mtf) (i : ℕ) : Action :=
  if i < 2 then
    if s.weight ≥ 2^21 then .fail .weight
    else .more {s with width := s.width + (i+1)*s.weight, weight := 2*s.weight}
  else if s.pos + s.width > b.limit then .fail .tooLong
  else if i = b.alphabet.length + 1 then .stop
  else if s.pos + s.width ≥ b.limit then .fail .tooLong
  else match s.table[i-1]? with
    | none => .fail .symbol
    | some c => .move ⟨c :: (s.table.eraseIdx (i-1)), s.pos+s.width, 1, 1⟩

def flush (s : Mtf) : List Run :=
  if s.width = 0 then [] else [(s.table.headD 0, s.width)]

def front (b : Block) (s : Mtf) : List ℕ → Except Error (List Run)
  | [] => .error .missingEnd
  | i :: is => match step b s i with
    | .fail e => .error e
    | .stop => .ok (flush s)
    | .more t => front b t is
    | .move t => (front b t is).map (flush s ++ ·)

def mtf (b : Block) : Except Error (List Run) :=
  if b.alphabet.isEmpty then .error .symbol
  else front b {table := b.alphabet} b.symbols

def expand (rs : List Run) := rs.flatMap fun (c,w) => List.replicate w c

def crcByte (v : UInt32) (c : ℕ) : UInt32 :=
  (fun x : UInt32 => if x &&& 0x80000000 == 0 then x <<< 1
                      else (x <<< 1) ^^^ 0x04c11db7)^[8] (v ^^^ (c.toUInt32 <<< 24))

structure Sink where
  last : ℕ := 0
  streak : ℕ := 0
  bytes : List ℕ := []
  crc : UInt32 := 0xffffffff

def emit (s : Sink) (c copies streak : ℕ) : Sink :=
  let xs := List.replicate copies c
  ⟨c, streak, s.bytes ++ xs, xs.foldl crcByte s.crc⟩

def settle (s : Sink) (c : ℕ) : Sink :=
  if s.streak = 4 then emit s s.last c 0
  else emit s c 1 (if c = s.last then s.streak + 1 else 1)

abbrev Result := Except Error (List ℕ × UInt32)
def finish (expected : UInt32) (s : Sink) : Result :=
  if s.streak = 4 then .error .unfinished
  else if ~~~s.crc = expected then .ok (s.bytes, ~~~s.crc)
  else .error .crc

def consume (expected : UInt32) (xs : List ℕ) := finish expected (xs.foldl settle {})

noncomputable section
variable {n : ℕ}

def walk (L : Fin n → ℕ) (q : Fin n) :=
  List.ofFn fun j : Fin n => L ((Tuple.sort L)^[j.val + 1] q)

abbrev State := WordIET ℕ ℕ
def wire (s : State) := s.flip.eval
def chase (next : ℕ → ℕ) (p : ℕ) : ℕ → List ℕ
  | 0 => []
  | k+1 => next p :: chase next (next p) k

def spell (s : State) (ps : List ℕ) := ps.flatMap s.wordAt

theorem spell_chase (s : State) (p k : ℕ) :
    spell s (chase (wire s) p k) = tourWords s p k := by
  induction k generalizing p with
  | zero => rfl
  | succ k ih => simp only [chase, spell, List.flatMap_cons, tourWords, wire] at *
                 rw [ih]

def pass1 (L : Fin n → ℕ) := WordIET.ofColumn L
def induce (L : Fin n → ℕ) (target : ℕ) :=
  elimToWidth target (pass1 L) (WordIET.ofColumn_represents L).wf

def initial (s : State) (p r : ℕ) := (s.wordAt p).drop ((s.wordAt p).length - r)

def read (s : State) (p r k size : ℕ) :=
  (initial s p r ++ spell s (chase (wire s) p k)).take size

-- The retained prefix may miss an orbit (including a periodic block).
-- Keep the plain walk as the total fallback, never assume a single cycle.
def route (useOpen : Bool) (target : ℕ) (L : Fin n → ℕ) (q : Fin n) : List ℕ := by
  classical
  let s := (induce L target).1
  have hs := elimToWidth_represents target (WordIET.ofColumn_represents L)
    (fun _ => WordIET.ofColumn_word_pos L)
  exact if useOpen then
    if h : ∃ k : ℕ, ((lf L).symm^[k] q).val < s.totalWidth then
      let p := startRow (lf L) s.totalWidth q h
      let r := startOffset (lf L) s.totalWidth q h
      let hp := (startRow_spec hs.1 q h).1
      read s p.val r (readoutTourLength s hs.1.wf hs.2 p.val hp r n) n
    else walk L q
  else walk L q

theorem route_eq (o : Bool) (target : ℕ) (L : Fin n → ℕ) (q : Fin n) :
    route o target L q = walk L q := by
  have hs := elimToWidth_represents target (WordIET.ofColumn_represents L)
    (fun _ => WordIET.ofColumn_word_pos L)
  unfold route
  dsimp only
  split
  · split
    · rename_i h
      obtain ⟨hp, hr, _⟩ := startRow_spec hs.1 q h
      unfold read initial
      rw [spell_chase]
      exact (tourReadout_eq_take_tourLength (n := n) _ hs.1.wf hs.2 hp hr.le).symm.trans
        (tourReadout_startRow_eq_walk hs.1 hs.2 q h)
    · rfl
  · rfl

theorem roundtrip [NeZero n] (o : Bool) (target : ℕ) (t : Fin n → ℕ) :
    route o target (bwtLast t) (bwtOrigPtr t) = List.ofFn t := by
  rw [route_eq]
  exact congrArg List.ofFn (funext (bwtLast_iterate_psi_origPtr t))

def downstream (o : Bool) (target : ℕ) (b : Block) (xs : List ℕ) : Result :=
  if h : b.primary < xs.length then
    consume b.expected (route o target xs.get ⟨b.primary,h⟩)
  else .error .primary

def decode (o : Bool) (target : ℕ) (b : Block) : Result :=
  (mtf b).bind fun rs => downstream o target b (expand rs)

theorem decode_eq (o : Bool) (target : ℕ) (b : Block) :
    decode o target b = decode false 0 b := by
  simp only [decode, downstream, route_eq]

end
end Decoder
