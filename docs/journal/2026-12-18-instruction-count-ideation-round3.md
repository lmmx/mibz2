# Instruction-count ideation, round 3: sixteen ideas, no survivor, and why the elimination step ignores its instruction count

*18 December 2026. Claim `instruction-count-ideation` (prototype batch 3, item 4). Research only:
no `src/` change and no prototype. Inputs, scripts and raw outputs are in
[research/explorations/instruction-count-ideation/](../../research/explorations/instruction-count-ideation/README.md).*

mibz2 decodes bzip2. Its fast route for ordinary text, Open, rebuilds each block's inverse
Burrows–Wheeler transform as a small program: a front end undoes move-to-front and the
run-length code (the *MTF front*), a first pass sorts the runs into per-byte queues (*pass 1*),
an *induction* eliminates the block's intervals in Rauzy fashion and leaves a dictionary of
words, and a *walk* spells those words in output order (*spelling*). Round 2 of the 18 December
ideation found no idea that cut instructions and survived registration: its best one, in-register
words for induction, had already lost twice when measured, both times from branch mispredictions
the compute projector cannot see. The owner asked for one more bounded round aimed only at
instructions per output byte in those four places, with every idea set against its nearest dead
end, and a fourth blind-spot check for branch mispredictions.

The short answer: sixteen ideas (and one bundle of them) were screened; none reaches the 8.5%
floor as a single mechanism, even if every instruction it removes became time. A copied-kernel
micro-screen then showed why the largest family cannot work at all: Open's elimination step runs
at the same speed with 36% fewer instructions, slower with 45% fewer mispredictions, and slower
again when its same-type runs are batched. The step is bound by its chain of dependent link reads
and writes, not by what it issues.

## Where the instructions are

Callgrind counted one warm-`Scratch` `decode_block` per block (a pool worker's steady state; the
Huffman scan runs before it, in the scanner) at master ebe048eaf6
([stage-profile.tsv](../../research/explorations/instruction-count-ideation/results/stage-profile.tsv)).
Block 85, round 2's audit block, takes 10.33M instructions for 899,988 output bytes, 11.48 per
byte; blocks 81–99 average 12.37. The 8.5% floor is therefore about 0.98 instructions per output
byte on block 85.

| Stage (block 85) | Instructions | Per output byte | Share | Callgrind mispredicts |
|---|--:|--:|--:|--:|
| Induction, of which | 2,801,991 | 3.11 | 27.1% | 15,690 |
| &nbsp;&nbsp;elimination steps | 1,667,359 | 1.85 | 16.1% | 10,664 |
| &nbsp;&nbsp;setup, bands, bottoms | 1,134,632 | 1.26 | 11.0% | 5,026 |
| MTF/RLE2 front | 1,847,497 | 2.05 | 17.9% | 4,189 |
| Pass 1 | 1,730,973 | 1.92 | 16.8% | 6,614 |
| Spelling and evacuation | 1,770,987 | 1.97 | 17.1% | 19,145 |

Per unit ([per-unit.tsv](../../research/explorations/instruction-count-ideation/results/per-unit.tsv)):
an elimination step costs about 138 instructions, of which 28 are bounds-check compares and
branches and 19 are stack loads and stores; setting up a strip costs about 115, a gap node about
65 and a band about 57; the front spends 29.5 a literal, pass 1 about 20 a record, spelling about
20 a pair of inline codes and about 75 for each exit to copy a long word.

Two consequences frame everything below. First, no stage is above 18% of the instructions, so an
idea that clears 8.5% alone must remove roughly half of the instructions of induction or
spelling, or nearly all of the front or pass 1. Second, instructions are not time. The i9 profile
of 17 December gives time shares of 17% for induction, 9% for the front, 10% for pass 1 and 17%
for spelling ([performance-interface note](2026-12-18-performance-interface-and-ideation.md)).
On the VM, the whole elimination of the corpus's 233 Open blocks takes about 45 ms of a ~400 ms
warm single-thread `decode_block` pass (11%), so even deleting it outright would only just clear
the floor.

