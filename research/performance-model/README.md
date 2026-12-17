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
| Scanner time under unpinned 20T placement, per release | Whether 20T can turn scanner-bound when the workers get faster |
