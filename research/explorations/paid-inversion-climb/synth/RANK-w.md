# Climb ranking (instance w) (checkpoint 1)

Tasks done 4 of 40; search effort: inventors 4, checkers 4, feed polls 0 (search effort is never charged to the decoder).
Savings are charged decoder CPU in x1 ms (bar 10.58), from counts and measured prices; none is a measured wall time. Native implementation and timing stay held until the blind calibration in ../synth/CAL passes.

## Shortlist (realistic saving >= bar, reproduced, semantics checked or proved)

(none yet)

## Survivors (charged ceiling >= bar), best first

(none yet)

## Below the bar (kept for composition, not refined)


## Pruned (8)

- w1 STOP: no held-out-specific single mechanism can qualify; class-transfer screen f...: inventor STOP: Every held-out-only cost is either covered by a prior record (fallback walk, within_cap) or bound by L277/L275 (chase L2 penalty, at most 22.5 ms x1-eq on held-out and 0 on x1). No stag... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-distinct.md)
- w2 STOP: no bzip2-format invariant lets one exact body save the 10.58 ms x1 bar on ...: inventor STOP: Every per-invariant ceiling is below 10.58 on Wikidata x4. The pieces sit on five different stages, each with its own floor and prior STOP, so no single body collects them. A compositio... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-format.md)
- w3 10 GB/s on 10t_direct at ten workers is not reachable at realistic prices (STOP;...: inventor STOP: - At realistic prices the best exact stack (39.9 model ms x1) reaches 6.7-7.0 GB/s. It would need c >= 3.2, and the best measured c is 1.051.
- With every family at its charged ceiling ... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-composition.md)
- w4 Alternative exact inversion algebras (Lyndon/bijective, cycle leaders, permutati...: inventor STOP: The highest charged ceiling of any algebra body is 7.16 ms x1 (A4, selective S-adic level 2 with free bands; 9.26 held-out), below the 10.58 bar. It falls to 2.52 at one mispredict a ba... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-algebra.md)
- w5 Recombination: #3940 with a 0.30n dense-admission bound (m/r guard) and build-on...: checker STOP: Counts and arithmetic reproduce, and exactness stands, but the candidate is a STOP for four reasons.

1. The x1 ceiling is at most 0.42 ms (0.04 of the bar). No x1 block is over 0.27 n. ... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-distinct.md)
- w6 Batched AVX2 QuartetMask over the seal's code array replaces per-band SWAR quart...: refuted: Natural, nothing planted: the 21 entities of Wikidata x1-b1 re-serialised as a JSON-lines dump, entities 17, 11 and 1 pretty-printed (json.dumps indent=2), RLE1-encoded. One block, n 774,576,... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-format.md)
- w7 Used-byte-map certificate replaces master's O(records) records_injective re-chec...: checker STOP: Exact but sub-bar, and it is PR #3925's M2. Exactness PROVED: the bitmap parse makes seq_to_unseq strictly increasing (block.rs:585-597, eob = nInUse+1), so is_injective() is true on eve... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-format.md)
- w8 Best exact stack at ten workers on #3940's head (recombination): 39.9 model ms x...: refuted: (1) FJ1 as stated, which the stack table calls "same operations, one stream". A block with nInUse 256 (alphaSize 258) emits MTF symbol 256. huff.rs:111 stages it as 0 in the chunk; block.rs:9... (research/explorations/paid-inversion-climb/synth/C/w-feed-w-composition.md)

## Queue


Resume: rebuild args.state from pool.jsonl (one JSON object per candidate) and queue.json, then relaunch synth/workflow/pic-climb.js. Replay a candidate: read its file and check file; rerun its witness command from /home/user/mibz2.
