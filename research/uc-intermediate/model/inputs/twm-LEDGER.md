# Memory-traffic ledger and avoided-traffic ranking (master after 0.5.38, `a60552acc`)

Investigation: `decoder-composition--ten-worker-memory-traffic`
Baseline pin: `a60552acc7deef25c68515f50932acc87cb3634f` (master after the 0.5.38 release, not the tag: it also has
#4027; below, "`0.5.38`" means this source. Default features including
`front-ranks`, `settled-ranks`, `retained-ranks`, `out-scratch-flat`, `spell-inline-long`, `atlas-elim-bm8`,
`atlas-settle-v6`, `atlas-magic-avx2`, `worker-kernel-stack`).
Toolchain: `rustc 1.99.1`, Valgrind `3.22.0` (`--cache-sim=yes`).
Corpus: pinned `wikidata.bz2` (11,854,933 B, SHA-256 `82f65ace...915`, 431 blocks, 233 Open, 198 small
non-Open, 209,700,196 decoded B, FNV-1a-64 `38e3c98a3b10adaa`) and `wikidata-x4.bz2` (47,419,732 B,
SHA-256 `0b820d14...08e`, 1,724 blocks, 932 Open, 792 small, 838,800,784 decoded B, FNV-1a-64
`d5cc8377f4962d85`).

> **Evidence boundary:** zero cloud wall timings are used as evidence. Every number below is an exact
> byte/object count from the instrumented `a60552acc` census, a deterministic Valgrind Callgrind/Cachegrind
> simulation on i9-10900K cache geometry (`L1i/L1d = 32 KiB 8-way`, `L2 = 256 KiB 4-way`, `L3 share =
> 2 MiB 16-way`, `L3 roomy = 16 MiB 16-way`), or a cited prior i9 hardware measurement.

## 1. Exact per-stage and per-structure byte ledger (`wikidata-x4.bz2`, 10 workers)

928 Open blocks took `front-ranks -> try_program_ranks`, 4 took `fallback_program`, 192 small blocks took
`mtf_compact` (all 932 Open blocks emitted via `Program::emit`).

| Structure / stage | Exact bytes (x4 total) | Per Open blk | Written by -> read by | Notes |
|---|---:|---:|---|---|
| Compressed input | 47.42 MB | 50.9 KiB | mmap/slice -> `candidates`, `read_item_compact` | read twice (47.42 MB x 2 logical) |
| `b.syms.bytes` | 99.09 MB live / 835.29 MB cap | 103.8 KiB | `decode_runs_bmi2` + `huff::Patches::flush` -> `bitmaps`, `ranks::front` | 1 B/sym; cap up to 900.1 KiB/worker |
| `r.lit` + `r.one` | 24.81 MB | 26.0 KiB | `ranks::bitmaps` -> `ranks::front` | 2 bits/sym |
| `r.strips` | 36.21 MB | 37.9 KiB | `ranks::front` -> **copied** to `edges[..3*ns]` | 3 u32/strip (`ns = 3.02M`) |
| `OutQ16` (`s.rle` head) | 328.15 MB alloc / 210.95 MB payload | 343.8 KiB alloc | `ranks::front` -> `wire_fwd_edges_aa` | 160,228 chunks vs 105,064 ideal (1.525x); 86 active bytes/blk |
| `FlatSlice` (`s.rle` tail) | 131.87 MB written | 138.2 KiB | `induced_out_scratch_flat_with` -> `seal` | `s.rle` len 1.424 MB/worker (`14.24 MB` across 10 workers) |
| `spill.next` + `spill.cuts` | 2.58 MB + 1.17 MB | 4.0 KiB | `ranks::front` -> `wire_fwd_edges_aa` | `cuts` truncated and re-zeroed (12 KiB/blk) |
| `self.edges` (`m` links) | 421.89 MB live / 1,175.56 MB cap | 442.1 KiB | `wire_fwd_edges_aa` -> `edited_length`, `chase_pages` | random reads during chase; cap up to 1.84 MB/worker |
| `self.bands` | 26.46 MB | 27.7 KiB | `seal` -> `wire_fwd_edges_aa` | 8 B/band |
| `inline16` (`Program::slots`) | 25.44 MB used / 50.79 MB cap | 26.7 KiB | `seal` -> `spell_inline_long_avx2` | actual payload 5.59 MB (avg 5.19 B/short code in 16 B slot) |
| `lens` (`Program::widths`) | 1.59 MB | 1.7 KiB | `seal` -> `spell_inline_long_avx2` | 1 B/code |
| `spelling` (`Program::long`) | 33.48 MB live / 87.54 MB cap | 35.1 KiB | `seal` -> `spell_inline_long_avx2` | LONG words (`len >= 17`) |
| `Buffer::pre` (page tape) | 259.06 MB res / 236.30 MB written / 212.54 MB payload | 271.4 KiB res | **`memset` 153.62 MB** -> `chase_pages` -> `Program::emit` | `cap` 726.54 MB (`1.53x` bloat from swapping with 900 KiB `s.ll`) |
| `dst` (fresh output) | 838.77 MB (+35.6 KB small) | 878.9 KiB | `clear_page` -> `spell_inline_long_avx2` -> `crc::update` | 25,164 CRC tiles (~33 KiB each); 838.8 MB read back for CRC |

