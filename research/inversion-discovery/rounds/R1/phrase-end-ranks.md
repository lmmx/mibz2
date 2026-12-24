# R1 inventor: phrase-end-ranks (ranks at phrase ends without the chase)

Status: RUNNING, checkpoint 1 (framing + lemmas drafted; counts running). Build-free. Scripts/raw outputs: `rounds/R1/phrase-end-ranks/`.

## Question
The typed-hole campaign concluded copy decoding needs the rank (row) at each phrase end -- "the chase's own
output" -- and that a constructor must cost < 83.3 ms x1 on 10t_direct (census-text repriced: 14.3 ns/end at
measured z; 58.1 ms / 10.0 ns on 10t_par_fused). Changed premise attacked here: choose a parse whose phrase
ENDS fall on rows whose ranks are structurally known without the chase (run heads, thin-run boundaries, band
starts, F-bucket boundaries, LF images of run heads in run space), or whose resume rank is computable from
the source's by run-space arithmetic, or whose decoding order is not text order (bidirectional macro scheme
resolved in run space).

## Plan
1. Read stops-ledger + census-text (done) and the specific sources for copy decoding/oracle pricing.
2. Formalise: what a copy decoder needs at a phrase end = (a) the next row isa[b] to resume, (b) the text
   position of the source, (c) length. Separate "rank known" from "time known" (the true obstruction may be the
   TIME (text position) of a structural row, not its rank).
3. For each structural class C (run heads, thin boundaries, band starts, F-bucket boundaries, LF(run heads)):
   derive the best parse whose cuts are restricted to times {sa[c] : c in C}; count phrases, copy lengths.
4. Price acquisition: what does it cost to know, for each class row, its TEXT POSITION (or the copy source)?
5. Bound / construct; verdict.

## Mechanism (exact)
Frame (holes.py `copies(oracle=True)`, branch e7c6cb45): the copy oracle sits in **Links -> Output**: Open's
construction (pass1..wire) is kept and paid outside the hole; chase + spelling are replaced by z copies, each
charged one chase hop + `word_copy_le64_avx2`, plus `word_copy_chunk32_byte` per byte. With the measured
z = 5,824,154 the free-oracle net is 66.15 pf / 93.90 direct and the constructor ceiling (net - bar) is
**58.10 ms pf / 83.32 ms direct = 10.0 / 14.3 ns per phrase end** (map/census-text s0.2, oracle_value.md).

A tour-resuming copy decoder needs, per phrase i: (E) its end row x_{t_i+l_i} (to resume / to find the next
source by rank), (S) its source time s_i, (Len) its length l_i. Restricting cuts to a structural row class C
(run heads, tails, thin boundaries, retained rows, width-1 runs, psi-piece starts LF(heads), F-bucket starts)
makes the ROW SET known, but not which element of C a given phrase ends on: that is the time order of the used
cuts, i.e. the first-return map of psi on the used cut set. Three acquisition families are examined:
(F1) arithmetic resume from the source path (twins / gap arithmetic), (F2) identification of the end row from
decoded context, (F3) induction of psi onto the cut set (elimination). Draft lemmas: G (gap law), X (crossing
lower bound), J (twin-break jump), K (context length). Details below as they are checked.

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
