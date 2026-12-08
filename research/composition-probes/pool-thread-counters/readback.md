# Readback: bench-pool-thread-counters (8 December 2026)

Receipt `receipts/bench-pool-thread-counters/20261208T112858Z-5ba9b1e5e431` on `origin/evidence`
(evidence commit be4033cb, bundle `pool-thread-counters/run-20261208T112903Z.tar.gz`, sha256
0504257c…818f verified), pin 5ba9b1e5e4313f9ad10749f0871fe62abec3edc3, exit 0. The bundle was
rescored with the frozen `physical.py score` at that pin (unchanged since): the outcome reproduces
the workstation's `outcome.txt` exactly. Numbers below are medians over 12 paired rounds;
core-ms are cycles at 4.905 GHz, the uncounted cells' effective clock. Per-arm detail is in
`findings.tsv`.

## Frozen verdicts (VALID; H1, H2, H3 scheduled 100%)

| comparison | active decoders | decode cycles difference | outcome | largest part |
|---|---|---|---|---|
| **contention** (primary): default window against window 9 | 7.09 vs 3.70 | +768.5M [+644.7, +892.2] = +156.7 core-ms | **DRAM-STALL-DOMINATES** (DRAM stall 65%, L3-hit stall -1%, core stall 34%, not stalled 1%) | invert (88%) |
| **matched**: window 9 against the stream | 3.70 vs 3.73 (within 10%) | +77.8M [+12.8, +142.8] = +15.9 core-ms | **NOT-STALLED-DOMINATES** (DRAM 0%, L3-hit -10%, core 48%, not stalled 61%) | invert (73%) |
| context: default window against the stream | 7.09 vs 3.73 | +846.2M [+714.4, +978.1] = +172.5 core-ms | DRAM-STALL-DOMINATES (59%) | invert (86%) |

No comparison is MORE-WORK: instructions x1.006, x1.001 and x1.007.

## What the counters say

- **The +27% is concurrency, not the pool.** At matched concurrency the pool's decode costs 2.8%
  more than the stream's (578.7 against 564.8 core-ms), with no DRAM component. The primary
  comparison carries 91% of the context difference (156.7 of 172.5 core-ms).
- **The cost is the walk's L3 misses.** In invert alone, DRAM-stall cycles rise from 19.1 to
  105.9 core-ms (+92.6 [+81.6, +103.5]), 59% of the whole decode difference.
- **The L2 behaviour does not change; the L3 hit rate does.** The walk's offcore data reads
  (2.32 GB default, 2.37 GB window 9, 2.36 GB stream) and its L2 non-silent evictions (2.77, 2.77,
  2.72 GB) are the same in every arm. What changes is how much of that stream misses the shared
  L3: invert's LLC misses 1.96 against 0.89 GB, and its demand data reads that miss L3 225.7
  against 33.0 MB (x6.8). Its RFOs barely move (727.5 against 681.9 MB): the excess is on loads,
  not stores. This answers pool-walk-footprint's open split: under contention the walk's load
  misses, not its store stream, carry the stall.
- **Traffic beside the memory controller (H2 cells):** default 2.654 GB LLC misses against
  2.721 GB at the controller; window 9 1.167 against 0.954; stream 1.215 against 1.045. Invert
  holds 74% of the default's LLC-miss bytes and 72% of its excess over window 9.
- **Fewer decoders is not the remedy.** Window 9's wall is 1.475x [1.402, 1.551] the default's
  (155.4 against 103.3 ms uncounted); the scoped STOP of staggered-phase-pool (decode gated to k
  of nine) points the same way.
- **Counter overhead:** counted walls are within 3% of their uncounted twins except the stream's
  H2 pass (1.033 [0.990, 1.078], flagged); it touches only the stream's context traffic, not a
  verdict.

## What the readback must name (owner, 09:37Z)

- **The operation:** the Open walk's (invert's) demand loads that miss the shared L3 when about
  seven decoders run at once. The walk's L2-miss stream is fixed at about 2.35 GB a decode; at
  3.7 active decoders most of it hits L3, at 7.1 most of it goes to DRAM.
- **Its cost:** +92.6 [+81.6, +103.5] summed core-ms of DRAM stall in invert (whole decode
  +102.4). **Milliseconds of the 16 moved: 0** (diagnostic). Projection, not evidence: spread
  evenly over 7.09 active decoders, removing it would be worth about 13 ms of wall, and it would
  bring decode to about 622 core-ms against the lead's 605 target.
- **The paired test that would price removing it:** at nine workers and the default window
  (concurrency held at about seven), the walk over production's Open tables against a walk with a
  smaller L2-miss stream, counted with this probe's H1 pass and timed uncounted. The registered
  "representation under contention" investigation (Open tables against interval-cut residual
  tables, 4 to 9 active decoders, lead 0 STEERING draft A) is that test if it adds the H1 pass
  at the default's concurrency. Test B (pool-delivery-delay, queued) prices the other L3
  occupant, the bytes waiting for delivery, at the same fixed concurrency.

What the counters do not separate: which co-runner's lines evict the walk's (L2 evictions and
prefetches belong to the requesting thread, not the victim), so whether the competitor is the
other walks' tables, their output streams or waiting blocks stays open; test B addresses the last.
