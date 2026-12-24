# R7 segment-stitch-delivery: text-order delivery of F2 copy-parse records

State: SKELETON (round R7, inventor). Checkpointed continuously.

## Question

R1 RANKING-2 untested premise 7 / seed S4: an F2 consumer (LZ-style copy decoder) needs its parse
records (phrase boundaries + sources) in text order. A constructor that discovers records in row/F
order must reorder them (a permutation of ~z items). Changed premise: records carry only a
segment-local order; segments are produced independently from anchors cheap to find from runs
(bucket heads, primary row, Open's tagged rows) and stitched by a prefix sum of segment lengths.
Does this remove the reorder from the allowance A while staying within the F2 allowance
(72.0 ms all-in = 4.76 ns/maximal run, R1 RANKING-2) together with the cheapest known acquisition
and the copy-loop consumer (R1 oracle-price-list K 34-47 ms)?

## Plan

1. Read the F2 allowance derivation (oracle-price-list + check, RANKING-2, kempa-lz + check).
2. Derive what a segment-local order requires (successor knowledge vs rank).
3. Count segments/records on <= 8 blocks (fit + held-out), numpy on captures, oracles for counting only.
4. Price reorder-free delivery vs radix reorder of ~z records at cited prices.
5. Decide fit inside 72.0 ms with cheapest acquisition + consumer K.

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
