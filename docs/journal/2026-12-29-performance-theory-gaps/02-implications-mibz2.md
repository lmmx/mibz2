# What it implies for mibz2

*Origin: Claude chat, 29 December 2026, written after the [11:55am response](01-response-verbatim.md). Read against master at
`1c559f697`. Advisory: nothing here is claimed, registered or queued.*

**The most useful step is to discount paper forecasts of new operations before they earn a build or an i9 run.** On the
evidence held, about 40% of a forecast gain arrives. The rest of the response matters less here than in upigz, because mibz2
already prices changes against a measured parent and its Lean costs are already tied to the algorithm.

| order | investigation | cost | what it decides |
|---|---|---|---|
| 1 | [A forecast ledger with discounts by class](#1-a-forecast-ledger-with-discounts-by-class) | existing records only | which ideas are worth building |
| 2 | [Rank the i9 queue by expected value](#2-rank-the-i9-queue-by-expected-value) | needs 1 | which runs come first |
| 3 | [Replay a stopping rule over past investigations](#3-replay-a-stopping-rule-over-past-investigations) | existing records only | when an investigation should end |
| 4 | [One source for one kernel](#4-one-source-for-one-kernel) | a bounded build | whether hand-kept copies can go |
| 5 | [A build, size and apply table for inversion](#5-a-build-size-and-apply-table-for-inversion) | paper | whether any design family is unexplored |

## 1. A forecast ledger with discounts by class

**What is known.** The [calibration record](../../../research/cost-map/calibration-record-2026-12-20.md) already separates
recombined operations, which forecast well, from new ones, which ran 30 to 150% optimistic. Fitting its full-decode i9 rows
puts a number on each ([forecast_shrink.py](forecast_shrink.py)):

| class | rows | ideas | share of the forecast log gain that arrived | range, leaving out one idea | residual sd, log ratio |
|---|--:|--:|--:|--:|--:|
| recombined | 11 | 6 | 0.92 | 0.79 to 1.02 | 0.011 |
| new | 8 | 4 | 0.40 | 0.25 to 0.53 | 0.016 |

**A later check.** The strip constructors were measured on 26 December and are in neither fit
([readback](../../../frontier/deltas/2026-12-26-strip-constructor-lb64-readback.md)):

| arm | forecast | discounted by 0.40 | measured |
|---|--:|--:|--:|
| H81 | 0.979, 0.978 | 0.992, 0.991 | 0.993, 0.990 |
| b2v9 | 0.977 | 0.991 | 0.990, 0.995 |
| LB64 over b2v9 | 0.990, 0.992 | 0.996, 0.997 | **1.042, 1.040** |

The discount fixes the first two and does nothing for the third. LB64 had the wrong sign, and no multiplier can repair a sign.

**What follows.** At 0.40, a 3% gain on the i9 needs a paper forecast of about 7.4%. A new operation forecast at 3 to 5% is
therefore a likely miss at the 3% gate, before it is built.

**Limits.** Four ideas is a very small sample. They are also survivors: ideas that failed at the VM kernel never reached the
i9, so the true figure for all new ideas is probably lower. Rows whose forecast was a kernel or stage ratio are left out.

**The investigation.**

1. Collect every forecast in `frontier/deltas/` and the cost map that has a later i9 result, with its date, class, parent and
   forecast. Assign the class from the forecast's own record, before looking at the result.
2. Fit on results up to a fixed date. Score later ones with the Brier score for the sign and the error in log ratio for the size.
3. Report a probability that the change clears its gate, beside the point forecast.

**Stop if** the discounted forecasts don't beat a plain base rate for each class on the later results. The classes would
then hold all the information, and the forecast sizes none.

**Don't** use this to accept a change. It ranks and discounts; the i9 still decides.

## 2. Rank the i9 queue by expected value

**What is known.** The workstation is the scarce resource, and it has one queue shared with upigz. I found no record in the
repository that orders runs by what they are expected to teach.

**The investigation.** With the probabilities from section 1, score each prepared run as the chance that it changes a
decision, times the milliseconds at stake on Wikidata ×4, divided by its minutes. Compare that order with the order in which
past runs happened, and count how much sooner the adopted changes would have been found.

**Stop if** the retrospective order finds the adopted changes no sooner. This is a small calculation and needs no Gaussian
process. The multi-source optimisation literature is worth reading only if the simple version pays.

**A caution.** Releases, recoveries and safety runs aren't chosen for information, and shouldn't be ranked this way.

## 3. Replay a stopping rule over past investigations

**What is known.** `frontier/dead-ends.tsv` has 294 entries, 238 of them STOP. The ideal-parts matrix gives each part's
measured room. In the GPU-kernel paper, stopping on the gap to a bound, or on stalled progress, saved 19 to 43% of tokens in
an offline replay. Its bound is a roofline model of the hardware.

**Use the right bound.** The 14.541 ms compulsory input and output estimate is too loose. It is CPU time, not wall time, and
the [representation programme](../2026-12-21-representation-programme.md) notes that it says nothing about the cost of
ordering. A rule based on it would never fire. The room measured by the ideal-parts screen for the stage in question is the
better candidate, because deleting that stage entirely can't gain more. It has to be current: a performance change
invalidates it (`frontier/MODEL.md`).

**The investigation.** Take past investigations with several recorded attempts. Replay two rules:

- stop when the discounted forecast of the best remaining idea is below the gate;
- stop after *w* attempts without progress.

Report the attempts saved and the adopted gains lost.

**A gap in the evidence.** I found no per-investigation token record. Attempts, commits or elapsed time are proxies.
Recording tokens in each delta from now on would make the next replay direct.

**Stop if** no setting saves a fifth of the attempts while keeping every adopted change.

## 4. One source for one kernel

**What is known.** `elimToWidth` in `Cost.lean` counts steps as it recurses on `WordIET.step`, and `lean_verify.py` checks
its counts against the census on small blocks. That is much of what the response asks for. What stays separate:

- the Rust kernel, its instrumented driver and the recorded distillate;
- the simulation between the Rust arena and `WordIET`, which the
  [decoder algebra](../2026-12-20-decoder-algebra.md) places outside its scope.

**The investigation.** Take one elimination kernel. Write it once against a small trait of operations (load, store, compare,
branch), with a plain interpreter, a counting one and a tracing one. The first test is `objdump`: the plain interpreter must
compile to the same loop as today's kernel, in both the default and `jcc32` builds.

**Stop at that first test if** the machine code differs in a way that costs time. The record shows that register pressure and
spills decide these loops, so an abstraction that disturbs them has no value, however tidy.

**What it would save** is the hand-porting of each variant into an instrumented copy. It would not improve the prices.

## 5. A build, size and apply table for inversion

**What is known.** The same idea of deferred evaluation applies to the inverse BWT. The object is a permutation, and the
designs differ in how much of it is composed before the tour: none (the plain walk), some (elimination to retained rows with
words), or more (nested references and grammars). Each has a build cost, a size and an apply cost.

The [consumer gate](../2026-12-21-representation-programme.md#consumer-gate-before-dispatch-21-december) already used half of
this. It priced construction at zero and asked whether the apply cost alone could fit, at 0.599 core-ns a step.

**The investigation.** Put the shipped design and the stopped ones on those three axes, using prices already held. Then ask
whether any region is both affordable and empty.

**Expect little.** This space has been searched hard. The likely product is a map that explains the dead ends, which is
useful to agents choosing work. **Stop if** every affordable region already has an entry in `dead-ends.tsv`.

## What not to do

- **Don't refit the L3 term.** The closed-queue correction was tried under a frozen rule and recorded NOT CALIBRATED: the
  missing term is exposure, not latency. That is a structural discrepancy, so more fitting will bias the other prices.
- **Don't apply upigz's 0.73 here.** It was fitted to a different model, and it doesn't hold even across upigz's own
  comparisons.
- **Don't widen a gate because a forecast is discounted.** The discount changes what is worth trying, not what counts as a win.
