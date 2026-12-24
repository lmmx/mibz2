# R3 RANKING-2: independent skeptical ranker across R1, R2, R3 (in progress)

Status: CHECKPOINT 2 (reading complete; derivations in progress). Scripts/raw outputs: rounds/R3/ranking-2/.

## Question
Rank every mechanism tested in R1-R3 (plus the principal's P8-P10 lane results that decide R3 items) by worst
defensible whole-call saving, paid construction cost and uncertainty; at most 2 native-lane entries (the principal
is implementing R3 forward-band-sim FT: is that justified, and what must its harness measure); closed routes with
their decisive bound; untested premises; wave-4 seeds with changed premises that reduce paid row acquisitions or
remove construction.

## Inputs read
BRIEF, principal P1-P10 (incl. P9.3, P10.2), map/* (6 parts), holes-output.txt; R3: 4 candidates + 4 checks;
R2: 5 candidates (cut-orbit-bands, streaming-induction in full) + 5 checks + RANKING-1/2; R1: 11 checks (+ summaries
in R2 rankings); R4 (bearing on R1-R3): construction-lower-bound + check, feasibility-envelope (+ check header),
simd-realisation, word-dag; R5 skeletons (to avoid duplicate seeds).

## Working conclusions so far (to be priced in the final)
- R3 FT: checked Tier B 39.34 (B) / 38.23 (B-seq) vs 39.79 at an UNBUILT event price A-ev 6.19 ns. Count is
  1.20x Open's steps; R4 construction-lower-bound (+check) puts every simulation/tower/prefix construction at
  1.57-4.21x Open's compositions: FT saves only by per-event price, never by structure.
- R3 post-p8-residual (P10): native-measured STOP for scalar (1.32-1.40x Open replaced, all-in).
- R3 adaptive-retained-set M2: -2.68 ms x1 at base (fails bar by 5.4); reopens only at link <= 6 ns + fused width test.
- R3 pass1-without-arena: exact null (0 ms).
- Family verdict forming: every R1-R3 lever is <= ~1 bar at checked realistic prices; native lane = decision
  measurements only.
