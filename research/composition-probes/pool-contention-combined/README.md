# Combined contention competitors: does capacity eviction plus output-stream prefetch loss reproduce the default's DRAM stall?

Investigation `decoder-composition--pool-contention-combined` (lead 0; frozen follow-up to
`decoder-composition--pool-contention-competitor`, [#2888](https://github.com/lmmx/mibz2/pull/2888),
whose readback `../pool-contention-competitor/readback.md` returned `VALID, UNREPRODUCED`).
Registered 9 December 2026, **before any timing**. Diagnostic only: no production path, adoption
or release gate changes.

## Question

`pool-contention-competitor` (receipt
`receipts/bench-pool-contention-competitor/20261208T142325Z-199156f1e366`, VALID, UNREPRODUCED)
measured the default window's excess invert DRAM stall over window 9 at
`E = +406.6M [+387.1, +426.0]` cycles (`+82.9 [+78.9, +86.8]` core-ms at 4.905 GHz), with two
simultaneous walk signatures: demand L3 misses rose `7.12x` (`128.0` vs `18.3 KB/block`) and L2
prefetch requests fell to `0.788x` (`PREFETCH-LOST`). No single aggressor class at the default's
own excess rate reached half of `E`:

- `+cap` (12 MiB reused at 12.0 GB/s): `+32.1` core-ms (39% of `E`), `PARTIAL`, `NOT-RESIDENT`
  (`46.4%` own LLC misses because 12 MiB overflowed the 20 MiB L3 beside window 9's ~10–12 MiB
  working set), demand L3 misses `73.3 KB/block` (`3.96x`), prefetches `0.905x`;
- `+read` (cold read stream at 9.3 GB/s): `+11.6` core-ms (14%), `PARTIAL`, demand L3 misses
  `27.6 KB/block` (`1.52x`), prefetches `0.853x` (`PREFETCH-LOST`);
- `+write` (write-allocate output stream at 8.7 GB/s): `+34.0` core-ms (41%), `PARTIAL`, demand
  L3 misses `29.6 KB/block` (`1.63x`), prefetches `0.751x` (`PREFETCH-LOST`).

The readback named two combined doses to test on the same pin (`5ba9b1e5`) and part passes
(`H1`–`H3`):

1. **`+read+write`** — the frozen next test required by `#2888`'s `UNREPRODUCED` rule: cold reads
   (`9.3 GB/s`) plus write-allocate output stream (`8.7 GB/s`) together at window 9.
2. **`+cap6+write`** — the post-hoc dual-signature test: capacity eviction (sized to stay
   resident in L3, matching the ~6.6 MiB extra reused working set of 3.4 extra active decoders:
   `3.4 × ~0.5 MiB` tables + `3.4 × ~0.9 MiB` active buffers + `1.8 MiB` waiting blocks) plus
   the write-allocate output stream (`8.7 GB/s`).
3. **`+cap6`** alone — the matched resident-capacity baseline, isolating the 6 MiB capacity set
   without `+write` so both its residency (`<= 10%` own LLC misses) and `+write`'s marginal
   effect on top of it are measured in the same paired run.

**Does combining eviction and prefetch-loss pressure (`+cap6+write`) or combining the two
streaming classes (`+read+write`) at window 9 reproduce at least 70% of the default window's
invert DRAM stall (`E`) and both of its walk signatures (`demand L3 miss rise` and `L2 prefetch
loss`)?**

## Arms

All five arms run the whole-block pool at nine workers in the exact `pool-thread-counters` /
`pool-contention-competitor` faithful lending cell (construction and codes/order supplied,
MTF/RLE2 real without the per-byte count, lent delivery folding every byte, ten requested
threads, scratch copy skipped), built against the decoder library extracted via `git archive`
from `5ba9b1e5e4313f9ad10749f0871fe62abec3edc3` (Test and Miri green).

Each aggressor component uses **2 dedicated threads** named `aggr-{class}-{k}` (`k in 0..2`).
This keeps active threads within the i9-10900K's 10 physical cores (at window 9, ~3.7 active
decoders + at most 4 aggressor threads ≈ 7.7 active threads, preventing SMT L2 pollution) and
lets `H2` measure `cap`'s own LLC miss share (`aggr-cap-*`) separately from `write`'s stream
(`aggr-write-*`).

