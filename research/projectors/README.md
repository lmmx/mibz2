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
system's time, a floor for compute-bound code. **Resolution: 8.5%.** Estimates that differ by
less are not ranked: branch alignment alone moved unchanged mibz2 code by that much.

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

## Known limits

- **The last level's latency is constant.** On the i9, an L3 access costs more as cores are
  added, at unchanged miss counts (research/distillate/README.md, step 5). The projector finds
  only capacity effects of sharing; `--l3-latency` allows bracketing provisional contention bands.
- **True LRU spills cleanly past capacity**; real last levels' replacement is adaptive and not
  public. Spill under sharing is an upper bound.
- **Logs from Valgrind's Lackey carry no dependences**, so their span is not measured and their
  time is the memory-level-parallelism bound only.

Validation of the cache and latency projectors is recorded in
[research/distillate/README.md](../distillate/README.md), where the logs come from.
