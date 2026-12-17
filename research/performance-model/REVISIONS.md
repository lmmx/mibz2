# Revisions of the model

Each revision is listed with what prompted it. A revision made after seeing a miss is never
called a prediction for the cell that prompted it.

## v1: 17 December 2026, before any comparison

The first complete model is `model.py` as committed with `predictions.tsv`. No comparison script
existed when it was committed. It is frozen; any later change gets its own entry here.

**Hindsight disclosure.** The outcomes of the six releases were already known when v1 was
written. The proposal lists them in §6, and the changelogs record them. v1 was built knowing
them, so this step can only show inadequacy, as the proposal says. The safeguards were:
- one set of relations for every release;
- every input taken from the predecessor's own run, from counts, or from measurements dated in
  `INVENTORY.md`;
- no term added to reach any particular cell.

**Choices made while writing v1, before committing:**
- **Footprint.** Touched footprint `F` comes from each kernel's own measured figure, not from
  the counting allocator's high-water. Reason: allocation counts gave lazy workers a spill stall
  larger than their total CPU, which is impossible. This was found by checking the counts, not
  by comparing with any outcome.
- **The 0.5.1 fixed cost.** For 0.5.1, `c` comes from the workers plan's cell at 8 threads.
  Reason: the teams' cells cannot anchor a workers prediction (R1's `W/N` does not describe a
  team).
- **The layout floor.** The 3% floor in R8 rests on synthesis 43 and on the proposal's §3
  ("a predicted gain of a few per cent is not a prediction").

## Comparison of v1 (no revision)

`compare.py` was written after `predictions.tsv` was pushed at `9a2ff28f`, then run once. Its output
is `comparison.tsv` and `comparison-summary.txt`. v1 was not changed.

- **Calls.** 28 of 30 match. The two misses:
  - 0.5.10 at one thread: called none (1.000), measured faster 0.956 [0.918, 0.996];
  - 0.5.23 at twenty threads: called faster (0.860), measured none 0.976 [0.919, 1.038].
- **Ratio inside the measured 95% interval.** 16 of 30, all of them cells where no change was
  predicted. None of the ten measured gains is inside.
- **Predicted over measured gain:**

  | Release | Thread counts | Ratio |
  |---|---|---|
  | 0.5.1 | 10 and 20 | 2.4 and 2.7 |
  | 0.5.10 | 8, 10 and 20 | 5.5, 3.4 and 5.1 |
  | 0.5.23 | 8 and 10 | 1.5 and 1.5 |
  | 0.5.26 | 4 | 1.09 |
  | 0.5.28 | 1 | 0.71 |

  The rank correlation over these cells is 0.20.
- **CPU ratio, against the counter test of the proposal's §3:**
  - 0.5.10 predicted 0.52–0.62, measured 0.91–0.95;
  - 0.5.1 predicted 1.0 and 0.97, measured 1.10 and 1.29;
  - 0.5.26 predicted 0.678, measured 0.684;
  - 0.5.28 predicted 0.816, measured 0.741.

**Verdict, under §6:** STOP. One set of relations was used and no term was written for one
release, but the model does not account for the six. README.md, "Result", gives the reasons.
§7's replay was not run.

## v2: 17 December 2026, after the comparison, for the forward test only

**Prompted by** v1's misses, chiefly 0.5.23 (R5 1.5× too high) and §4's warning that a price
built from latency alone overprices a walk that already hides latency.

**Change.** Only R5's price. A retained row removed from Open's walk costs what removing rows
measurably saved in the shipped four-lane walk of the streaming decoder: 151.2 µs an Open block
for 114.0k → 32.0k kept rows, or 1.84 ns a removed row. This is i9, from the
interval-cut-real-pool-kappa run, evidence `57e63165`. The cut that set this price also moved the
table into L2, so the L2 effect is already in the price, not added to it. The 4-vCPU VM's 2.0 ns
(fused-interval-cut) is a cross-check only and is not mixed in.

**Scope.** v2 is not a prediction for any of the six, and it is not applied to them. Re-scoring
the six with it would be fitting. It is stated beside v1 only in `forward-idea4.tsv`, for an
idea that has not been built. R4 is unchanged: idea 4 does not engage it, since 7 × 1.35 MiB is
under the effective L3.

**v1's forward statement needed one new input,** the L2 latency (14 cycles, from
`bench/moonshot/calibration.json`, i9). It also applies v1's capacity rule a block at a time:
- a block whose kept rows stay at 65,536 or more keeps 32-bit edges and stays in L3;
- by the counts, 90 of the 233 Open blocks do, under a uniform 38.7% cut.