| arm | window | aggressor components (active only during the timed decode) | total footprint / rate |
|---|---|---|---|
| `PW9Ca0nL` (**base**) | 9 | none | 0 |
| `PW9Ca0nL+cap6` | 9 | `cap`: 2 threads × 3 MiB @ 6.0 GB/s/thread (Lemire fast-range uniform random 64-byte line reads over 49,152 lines/thread) | 6 MiB reused (30% of L3), 12.0 GB/s |
| `PW9Ca0nL+read+write` | 9 | `read`: 2 threads × 256 MiB @ 4.65 GB/s/thread + `write`: 2 threads × 256 MiB @ 4.35 GB/s/thread | 9.3 GB/s cold reads + 8.7 GB/s write-allocate (4 threads) |
| `PW9Ca0nL+cap6+write` | 9 | `cap`: 2 threads × 3 MiB @ 6.0 GB/s/thread + `write`: 2 threads × 256 MiB @ 4.35 GB/s/thread | 6 MiB reused (12.0 GB/s) + 8.7 GB/s write-allocate (4 threads) |
| `PCa0nL` (**reference**) | 36 (default) | none | 0 |

Each aggressor first-touches every page of its buffer before the barrier outside the clock,
paces in 64 KiB steps (`1024` lines), is counted in part `other`, and is stopped and joined
before counts are flushed. The child is `#![forbid(unsafe_code)]`, with no non-temporal stores.

## Passes

Identical to `pool-contention-competitor`: `H1` (cycles, instructions, `STALLS_TOTAL`,
`STALLS_L2_MISS`, `STALLS_L3_MISS`), `H2` (`LONGEST_LAT_CACHE.MISS`,
`OFFCORE_REQUESTS.ALL_DATA_RD`, `.DEMAND_RFO`), `H3` (`L2_LINES_OUT.NON_SILENT`,
`L2_RQSTS.PF_MISS`, `OFFCORE_REQUESTS.L3_MISS_DEMAND_DATA_RD`); 15 cells per round, plus
idle-corrected system-wide IMC reads and writes around the timed decode in every cell.

## Frozen contract

i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`, clean checkout at
the ready pin; Wikidata x4 against libbzip2; a fresh process per child. 12 complete paired
rounds of the 15 cells, cell order from `random.Random(20261219 + round)`, per-child timeout
180 s. One attempt; measurement cap 5,400 s (`expect=30m`; `#2888` took 11 minutes for the same
180 children).

## Frozen decision rule (`physical.py score`)

**VOID** as `pool-contention-competitor`, plus per-component checks: every aggressor arm must
record exactly its expected `aggr-{class}-{k}` threads and its exact component list
`(class, threads, bytes_per_thread, rate_bps)`; non-aggressor arms must record `aggressor: null`
and zero `aggr-*` threads.

**UNMEASURED** if `H1`'s summed running time across counted cells is under 99.5% of enabled time.
`H2` or `H3` below 99.5% leaves the mechanism readings unmeasured, not the primary verdict.

**The default's excess** `E`: paired (by round) 95% t-interval of workers' summed invert
`STALLS_L3_MISS` cycles (`H1`), `PCa0nL` minus `PW9Ca0nL`. Unless wholly above zero, outcome is
**GAP-NOT-REPRODUCED** and no aggressor arm is scored.

**Each aggressor arm `X`** (`cap6`, `read+write`, `cap6+write`), paired by round against
`PW9Ca0nL` on the same quantity:

