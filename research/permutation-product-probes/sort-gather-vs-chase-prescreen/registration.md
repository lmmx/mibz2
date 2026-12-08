# Pre-data registration: gathering by sorting against chasing, on a cache-resident Open-sized map

- **Investigation:** `permutation-product-discovery--sort-gather-vs-chase-prescreen`
- **Mechanism:** `sort-based-list-ranking`
- **Base `origin/master`:** `cc5ce8cb6ba3d20d3589cfd781cea29744b35912`
- **Scope:** standalone `#![forbid(unsafe_code)]` probe under this directory. No edit to `src/`,
  root `Cargo.*`, `bench/`, the workstation queue or `frontier/atlas/catalog.json`. Measurements are
  a diagnostic on the cloud VM that runs it. They are not i9-10900K evidence, not a decoder price
  and not an adoption claim.

## 1. Question

Lead 0 of `docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md`
asks for the computational barrier stated precisely, with a paper pre-screen before anything is
built. `walk-free-decoding-and-prior-formulation.md` (same directory) names the classical alternative
to the walk: "gathering by sorting: external-memory list ranking costs about a sort's worth of block
transfers, not one random read per element", and says whether that price holds "against an
L3-resident block and the four-lane walk, is a question the goal-specification work should
settle, not assume". The 20 November audit (`docs/journal/2026-11-20-carbon-depth-audit.md`) priced
Chiang list ranking at an asserted 4 x (16 B + 12 ops) per element, a model estimate, not a
measurement.

The question here is narrow. Placing every retained row's word at its byte offset in the output is
list ranking with weights (the weighted prefix sum along the successor list). Open solves it by
chasing: a dependent load per visit, with sixteen free anchors and four lanes acting as a sparse
ruling set. Every non-chasing method replaces the dependent chain with independent or sequential
accesses at the price of more of them. **On a successor map of Open's per-block size that fits in
cache, does any non-chasing list-ranking method take less time than the anchored multi-lane chase,
and at what map size, if any, does the order change?**

## 2. Exact contract

Input: a successor map `succ: [0, m) -> [0, m)` forming one cycle, a weight `len[v] >= 1` (the
word length a retained row emits, `u32`), and a head `h`. Output: `off[v]`, the byte offset of
`v`'s word when the cycle is read from `h`, that is `off[h] = 0` and
`off[succ[v]] = off[v] + len[v]` for every `v` except the predecessor of `h`. Every method must
produce the identical `off` array, checked against the serial chase on every measured instance.

Methods (all exact, all safe Rust):
- **chase-1:** the serial walk.
- **chase-K, K in {4, 16, 64, 256}:** sparse ruling set with K rulers (the head plus K-1 rows at
  evenly spaced indices, free as Open's sampled anchors are). Phase 1 walks the K segments
  interleaved, one step per lane per round, writing segment-local offsets and the segment each row
  belongs to; phase 2 chains the K rulers serially; phase 3 adds each segment's base in one
  sequential pass. `pieces` timing stops after phase 1 (Open keeps output in pieces); `full`
  includes phases 2 and 3.
- **wyllie:** pointer jumping. Every round is one pass of independent gathers over all m rows;
  ceil(log2 m) rounds; O(m log m) work, no dependent chain longer than one load.
- **isr:** randomised independent-set removal (the RAM form of the Anderson-Miller and Chiang et
  al. reduction). Each round flips one coin per live row and splices out every live row whose coin
  is 1 and whose predecessor's coin is 0 (never the head), folding its weight into its predecessor;
  live rows are compacted by a sequential pass; reinsertion runs in reverse round order. Expected
  O(m) work in O(log m) rounds, all accesses independent within a round.
- **sort-floor:** one LSD radix sort of the m records `(succ[v], v)` by key (11-bit digits, so two
  passes for m <= 2^22 and three above). This is not a list-ranking method. It is a floor for the
  sort-based family: in the I/O model every method that replaces random access by sorting must at
  least permute the m records once (Aggarwal and Vitter's permuting bound), and the external
  list-ranking algorithms sort several times per round.

Instances: uniform random single cycles (Sattolo's algorithm, fixed seeds) with `len` drawn
uniformly from 1..=15. A uniform random cycle has no locality at all, which is the worst case for
the chase and costs the oblivious methods nothing extra, so it favours sorting: a STOP on it holds a
fortiori on Open's real maps, while a PASS would need confirmation on real maps.

Sizes: m in {2^14, 2^16, 116,600, 2^18, 2^20, 2^22, 2^24}. 116,600 is Open's mean visit count per
held-out Wikidata block (13,525,480 visits over 116 blocks,
`research/composition-probes/open-selective-contraction/RESULTS.md`); with an 8-byte record
(successor plus length) that map is 0.93 MB.

## 3. Measurement and validity

One pinned thread (`taskset -c 0` if available), thread CPU time from `/proc/thread-self/schedstat`
and wall time both recorded, inputs built outside the clock, output buffers allocated and touched
outside the clock. Seven interleaved rounds per (method, size), rotating the method order each
round; report the median and min/max of ns per element. A (method, size) cell is VALID if its
max/min thread-CPU ratio is at most 1.25; otherwise one retry, and a second failure leaves it VOID
and visible. Every timed run's `off` is compared against chase-1's; a mismatch voids the whole run.

## 4. Decision rule (frozen before data)

Let `T4` be the median of chase-4 `full` and `S*` the smallest median among wyllie, isr and
sort-floor, both at m = 116,600.

- **STOP (scoped)** for gathering by sorting or independent gathers on Open-sized cache-resident
  maps, on this VM, if `S* >= T4`. The receipt states the ratio and the size, if any, at which
  isr or sort-floor first falls below chase-4 (the regime in which the question could return).
- **PASS (diagnostic)** if `S* < T4`: the next step is a frozen comparison on Open's real retained
  maps and then an i9 registration, never an adoption claim from this VM.
- Also reported, outside the verdict: the best K and its gain over K = 4 at each size (lead 0's
  escape 3, more loads in flight per core), and the bytes each method reads and writes per element.

Budget: at most 30 minutes of CPU on this VM for all measurement, one implementation, no queue or
workstation use.

## 5. Amendments (before any recorded data)

1. **Batched samples.** A smoke run at m = 116,600 (discarded, not recorded as data) showed
   `/proc/thread-self/schedstat` advancing in scheduler ticks on this VM (about 4 ms), so a single
   sub-millisecond call reads as 0 or one tick. Each timed sample therefore runs the method
   `reps = max(1, 2^24 / m)` times back to back on the same input and reports time over the batch;
   ns per element is time / (reps x m). Exactness is checked after the batch. Repeated runs on one
   input keep the map cache-resident, which is the regime the question names (Open walks records
   its construction has just written). Everything else in §3 and the decision rule in §4 is
   unchanged.
2. **Kernel quality.** chase-K here is one generic safe-Rust loop with a live-lane list, not
   Open's unrolled four-lane kernel. Any overhead it carries counts against the chase, the same
   direction as the instance choice: it cannot turn a sort-favouring PASS into a STOP.