**10-worker handoff volume (`base`, `wikidata-x4.bz2`, 10 threads, 43 live `Buffer`s):**
- `Plan -> Finish` on a **different** worker: **1,308 / 1,724 (75.9%)**, moving **280.22 MB live** (**1,214.79 MB cap**).
- `Finish -> free -> Plan` on a **different** worker: **995 / 1,681 (59.2%)**, moving **931.24 MB cap**.
- `peak_pending = 40`, `peak_free = 43`, `peak_live_buffers = 43`.
- `peak_pending_live_bytes = 9.89 MB`, `peak_pending_cap_bytes = 41.06 MB` (`2.05x` the i9's 20 MiB L3).

## 2. Deterministic cache simulation (`wikidata.bz2` x1, unmodified `a60552acc`, scaled x4)

| LL cache model | `Ir` (x1) | `Dr` (x1) | `Dw` (x1) | `DLmr` (x1) | `DLmw` (x1) | `DLmr + DLmw` (MB x4) |
|---|---:|---:|---:|---:|---:|---:|
| **256 KiB 4-way** (per-core L2) | 2,335,952,843 | 456,905,006 | 290,000,682 | 13,206,234 | 9,919,558 | **5,920.2 MB** (3,380.8 R + 2,539.4 W) |
| **2 MiB 16-way** (L3 share @ 10W) | 2,335,952,843 | 456,905,006 | 290,000,682 | 425,963 | **7,232,866** | **1,960.7 MB** (109.0 R + 1,851.6 W) |
| **16 MiB 16-way** (uncontended L3) | 2,335,955,118 | 456,905,488 | 290,000,967 | 372,504 | **3,469,018** | **983.4 MB** (95.4 R + 888.1 W) |

**The 2 MiB L3 cliff (`2 MiB - 16 MiB` = +3,763,848 `DLmw`/x1 = +963.5 MB/x4 write misses!):**
One worker's active working set (`~1.43 MiB`) plus one fresh output block (`0.88 MiB`) is **`~2.31 MiB > 2.0 MiB`**.
Every `dst` write streams through L3 and evicts the worker's reusable buffers:

| Function (exclusive self `DLmw` cliff, `2M - 16M`) | `16M DLmw` (x1) | `2M DLmw` (x1) | Cliff (x1) | Cliff (MB x4) |
|---|---:|---:|---:|---:|
| `runs::ranks::front` (`OutQ16`) | 3,340 | 753,406 | +750,066 | +192.02 MB |
| `wire_fwd_edges_aa` (`edges`) | 21,677 | 568,005 | +546,328 | +139.86 MB |
| `__memset_avx2_unaligned_erms` (**`Program::record` tape!**) | 96,322 | 600,798 | +504,476 | **+129.15 MB** |
| `__memcpy_avx_unaligned_erms` (`Patches::flush` + `induced`) | 36,861 | 540,951 | +504,090 | +129.05 MB |
| `induced_out_scratch_flat_with` (`FlatSlice`/dict) | 9,432 | 403,945 | +394,513 | +101.00 MB |
| `put_cold_bm8` | 8,490 | 280,533 | +272,043 | +69.64 MB |
| `outq::wire_fwd_slow` | 7,286 | 269,229 | +261,943 | +67.06 MB |
| `FlatSliceElim` | 4,462 | 170,188 | +165,726 | +42.43 MB |
| `run_out_u16_const_bits::<18,12>` + `<17,12>` | 81 | 132,459 | +132,378 | +33.89 MB |
| `runs::ranks::bitmaps` (`lit`/`one`) | 1,938 | 94,321 | +92,383 | +23.65 MB |
| `Huff::fill_lut` | 0 | 82,726 | +82,726 | +21.18 MB |
| `spell_inline_long_avx2` (`dst` output) | 3,266,318 | 3,266,341 | +23 | +0.01 MB |

## 3. Reconciliation with the i9's `3.457 GB` (`0.5.35`) and what is unexplained

On `0.5.35` (`de62367f`), i9-10900K `uncore_imc` measured **1.512 GB read + 1.940 GB write = 3.457 GB**
for `wikidata-x4.bz2` at 10 unrestricted threads (matched paced fresh-output control: `1.05 KiB R + 4.12 KiB W`
per 4 KiB page = **0.215 GB R + 0.844 GB W = 1.059 GB**). That leaves **~1.250 GB extra reads + ~1.096 GB
extra writes = ~2.35 GB** beyond fresh output and compressed input (`0.047 GB`).

Our `0.5.38` 2 MiB/worker L3 simulation produces **+0.964 GB/x4** of extra write-allocate misses (`DLmw`)
from evicted worker buffers. On an inclusive/mostly-inclusive Comet Lake L3, each evicted dirty line produces
**~1 DRAM writeback** (~0.96-1.02 GB, closely matching the observed **1.096 GB** extra writes) **plus ~1 DRAM RFO
read** on next reuse (~0.96-1.02 GB, accounting for most of the **1.250 GB** extra reads).

**Explicitly unexplained (requires the registered i9 run):**
1. **Current `0.5.38` i9 traffic is unmeasured** (`0.5.35` predates `front-ranks` #3940 and
   `wide-symbol-front` #3992).
2. **Cachegrind does not model** dirty writeback traffic separately, `clear_page` full-line zeroing vs RFO,
   hardware prefetcher overfetch, or cross-worker MESI snoop/ownership transfers (`p2f_diff = 1,308/1,724`
   blocks, `280.2 MB` live / `1,214.8 MB` cap in `base`).
3. **Background OS DRAM traffic** (up to ~4.6 GB/s = ~0.63 GB during a 136 ms call per `DRAM.md`) and
   13,573 non-output minor faults (~55.6 MB) cannot be separated from the historical `0.5.35` reading.
4. **The `8 -> 10` worker 10.6-12.1 ms scaling gap** (`WIDTH.md`) is from an older build (`30136eac`) and
   different route/masks. Our ledger points to a concrete hypothesis — at 8 workers each worker gets
   **2.5 MiB** of the 20 MiB L3 vs **2.0 MiB** at 10 workers, straddling the `~2.31 MiB/worker` cliff —
   which our registered i9 recipe measures directly (`base` at W=8 vs W=10 with `uncore_imc`).

## 4. Ranked avoidable traffic and tested variants

All variants are 100% safe Rust, verified byte-exact on both `wikidata.bz2` (1w) and `wikidata-x4.bz2` (10w),
and measured with `valgrind --tool=cachegrind --cache-sim=yes` on `wikidata.bz2` (x1, `256 KiB` L2 and
`2 MiB` L3-share):

| Variant | Mechanism | `Ir` Δ (x1) | `Dw` Δ (x1) | `256K DLmr` Δ | `256K DLmw` Δ (MB x4) | `2M DLmw` Δ (MB x4) | Disposition |
|---|---|---:|---:|---:|---:|---:|---|
| **`A_tape`** | Separate `Program::tape` (`reserve_exact`, monotonic) | **-50.22M (-2.15%)** | **-50.33M (-17.6%)** | -190.0K | **-742.4K (-190.1 MB)** | **-271.3K (-69.4 MB)** | **Keep base of A2** |
| **`A2`** | `A_tape` + copy `s.ll` when `n <= 64 KiB` (keep 900 KiB `s.ll` on decoder) | **-50.22M (-2.15%)** | **-50.33M (-17.6%)** | -172.8K | **-741.4K (-189.8 MB)** | **-267.9K (-68.6 MB)** | **SURVIVES (`a2.patch`)** |
| `B1_q512` | Shrink `OutQ16` `CHUNK/STRIDE` to `496/512` | +4.97M (+0.21%) | +0.70M | +18.7K | +9.1K (+2.3 MB) | -3.9K (-1.0 MB) | Rejected (more `Ir`/misses) |
| `B2_q256` | Shrink `OutQ16` `CHUNK/STRIDE` to `240/256` | +16.13M (+0.69%) | +2.97M | +72.3K | +37.2K (+9.5 MB) | +16.7K (+4.3 MB) | Rejected (more `Ir`/misses) |
| `B3_q128` | Shrink `OutQ16` `CHUNK/STRIDE` to `112/128` | +40.24M (+1.72%) | (not re-run) | — | — | — | Rejected (`Ir` +1.72%) |
| `C_nostrip` | Read `r.strips` directly, skip 36.2 MB copy into `edges` | +7.22M (+0.31%) | -3.06M | +27.6K | -179.1K (-45.9 MB) | +46.9K (+12.0 MB) | Rejected (+`Ir`, +2M `DLmw`) |
| `D_nocuts` | Keep `spill.cuts` via `used_cuts` (no 12 KiB re-zero) | +3.61M (+0.15%) | -0.91M | -19.1K | -45.0K (-11.5 MB) | -79.8K (-20.4 MB) | Rejected (+`Ir` slice check) |
| `D2` | Sentinel row `[u32::MAX; 256]` in `cuts[cuts]` | +15.83M (+0.68%) | -1.63M | -15.3K | -42.7K (-10.9 MB) | -74.3K (-19.0 MB) | Rejected (LLVM spill in `ranks::front`, +18.55M `Ir`) |
| `AD` | `A_tape` + `D_nocuts` | -46.61M (-2.00%) | -51.24M | -207.5K | -787.8K (-201.7 MB) | -353.5K (-90.5 MB) | Dominated on `Ir` by `A2` |
| `AB1D` | `A_tape` + `B1_q512` + `D_nocuts` | -41.60M (-1.78%) | -50.53M | — | — | -372.4K (-95.3 MB) | Dominated on `Ir` by `A2` |
| `ACD` | `A_tape` + `C_nostrip` + `D_nocuts` | -39.39M (-1.69%) | -54.30M | — | — | -306.2K (-78.4 MB) | Dominated by `A2` |
| `A2D2` | `A2` + `D2` | -34.39M (-1.47%) | -51.96M | -189.6K | -784.7K (-200.9 MB) | -345.1K (-88.4 MB) | Dominated on `Ir` by `A2` |

Why `A2` beats bare `A_tape`: on `wikidata-x4.bz2` (10 workers), bare `A_tape` kept `s.ll` (900 KiB virtual
cap from `mtf.rs:250`) swapping into `buf.pre`, raising `peak_pending_cap_bytes` from **41.06 MB** to
**58.68 MB**. `A2` copies `s.ll` into `buf.pre` when `n <= 64 KiB`, dropping:
- `sum_tape_zero_fill_bytes`: **153.62 MB -> 19.96 MB (-87.0%)** at 10w; **50.85 MB -> 0.51 MB (-99.0%)** at 1w
- `sum_tape_cap_bytes`: **726.54 MB -> 374.98 MB (-48.4%)** at 10w
- `peak_pending_cap_bytes`: **41.06 MB -> 24.77 MB (-39.7%)**
- `max_buf_cap_bytes`: **1,294.96 KiB -> 782.36 KiB (-39.6%)**
- `sum_p2f_diff_cap_bytes`: **1,214.79 MB -> 651.23 MB (-46.4%)**

Raw data: `data/census-x1-1w.json`, `data/census-x4-10w.json`, `data/census-A-x1-1w.json`,
`data/census-A-x4-10w.json`, `data/census-A2-summary.txt`, `data/variants.tsv`, `data/variants2.tsv`, `data/variants3.tsv`.

## 5. The production form of A2

The first `a2.patch` left the old scratch arguments in place beside the new tape. The registered one removes them and
updates the tests; the mechanism is the same. One worker on `wikidata.bz2`, cachegrind with a 2 MiB last level, whole process:

| source | instructions | data writes | last-level write misses |
|---|---:|---:|---:|
| `base` | 2,569,661,661 | 518,851,363 | 10,898,851 |
| first `a2.patch` | 2,519,439,463 | 468,517,080 | 10,631,927 |
| production form | 2,518,802,763 | 468,427,348 | 10,631,837 |

These count the output's own first zeroing too, so the totals are above section 2's. Peak memory at ten workers, median of
five processes on a 4-CPU VM: x4 935 to 932 MiB, x1 288 to 285, `random` 160 to 159, `records` 181 to 184, text 204 to 203.
