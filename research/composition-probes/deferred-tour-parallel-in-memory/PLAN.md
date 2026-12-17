# Investigation Plan: Deferred Interval Tour (#3612) in `BzReader::parallel_in_memory`

- **Claim ID:** `decoder-composition--deferred-tour-parallel-in-memory`
- **Mechanism ID:** `lent-reader-deferred-interval-tour`
- **Branch:** `research/deferred-tour-parallel-in-memory`
- **Base commit (`origin/master`):** `f49c30fab1ecfbb9b30e69b96be99b070da2b29d`
- **Baseline reference (`v0.5.32`):** `5d90372e61ac` (verified: `git diff v0.5.32..HEAD -- src/` contains only PR `#3612` `c85b6d2c5`; `src/read.rs`, `src/pooled.rs`, `src/lib.rs`, `src/bwt.rs`, and `OpenCells::invert_and_unrle_runs` are identical to `v0.5.32`)
- **Policy constraints:** Do NOT merge `src/` changes until `v0.5.33` is tagged. No CPU-specific gates. Preserve exact bytes, combined CRC, all fallbacks, and malformed-input behaviour. No new `unsafe` outside existing B5-audited helpers (`chase_pages`, `spell_codes_until_long`).

## 1. Research Question

In `decode_parallel` (`src/placed/contiguous.rs`), `#3612`'s deferred interval tour (`Qbase`) beat `v0.5.32`'s fused RLE1/CRC route (`try_walk_settle`, `#3491`) by ~9% on Wikidata x4 (160.4 -> 145.6 ms, 5.22 -> 5.76 GB/s) primarily because knowing exact post-RLE1 length early eliminated materializing each 900 KiB block into `buf.pre` and copying 838 MB from `buf.pre` to the contiguous destination.

In `BzReader::parallel_in_memory` (`src/read.rs` + `src/pooled.rs`), blocks are **lent directly** from recycled per-block `Vec<u8>` buffers — there is no contiguous whole-output `buf.pre -> dst` copy to eliminate, and `v0.5.32` already runs `#3491`'s fused single-pass RLE1/CRC (`try_walk_settle` with `spell_codes_until_long` + 8 KiB `PageSettlement<true>`) inside each pool worker.

**Question:** Which components of `#3612`'s deferred interval tour still help `BzReader::parallel_in_memory` when blocks are lent and buffers recycled, which hurt or do not transfer, and why?

## 2. Exact Contract & Invariants

