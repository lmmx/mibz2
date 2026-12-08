# Gathering by sorting against chasing, on a cache-resident Open-sized successor map

**Kind:** exact list-ranking kernels with an exactness proof by exhaustion and a diagnostic timing
on one cloud VM. Not i9 evidence, not a decoder price, no `src/` or `frontier/atlas/catalog.json`
edits. Campaign lead 0 (paper pre-screen of a non-walk route), the question left open in
`docs/journal/2026-12-05-algebra-of-computational-structures/walk-free-decoding-and-prior-formulation.md`.

**Investigation:** `permutation-product-discovery--sort-gather-vs-chase-prescreen` (mechanism
`sort-based-list-ranking`). **Frozen registration:**
[`registration.md`](../../../research/permutation-product-probes/sort-gather-vs-chase-prescreen/registration.md)
frozen at `b046361c2b58494763eba1366d51543813fa0faa`, amended before any recorded data at
`da0900dc03f5a7f74deee32456767176f5072db9` (batched samples; kernel-quality note). Base
`origin/master` `cc5ce8cb`. Probe `src/lib.rs` SHA-256 `2afb025b…`, `src/main.rs` `71b085c2…`;
raw rows and summary in `data/` with `data/MANIFEST.sha256`.

## The operation

Placing every retained row's word at its byte offset is weighted list ranking on one cycle:
`off[h] = 0`, `off[succ[v]] = off[v] + len[v]`. Open solves it by chasing, a dependent load per
visit, with free anchors and four lanes acting as a sparse ruling set. The classical alternative
replaces the dependent chain by independent or sequential accesses at the price of more of them:
pointer jumping (Wyllie), independent-set removal (Anderson-Miller, the RAM form of the Chiang et
al. external-memory reduction) and, in the I/O model, sorting. Instances are uniform random single
cycles with weights 1..=15, which removes all locality: the worst case for the chase, free for the
oblivious methods, so the comparison is tilted towards sorting.

## Exactness (PASS)