- **REPRODUCES** if its paired 95% t-interval lies wholly above zero and its mean difference is
  at least **70% of `E`** (`REPRODUCES = 0.70`, well above `#2888`'s single-class maximum of 41%);
- **PARTIAL** if wholly above zero and under 70% of `E`;
- **NO-EFFECT** otherwise.

**Flags**, any of which keeps an arm from being named clean:

- **DOSE-SHORT**: the slowest thread across any component in the arm has median realised rate
  under 90% of its paced rate (`0.90`).
- **CONCURRENCY-SHIFTED**: median mean active decoders (`H1`) more than 10% from `PW9Ca0nL`'s.
- **L2-POLLUTED**: the walk's invert L2 non-silent evictions (`H3`) or offcore all-data reads
  (`H2`) per block more than 5% from `PW9Ca0nL`'s (paired ratio median).
- **CAP-NOT-RESIDENT** (arms containing `cap`): `aggr-cap-*`'s own LLC misses (`H2`) above 10%
  of `cap`'s touched line bytes (`RESIDENT = 0.10`). Even when flagged, the exact `cap` LLC miss
  share is always reported as dose.

**Dual-signature check (`H3`, reported per arm and for the default):**

- **DEMAND-MISS-MATCH**: invert demand L3 misses per block reach at least 50% of the default's
  excess (`base + 0.50 * (default - base)`) with paired ratio 95% CI wholly above 1.
- **PREFETCH-LOST**: invert L2 prefetch requests per block paired ratio `<= 0.90` with upper CI
  `< 1.0`.
- **BOTH-SIGNATURES**: both `DEMAND-MISS-MATCH` and `PREFETCH-LOST` hold.

**Direct paired contrasts (reported in `score.json` and `outcome.txt`):**

- `cap6+write` vs `read+write`: paired 95% t-interval on invert DRAM stall (cycles) and paired
  ratio CIs on demand L3 misses and L2 prefetch requests.
- `cap6+write` vs `cap6`: marginal invert DRAM stall added by `+write` on top of resident `+cap6`.

**Answer:** `COMBINED-COMPETITOR: <NAME>` (`CAP6+WRITE`, `READ+WRITE`, or `CAP6`) if exactly
one unflagged arm `REPRODUCES`; if several do, the largest share is named first with the others
listed; `COMBINED-COMPETITOR-FLAGGED: ...` if only flagged arms reproduce; `UNREPRODUCED` if
none reaches 70% of `E`.

**What the readback must name** (owner, 8 December 09:37Z):

- **The operation:** whether the default's `+82.9` core-ms invert DRAM stall requires both
  capacity eviction and stream-driven prefetch loss (`CAP6+WRITE`), streaming bandwidth/prefetch
  loss alone (`READ+WRITE`), resident capacity alone (`CAP6`), or an uninjected factor
  (`UNREPRODUCED`).
- **Its cost:** share of `E` in core-ms (milliseconds of the 16 moved: `0`, diagnostic), plus
  whether `cap6` stayed resident (`<= 10%` own LLC misses) alone and alongside `write`.
- **Next paired test:** if `CAP6+WRITE` (or `CAP6`) reproduces with `DEMAND-MISS-MATCH`, the
  remedy target is confirmed as L3 working-set size / walk demand-miss reduction (the
  representation-under-contention test with a smaller reused set at the default's concurrency,
  plus reducing recycled output L3 residency pressure); if `READ+WRITE` dominates without
  capacity, the remedy target shifts to streaming write-back / non-temporal or direct-placement
  traffic suppression rather than table size; if `UNREPRODUCED`, test the fully real pool cell
  where tables are built in cache rather than borrowed from cold oracle stores.

## What is not claimed

Aggressor threads are controlled analogues, not the extra decoders themselves. The test runs in
the construction-oracle cell (`5ba9b1e5`), whose borrowed stores may be more sensitive to stream
pressure than the fully real pool. Carry-over to the fully real pool requires a paired run there.

## Running it

Workstation: `just submit bench-pool-contention-combined` at the ready pin.
Local smoke (VM, no PMU: software pass, 3 rounds, 8 threads):
`python3 research/composition-probes/pool-contention-combined/physical.py run DIR --smoke`.
Tests: `pytest research/composition-probes/pool-contention-combined/test_physical.py` and
`cargo test --manifest-path research/composition-probes/pool-contention-combined/Cargo.toml --locked`.
