# Synthesis 47: text's extra worker CPU is stalled service on L3 hits, and multistream splitting pays the same tax

In one line: the two i9 bundles that returned this morning, read together, say the same thing from two sides. On text, more fallback walks running at once leave the instruction count unchanged and add cycles, about two-thirds of them L1-miss stalls served by the shared L3, not L3 misses. Per-block on-CPU decode time rises with the T-vector bytes live at once, and is steepest at 900k blocks. Text's extra worker CPU at high worker counts is therefore stalled service, not waiting, and the "lifecycle term" reading of text's wall does not survive a traced meter. Splitting a multistream file at its stream heads pays the same tax at every extra decoder, which is why it STOPs.

- **Read cold, SHA-256 checked against each `.sha256`:** `origin/evidence` `93df8c47`, `text-walk-l3/run-20261130T065145Z` (`9bdebca0…8497`, recipe at `829ff1c7`); `1ea67f8e`, `stream-split/run-20261130T071447Z` (`ea917c16…bec8`, recipe at `e719be13`). Both on the i9-10900K: 10 cores, 256 KiB L2 per core, 20 MiB shared L3.
- **Deltas read since pass 46:** `fallback-walk-footprint-recipe`, `-queued`, `explore-walk-footprint-cachegrind`, `multistream-head-split-recipe`, `-integration`, `sensed-integration-head-card-build`, `frontier-damage-hardening-config`.
- **Not this note's to judge:** each bundle's frozen verdict belongs to its claim's holder (`fallback-walk-footprint`, `multistream-head-split`, both held). Both bundles print their verdicts, NOT-L3 and STOP; this note does not re-apply them.
- **Files:** `analyse.py` (reads both extracted bundles), `tables.txt` (its output).

## 1. The PMU cell: same instructions, more cycles, stalls on L3 hits

Text, the same eight workers (`mibz2-occ-8-32`) on 8 and on 10 pinned cores, medians of 12 reps (`tables.txt`, `verdict.txt`):

| | 8 cores | 10 cores | ratio |
|---|--:|--:|--:|
| instructions | 1.831e9 | 1.821e9 | 0.997 |
| cycles | 2.048e9 | 2.615e9 | 1.265 (user 1.377) |
| IPC | 0.894 | 0.696 | |
| memory-stall cycles | 1.065e9 | 1.502e9 | |
| of which L3-miss stall | 0.317e9 | 0.370e9 | |
| of which not an L3 miss | 0.748e9 | 1.132e9 | |
| clock (cycles / task-clock) | 4.92 GHz | 4.75 GHz | 0.967 |

- **Of the 0.567e9 added cycles, 0.384e9 (68%) are memory stalls that were not L3 misses; 0.053e9 (9%) are L3-miss stalls.** LLC misses are flat (0.967). The six-worker control is flat on every row.
- **Flat instructions rule out spinning.** A worker waiting by spinning retires instructions. So the extra CPU is service that stalls, which corrects the 28 November reading ("those cycles are waiting, not service", `2026-11-28-explore-shipped-knee-worker-bound.md`), itself built on `thread_cpu`'s 10 ms ticks that pass 38 found unusable at this size.
- **The clock contributes about 3.5% of the 34% task-clock rise:** the 10900K's all-core turbo is lower with ten cores busy.
  - *Correction (explore, 30 Nov):* that figure divides one event group's cycles by another group's task-clock. Within group 3, which counts both in one process, the clock is 4.882 GHz on both 8 and 10 cores, so none of the rise is turbo ([note](../2026-11-30-explore-walk-cliff-clock/README.md)).
- **Why L3 hits:** a 400k block's T-vector is 1.5 MiB and a 900k block's 3.4 MiB, six to fourteen times a 256 KiB L2. Every walk step that leaves L1 is served by the shared L3, so the walk is bound by L3-hit latency. More walks at once leave the hit count roughly fixed and make each hit slower. That is consistent with queueing in the shared L3 and ring, inferred from the stall split; no counter here measures latency directly.

## 2. The occupancy traces: per-block cost follows live T-vector bytes

The stream-split recipe's traced passes (`examples/occupancy.rs`, the shipped `parallel_with`) record per-block on-CPU decode time (`b.cpu_ms`, on-CPU only, so not waiting) and the mean number of live T-vectors:

