# A performance model of the streaming reader, reconstructed from six releases

*Claim `performance-model`. The owner asked for this on 17 December 2026, after the proposal in
[docs/journal/2026-12-17-performance-model-proposal.md](../../docs/journal/2026-12-17-performance-model-proposal.md).
Diagnostic only: there are no `src/` changes and no i9 runs.*

The model takes counts from a block, the machine's parameters and measured prices. From them it
says, at 1, 4, 8, 10 and 20 threads, whether a release will be faster than its predecessor,
slower, or show no clear change. Each call comes with the reason.

| File | What it is |
|---|---|
| [`INVENTORY.md`](INVENTORY.md) | The measurements already in the repository that supply counts or prices, each with its machine, build and commit |
| [`instrument/`](instrument/) | The counting hooks, applied to each release in a throwaway worktree, never to `src/`, and the driver |
| [`counts/`](counts/) | Per-block counts for 11 tags on the pinned Wikidata file, with output SHA-256 checks and a summary |
| [`inputs/`](inputs/) | Each predecessor's own i9 release-scaling measurements, with the script that extracts them |
| [`model.py`](model.py) | Relations, machine parameters and prices as code; writes `predictions.tsv` |
| [`predictions.tsv`](predictions.tsv) | The 30 calls (six releases × five thread counts), committed before any comparison |
| [`REVISIONS.md`](REVISIONS.md) | Every revision of the model and what prompted it |
| [`compare.py`](compare.py), [`comparison.tsv`](comparison.tsv), [`comparison-summary.txt`](comparison-summary.txt) | The comparison with `releases.tsv`, written and run after the predictions were pushed (`9a2ff28f`) |
| [`forward_idea4.py`](forward_idea4.py), [`forward-idea4.tsv`](forward-idea4.tsv) | The forward prediction for idea 4 of the 17 December list, committed before it is built |

## Result: v1 fails the proposal's stop condition

**It says where, but not how much or why.** v1 uses one set of relations and has no term for any
single release. Its call matches the measured step in 28 of the 30 cells. Of the ten cells that
got faster, it puts nine at the right thread counts. The tenth is 0.5.10 at one thread, which is
probably a clock mode. But the stop condition asks whether the model *accounts for* the six. On
that it fails, for three reasons:

1. **Its cache term names the wrong counter.** The proposal (§3) says a model is wrong when the
   counter it names does not move, even if the program gets faster. R4, the spill term, says
   0.5.10's diet cut the workers' CPU by 38–48% at 8–20 threads; it fell by 5–9%. For 0.5.1 R4
   says CPU stays flat; it rose by 10% at ten threads and 29% at twenty. Those are the two
   releases that test workers sharing the L3. R4 has capacity and bandwidth but no loads in
   flight, which is the failure §4 warned of.
2. **It cannot size the gains.** None of the ten measured gains falls inside its 95% interval.
   Predicted over measured gain ranges from 0.71 (0.5.28) to 5.5 (0.5.10 at eight threads).
3. **It cannot rank them.** Across the ten gains, the rank correlation of predicted with
   measured is 0.20. §7's bar is ranking and refusal. On a replay, a model that ranks the known
   gains this poorly would turn every footprint idea into a false "faster", so §7 was not run.

**What carries the calls is the plan and the routing, not the physics.** R6 and R7 are counted
from each tag's code. Together they say which kernel runs on how many workers at each thread
count, and so where a change can act at all. That explains every "nothing clear elsewhere" in
§6. Where a price is borrowed from the same kernel measured on the same machine, the size comes
out close: 0.5.26 is 1.09× and 0.5.28 is 0.71×. R1 and R2 (the bound and κ) explain why 0.5.22's
small, real cut does not reach the wall. R5 (chains) gets the direction of 0.5.23 and is 1.5×
too high.

**What it cannot explain:**
- 0.5.10 at one thread, where Open does not run;
- 0.5.23 at twenty threads, where 0.860 was predicted and the measured interval is
  [0.919, 1.038]. The scanner's unpinned SMT placement is the candidate, but v1 has no placement
  term;