- **Target path:** `BzReader::parallel_in_memory` whole-block lent pool (`src/pooled.rs` + `src/read.rs`), exercised on this 4-vCPU VM via `BzReader::parallel_in_memory_as(data, threads, Some(workers))` (zero CPU-specific gates added; matches the exact `Inner::Pool` / `PoolRead` / `Lent` path that runs on the target machine). Worker-side improvements that live in `OpenCells` are also checked on `BzReader::parallel` (`parallel_in_memory_as(..., None)`).
- **Consumption contracts:**
  1. **Lent (`BufRead::fill_buf` + `consume`)**: zero-copy block lending (as in `examples/ab.rs`'s `mibz2-inmem-lent`), hashing/folding every byte in-place.
  2. **Read (`Read::read` into a 64 KiB buffer)**: streaming copy-out (as in `examples/ab.rs`'s `mibz2-inmem`).
- **Correctness invariants:**
  - Byte-exact decoded output and identical FNV/SHA-256 digest across all corpora and worker counts.
  - Exact malformed-input error parity with `v0.5.32` (truncated streams, flipped bits in header/symbols/block-CRC/combined-CRC, trailing garbage, unfinished RLE1 terminal quartets, >2n RLE1 expansion, short cycles, concatenated streams).
  - All existing `cargo test` tests pass, plus new dedicated parity and adversarial malformed tests on `BzReader::parallel_in_memory_as`.

## 3. Component Decomposition (Experimental Arms)

To separate every causal factor cleanly without confounding, we evaluate six arms on the identical `Pool`/`Lent` harness:

| Arm | Execution Site | Page Tape | RLE1 + CRC Strategy | Speller Kernel | Extra Worker Scratch |
|---|---|---|---|---|---|
| **`C0` (Control, v0.5.32)** | Worker | In-place `out` tail + `evacuate_to_edges_u16` | 8 KiB `PageSettlement<true>` (fused `try_update_clean_rle1_with` + `find_runs`/`copy_within` fallback) | `spell_codes_until_long` (2x-unrolled, unsafe) | 0 KiB |
| **`A` (`DEFERRED_CONSUMER`)** | Worker plans `try_program`; Consumer (`Lent::next`) runs `Program::finish` | Recycled ~256 KiB tape buffer crossing queue | `RleMeta` + `interval_rle::edited_length` + 32 KiB `crc::update_with` | `Program::spell` (16-code SIMD bitmask, safe) | `s.rle` (~900 KiB/worker) + single 900 KiB consumer `cur`; queue holds ~256 KiB tapes instead of 900 KiB blocks |
| **`B` (`WORKER_PROGRAM_WIDESPELL`)** | Worker runs `try_program` + immediate `Program::finish` into recycled `out` | Disjoint worker-private `s.rle` (zero evacuation, `out` written once) | `RleMeta` + `interval_rle::edited_length` + 32 KiB `crc::update_with` | `Program::spell` (16-code SIMD bitmask, safe) | `s.rle` (~900 KiB/worker) |
| **`B2` (`WORKER_PROGRAM_HOISTED`)** | Worker runs `try_program` + immediate hoisted emit into recycled `out` | Disjoint worker-private `s.rle` (zero evacuation, `out` written once) | `RleMeta` + `interval_rle::edited_length` + 32 KiB `crc::update_with` | `spell_codes_until_long` (2x-unrolled, unsafe) | `s.rle` (~900 KiB/worker) |
| **`C` (`INPLACE_INTERVAL_WIDESPELL`)** | Worker | In-place `out` tail + `evacuate_to_edges_u16` | `RleMeta` + `interval_rle::edited_length` + 32 KiB `crc::update_with` | `Program::spell` (16-code SIMD bitmask, safe) | 0 KiB |
| **`D` (`INPLACE_FUSED_WIDESPELL`)** | Worker | In-place `out` tail + `evacuate_to_edges_u16` | 8 KiB `PageSettlement<true>` (identical to `C0`, no `RleMeta`) | `Program::spell` (16-code SIMD bitmask, safe) | 0 KiB |

### Clean Factorial Contrasts
1. **`A` vs `B`**: Effect of deferring `Program::finish` to the lending consumer (zero cross-core output bounce & lower queue RSS vs serializing spelling+CRC on 1 consumer thread).
2. **`B` vs `C`**: Effect of disjoint worker-private `s.rle` work+tape (zero evacuation + `out` touched once, +~900 KiB/worker RSS) vs zero-extra-RSS in-place `out` tail + evacuation.
3. **`C` vs `D`**: Effect of `interval_rle::edited_length` + pure 32 KiB Tile-CRC vs `v0.5.32`'s 8 KiB `PageSettlement<true>` (both using safe `Program::spell`, zero extra RSS).
4. **`D` vs `C0`** and **`B` vs `B2`**: Effect of `#3612`'s safe 16-code SIMD wide-bitmask speller (`Program::spell`) vs `v0.5.32`'s 2x-unrolled unsafe speller (`spell_codes_until_long`), under both fused RLE1/CRC and Interval-RLE1+Tile-CRC.
5. **Stage-level micro-attribution** (untimed separate diagnostic run at 1T on Wikidata x1): exact nanosecond breakdown of `construct_capped` (with/without `RleMeta`), `interval_rle::edited_length`, `chase_pages`, `evacuate_to_edges_u16`, `spell`, `PageSettlement` fast/slow paths, and `crc::update_with`.

## 4. Corpora, Regimes, & Measurement Protocol

- **Primary corpora:**
  - `wikidata-x1` (`209,700,196` B, 233 blocks, built from `/tmp/mibz2-bench-data/windows/wikidata-20261019/`, verified against `bench/wikidata.json` SHA-256 `82f65ace...`).
  - `wikidata-x4` (`838,800,784` B, 932 blocks, 4× concatenated `wikidata-x1`).
- **Guard corpora** (from repository pinned fixtures):
  - `text-x8` (`research/composition-probes/whole-pool-parallel-copy/text-x8.bz2`)
  - `text` (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`, ×4)
  - `records` (`research/pooled-division/corpora/records.bz2`, ×4)
  - `random` (`research/pooled-division/corpora/random.bz2`, ×4)
  - `runs` (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2`, ×32)
  - `pattern` (`research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2`, ×32)
  - `onebyte` (`research/composition-probes/middle-workers-open/onebyte.bz2`, ×32)
- **Thread regimes (4-vCPU VM, all heavy commands serialized via `flock /tmp/mibz2-heavy.lock`):**
  - `w=1` (single worker + consumer)
  - `w=3` (3 workers + 1 consumer = 4 threads matching 4 vCPUs)
  - `w=4` (4 workers + 1 consumer = 5 threads, testing oversubscribed worker pool)
- **Paired alternating design:** Fresh child process per `(arm, round)`, alternating arm order across rounds (forward on even rounds, reversed on odd rounds). Each child loads the compressed input into memory before starting the wall timer (`Instant::now()`), then constructs `BzReader::parallel_in_memory_as`, drains via `BufRead` (Lent) or `Read` (64 KiB buffer), verifies output length and FNV-1a/CRC-64 digest, and reports:
  - `wall_ms` (in-memory reader span: construct + decode + consume)
  - `cpu_ms` (`getrusage` / `wait4` user + system CPU time)
  - `rss_kb` (`wait4` peak RSS)
- **Statistics:** Paired per-round geometric mean ratio `arm / C0` with 95% Student-$t$ confidence interval on log-ratios, plus win count and median absolute values.

## 5. Decision Rule

- **TRANSFER PASS (Clear Yes):** An arm achieves a paired geometric ratio `<= 0.980` (`>= 2.0%` faster) on `wikidata-x4` at `w=3` (4 total threads) for BOTH Lent wall time and CPU time with 95% CI upper bound `< 0.990`, peak RSS `<= 1.05x` (or justified/bounded), and no guard corpus regression with geometric ratio `> 1.030` and 95% CI lower bound `> 1.010`.
- **PARTIAL TRANSFER:** At least one isolated component achieves a consistent, statistically significant win (`<= 0.985`, 95% CI upper bound `< 1.000`, `>= 6/7` rounds) on `wikidata-x4` without guard regressions, while other `#3612` components (e.g., consumer-side deferral or disjoint scratch) fail to transfer or regress.
- **CLEAR NO (Scoped Negative):** No arm achieves a statistically significant improvement (`<= 0.985`, 95% CI `< 1.000`) on `wikidata-x4` over `v0.5.32`'s fused RLE1/CRC lent reader (or any win is `< 1.5%` / paid for by disproportionate RSS or guard regression), supported by stage-level micro-attribution explaining the exact cycle balance.

## 6. Finite Execution Budget

- **Stage 0 (Correctness, `v0.5.32` parity check, stage micro-attribution):** `<= 20` runs.
- **Stage 1 (Screening all 6 arms `C0, A, B, B2, C, D` on `wikidata-x1` at `w=1, w=3` Lent & Read, 5 paired rounds):** `120` timed children.
- **Stage 2 (Confirmation of `C0` vs top arms on `wikidata-x4` at `w=1, w=3, w=4` Lent & Read, 7 paired rounds, plus 7 guard corpora at `w=3` Lent, 5 paired rounds):** `<= 180` timed children.
- **Hard ceiling:** `<= 320` timed children total.
