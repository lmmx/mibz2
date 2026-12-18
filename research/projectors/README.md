# Projectors: questions asked of any recorded access log

*Research crate, part of claim `cache-distillate`. No dependency on mibz2: it reads only the
`dstl 1` log format, documented in [FORMAT.md](FORMAT.md), and can be moved to its own repository.*

After CFAR ([Iyer, Argyraki and Candea, OSDI 2024](https://usenix.org/system/files/osdi24-iyer.pdf)):
a *distillate* records how code accesses memory, and each *projector* answers one question about
any distillate while knowing nothing about the code. CFAR's projectors count hits and misses.
These add what a decoder that keeps many loads in flight needs: each access names the earlier
load its address depended on, so a projector can report **work** (total traffic) and **span**
(the longest chain of dependent loads) as well as a count of misses.

```sh
cargo build --release
./target/release/projectors text LOG [N]          # header and first N records
./target/release/projectors footprint LOG [--only STAGE[,STAGE]]   # step 2
./target/release/projectors cache [OPTS] LOG...   # step 3
./target/release/projectors latency [OPTS] LOG... # step 4
./target/release/projectors compute [OPTS] LOG... # per-stage instruction counts + issue-rate vs memory bounds
```

## Footprint (machine-independent)

[`src/footprint.rs`](src/footprint.rs). Per stage and in all: records, loads, stores, bytes, line
accesses, **working set** (distinct 64-byte lines and 4 KiB pages; by region too) and **reuse
distance**, the number of distinct other lines touched since a line was last used (Mattson's LRU
stack distance, computed exactly with a Fenwick tree). A fully associative LRU cache of `C`
lines misses exactly the accesses at distance `C` or more, so the report's `miss@32KiB`,
`miss@256KiB`, `miss@2MiB` and `miss@20MiB` columns are the miss ratios of such caches of those
sizes, first touches included (32 KiB to 20 MiB, with 350 KiB for the per-worker budgets some
designs assume). No machine enters: sizes are only where the curve is read.

## Cache

[`src/cache.rs`](src/cache.rs). Replays logs through set-associative caches: private L1d and L2
per core, a shared last level, true LRU, write-back and write-allocate, optionally inclusive.
Several logs run on several cores at once, one record each in turn, sharing the last level; a
core given more than one log runs them one after another in one address space. Virtual pages are
mapped to pseudo-random physical frames before L2 and L3 index them (`--virtual` turns this off).
An optional stream prefetcher (`--prefetch stream`) fetches the next four lines of a page after
an ascending L2 miss. Machines: `i9` (the i9-10900K: 32 KiB 8-way L1d, 256 KiB 4-way L2, 20 MiB
16-way inclusive L3), `vm` (the research VM's Xeon, latencies measured on it by
`research/distillate`'s probe) and `cg` (Cachegrind's two levels, for validation). The last
level is true LRU by default; `--l3 dip` gives it dynamic insertion (LRU and bimodal leader sets,
set duelling) and `--non-inclusive` turns off back-invalidation, both as sensitivity checks.

## Latency

[`src/latency.rs`](src/latency.rs). From the cache projector's level for every record:
- **work**: the loads, and how many each level served;
- **span**: the longest chain of address-dependent loads, in loads and in cycles at each load's
  level's latency;
- **estimated time**: a replay in program order with a load buffer (in-order retirement), a store
  buffer, a limit on L1 misses in flight (fill buffers, 12 on the i9) and issue rates of two
  loads and one store a cycle.

Instructions that are not memory accesses are not in a log, so the estimate is the memory
system's time, a floor for compute-bound code. **Load-dependent latency:** `--l3-ns K:NS,...` and `--dram-ns K:NS,...` give
the last level's and memory's latency as curves against busy cores, interpolated linearly at
`--busy` (default: the run's `--cores`) and converted at `--ghz`. The i9's measured curve is in
[research/distillate/results/i9-l3-curve.tsv](../distillate/results/i9-l3-curve.tsv). **Resolution: 8.5%.** Estimates that differ by
less are not ranked: branch alignment alone moved unchanged mibz2 code by that much.

## Calibrations (claim `model-calibration`)

[`src/calibrate.rs`](src/calibrate.rs). Three corrections from the i9 run, each behind an option
so that every earlier figure stays reproducible
([research/explorations/model-calibration/](../explorations/model-calibration/RULE.md) has the
frozen rule, the fits and the scores):

- `--l3-queue L0:S` (`latency`): the last level's latency against the **requests in flight at
  it**, from all cores, by exact mean-value analysis of a closed network (one delay `L0` ns, one
  queueing server of `S` ns a request), fitted to the i9 probe's curve (`default`: `10.89:0.309`).
  Its ratio to one chain alone multiplies the machine's L3 latency. Each core's requests in flight
  are `K × n3 × L / T` by Little's law (`n3` its records served by L3 or DRAM, `T` the larger of
  its replayed time and its instructions at `--queue-ipc F`, from `meta instructions` or
  `--queue-insns-per-rec F`; `K` is `--queue-scale`, the hardware's L3 references per such
  record), iterated to a fixed point. The header reports the requests in flight and the ratio.
- `--dram-exposed F`: a DRAM-served access costs `L3 + F × (DRAM − L3)` cycles (default 1, the
  old price).
- `--computed STAGE=IPB:IPC` (`latency`): the stage leaves the replay and costs `bytes × IPB / IPC`
  cycles in sequence, `bytes` the distinct 64-byte lines it touches; reported as a `computed`
  line and included in `estimate`.

## Compute

[`src/compute.rs`](src/compute.rs). Adds a generic per-stage instruction-count and issue-rate
model on top of the cache and latency projectors, so ideas that cut computation rather than misses
can be screened with zero mibz2 imports. Instruction counts are read from `meta instructions` /
`meta stage_insns` headers (when recorded by Lackey or Cachegrind) or supplied/overridden via
`--stage-insns STAGE=COUNT`, `--insns-per-rec [STAGE=]F`, and `--scale-insns STAGE=N/D`.
For each stage it reports `t_issue_us` (`insns / (ipc × ghz)`), `t_port_us` (AGU load/store port
floor), `t_mem_us` (memory replay bound), `t_max_us = max(t_issue_us, t_mem_us)`, and the
dominant bound (`compute`, `mem`, or `port`). At the whole-log level it reports:
- `t_whole_max_us = max(total_issue, total_mem)` (optimistic full overlap),
- `t_phase_sum_us`: groups stages whose active record intervals overlap by >50% of the shorter
  stage into concurrent phases and sums `max(phase_issue, phase_mem)` across disjoint sequential
  phases (capturing e.g. memory-bound chase followed by compute-bound spelling without double-counting
  interleaved stages),
- `t_upper_us = total_issue + total_mem` (zero-overlap ceiling).

**Validation:**
1. *Instruction count vs Cachegrind `Ir`:* on the single-block whole-worker trace (`block85.bz2`),
   Cachegrind `Ir` (`23,705,049`) matches Lackey's `I` (`23,707,293`) to **+0.0095%**.
2. *Timing vs Step 4 VM measurements (`research/distillate/results/walktime-vm.tsv`, 233 Open blocks):*
   step 4's uniform 4.0-IPC whole-log `max(t_mem, t_ins)` under-predicted the VM walk by 1.300×
   (mean 275.7 µs predicted vs 354.6 µs measured; block 85: 242.0 vs 310.6 µs). Separating
   memory-bound chase from compute-bound spelling via `t_phase_sum_us` at 4.0 IPC yields a 233-block
   mean `measured / predicted = 1.028` (range 0.85–1.26, zero fitted parameters); on block 85 at
   3.0 IPC, `t_phase_sum_us = 326.7 µs` vs `310.6 µs` measured (`0.951×`).

## What-if transforms

All transforms operate strictly on `dstl 1` records, stages, regions and cache geometry; the crate remains free of mibz2 imports.

- `--scale REGION=N/D` (repeatable): asks what happens if a region's elements were `N/D` their size (`base + offset × N/D`, size scaled the same way). E.g. `--scale links=1/2` is 16-bit instead of 32-bit links.
- `--only STAGE[,STAGE]` / `--drop-stage STAGE[,STAGE]`: keep or drop listed stages' records, remapping dependences.
- `--drop-region REGION[,REGION]`: remove accesses falling inside listed region(s), remapping dependences.
- `--ring [STAGES:]REGION=BYTES` (repeatable): fold addresses in `REGION` modulo `BYTES` (optionally restricted to listed stages), modelling a bounded streaming ring buffer.
- `--thin-stores STAGE=N/D` / `--thin-stage STAGE=N/D` (repeatable): keep `N` of every `D` stores or records in `STAGE`.
- `--bin-stage STAGE=WINDOW` (repeatable): sort records in `STAGE` by 64-byte cache line within each `WINDOW`-record chunk, modelling radix-bucketed / cache-tiled batching.
- `--bypass-cache REGION[,REGION]`: stores into `REGION` bypass L1/L2/L3 (non-temporal write-combining stores).
- `--stagger`: offset each core's starting record evenly across the log (`c × len / cores`), de-correlating phases across cores.
- `--shared-region REGION[,REGION]` with `--share-group G`: map `REGION` to shared physical frames across groups of `G` cores (default 2; `0` = all cores).
- `--rotate-region REGION=W`: rotate `REGION` across `W` distinct physical slots across consecutive blocks/passes on a core (modelling multi-buffer ready windows vs immediate LIFO reuse).
- `--partition-l3`: partition L3 sets evenly across physical cores.
- `--smt N`: map `N` logical threads onto each physical core's private L1 and L2.
- `--interleave Q`: interleave multiple logs assigned to one logical core in chunks of `Q` records.
- `--l3-latency CYCLES`: override the machine model's L3 load-to-use latency for provisional L3-contention sensitivity sweeps.
- `--ipc F` / `--stage-ipc STAGE=F` / `--stage-insns STAGE=COUNT` / `--insns-per-rec [STAGE=]F` / `--scale-insns STAGE=N/D`: compute projector parameters and what-if instruction-count transforms.

## Known limits

- **A spilled line's price is calibrated, its exposure is not general.** On the i9 the spill count
  is right (0.98–1.25× the LRU count) and nearly free in cycles, because the prefetchers fetch
  it ahead of demand. `--dram-exposed 0.131`, fitted on measurement 1, prices it
  (research/explorations/model-calibration). `--prefetch stream` charges three to five times
  measurement 1 and is not a calibration. F is fitted on Open kernels at 6 and 7 workers only.
- **How much of a loaded L3 latency a kernel waits on is not modelled.** `--l3-queue` gives the
  loaded latency from the requests in flight, but the replay charges it through twelve fill
  buffers and in-order retirement. That over-prices Open's walk at ten workers by 61% while the
  lazy kernel needs at least half the charge: no L3 axis holds both
  (model-calibration's verdict). The demand unit (`--queue-scale`) is also open: the probe
  loaders' own `llc_ref` was not measured.
- **Settlement is a computed stage when asked** (`--computed settle=0.8803:3.305`, 48.9 µs a
  full block at 4.9 GHz). Without it the latency projector misses that fixed cost per block.
- **True LRU spills cleanly past capacity**; real last levels' replacement is adaptive and not
  public. On the i9 it was close enough for Open's spill counts.
- **Logs from Valgrind's Lackey carry no dependences**, so their span is not measured and their
  time is the memory-level-parallelism bound only.

Validation of the cache and latency projectors is recorded in
[research/distillate/README.md](../distillate/README.md), where the logs come from.