- 0.5.1's CPU rise;
- the size of 0.5.10's gain.

Each of these is listed below with the measurement that would settle it. Nothing in v1 was changed
after the comparison (REVISIONS.md).

## The relations

A decode on the streaming reader has stations. The scanner Huffman-decodes blocks one after
another, `N` workers invert them, and the reader delivers the output in order. The wall time is
whichever station binds, plus a fixed cost:

**R1 (the roofline).** `wall(T) = c + max(S, W/N, (W + S + O)/cores, Q/BW)`

| Symbol | Meaning |
|---|---|
| `S` | the scanner's CPU |
| `W` | all workers' CPU |
| `O` | the other threads' CPU (reader, caller) |
| `cores` | the physical cores the run may use |
| `Q` | spilled DRAM traffic |
| `c` | startup and tail |

At one thread the whole decode runs on one core, so `wall = c + S + W + O`. This is the
two-station model of [§57](../../docs/journal/2026-11-24-algorithm-level.md) with the
core-capacity and DRAM roofs added.

**R2 (κ).** `κ = ∂wall/∂W`. It is read off whichever bound binds, with no parameter of its own:
- `1/N` when the workers bind;
- `1/cores` when the cores do;
- `0` behind the scanner;
- `1` at one thread.

This is the term the proposal (§3) says must be derived again whenever the bottleneck moves.

**R3 (Amdahl).** A phase whose price changes moves `W` by its count times the change in price.

**R4 (spill).** Each worker touches a footprint `F` per block. When `N·F` exceeds the effective L3
(`0.8 × 20 MiB`), a fraction `φ = max(0, 1 − L3eff/(N·F))` of each block's footprint goes to DRAM
and comes back. That is `2φF` bytes a block. The workers share the bandwidth, so this costs
`W += Q·N/BW`.

