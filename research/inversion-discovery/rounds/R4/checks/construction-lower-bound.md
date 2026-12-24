# R4 check: construction-lower-bound (adversarial)

Status: COMPLETE (2026-12-24). Build-free; scripts and raw outputs in `construction-lower-bound/`.
Verdict on the candidate: **arithmetic and Lean SOUND; decisive premise TOO STRONG. The bound d_2 = r2_E holds
only if tagging a band with its I-gap / R-block atom is charged as a composition. Under M's own rules (split/restrict
and compare free), those junctions cost nothing, and the valid composition floor is d_SS (strip-strip bigrams)
= 0.47-0.51 d_2, about 0.87-0.94M x1. Open then sits at about 2.9x the bound, not 1.46x. The zero-overhead count lever
is about 9.2-9.6 ms x1 at i9 floors (1.14-1.19 bars), not 4.47 ms (0.55 bar). The "10 GB/s cannot come from this
hole" conclusion is unaffected, because it follows from the hole budget alone.**

## Question
Is the STOP sound? It claims that every construction in M performs >= 1,831,217 compositions x1, that Open performs
1.4575x that, and that the construction-order lever is <= 4.47 ms at floors (9.22 ms at the stage price).

## What holds (verified)
- **Lean.** `JunctionProgram.lean` and `JunctionBound.lean` both check silently with lean v4.37.1 (about 1 s).
  `program_bound` correctly states that the number of distinct bigrams over all produced words is <= #cat steps,
  with free atom and factor steps.
- **Identification of d_2.** I recounted it independently (`dss.py`: bigram at row y = (bot[y], top[y]), where
  bot = top∘psi off J and bot is the I-gap id on J). Fresh 8 d_2 = 60,712, equal to the candidate's number. Per-block
  values also match (7: 8548; 270: 1703; 153: 4100). Open steps match block-costs.tsv.
- **Price arithmetic.** 837,753 x 5.33 = 4.465 ms; x 11.00 = 9.215 ms; Open at floors 25.01. These match prices.md s3
  rows 64-66 (elimination 11.00 pf, floor 5.33). The P9 realisation is applied correctly to the composition term.

## Decisive objection: gap-atom junctions are not compositions
M requires every output word to carry its I-gap prefix and its R-block suffix (word = I, S_1..S_k, R). An I-gap
bottom piece has identity translation. "Composing" it with S_1 gives exactly the piece S_1 restricted to that J run.
That is a **split/restrict**, which M makes free, and the gap identity it records is a free **compare/lookup**.
Likewise, the (S_k, R) junction is a restriction of the composed piece to the rows whose image lands in an R-block.
The exit row is the translation applied to the domain. None of the downstream outputs needs the gap labels:
- the domain and the translation come from strip compositions plus splits;
- the byte word comes from the strip bytes, which the candidate itself says;
- the exit/R-block is needed for wiring, and it follows from the translation.

So under M's own rules, the only bigrams that must be created by `cat` are strip-strip bigrams. The Lean lemma
applied to strip-only words gives **compositions >= d_SS**.

Counts (`dss.py`, `fresh8.jsonl`, `new8.jsonl`):

| set | d_2 | d_SS | gap-start (I,*) | gap-end (S,R) | Open steps | d_SS/d_2 | steps/d_SS | steps/d_2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| candidate's fresh 8 (7,57,103,160,240,277,323,405) | 60,712 | 28,702 | 25,202 | 6,808 | 89,461 | 0.473 | 3.117 | 1.474 |
| new 8 (26,79,110 fit; 218,248,301,359 held-out; 153 edge) | 63,902 | 32,888 | 24,670 | 6,344 | 91,129 | 0.515 | 2.771 | 1.426 |

The fresh-8 gap total, 32,010, equals the candidate's own "junctions with a gap atom". Per block, d_SS/d_2 runs
from 0.379 (block 153) to 0.582 (block 79), and steps/d_SS from 2.40 to 3.81.

x1 estimate. d_SS is about 0.473-0.515 x r2_E, which gives **0.87-0.94M** (pooled 16 blocks: steps/d_SS 2.93, so
about 0.91M). The removable count is Open's steps minus d_SS, about 1.73-1.80M. Charged at Open's realised
per-event prices, that is:
- **9.2-9.6 ms at the 5.33 floor (1.14-1.19 bars)**;
- 7.8-8.1 ms at v6 4.50;
- 19.0-19.8 ms at the stale stage price of 11.00 (2.4-2.5 bars).

These figures are an upper bound on the lever. They hold only if splits/restrictions and gap tagging are free
and selection overhead is zero, which is the same idealisation the candidate uses for its 4.47 ms.

**What survives.** If each gap tag (a restriction that records which I-gap or R-block a piece lies in) is charged
one event, then program_bound gives (compositions + gap tags) >= d_2. Model each tag as cat(I, w) or cat(w, R).
This is the candidate's bound with the right name. Whether a gap tag can be priced below a step is now the
open lever. A sorted merge of strip pieces against J and R boundaries is a vectorisable compare, not a dependent hop.
prices.md has no row for it, so it stays UNPRICED, not excluded.

## Minor points
- **Zorich batches.** block-costs gives zorich_batches = 1,644,697 x1, which is below d_2. A batched (division)
  event creates several distinct bigrams, so "events >= d_2" holds only for binary compositions. The candidate covers
  this as "per-unit price", and the stops ledger already rejects it (DE:192: Zorich 1.27x slower). This is not a new
  escape.
- **Model breadth otherwise.** Free factors, any order and any sharing are handled correctly. The escapes listed
  (other atoms, outside information, band-skipping holes) are honest.
- **Periodicity, primary row, RLE1/CRC.** Handled adequately for a counting statement.

## Corrected verdict
- **Stays IMPOSSIBILITY:** reaching 10 GB/s from Strips->Bands. That follows from the budget (prices.md s0); the
  bound is not needed for it.
- **Stays IMPOSSIBILITY:** simulation, tower and prefix-reuse subclasses beating Open on count (1.57-4.21x).
- **Changed from STOP to OPEN/CONDITIONAL:** "Open is within 1.46x of every construction; the redesign lever is
  <= 0.55 bar." The valid composition floor is d_SS, about 0.91M x1 (Open about 2.9x it). The count lever is <= about
  9.4 ms x1 at floors (about 1.17 bars), conditional on gap tagging and splits that cost well below a step. The
  candidate's d_2 bound is correct only for the model where gap tagging is charged at the composition price.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/checks/construction-lower-bound
python3 dss.py 7 57 103 160 240 277 323 405 > fresh8.jsonl   # < 1 s (cached captures)
python3 dss.py 26 79 110 218 248 301 359 153 > new8.jsonl
L=~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean; (cd ../../construction-lower-bound && $L JunctionProgram.lean && $L JunctionBound.lean)
```
