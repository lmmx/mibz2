# Frozen plan: concurrent first discovery on real threads

Investigation `decoder-composition--entrant-threads`, 13 December 2026. Written after the correctness gate and the model prediction below, **before any timed run**. Local 4-vCPU VM only. No i9 run, queue entry or production claim.

## Question

[The independent reference](../entrant-independent-reference/README.md) reproduced Persistent III's concurrent first discovery exactly in abstract slots, but priced no publication, synchronisation or copy cost. When real threads run the same lane machine, how much of the model's slot speedup survives those costs? Lanes publish each body with a release store and wait on an acquire load, and each reuse copies the published bytes out of the final output.

## Contract

* Input: pinned Wikidata ×1, SHA-256 `82f65ace…9915`. Answer `3f075e30…cdaf`.
* **Supplied, outside the clock:** entropy decoding, inverse BWT, strip construction (the reference's `parse` and `build`, included unchanged), stride-256 cuts (`choose_cuts`), and each path's output offset. Preparation takes about 18 s on this VM. It is not attributed to any arm and stays an open, unpriced acquisition cost.
* **Inside the clock:** thread start and join, memo reset per block, per-block barrier, every primitive emission (memset), every close (release publication), every open (CAS), every wait (spin with `pause`), every reuse copy (memcpy from the final output), and the terminal steps. Output is written once, directly in final orientation.
* Arms: **N**, the plain serial walk from the primary (one path, no memo). **E1, E2, E4**, the lane machine on 1, 2 and 4 threads at stride 256. E1 is the same code on one thread.
* Correctness, every decode, outside the clock: every block CRC recomputed from the output. Once per arm before timing: whole-output SHA-256. Already done for N and E4, both `3f075e30…cdaf`. E4 reported opens 1,969,838 and reuses 5,413,897, equal to the one-cut model's closes and reuses.
* Schedule: one untimed warm decode per arm, then 12 rounds. Each round runs the four arms in an order shuffled by `std::mt19937_64(1213)`. Output is zeroed before each decode.
* Model prediction: abstract rounds `R_k` from `ref.cpp`'s `run_block` at stride 256 (`threads CORPUS model K 256`). Recorded in [model.txt](model.txt) before timing.

## Rule

For k ∈ {2, 4}, per round, the **realisation** is ρ_k = (T_E1 / T_Ek) / (R_1 / R_k): the share of the model's speedup that the threads achieve.

* **Primary, k = 4: REALISED** if the median ρ_4 ≥ 0.80 and the 3rd smallest of 12 ≥ 0.70. **NOT REALISED** if the median ρ_4 < 0.60. Otherwise **PARTIAL**.
* **Secondary, against the serial walk:** per-round ratio E4/N. **FASTER** if the 10th smallest of 12 is below 1. **SLOWER** if the 3rd smallest is above 1. Otherwise **TIED**. The same is reported for E1/N, the machine's own bookkeeping and copy against row-by-row emission on one thread.
* k = 2 and the wait and spin counts are reported without a verdict.

One attempt. A failed rule is preserved and not retuned. The VM has 4 vCPUs, so E4 uses all of them, the calling thread included. This prices synchronisation and copies on a small shared host. It does not price an issuer that produces the strips, the i9, or more lanes.

## Attempt 2 · interleaved lanes on one thread (frozen before its timing)

Added after attempt 1's frozen PARTIAL and its diagnosis, which put E1 at about 72 ns per action, so per-action cost dominates. This is a distinct rescue aimed at that cost, not a retry of attempt 1.

* **IK:** one thread runs K lanes round-robin in the model's lockstep rounds. Each action is split into a phase that loads `strip_of[x]` and prefetches the strip record and memo, and a phase that acts on them. A lane that meets a body opened by another lane of the thread waits one round instead of spinning. Strip records are packed into 16 bytes with the cut flag folded in, built with the strips outside the clock. A one-byte word is stored directly rather than through `memset`. Everything else in the contract, the correctness checks and the output placement is unchanged.
* Exploratory untimed dumps before this freeze, each byte-exact: I1 1,726 ms (45,106,832 rounds), I8 672 ms (6,184,429), I16 683 ms (3,513,528), I32 700 ms (2,271,434). These dumps chose the arms, nothing else.
* Arms: E1 (unchanged), I1, I8, I16. 12 rounds, shuffled by seed 1215, one untimed warm-up per arm, every block CRC checked after every decode.
* **Primary: I8/E1** per round. **GAIN** if the 10th smallest of 12 < 0.60. **NO GAIN** if the 3rd smallest > 0.90. Otherwise **MARGINAL**.
* Reported without a verdict: I1/E1 (packing and stores alone), I16/E1, and I8 against the stock decoder's whole pipeline on one thread. The stock figure is unpaired context, measured in 6 separate process runs right after the rounds.

## Attempt 3 · threads × interleaved lanes (frozen before its timing)

This composes attempt 2's GAIN with attempt 1's threads, and asks whether sharing a block across threads competes with giving each thread its own blocks.

* **MtxK:** t threads, each running K interleaved lanes, all on the same block, with a barrier per block. Paths come from an atomic counter. Bodies are opened by CAS and published by a release store. A lane that meets an open body owned by any lane **yields one round** instead of spinning, and a thread with no lane able to act executes one `pause`. **QtxK:** t threads, each running attempt 2's IK on whole blocks taken from a counter, sharing nothing inside a block. Records, output placement, contract and checks are unchanged.
* Exploratory untimed dumps before this freeze, each byte-exact: M4x8 358 ms, Q4x8 194 ms, M4x4 312 ms.
* Model rounds at stride 256, appended to [model.txt](model.txt) before timing: R₈ = 3,095,364, R₁₆ = 1,758,587, R₃₂ = 1,136,851. R₈/R₃₂ = 2.7227.
* Arms: I8, M4x8, M4x4, Q4x8. 12 rounds, seed 1216, one untimed warm-up per arm, every block CRC checked after every decode.
* **Primary: M4x8/Q4x8** per round. **COMPETITIVE** if the 10th smallest of 12 ≤ 1.10. **LOSES** if the 3rd smallest > 1.25. Otherwise **BETWEEN**.
* **Secondary:** realisation ρ = (I8/M4x8)/(R₈/R₃₂), judged by attempt 1's thresholds (REALISED, PARTIAL or NOT REALISED).
* Reported without a verdict: M4x4/Q4x8 and Q4x8/I8, plus 6 unpaired stock `bzcat 4` runs right after the rounds.

## Attempt 4 · acquisition charged from L, against the production inverse (frozen before its timing)

This carries out the handoff in the README addendum. Both arms receive only each block's L column, primary and stored CRC, dumped once by `threads CORPUS dumpL` from the reference's front end. They produce the block's pre-RLE1 text. RLE1 and CRC are checked outside both clocks, every block, every repetition.

* **A8**, inside the clock (`threads LFILE acq 1 8`):
  * strips from L-runs, primary peeled, with deltas by C + rank;
  * cuts at every 256th singleton plus the primary;
  * eight interleaved lanes emitting raw L letters into private arenas, with reuse copied between arenas;
  * paths chained by their terminal cut, then a reversing gather.

  Phase times are recorded beside the total.
* **Cells**: `mibz2::bwt::Cells::invert` (the one-thread default kernel) from the crate at `c42221f2`, driven by [cells_comparator.rs](cells_comparator.rs), built with rustc `-C opt-level=3 -C target-cpu=native` against the release library. Each process loads L and counts outside the clock.
* Exploratory untimed runs before this freeze, each with every CRC correct: A1 2,470 ms, A8 1,804–1,873 ms, A16 1,835 ms. For A8 the phases were strips 1,158 ms, lanes 541 ms and gather 105 ms. Cells took 555–592 ms. **The outcome is therefore expected before timing.** This readout fixes its size and its interval. It does not test a hypothesis blind.
* Schedule: 12 rounds. In each round, one process per arm runs in an order fixed by `random.Random(1217)`, and each process makes one warm-up and one timed repetition.
* **Primary: A8/Cells** per round. **COMPETITIVE** if the 10th smallest of 12 ≤ 1.10. **LOSES** if the 3rd smallest > 1.25. Otherwise **BETWEEN**.
* Reported without a verdict: lanes-only/Cells and (lanes + gather)/Cells, from A8's own phase times. These are the ratios if strip building were free.