**R5 (chains).** A walk of `D` dependent loads of latency `L`, spread over `c` concurrent chains,
takes `D·L/c`. This is the term [§4](../../docs/journal/2026-12-17-performance-model-proposal.md#4-a-worked-example)
says cache capacity alone cannot supply.

**R6 (plan).** The workers `N`, their kernel and the cores at each `T` come from the release's code.
The thread names in its release-scaling run confirm them.

**R7 (routing).** The kernel each block takes comes from the counts.

**R8 (detection).** A predicted ratio `ρ` is called faster or slower only beyond a bar. The bar is
`max(δ_T, 0.03)`, where:
- `δ_T` is the median 95% half-width at that thread count over the releases timed earlier;
- 3% is the layout floor (a build's code layout alone moves a cell by about that much).

Anything inside the bar is called **no clear change**, which includes "too small to call".

**Anchoring.** Each prediction is anchored on the predecessor's own run. `c` is that run's wall
minus its binding bound. `W`, `S` and `O` are its process CPU split by the sampled per-thread CPU.
When the plan family changes (teams → workers in 0.5.1), `c` comes instead from the predecessor's
nearest cell of the new family.

A change enters only through the counts it moves, and every prediction uses the same equations.
There is no term per release: each mechanism in `model.py` is one of R3–R7 applied to that
release's counts.

## Status of every term

| Term | Value | Status | Source |
|---|---|---|---|
| R1–R2 form | stations and roofs | **proved** (a pipeline's throughput is its slowest stage); `c` absorbs fill and drain | §57's two-station fit (`a`, `b`, `c` on the i9, about 0.5.14) |
| R6 plan | per release and `T` | **counted** from `src/parallel.rs` at each tag; confirmed by `observed_threads` | `PLANS` in `model.py` |
| R7 routes | 233 full blocks of 431 | **counted** with the `pm` hooks | `counts/summary.tsv` |
| Retained rows Σm | 26,567,581 | **counted**; equal to `fused-interval-cut`'s independent count | `counts/raw/0.5.22.ocells.tsv.gz` |
| Thick strips | 755,021 | **counted**; equal to the same | same |
| Edges table | 456 KB a block (mean) | **counted** (`table_bytes`) | same |
| Walk chains | 1 (0.5.9/0.5.10); 2 on 232 blocks (0.5.21/0.5.22); 4 on 233 (0.5.23 on) | **counted** at the walk | same |
| SeqRouted at one thread | 233 full blocks to Open, 150 runts to Cells | **counted** on 0.5.28's own `decode` | `counts/raw/0.5.28.sha.txt` |
| RLE1 run codes | 12,029 (53,784 bytes) | **counted** from the output | `counts/summary.tsv` |
| L3 | 20 MiB | **assumed** (spec) | |
| L3 share a worker's data can hold | 0.8 | **assumed** (the repository's 0.7–0.8 heuristics) | |
| DRAM bandwidth | 33.1 GB/s | **measured**, i9 | knee run 20261117T230729Z; i9-bandwidth-budget |
| L3 latency under load | 65 cycles (13.3 ns) | **measured**, i9, about 0.5.4 | 2026-11-17 cache blog; f_eff from T97 |
| Busy lanes of four | 3.15 | **measured**, i9, base 0.5.17 | four-lanes blog |
| Layout floor | 3% | **measured** (CI synthesis 43; VM JCC-32B) | |
| Touched footprint, lazy | 3.13 MB | **measured+counted** (code constants at v0.5.1 plus the output) | |
| Touched footprint, Open 0.5.9 → 0.5.10 | 4,236 → 1,200 KiB, plus the output | **measured** by #692 natively | CHANGELOG 0.5.10 |
| Touched footprint, Open 0.5.25 | 1.352 MiB | **measured** (footprint census, about 0.5.16 code) | 2026-11-26 delta |
| `W`, `S`, `O`, wall of each predecessor | per cell | **measured**, i9, that predecessor's own run | `inputs/baseline.tsv` |
| RLE1's share of a decode | 20.4 ms | **measured on a VM** (2-vCPU Haswell) | 2026-11-26 single-pass-rle1-crc |
| RLE1 stage cut | −45.1% | **measured on CI's EPYC 9V74** | run 46337139805 |

**Machines.** Every price is an i9 price except 0.5.22's two. No i9 RLE1 price existed before
0.5.22, so that estimate mixes a VM price with an EPYC ratio. `price_status` in
`predictions.tsv` says `MIXED MACHINES` on those five rows.

**Allocation is not footprint.** The counting allocator records each kernel's allocation
high-water. It is in `counts/summary.tsv`, for example 4.6 → 3.4 MB for Open from 0.5.9 to
0.5.10, and 8.8 MB for lazy Cells. It is not used as `F`. Allocated buffers are mostly not touched
on every block, and the lazy figure would make the spill stall larger than the workers' whole CPU.
Bytes touched per block is a missing count (see below).

## Counting

`instrument/patch.py` adds a `pm` cargo feature to a worktree of each tag. Its hooks only record
what happens; none changes control flow. They sit at:
- the entries of the leaf kernels (Cells, LazyCells, Segmented);
- the open kernel's construction counts and its walk's choice of chains;
- 0.5.28's router.

`instrument/pm_count.rs.in` decodes the pinned file (SHA-256 `82f65ace…`, 431 blocks, 209,700,196
bytes) block by block with each kernel. It records the route, `n`, records, `m`, strips, bands,
table bytes, chains and RLE1 runs, and the allocation inside `decode_block`. It also runs the
production `decode` and `BzReader::parallel` at 2 and 4 threads.

All 64 outputs (11 tags × 3 kernels and 3 production readers) have SHA-256 `3f075e30…`, the
reference, so the instrumented builds are byte-identical. The counts were taken on a 4-vCPU Xeon
VM. Counts do not depend on the machine, and nothing here is timed.

## Missing measurements

| Missing | What it would settle |
|---|---|
| Bytes touched per block per worker, by kernel and release (not allocated) | R4's `F` without borrowing each release's own scratch figure; whether 0.5.10's gain is spill traffic or something else |
| i9 DRAM bytes per output byte for Open at 6–7 workers, before and after 0.5.10 | Calibrates R4's spill directly |
| An i9 RLE1 stage price before and after 0.5.22 | Removes the VM/EPYC mix |
| The 0.5.10 one-thread cell read within one clock mode | Whether its 0.956 is the decoder or the clock (INVENTORY.md) |
| Scanner time under unpinned 20T placement, per release | Whether 20T can turn scanner-bound when the workers get faster; the 0.5.23 twenty-thread miss |
| Per-thread CPU split (worker busy, wait, scanner, reader) for 0.5.0's 8 and 0.5.1's 10 lazy workers at 10 pinned threads | Where 0.5.1's extra 10% of CPU went: spin or wait with 12 threads on 10 cores, or cache contention beyond R4 |
| LLC misses per output byte and the L3 hit latency for Open at 6 and 7 workers, before and after 0.5.10 (one paired i9 counter run) | Whether R4 fails on its capacity (`phi`) or its price (spilled bytes at bandwidth rather than at latency over loads in flight) |

## Forward test: idea 4, committed before it is built

[Idea 4](../../docs/journal/2026-12-17-neon-moonshots.md) of the 17 December list is the
fanout-1 zero-split pullback with 16-bit edges. Its own census says it cuts 38.7% of Wikidata's
retained rows and 23.8% of bands, with no new strips. [`forward_idea4.py`](forward_idea4.py)
predicts it for the streaming reader on the i9, against v0.5.33 on the pinned file. Both
versions are frozen by this commit:
- **v1** is the failed model, unchanged.
- **v2** changes only R5's price, to the measured saving per removed row (REVISIONS.md).

Each version is given twice: with no cost for the idea's filter, and with the filter at its own
kill threshold, 0.08 ns/B.

| Threads | v1, free filter | v1, filter at kill | v2, free filter | v2, filter at kill |
|--:|--:|--:|--:|--:|
| 1 | 0.720 faster | 0.786 faster | 0.925 faster | 0.991 none |
| 4 | 0.706 faster | 0.776 faster | 0.921 faster | 0.991 none |
| 8 | 0.771 faster | 0.799 faster | 0.930 faster | 0.992 none |
| 10 | 0.765 faster | 0.820 faster | 0.937 faster | 0.993 none |
| 20 | 0.817 faster | 0.860 faster | 0.951 faster | 0.994 none |

**Counters, which are the real test (§3):**

| Counter | v1 | v2 |
|---|--:|--:|
| Walk time saved, a block | 304 µs | 81 µs |
| Worker CPU saved, before the filter's cost | 70.9 ms | 19.0 ms |

Worker CPU is for the pinned file, over its 233 Open blocks.

**What each outcome would mean:**
- **Ten-thread wall below 0.90, with the walk saving 250 µs a block or more.** v1's
  latency-over-lanes price was right and v2's revision was wrong.
- **Walk saving 60–100 µs a block.** v2's price holds.
  - With the wall at 0.93–1.0, the 16-bit table adds nothing beyond the rows.
  - With the wall gain larger than v2's, the extra comes from the 23.8% fewer bands, a term
    neither version has. That is the term to price next.
- **The wall ratio alone settles nothing.** Two of the three outcomes above share a ten-thread
  wall of 0.93–1.0, and the filter's cost can hide a real walk saving. The walk-saving counter
  is what tells them apart.

**A counted caution for whoever builds it.** On the pinned file the mean is 114,024 retained
rows per Open block, and the median is 101,980. The idea's "61.8k after the cut" matches the
median block, not the mean. Under a uniform 38.7% cut, only 143 of the 233 Open blocks fall
under 65,536 kept rows. The other 90 still need 32-bit edges, or a second edge width.

### Readback, 18 December

The swarm's build of idea 4 (#3654, VM prototype) did not reach the idea's census, so neither
prediction was tested. The fanout-1 arms cut retained rows by 15–22%, not 38.7%, and multiplied
strips by 1.6–3.4×. Only 1–3% of blocks fit 16-bit edges. The build's base count, 114,024 rows a
block, matches this model's count exactly. The prototype's walk is not the shipped one, so its
per-row saving cannot score v1 against v2. The idea lost on construction growing with strips, the
term neither version has. Details are in
[the readback delta](../../frontier/deltas/2026-12-18-performance-model-idea4-readback.md).
