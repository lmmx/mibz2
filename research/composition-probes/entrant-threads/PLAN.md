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
