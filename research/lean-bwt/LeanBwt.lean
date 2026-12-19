module

public import LeanBwt.BWT
public import LeanBwt.FirstReturn
public import LeanBwt.IET
public import LeanBwt.Elimination
public import LeanBwt.Inversion

/-!
# Mathematical Verification of mibz2's BWT Inversion

This library formalises the mathematical algorithm behind mibz2's Burrows–Wheeler transform (BWT)
inversion pipeline in five stages, readable top-to-bottom as a self-contained proof outline:

1. **`LeanBwt.BWT`** defines the BWT last column `L`, primary index `orig_ptr`, and the
   Last-to-First bijection `LF = (Tuple.sort L).symm`, proves that `LF` translates each constant
   run of `L` uniformly, and establishes the reference forward `Ψ`-walk inversion
   (`walk` in `src/bwt.rs`).
2. **`LeanBwt.FirstReturn`** develops general discrete Poincaré first-return maps `π_S` and
   forward-order excursion words `returnWord` for any permutation on a finite type, proving the
   one- and two-step tower laws that govern shrinking the retained subset `S`.
3. **`LeanBwt.IET`** models a run-level piecewise translation carrying return words (`WordIET`),
   builds the initial state `WordIET.ofColumn L` from maximal equal-symbol runs of `L`, and proves
   that it realizes `LF` exactly on every row.
4. **`LeanBwt.Elimination`** formalises one step of right-end Rauzy–Veech / Narrow elimination
   (`WordIET.step`, matching the four single-step branches of `FlatSliceElim::eliminate` /
   `eliminate_narrow` in `src/open/endpoint/out_scratch_flat.rs`) and proves by induction that every
   step preserves the first-return map and return words on the shrinking active prefix `[0, m)`.
5. **`LeanBwt.Inversion`** proves that stopping elimination at any retained prefix `[0, m)` that
   meets `orig_ptr`'s orbit and touring the forward first-return map while concatenating return
   words (`tourReadout`, matching `Kernel::walk` in `src/open.rs` and `Arena::try_walk` in
   `src/open/out_tail_tour.rs`) recovers the original block `t`, with full elimination (`target = 0`,
   `invertBWT`) as the fixed-point special case.
-/
