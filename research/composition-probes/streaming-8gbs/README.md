# Streaming Resource Ledger & Frozen Forecasts: v0.5.41 -> 8 GB/s

**Target:** `>= 8.00 GB/s` (`<= 26.21 ms`) on the **ordinary public streaming reader** (`BzReader::parallel` via `std::io::Read`, `examples/ab` arm `mibz2`), Wikidata x1 (`209,700,196` bytes, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), unrestricted 10 threads on the physical i9-10900K (10C/20T, 20 MiB L3, 4.9 GHz 10-core turbo), as tracked by *Release scaling: streaming reader*.

**Base:** exact released `v0.5.41` (`e29814536` / `origin/master` `1cdfa0422`, 0 diff in `src/` and `Cargo.toml`).

---

## 1. Explicit Contract & Measurement Boundary Reconciliation (v0.5.41 i9-10900K)

All receipts parsed directly by [`ledger.py`](ledger.py) into [`results/streaming-resource-ledger.json`](results/streaming-resource-ledger.json):

| Contract / API (Wikidata, 10T, i9-10900K) | Timing Boundary | Measured Rate | Wall / x1 Copy | Key Contract Differences |
|---|---|---:|---:|---|
| **Release scaling: `BzReader::parallel` (`mibz2`, x1)** | Full process span (`File::open` + `BzReader` + `Read` 4 MiB copy + `Hash` + `drop()`) | **5.33 GB/s** | **39.35 ms** | Serial Huffman scanner (`34.43 ms` hard 1-core floor!), 6W trim, `Read` copy, `drop()` = `1.00 ms`, `Machine::here` = `~0.85 ms` |
| `BzReader::parallel` over `Cursor` (`mem`, x1) | `last_byte_s - read_s` (excludes file read & `drop()`) | 5.50 GB/s | 38.15 ms | Removes `1.00 ms` `drop()` + `0.20 ms` exposed open/chunk-0 |
| `BzReader::parallel_in_memory` (`inmem`, `Read`, x1) | `last_byte_s - read_s` | 6.14 GB/s | 34.14 ms | Parallel magic+Huffman (`par_fused`, 9W+caller), NO `joined::Front`, `W=40 / READY=32 MiB`, separate `q.queues` (`+11.6 MiB` L3 cliff!) |
| `BzReader::parallel_in_memory` (`inmem_lent`, `fill_buf`, x1) | `last_byte_s - read_s` | **6.91 GB/s** | **30.33 ms** | Removes `Read` copy + 0.5.39 L3 cliff on `Read` (`-3.81 ms`) |
| `BzReader::parallel_in_memory` (`inmem`, `Read`, x4) | `last_byte_s - read_s` (per x1 copy) | 6.92 GB/s | 30.32 ms | Amortizes `3.92 ms` x1 startup/first-touch/ramp/drain; hits hard **6.92 GB/s** L3/Read wall at T=8, 10, 12, 20! |
| `BzReader::parallel_in_memory` (`inmem_lent`, `fill_buf`, x4) | `last_byte_s - read_s` (per x1 copy) | **7.94 GB/s** | **26.41 ms** | Steady-state 10-core recycled-buffer decode + overlapped L3 `Hash` (still WITHOUT `src/joined/`!) |
| `decode_parallel` fresh whole-output (`mibz2-whole`, x1 / x4) | `api_s` alone (excludes `4.18 ms` `fs::read`, `14.72 ms` DRAM `Hash`, `10.85 ms` `munmap`) | 6.85 / 7.76 GB/s | 30.59 / 27.01 ms | Uses `src/joined/` (`-20.64%` decode `Ir`, `-7.1%` fresh x4 wall), pays 209 MB / 839 MB Linux demand-zero page faults |

### Crucial Empirical Findings (Validated, Not Assumed)