All methods (chase-K for K in 1, 2, 4, 16, 64, 256; wyllie; isr with base cases 1, 2, 16, 256)
produce the identical `off` on every single cycle with m <= 7 and every head (the 1 + 1 + 2 + 6 +
24 + 120 + 720 cycles, all checked against the (m-1)! count), and on random cycles of 8 to 116,600
rows. Every timed batch was checked against the serial chase after the clock stopped; 0 mismatches.
`sort-floor` is checked as a sort (keys 0..m in order, each payload's successor equal to its key).

## Timings (diagnostic; ns per element, median thread CPU, one pinned thread)

Machine: 4-vCPU Intel Xeon at 2.10 GHz (2 MiB L2 per core, 260 MiB shared L3), rustc 1.99.1.
Seven rounds per cell, methods rotated each round; a cell is VALID at thread-CPU max/min <= 1.25,
otherwise retried once (`data/retry.tsv`). VOID cells remain marked.

| m | chase-1 | chase-4-full | chase-16-full | chase-64-full | chase-256-full | wyllie | isr | sort-floor |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 16,384 | 5.01 | 3.81 VOID | 3.57 | 3.56 | 3.55 | 31.22 | 64.08 | 6.91 |
| 65,536 | 6.90 | 4.23 | 4.99 | 4.26 VOID | 4.16 VOID | 37.87 | 70.39 | 11.20 |
| **116,600** | 7.79 | **5.03 VOID** | 5.64 VOID | 4.55 VOID | 4.35 VOID | 44.26 | 75.21 | **12.19** |
| 262,144 | 29.85 | 24.06 | 10.96 | 10.86 VOID | 8.75 | 107.47 VOID | 87.62 | 15.55 |
| 1,048,576 | 64.83 | 28.05 | 17.80 | 17.66 | 16.17 | 231.93 | 110.53 | 78.42 |
| 4,194,304 | 152.51 VOID | 101.66 | 41.71 | 25.74 VOID | 25.18 VOID | 574.52 | 136.75 | 94.28 |
| 16,777,216 | 184.23 | 100.35 | 95.79 | 40.93 | 38.13 | 679.04 | 252.90 | 126.79 |

116,600 is Open's mean retained visits per held-out Wikidata block (13,525,480 over 116); its 8-byte
records take 0.93 MB, inside this VM's L2. `pieces` columns (no stitching) are in `data/summary.txt`.

## Verdict under the frozen rule

**Formally VOID at the decision cell.** The rule compares `S*` (best of wyllie, isr, sort-floor)
with `T4` (chase-4-full) at m = 116,600. `S*` is sort-floor, 12.19 ns, VALID; `T4` is 5.03 ns but
VOID after its one retry (thread-CPU spread 2.256; every chase cell at that size was VOID on both
attempts on this shared VM). The frozen rule is not relaxed.

**Observation outside the verdict.** The direction does not depend on the noise: across both
attempts, all 14 chase-4-full samples at m = 116,600 lie in 4.32–9.74 ns and all 14 sort-floor
samples in 11.27–14.52 ns, so every chase sample is faster than every sample of a single sort.
Even the serial chase (7.62–11.45) overlaps the single sort. The only real non-chasing O(m) list
ranker, isr, took 69–77 ns, 14x chase-4, and never fell below chase-4 at any size up to 2^24.
Wyllie never did either.

## What this settles, and in what model

- **In cache, the sort is not a cheaper gather.** At Open's block size the whole map is
  cache-resident, so in the I/O model the chase already costs a scan's worth of block transfers,
  the same as one sort; the external-memory advantage of sorting does not exist there. What the
  chase pays is latency, and four interleaved lanes hide enough of it that one radix sort of the
  same records, which is only a floor for any sort-based ranking (each round of the external
  algorithms sorts several times), costs 2.4x the median chase.
- **The order changes only out of the inner cache, and only against too few lanes.** The single
  sort first beats chase-4 at 262,144 rows (2.1 MB, just past this VM's L2), but chase-256 is faster
  than it there (8.75 against 15.55) and at every larger size. No complete non-chasing ranker beat
  chase-4 anywhere.
- **So the binding quantity on an Open-sized map is loads in flight, not total work.** At L3-resident
  sizes this generic kernel gains 2.75x (262,144) to 4.0x (2^22) from K = 4 to K = 256. That is lead
  0's escape 3 measured on a locality-free map, not on Open's real maps, and without emission.
  The earlier real-map attempt at more anchors
  ([absorbing-multi-anchor-walk](../../deltas/2026-12-02-absorbing-multi-anchor-walk.md)) found that
  raising anchors cuts straggler steps but meets slab, tail-writeback and arena walls once output
  bytes are emitted; this result does not contradict it. It locates the residual: the walk is
  latency-bound and lane-limited, and sorting cannot substitute for overlap.

## Scope and limits

- One VM, not the i9-10900K (256 KiB L2, 20 MiB L3 shared by ten cores); there Open's 0.93 MB map
  is L3-resident, the regime of the 262,144 row here, where the relative gains of more lanes were
  largest. That is a reason to measure, not a measurement.
- The kernels place offsets; they do not emit word bytes, so output traffic is excluded for every
  method alike.
- chase-K is a generic safe-Rust loop, not Open's unrolled kernel; its overhead counts against the
  chase. Uniform random cycles remove the locality real maps have, also against the chase. Both
  biases favour sorting, so the observation's direction holds a fortiori on real maps; the
  magnitude of the lane gain does not transfer.
- Thread CPU came from `/proc/thread-self/schedstat`, which advances in ticks on this kernel; samples
  were batched to at least 2^24 elements (amendment 1). The VOIDs are real run-to-run spread on a
  shared VM, not tick quantisation (a 116,600-row sample spans about 20 ticks).

## Next question (not opened here)

Lane count on Open's actual retained maps at the i9's L3-resident sizes, with emission charged,
belongs to `decoder-composition` and its existing multi-anchor record, not to this programme. A
nanosecond thread clock (`CLOCK_THREAD_CPUTIME_ID`) would let this same frozen comparison return a
VALID cell; it would be a new registered attempt, not a rescue of this one.