## A census of the elimination

A throwaway patch counted what every step does on all 233 Open blocks
([elim-census.tsv](../../research/explorations/instruction-count-ideation/results/elim-census.tsv)):

- 2,668,970 steps, 0.0127 an output byte; no block takes the spiral path (`widest` never exceeds
  `CERTIFIED_WIDTH`), and no step has both tails on the same node.
- 37.0% of steps are equal-width (both tails consumed), 39.3% have the side-0 tail wider and
  23.7% the side-1 tail.
- 27.2% of steps have an empty word on the side-0 tail and 27.8% on the side-1 tail (gap nodes),
  so 0.62 concatenations a step reach the tape; those average 20.0 bytes, 82.6% take the inline
  path and 60.0% are 7 bytes or fewer (round 2's census figure, reproduced).
- Same-type strict steps come in runs: 47% of them sit in runs of five or more, 25% in runs of
  17 or more.

The runs looked like the most promising lever in the round: Zorich's acceleration of Rauzy
induction batches exactly such runs, and a run's link writes collapse into one splice.

## The ideas and their screen

Every idea was screened with the compute projector (`research/projectors`, `compute`) on block
85's stage counts at 3.0 instructions a cycle and 4.9 GHz, the round-2 setting
([screen/](../../research/explorations/instruction-count-ideation/screen/),
[compute-projector-screen.tsv](../../research/explorations/instruction-count-ideation/results/compute-projector-screen.tsv)).
With one placeholder record a stage, every stage is compute-bound by construction, so the
projection is the instruction change at a fixed rate: an upper bound on what an instruction cut
can buy. **`model-calibration` had not landed on master when this screen ran** (open and held at
b0949c0ba0), so every projected gain here is provisional. Nearest dead ends are rows of
`frontier/dead-ends.tsv` (row n is line n + 1), found with `frontier.py evidence`.

| Id | Place | Mechanism | Nearest dead end, and what is new | Ir per output byte | Share of floor | Screen | Disposition |
|---|---|---|---|--:|--:|---|---|
| I1 | induction | The elimination step with no bounds checks and the spills they force (B5 unsafe), algorithm unchanged | Row 121 (A6b's ported endpoint with register-cached elimination: real but 1.5% wall); row 171 (endpoint-direct-tie, lost in codegen). New: removes only checks and spills on the shipped out-scratch-flat Narrow step, nothing else moved | −0.66 | 0.68 | Copied kernel, measured: −35.6% of the step's instructions (136 → 88), time 0.999 / 0.994 of the verbatim copy | Kill, measured: does not convert |
| I2 | induction | Zorich batching: a run of same-type strict steps as one scan and one splice of the run's nodes, words put in the same order | Row 3 (Rauzy induction order: −16.7% steps, 1.41% ceiling); the shipped spiral `power` path. New: same steps in the same order, link writes O(1) a run | −0.61 | 0.63 | Measured: −33% instructions, +20% mispredicts, time 1.27 / 1.25 | Kill, measured: slower |
| I3 | induction | Branchless step: type, equality and empty-word handling by select, equality removal through a self-linked dummy node | Rows 30 and 43 (branchless RLE2 and a cmov walk, both slower). New: the Rauzy step itself | −0.11 | 0.11 | Measured: −45% mispredicts against the verbatim copy, time 1.46 / 1.49 | Kill, measured: slower |
| I4 | induction | Equal-width fast path (37% of steps): x takes y's place on side 0 in place of insert-then-cut | Rows 158 and 171 measured explicit tie handling on this kernel: +0.85% and +2.38% instructions. Nothing new beyond them | +0.02 | — | Paper, on those rows | Kill: dead end |
| I5 | induction | Renumber nodes in side-0 order so side-0 links are an iota written by vector stores; read each strip once | Row 69 (16 B/node layouts cut setup 3–4 ms but slowed the elimination); row 19 (row renumbering on the return map, null). New: node numbering, not layout or rows | −0.44 | 0.45 | Projector | Kill: under the floor at full conversion |
| I6 | induction | Band emission through raw pre-sized writes (no `Vec` capacity or bounds checks) | Row 104 (packed word16: the `lens` representation was null). New: removes checks, not a representation | −0.13 | 0.13 | Projector | Kill: under the floor |
| I7 | induction | Carry the two tails in registers instead of reloading them through the sentinel the step has just written | Rows 121 and 15 (A6b register caching; "not a dependent-load chain"). New: isolates the one reload on the chain | −0.61 | 0.62 | Measured: time 1.048 / 1.045 of the verbatim copy (and of the unchecked one) | Kill, measured: no gain |
| M1 | front | One shuffle for MTF indices below 17 (f1 untouched), branch on the class | Row 57(1) measured this: +10..+18% from 15–17.5% mispredictions | −0.33 | 0.34 | Paper, on row 57 | Kill: dead end, sign decided by mispredicts |
| M2 | front | Drop the per-literal count update; derive counts from the records later | Row 57(5) (direct-count variants regressed) | −0.07 | 0.07 | Projector | Kill: under the floor |
| M3 | front | Compose two literals' moves into one shuffle (a 4 KiB table of pair moves for indices below 17) | Rows 57(1) and 105 (one-class split; two-chain MTF). New: composition, not a second chain | −0.08 | 0.08 | Projector | Kill: under the floor, and its pair-class branch is row 57's |
| M4 | front | Compact the literal stream in pass 1 of the front (symbol, run) so pass 2 has no bit scanning | Row 57(5) ("tight `while w != 0`", +8..+15%); row 30. New: moves the bookkeeping into vector code | −0.35 | 0.36 | Projector | Kill: under the floor |
| P1 | pass 1 | Two records an iteration with one 32-bit record load | Row 101 (default-a5a6a-fast-build: batch-hoisted first pass, −6..−9% CPU, adoption an owner decision) | −0.21 | 0.22 | Projector | Kill: under the floor; the live lever there is row 101's decision |
| P2 | pass 1 | Run descriptors in the queues instead of 16-row iota stores; wiring expands them | Row 141 (run-record handoff) | +0.08 | — | Projector | Kill: the work moves to wiring |
| S1 | spelling | Copy LONG words inside the pair loop instead of returning `ChunkHit::Long` and re-entering | Row 176 (deferred-tour-writer-cost arm B on Qbase; its stated open lead is the LONG copy alone). New: the shipped out-tail speller, whose exit costs about 75 instructions a long word | −0.35 | 0.36 | Projector | Kill: under the floor at full conversion |
| S2 | spelling | No evacuation: a tail margin so the last pages need not move to `edges` | Round 2 R2-A1's tail-margin part (never measured alone) | −0.06 | 0.06 | Projector | Kill: under the floor (evacuated codes are spelled at the same rate) |
| S3 | spelling | Pairs of literal codes stored as two bytes without slot or width loads | Row 34 (splitting code < 256 costs ROB-flushing mispredictions); row 176 arm R (+10M mispredictions) | −0.22 | 0.22 | Paper, on those rows | Kill: sign decided by mispredicts |
| X1 | all four | Every trim above that is not already dead (I1, I5, I6, M4, P1, S1) at once | — | −2.10 | 2.15 | Projector | Not a mechanism; its largest part (I1) is measured at zero |

X1 is recorded only as the round's ceiling: trimming every place at once projects −18% of a
decode at a fixed instruction rate. It is not registrable. It names a target, not a mechanism,
which is why the owner withdrew `fewer-instructions-induction`. Its largest single part is I1,
measured below at no gain. The rest is five unrelated changes in four places, none above 0.36
of the floor.

## The blind-spot checks, and the micro-screen that settled the induction family

No idea survived the screen. So the registration test's four checks (emission order, register
pressure, exactness and branch-misprediction exposure) bind no survivor. They were still run on
the induction family, because it holds the round's largest projected cuts and because round 2's
best idea came from it. The screen copied the shipped `FlatSliceElim::<Narrow>::eliminate::<false>` and
`FlatSlice::put` into a standalone crate. It fed them every Open block's node arena, dumped just
before elimination. Each arm was then timed in interleaved, rotated rounds in both the default build
and the 32-byte-aligned build
([elim-screen.tsv](../../research/explorations/instruction-count-ideation/results/elim-screen.tsv)).

| Arm | Change | Ir a step | Mispredicts a step | Default, paired median (min–max) | 32B-aligned, paired median (min–max) |
|---|---|--:|--:|--:|--:|
| A | verbatim copy | 136.1 | 0.96 | 1 (16.95 ns a step) | 1 (16.32 ns a step) |
| B | unchecked indexing | 87.7 | 0.77 | 0.999 (0.78–1.07) | 0.994 (0.74–1.04) |
| Z | B + Zorich batching | 91.0 | 1.16 | 1.273 (1.02–1.33) | 1.254 (0.91–1.53) |
| L | B + branchless step | 128.0 | 0.53 | 1.457 (1.18–1.67) | 1.489 (1.09–1.91) |
| T | B + tails in registers | 91.4 | 0.77 | 1.048 (0.88–1.10) | 1.045 (0.90–1.16) |

- **Exactness.** Every arm gives the same steps (2,668,970), the same tape bytes, the same final
  lists, widths and words as the verbatim copy on all 233 blocks, checked before any timing.
  No deliverable changes, so the elimination order and the dictionary's numbering do not change
  either. **Emission order** is not touched.
- **Register pressure.** The verbatim step compiles to 471 instructions with 89 stack references
  and 24 calls (panic paths); the unchecked one to 239, 54 and 2. Its dynamic stack traffic was 14%
  of the step's instructions. B removes most of it and gains nothing.
- **Branch-misprediction exposure.** The 4th check decides the family's sign: the step depends on
  its predictor. L removes 45% of the modelled mispredicts and runs 46–49% slower. The type branch's
  control dependence becomes a data dependence on the very link writes the next step reads, so
  the processor can no longer run ahead speculatively. Z replaces per-step decisions with a run
  scan whose exit and re-walk add mispredicts, and is 25–27% slower. T removes the one reload
  that looked like it lay on the chain, with no gain. (Callgrind's branch predictor is a model,
  not the CPU's. The direction of every arm agrees with the timing.)

So the elimination step's time is set by its dependent chain of link reads and writes through
node memory: each step reads both tails' widths and words, rewrites up to eight link halves,
and the next step starts from what those writes produced. Neither the instruction count (A → B),
nor the mispredictions (B → L), nor the batching of runs (B → Z), nor the sentinel reload (B → T)
moves it. This matches the record. A6b's register-cached elimination bought about 1.5% of wall
(row 121). Round 2's top idea, in-register words in this step (R2-A2), lost when measured. And the
projector's fixed-rate answer for I1, −5.75% of a decode, is in fact zero.

## What this round leaves

- **Zero survivors**, each with its reason above. The measured family (I1, I2, I3, I7) is added
  to `frontier/dead-ends.tsv` as one row; the rest are paper kills on the floor or on rows that
  already measured them.
- **For the projectors (`model-calibration`):** a compute-bound stage at a fixed issue rate is
  not a safe assumption for Open's elimination. It sits at the same time from 88 to 136
  instructions a step on the VM. A stage whose critical path runs through stores that later loads
  read is invisible to `t_issue`, and the walk-only distillate does not record construction at
  all. Projections of instruction cuts in this stage should be treated as zero until a chain
  term exists.
- **What would reopen instruction work here:** a mechanism that shortens the chain per retained
  row rather than the instructions, such as fewer steps (row 3 bounds reordering at 1.41%) or
  fewer link round trips a step. Or a mechanism that removes a whole stage, since only induction
  and spelling are large enough in time for a part of them to clear 8.5%. The front and pass 1
  would need to vanish almost entirely. Their fusions are recorded dead (rows 57–58 for
  `mtf-fold`, row 174 for an RLE2-executing Huffman front), and pass 1's measured lever waits on an
  owner decision (row 101).