1. **Mathematical obstruction against serial Huffman scanning:** On Wikidata x1 (`24,978,868` symbols), i9 `huffman_scan` costs `6.728` cycles/sym (`i9-prices.json`). At `4.881 GHz` (10-core turbo), 1 serial scanner takes **`34.43 ms` (`6.09 GB/s` ceiling)** — making 8 GB/s (`26.21 ms`) **impossible** without parallelizing Huffman decoding across cores.
2. **The 0.5.39 `settled-ranks` L3 cliff on 10T `Read` (`release-in-memory` history):**
   - In `v0.5.38` (pre-`settled-ranks`), `inmem` (`Read`) x4 at 10T ran at **7,207.9 MB/s** (`29.10 ms/copy`) vs `inmem_lent` `7,761.5 MB/s` (`27.02 ms/copy`) — a `+2.08 ms` Read gap.
   - In `v0.5.39` (when `settled-ranks` added `q.queues` of `ROOM = 933 KiB` + `q.ranks` to every worker's `Scratch`), `inmem_lent` x4 sped up to `7,886.6 MB/s`, while **`inmem` (`Read`) x4 DROPPED `-5.1%` to `6,839.9 MB/s`** (`rss_ratio` jumped `1.315 -> 1.421` on x1; `cpu_ratio` jumped `1.111 -> 1.149`)!
   - Cause confirmed by **CFAR 10-core i9 cache projection** (`cfar_residency.py` -> `results/cfar-residency-i9.txt`): with `WINDOW=40 / READY=32 MiB` and separate `syms` + `q.queues` + `open_tables` + `out`, 10-core working set is **~59.5 MiB >> 20 MiB L3** (`884,690` DRAM fills, `557,008` writebacks per 60 blocks). Overlaying `queues` into recycled `out` + `joined::Front` + tight L3 ready window (`W=14..16`, `READY=6 MiB`) drops 10-core working set to **~17.3 MiB (< 20 MiB L3)**, cutting DRAM fills by **-48.5% to -64.7%** and DRAM writebacks by **-76.4% to -95.5%**, and driving steady-state `deliver_copy` DRAM misses to **0**!
3. **Storage-Effects Algebra proof (`storage_effects.py` -> `results/storage-effects.json`):**
   - Naive overlay (`queues` overwritten by `out`, then `RetryFromRuns` re-reading `queues`) evaluates to `R |> K |> (I | R) = F` (**REJECTED: stale read fault**).
   - Segment-backed overlay (`joined::Front` writes queues into recycled `out`; `construct_ranks` reads `queues` and uses tail as `tape`; `try_walk_settle` overwrites `out` with settled bytes; on ultra-rare `RetryFromRuns` [0/233 on Wikidata], worker falls back to plain separate-buffer `decode_owned` from the immutable `Arc<Segment>`): evaluates to `R |> K |> I = A <= A` (**ACCEPTED: safe**, zero new `unsafe`!).
4. **Controlled VM Micro-Dissection (`probe/`):**
   - `Machine::here()` fresh-process median = **`0.795 ms`** on a 4-vCPU VM (`0.64–0.92 ms`), because `Machine::read` reads `/proc/self/status` and `/sys/devices/system/cpu/cpuN/topology/{core_id,physical_package_id}` **three separate times** (~120+ file opens on 20-CPU i9!).
   - Chunked `File::read` on 11.85 MB `wikidata.bz2`: `512 KiB` reused = **`1.109 ms`** vs `4 MiB` fresh = **`2.113 ms`** (`1.9x` faster; first 256 KiB chunk contains ~9 full Wikidata blocks in `<0.05 ms`!).
   - `AB_READ_BUF` lazy fault check: returning 1 block (~486–900 KiB) at `buf[0..n]` leaves the upper 3.1 MiB of `drain()`'s 4 MiB `buf` **unfaulted** and keeps `buf[0..n]` hot in L2/L3 for `Hash::update`.
   - Delivery ring cliff: `copy+hash` rises from `21.48 ms` (0.5 MiB ring) to `33.82 ms` (37 MiB DRAM ring, `+57%`) on the VM.

---

## 2. Frozen Quantitative Forecasts (Committed Before Implementation)

All numbers frozen in [`results/streaming-resource-ledger.json`](results/streaming-resource-ledger.json).

### Target: Physical i9-10900K, `BzReader::parallel` (`Read`), Wikidata x1, 10T

Baseline: **`39.35 ms` (`5.329 GB/s`)** -> Target: **`<= 26.21 ms` (`>= 8.00 GB/s`)** (`-13.14 ms` / `-33.4%`).

| Lever | Mechanism | Forecast i9 Delta (ms) | Counter Predictions |
|---|---|---:|---|
| **L1** Unified streaming block pool | Progressive chunked feeder (256 KiB first chunk -> 1 MiB chunks, parallel decode across 9W + caller, capped `C=6` concurrent fallback walks so `text`/`pattern` never blow L3, zero sacrificial `StreamDecoder`) | **-4.30** `[-5.20, -3.40]` | Active cores `6 -> 10`; serial Huffman `34.4 -> 3.4 ms`; `text` concurrent walks `<= 6` |
| **L2** `joined::Front` in streaming settled path | Reuse B5-reviewed `src/joined::Front` (AVX2/BMI2 fused Huffman lane + dense rank front-end) directly before `OpenCells::invert_ranks` | **-3.10** `[-3.80, -2.40]` | Decode `Ir` `-18% to -21%`; `syms` R/W traffic `-480 KB/Open-blk`; CPU `-10% to -14%` |
| **L3** Storage-effects `queues`-in-`out` overlay + tight L3 ready window + `Done` length-preserving recycle | Recycled `Vec<u8>` (`len = ROOM = 933 KiB`) serves `queues -> queues+tape -> settled out`; `WINDOW=16`, `READY_CAP=6 MiB`; immediate recycle on `Read` copy; zero `memset` on reuse | **-2.90** `[-3.80, -2.00]` | CFAR DRAM writebacks `-76% to -95%`; `minflt` `-30% to -45%`; RSS `<= 36 MiB` |
| **L4** Single-pass `Machine::here()` + fast EOF teardown | Deduplicate 3x sysfs topology walk in `Machine::read`; workers exit immediately at EOF so `drop()` joins already-exited threads | **-1.10** `[-1.50, -0.70]` | `Machine::here` `0.80 -> <= 0.25 ms` (VM); `drop()` `1.00 -> <= 0.50 ms` |
| **L5** Delivery copy reduction & frontier prioritization | Prioritize frontier delivery/recycle when ready queue grows; direct-into-`buf` or zero-stall delivery on `Read::read` | **-1.50** `[-2.20, -0.80]` | `Read`-vs-`Lent` gap `3.81 ms -> <= 1.2–1.5 ms` |
| **Composed (overlap-damped)** | L1 + L2 + L3 + L4 + L5 (with conservative 8% interaction damping beyond L1) | **-12.21 ms** (`27.14 ms`, `7.73 GB/s`; range **`23.42–30.76 ms` = `6.82–8.96 GB/s`**) | Ratio `0.690` (`[0.595, 0.782]`) vs `0.5.41` |

*Note on unpinned 10T vs pinned 10T:* If baseline unrestricted 10T is slower than pinned `39.35 ms` (e.g. `40–44 ms`, matching `12T` unpinned `45.30 ms`), L1 recovers an additional `1–4 ms`, while the absolute wall target (`<= 26.21 ms`) depends on total work + overhead.

### VM 4-vCPU Verification Forecasts (Checked Immediately After Implementation)

- Baseline `v0.5.41` `mibz2` (`T=4`, `wikidata.bz2`): `146.5 ms` wall, `497 ms` CPU, `7,195` `minflt`, `29.6 MiB` RSS.
- Candidate (`L1+L2+L3+L4+L5`) at `T=4`:
  - Wall: **`100–116 ms`** (point **`108 ms`**, ratio **`0.737`** — faster than `v0.5.41` `mibz2-inmem-lent` `126.8 ms`!)
  - Decode `Ir` (Callgrind 1T on `wikidata.bz2`): **`-16% to -22%`**
  - `minflt` (`T=4`): **`-10% to -35%`**
  - Peak RSS (`T=4`): **`24–32 MiB`** (at or below baseline!)
  - Breadth guards (`text`, `random`, `records`, `pattern`, `runs`, `onebyte`): exact bytes & error parity, no severe regressions, bounded memory.

### Explicitly Independent Scope

- `decode_parallel` (C4 fresh whole-output qualification, live `explore--v0541-10gbs-fresh-whole`) is kept **completely untouched and independent**.
- No new `unsafe` code is introduced in the streaming pool (reusing the already B5-reviewed `src/joined::Front` safe internal interface).