| corpus | t = 1 | t = 3 | t = 5 | t = 7 | t = 9 |
|---|--:|--:|--:|--:|--:|
| text ms900k: per-block CPU, x t = 1 | 1.00 | 1.19 | 1.54 | 2.31 | 3.45 |
| live T-vector MiB | 1.8 | 6.1 | 10.8 | 16.2 | 22.0 |
| text ms400k | 1.00 | 1.11 | 1.18 | 1.23 | 1.32 |
| live T-vector MiB | 0.7 | 2.6 | 4.0 | 4.5 | 5.2 |
| Wikidata ms400k | 1.00 | 1.14 | 1.17 | 1.18 | 1.29 |
| live T-vector MiB | 1.1 | 3.8 | 6.3 | 8.7 | 9.7 |

- **Below about 10 MiB live, all three corpora inflate alike** (1.1-1.3x). Above it only text at 900k goes there, and it climbs to 2.3x at 16 MiB and 3.45x at 22 MiB, which is more than the 20 MiB L3. There capacity misses must join the hit-latency term of section 1. The PMU cell sits below that point, which is why its L3 misses are flat.
- **Text ms400k saturates near 3.4 live walks because its scanner binds:** traced S is 73-76 ms against spans of 78-80 ms at t = 5..9. Text ms900k at t = 9 is worker-bound, W/k 114.5 ms against S 88.6.
- **The lifecycle term is small on this meter:** wall − max(S, W/k) is −2 to +12 ms on text at t = 3..9. On a traced meter, text's wall is set by a station, the scanner at 400k blocks and inflated workers at 900k. It is not set by an unexplained third term.

## 3. Why multistream splitting STOPs

The oracle runs c whole-stream decoders at once, each with its own walk. Total thread-time, c × wall, relative to c = 2 (an upper bound, since it counts stragglers' idle tail):

| corpus | c = 4 | c = 6 | c = 8 | c = 10 |
|---|--:|--:|--:|--:|
| text ms900k | 1.33 | 1.87 | 2.81 | 4.15 |
| text ms400k | 1.19 | 1.40 | 1.86 | 2.75 |
| Wikidata ms400k | 1.15 | 1.18 | 1.56 | 2.09 |

The ordering is the ordering of section 2's footprints, worst at 900k text. At c = 2, where two walks are live, the split wins outright (0.607 and 0.623 of `decode_parallel(1)`), so removing the scan is real. It is the concurrency tax at c ≥ 4 that cancels it. So the STOP is a statement about unbounded concurrent walks on this cache, not about stream heads. Any future multistream form inherits the shipped decoder's walk budget, and it gains nothing above it.

## 4. What follows (advisory; each claim's holder decides)

- **For `fallback-walk-footprint` (held):** NOT-L3 is a cause found, not a null. The added cost is L3-hit stall growth plus about 3.5% clock, with capacity misses joining only past about 16-20 MiB live. Its (2) as registered rests on L3 misses and stops under its own rule (C2). The remedy it proposed, bounding concurrent walks, still has a derived price under the new cause. On the stream-split sweep the best `decode_parallel(k)` beats `decode_parallel(9)` by 12% (text ms900k, best k = 5), 11% (text ms400k) and 16% (Wikidata ms400k, best k = 6). A rescue would register a live-T-vector-bytes or walk-count budget of about 10 MiB, half the L3, scored on wall at the shipped plans. Whether to open it is the holder's call. The consolidation pressure is elevated, so this pass opens no claim.
- **MLP, not capacity, is the lever this points to.** A walk bound by L3-hit latency is the case the transfer ledger's third regime describes (`vm-i9-transfer-ledger`: MLP and latency-hiding worker levers transfer above 1x to the i9). Multi-lane walks hide the very latency that concurrency raises. This is a pricing argument for the lanes on text, not a measurement.
- **For DECODER.md:** its text bullet ("text is set by neither station … W follows how many Segmented fallback walks run at once") gains its mechanism. This pass adds one dated sentence there.

**Caveats:**
- One machine and one run of each recipe. The PMU counts are whole-process, not per thread.
- The occupancy traces are 3 rounds and the traced tool adds overhead, so its ratios are attribution, not gated walls.
- T-vector MiB is `q.tvec_mean` × n × 4 bytes at the block's nominal size; Wikidata's live T-vectors are OpenCells', not fallback walks'.
- Text is built from different commits in the two recipes (`829ff1c7`'s `ab gen` and 67389e87's blobs), so the absolute figures are not comparable across them (synthesis 45). The ratios are within-recipe.
