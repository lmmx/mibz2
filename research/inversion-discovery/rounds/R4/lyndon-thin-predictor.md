# R4 — lyndon-thin-predictor (run-only predictor for the Lyndon C-thin excision groups)

State: RUNNING (2026-12-24). Inventor, round R4. Build-free: Python 3 + numpy on the shared captures.
Scripts and raw outputs: rounds/R4/lyndon-thin-predictor/.

## Question
R1 lyndon-cycle-splitting C-thin (oracle-selected partial excision of thin co-travel groups, law T5) is
OPEN-CONDITIONAL in its check: ceiling ~11-12 ms x1 pf with ORACLE selection (greedy4, 9.4 ns copy cost),
against the 8.05 ms bar. Can a run-only predictor (quantities available from runs at Pass-1/construction
time: w, byte, the first 1-2 interval steps, landing-run width/thickness) select the groups with enough
precision/recall, at < ~4 ns per thin run, that C-thin still clears the bar once the predictor's
evaluation, its false inclusions (walked chains that do not pay) and its misses are charged, and once the
P9 realisation evidence is applied to the chain walk (an interval-walk event priced at one chase hop)?

## Plan
1. Recompute the greedy4 oracle set per block (fresh blocks, fit + held-out), labels per thin run (w 2-16).
2. Run-only features per thin run: w, byte, step-1 (G_1 inside one run, landing width, tunnel, thick),
   step-2 (same), via per-byte LF bases (Pass-1 quantities) and run-boundary lookups.
3. Fit a cost-aware rule on fit blocks; evaluate precision/recall and realised net on held-out blocks.
4. Charge: feature acquisition per thin run (cited prices), chain walks of all predicted groups
   (P9-realised step price), excision charges of the check, misses forfeited.
5. Reprice C-thin; verdict.

## Mechanism or bound (exact)
(pending)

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
