# R1 orbit-ruling-sets: work-efficient orbit decomposition with structural rulers and segment dedup

Status: SKELETON (started 2026-12-24). Owner: orbit-ruling-sets inventor (build-free). Scripts and raw
outputs: rounds/R1/orbit-ruling-sets/.

## Question
Can a ruling-set decomposition of the single psi tour cycle, with rulers placed at rows that are
computable WITHOUT the chase (structural rows: run heads/tails, band starts, strip rows, F-bucket
boundaries ...), REMOVE visits by emitting each canonical ruler-to-ruler segment once and copying the
repeats? Changed premise vs multi-lane chasing (hides latency only) and #4024's rulers: the aim is
fewer visits via segment dedup, or a count showing structural rulers cannot deliver it.

## Plan
1. Formalise: ruler set S (structural), segment = maximal tour stretch between consecutive rulers;
   segment identity = (start ruler, length) is trivially unique per start ruler (each row is visited
   once in the single cycle) -> dedup must be on CONTENT (spelled bytes) or on (ruler-sequence) shape.
2. Count on captured blocks: number of segments, distinct segment contents, copied fraction, for
   several structural ruler choices.
3. Charge: ruler discovery, segment pass (chase within segments), dedup lookups (hash of what?),
   copies, offsets (prefix sum over segment lengths in ruler-cycle order), RLE1 seams, CRC.
4. Verdict vs Runs->Output 180.85 ms / Links->Output 90.61 ms / Tour->Output 52.53 ms budgets.

## Mechanism (exact)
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
