# Concurrent first discovery on real threads

Append-only investigation record, `decoder-composition--entrant-threads`, 13 December 2026. [Frozen plan](PLAN.md), pushed as `1a7cf85252` on `research/entrant-threads` before any timing. Local 4-vCPU VM only. No i9 run, queue entry or production claim.

**Question.** [The independent reference](../entrant-independent-reference/README.md) reproduced Persistent III's concurrent first discovery (`convergence.md` at `9988f73a`) exactly, in abstract slots. When real threads run the same lane machine and pay for publication, waiting and copies, how much of the model's speedup survives?

## Apparatus

[threads.cpp](threads.cpp) includes the reference's `ref.cpp` unchanged for parsing, the inverse BWT, strip construction and cut choice. These run outside the clock, together with each path's output offset. They took about 18 s, which stays an unpriced acquisition cost. Inside the clock, each lane takes a path from an atomic counter and writes it straight into the final output in final orientation.

* A primitive is a `memset` of the strip's word.
* Opening a body is a CAS on a per-strip state byte.
* Closing publishes the exit row, offset and length, then makes a release store.
* A lane that meets an open body spins with `pause` on an acquire load.
* A reuse is a `memcpy` of the published bytes from the output itself.

Memo resets and a barrier at each of the 431 blocks are charged too. Arm **N** is the plain serial walk from the primary. **E1, E2, E4** are the lane machine at stride 256 on 1, 2 and 4 threads.

**Correctness.** Whole-output SHA-256 equals the pinned answer `3f075e30…cdaf` for N, E4 and the diagnostic B4. In every timed decode, every block CRC was recomputed from the output. The threaded run performed 1,969,838 opens and 5,413,897 reuses, exactly the one-cut model's closes and reuses. So real interleavings called the same set of bodies, as the theorem says they must. A ThreadSanitizer build of E4 is reported [below](#threadsanitizer).

**Model prediction** ([model.txt](model.txt)), stride 256: R₁ = 22,574,973 rounds, R₂ = 11,395,655, R₄ = 5,840,969. The predicted speedups are 1.981× and 3.865×.

## Attempt 1 · frozen readout

[Raw](run1.txt), [readout](run1-stats.txt) from [stats.py](stats.py). Host: Xeon @ 2.10 GHz, 4 vCPU, GCC 13.3, `-O2 -march=native`. 12 shuffled rounds.

| Arm | Median wall, Wikidata ×1 |
| --- | ---: |
| N, serial row walk | 6,984 ms |
| E1 | 1,655 ms |
| E2 | 1,023 ms |
| E4 | 610 ms |

| Contrast | Median | 3rd / 10th of 12 |
| --- | ---: | --- |
| **ρ₄ = (E1/E4)/(R₁/R₄)** | **0.716** | 0.672 / 0.737 |
| ρ₂ | 0.822 | 0.772 / 0.857 |
| Speedup E1/E4 (model 3.865) | 2.765 | 2.598 / 2.849 |
| Speedup E1/E2 (model 1.981) | 1.628 | 1.529 / 1.698 |
| E4/N | 0.086 | 0.083 / 0.089 |
| E1/N | 0.234 | 0.226 / 0.255 |

**Frozen verdict, primary: PARTIAL.** Four real lanes achieve about 72% of the model's slot speedup. The median is below the 0.80 needed for REALISED and above the 0.60 that would mean NOT REALISED. Two lanes achieve 82%. The median wait count is 7,934 episodes and 2.33 M `pause` iterations per decode at four lanes, and 2,429 and 0.87 M at two.

**Secondary: FASTER** for both E4/N and E1/N. Read this narrowly. N walks every one of about 190 M rows through a cache-missing strip lookup, so it is a weak baseline. Most of the E1/N gain is memoisation: 22.5 M actions replace the row walk, and 194.6 MB of reuse is copied by `memcpy`. Concurrency is not the source.

## Diagnosis after the freeze (not a verdict)

**Where the shortfall lies.** I added a block-parallel arm **B4** after the frozen run: four threads, each running the one-lane machine on whole blocks taken from a counter, with no sharing inside a block. Same work, same build, 12 rounds ([raw](diag-b4.txt)):

| Contrast | Median | 3rd / 10th |
| --- | ---: | --- |
| E1/B4, what this host gives four independent lanes | 3.745 | 3.535 / 3.875 |
| E1/E4 | 2.859 | 2.777 / 2.969 |
| E4/B4 | 1.311 | 1.266 / 1.400 |

The host delivers about 94% of four lanes when they share nothing. Memory bandwidth and VM contention therefore explain only a small part of ρ₄ ≈ 0.72. Most of the gap is inside the block. Two causes are likely, and they are not separated here:

* Waiting, with 2.3 M spins at about a hundred cycles each.
* The lockstep model's equal-cost slots, where in practice a reuse can copy a long body while another lane issues a one-byte primitive.

**Absolute scale.** These are context figures, measured after the freeze ([stock-context.txt](stock-context.txt)). The stock decoder runs the *whole* pipeline from the compressed file in about 0.59 s (`bzcat 1`) and 0.24 s (`bzcat 4`) on this VM. Even with its strips supplied free, the lane machine takes 1.6 s on one thread and 0.58 s on four. This apparatus spends about 72 ns per action, mostly on dependent strip lookups and small `memset` calls. It is a straightforward implementation, not a tuned kernel. Within-block concurrency is real but partial. To matter, the per-action cost needs to fall by several times *and* an issuer needs to produce the strips during acquisition. Neither is shown here.

## ThreadSanitizer

<!-- filled from tsan.txt -->

## Conclusion and handoff

The theorem's structural promises carry into real threads. The same bodies are called, nothing deadlocks, and the output is exact. Of the model's speedup, 72% survives at four lanes and 82% at two on this VM. Most of the loss comes from synchronisation and cost imbalance inside the block, not from host contention. Block-level parallelism over the same work reaches 3.7× here, so on a 431-block input concurrent first discovery would pay only where there are fewer blocks than lanes, or where a single block's latency is critical.

Three next questions, none started:

1. Asynchronous waiting. A lane that finds a body open could take another path instead of spinning. The model forbids this, but it would test whether the waits or the cost imbalance carry the loss.
2. A tuned per-action kernel: run-length primitives batched per strip, and strip lookup by rank interval.
3. The physical issuer question from the reference record. No i9 run is justified until (2) brings E1 near the stock decoder's per-byte cost.
