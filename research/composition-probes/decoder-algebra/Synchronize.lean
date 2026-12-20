import Separation

/- Compress a transfer when a prefix is synchronizing. Before settling a
lane we do not know the predecessor's phase, output offset or register.
No bound on the undecided prefix is assumed. -/
namespace Decoder.Lane

-- After x,y with x ≠ y we are either idle (y was a count), or one y.
-- Thus z ≠ y emits exactly z and leaves one z even for an incoming count.
theorem reset (x y z : ℕ) (xy : x ≠ y) (yz : y ≠ z) (q : Phase) :
    byte z (act [x,y] q).exit = byte z .idle := by
  cases q <;> simp [act, empty, thenDo, byte, Ne.symm xy, Ne.symm yz] <;>
    split_ifs <;> simp [Ne.symm xy, Ne.symm yz]

theorem suffix_exit (pre : List ℕ) (x y z : ℕ) (xy : x ≠ y) (yz : y ≠ z) (q : Phase) :
    (act (pre ++ [x,y,z]) q).exit = .one z := by
  rw [show [x,y,z] = [x,y] ++ [z] from rfl, append, append]
  simp only [thenDo, show act [z] = byte z by simp [act], reset _ _ _ xy yz]
  rfl

structure Summary where
  raw : List ℕ
  tail : Option Effect

def Summary.use (a : Summary) : Transfer := fun q =>
  let e := act a.raw q
  match a.tail with
  | none => e
  | some t => ⟨e.out ++ t.out, t.exit⟩

def cut (pre : List ℕ) (x y z : ℕ) (rest : List ℕ) : Summary :=
  ⟨pre ++ [x,y], some (act (z :: rest) .idle)⟩

theorem cut_sound (pre : List ℕ) (x y z : ℕ) (rest : List ℕ)
    (xy : x ≠ y) (yz : y ≠ z) :
    (cut pre x y z rest).use = act (pre ++ [x,y] ++ z :: rest) := by
  funext q
  have hz : act (z :: rest) = thenDo (byte z) (act rest) := rfl
  simp only [cut, Summary.use, append, hz, thenDo, reset _ _ _ xy yz]

theorem fallback (xs : List ℕ) :
    (Summary.mk xs none).use = act xs := rfl

-- Join a settled tail to a running register. Only the raw prefix must be
-- replayed. The transport of tail bytes is a shift and an XOR.
def glue (a : Summary) (q : Phase) (r : UInt32) : Effect × UInt32 :=
  let p := act a.raw q
  let u := p.out.foldl crcByte r
  match a.tail with
  | none => (p,u)
  | some t => (⟨p.out ++ t.out,t.exit⟩,
      (crcByte · 0)^[t.out.length] u ^^^ t.out.foldl crcByte 0)

theorem glue_eq (a : Summary) (q : Phase) (r : UInt32) :
    glue a q r = (a.use q, (a.use q).out.foldl crcByte r) := by
  unfold glue Summary.use
  cases a.tail with
  | none => rfl
  | some t =>
    simp only [List.foldl_append]
    rw [← shift_crc]

end Decoder.Lane
