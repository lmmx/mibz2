# R1 / cut-orbit-copy-lengths — copy lengths from backward orbits of cut points

Status: CHECKPOINT 1 (2026-12-24): first counts in (S12 + open-structure 12). Provisional verdict: STOP
(cut set is ~thin runs, not ~bands; orbit work is Theta(saved visits)). Pricing in progress.

## Question
In an interval exchange, two points have equal k-step itineraries iff no discontinuity of the k-th
iterate separates them; the discontinuities of pi^k are backward orbits of the original cut points.
Can the co-travel (itinerary-LCP) length between every retained row and its rank neighbour be
computed in band/run space from the backward orbits of the ~#bands cut points of pi_R, cheaply
enough to feed a copy consumer that replaces the chase, within the budgets of BRIEF.md section 3?

## Plan
1. Read BRIEF, map/open-structure.md, map/census-tour.md (+ relevant R1 neighbours).
2. Formalise: cut set C of psi (L-run boundaries) and of the first-return map pi_R on retained rows;
   co-travel length of rows i, i+1 = min over k of first k with a cut of psi^k between them
   = LCP of suffixes (oracle lcp) -> relate to "backward orbits of cuts".
3. Count: orbit work vs depth D on 6-12 captured blocks; copy coverage (fraction of output bytes
   produced by copies of length >= threshold); the per-row work to derive co-travel lengths.
4. Charge every operation against holes.py budgets (Runs->Output 180.85 ms, Tour->Output 52.53 ms,
   phrase-end constructor < 85.7 ms).
5. Verdict + next step.

## Mechanism (exact)
pending

## Exactness
pending

## Counts
Checkpoint-1 raw outputs: `cut-orbit-copy-lengths/out_s12.jsonl`, `out_os12.jsonl`, `agg_s12.txt`, `agg_os12.txt`.
S12 (census-tour sample 47,120,194,85,5,41 | 359,367,305,321,399,387; m = 1,429,907, n = 10,799,959):
- cut points of pi_R as a self-map in R-order (P_1) 779,551 = 0.545 m = **18.4 x sealed bands** (42,414) = 0.998 x
  thin runs. The "~#bands cut points" premise is false by 18x; the cut set is the thin-run boundaries.
- twin pairs 650,356 (0.455 m), 99.99% row-adjacent (same thin run); strands 116,136, mean 5.60 visits / 56 B.
- backward-orbit work W(D) = sum_b min(D, s_b+1): D=1 0.545 m (break tests only, no copy), D=8 0.736 m,
  D=64 0.926 m, D=inf 1.000 m (the backward segments partition the cycle).
- ideal consumer (copy from either R-neighbour visited earlier, per-row records free): D=8 saves 0.171 m visits /
  36.9% bytes; D=inf 0.375 m / 49.1% bytes, 91,612 copies (5.85 visits, 57.9 B each), 52% of long visits.
- starts-only consumer (records only at chased strand-orbit entries): 0.297 m visits, 38.2% bytes, 80,569 copies.
- forward strand walk sum(lam_s+1) = 0.536 m hops = 1.80 hops per visit saved by the starts-only consumer.
Checkpoint-2 (`cutorbit2.py`, 23 distinct blocks = S12 U open-structure 12, `out2_s23.jsonl`):
- band-space grouping is REAL: twin pairs 0.467 m sit in 0.135 m non-trivial pieces (3.45 pairs/piece); a
  generous grouped-walk unit count is 0.169 m = 2.76x fewer hops than pair walking (0.547 m). So the
  'walk hops = saved visits' identity holds only for pair walks; interval walks beat it. Pricing must decide.
- offsets d=2..4 add little: ideal multi-offset saved 0.383 m (d<=1) -> 0.431 (d<=2) -> 0.456 m (d<=4) while
  pair-walk cost grows 0.547 m -> 0.936 -> 1.487 m.

## Charged budget
pending

## Verdict
pending

## Replay
pending
