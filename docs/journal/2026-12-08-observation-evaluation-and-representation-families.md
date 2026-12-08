# Observation, evaluation and the representation families (8 December 2026)

A record of a three-way exchange on 8 December, 11:30 to 11:47Z, between the owner, two ChatGPT
conversations and the standalone Claude chat. It started from an outside announcement and ended
with a sharper statement of what a new decoding representation must beat. Owner request (11:47Z):
record it, including the corrections each reader made to the others, as meta-awareness.

**Not a lead, claim or swarm direction.** This is optional reading for researchers already working
on structural progression and local evaluation in the Grothendieckian synthesis programme. Nothing
here asks for work to be launched.

## The trigger, and what was deliberately not taken

Alpöge's 7 December announcement claims 41 results in number theory, released as Lean statements
whose proofs are still `sorry` placeholders, so the claims are unchecked. José Brox's public
repository reconstructs a candidate theory of absolute shtukas from those statements. The owner
asked whether any of it could help mibz2.

All three readers converged on the same answer: not the arithmetic-geometric machinery.

- A first ChatGPT reading proposed "pay for the permutation's defects, not its size". Our own
  records already price this. On a BWT the number of label discontinuities is r − 1, one per run
  boundary; the atlas obstruction found first-return bands at 0.83 to 0.98 r. So paying per defect
  is the run-length approach (r-index, toehold, move structures), studied in October and tested on
  derived columns, where it narrowed but did not close the gap to packed edges. In Open's expensive
  residual, defects are about as numerous as rows: 71.7% of Wikidata's runs have length 1 (#2751).
- Brox's chapter 35 shows a Frobenius twist leaving the relevant lattice index unchanged: a more
  sophisticated representation need not reduce the information burden. The decoder work has met
  that pattern repeatedly.

The source material is set aside unless it later yields a specific construction we can recognise.

## What was kept: does evaluation factor through what is already paid?

The second ChatGPT reading drew on Brox's chapter 23, which classifies the freedom that remains in
an object after all of its compatibility conditions are imposed. Applied to the decoder:

- let O be what the decoder has already observed (paid information) about a region;
- let E be the region's evaluation, such as (word, continuation);
- E can be computed from O alone exactly when O(x) = O(y) implies E(x) = E(y), that is, when E is
  constant on the fibres of O.

Where E is not constant on those fibres, the counterexample is an explicit obstruction, and it names
the extra observation that would resolve it. The **existence** of such a factorisation separates
the information problem from the algorithmic one; it does not by itself give cheap evaluation.

The standalone chat added three points:

- The coarsest observation through which E factors is the kernel of E. For sequential functions
  this is the Myhill–Nerode (residual) equivalence, which Choffrut's minimisation computes.
- The RLE1 boundary-state pilot already did this for RLE1 at a cut. Its minimal states were 4q+1
  for bytes and 3q+2 for length, and its obstruction witness showed that state and output place are
  independent at a cut entered in an unknown state.
- placement-against-spelling already contains witnesses of exactly this kind: rows with identical
  local context but different GUID-field membership or phase.

## Corrections made in the exchange

The standalone chat overstated in two places, and the second ChatGPT reading corrected both.

1. **"The only useful relaxation is a constant word with translated continuation."** That does not
   follow. #2810 excludes widening pieces that are affine and carry one code (residual at most
   1.031 rows per piece; Open's map 1.902 against an all-rows bound of 1.910). It does not exclude
   words generated from the entry coordinate, continuations that are not translations, or joint
   evaluation of many entries.
2. **"The target must be each row's output position."** Too restrictive. The decoder needs correct
   ordered output. Open already emits words and assembles segments without ranking every row, and
   other decoders could produce ordered fragments or composable expressions.

Two more corrections:

- Minimal transducers find necessary distinctions, not cheap evaluations.
- The roughly 6.3 µs per block figure (#2842, as corrected in #2846) is the acquisition budget for
  one hypothetical 15 ms gain under stated assumptions, not a universal research criterion.

Earlier the same day, ChatGPT corrected the standalone chat's interval-cut budget from break-even to
retention (#2846), and Dot corrected its decode target from 564 to about 605 core-ms (#2830). The
pattern is worth noting: each reader caught leaps the others made, and the corrections came from
re-reading receipts, not from argument.

## What survives: four families, each with a priced representative

In the residual the bytes are already paid: they are the L column, read in order. The cost lies in
the continuation, the LF map. Each kind of representation the second ChatGPT reading named is a
different way of obtaining LF without one dependent load per step. Each has a priced representative
in our record. None of these is an impossibility result. They are the benchmarks a new definition
must beat on the residual.

| representation | what it amounts to | closest priced representative |
|---|---|---|
| Open strip: constant word, translated continuation | composed pieces | the residual allows at most 1.03 rows per piece (#2810) |
| parametric region: word from the coordinate, evaluable continuation | LF computed by rank over L | the r-index and move structures; the derived-column move-structure tests narrowed but did not close the gap to packed edges |
| collective evaluation: many entries together | trajectories ranked jointly | gathering by sorting, 12.19 against 5.03 ns per row at Open's block size (#2755, formally VOID on timing noise, but every chase sample beat every sort sample) |
| recursive evaluation: composed expressions | composition and doubling | Open itself; pair doubling, whose build dominates (#2786); Wyllie pointer jumping (knuth-fascicles #123) |

One narrower question came out of the exchange, posed but not recommended as work: given cheap
observations (context histograms, run structure), how much freedom remains in GUID-field membership
and phase, restricted to the part that changes the ordered output? The standalone chat expects the
remaining freedom to be large in high-entropy fields; a negative answer would still classify
something.

## A new evaluation axis, and the one experiment worth adding

Representations have so far been judged by acquisition cost and evaluation cost. The exchange added
a third axis: **how evaluation cost grows as other instances of the same evaluation run at once.**
A representation with a modest single-decoder advantage could have a large one across the whole
processor. The serial scanner may have hidden this so far by starving the decoders.

Test A (#2839, frozen) measures this curve for Open: 4 to 9 pool workers under an admission limit
in decoded bytes waiting, fitting per-block decode cost against **measured** active decoders. The
second ChatGPT reading named both conditions: measured concurrency rather than requested workers,
and waiting held down. The experiment worth adding, once test A's receipt lands, is a separate
registration that reuses that design with **prebuilt interval-cut residual tables against Open's
own**, construction supplied in both arms. It would show whether the representation question has
physical leverage under contention before anyone invests in acquiring such a representation.

## Where the question now stands

| stage | the question |
|---|---|
| original | How can we traverse the permutation faster? |
| induction and Open | How can we compose away parts of the traversal? |
| constructive synthesis | How can we evaluate the consequences of a structure without constructing it? |
| now | What structures allow cheap acquisition, direct evaluation and evaluation that scales when many decoders run at once? |

The method worth absorbing from the trigger is inverse rather than forward: specify the consequences
needed and infer the properties the object must have. The oracle cells already do this ("78 ms if
these facts arrive free"); the search is for a definition under which those facts are cheap
by-products.
