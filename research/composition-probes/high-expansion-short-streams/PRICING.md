# Pricing & Diagnostic Separation: High-Expansion and Short Streams (`mibz2 0.5.42`)

Baseline commit: `f08bbb9c` (`v0.5.42` source in `src/`, `Cargo.toml`, `Cargo.lock`).
Host: 4-vCPU Intel Xeon @ 2.00 GHz (AVX2, BMI1, PCLMULQDQ).
Competitors built from pinned `bench/alternatives`: `pbz2 0.2.0` (`simd`), `bz2ngrs 6a92590`.
All corpora in `/tmp/mibz2-high-exp-corpora` (scale-4 exact matches of i9 `onebyte` 51 B, `pattern` 1,116 B, `runs` 37,995 B, plus varied generated/real high-expansion & short inputs, plus verified `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).

## 1. Phase Decomposition (`diag-baseline.txt`)

| Corpus | In (KiB) | Out (KiB) | Blocks | Exp | Scan+Front+Invert (ms) | `unrle` (ms) | `crc` (ms) | Run merges | Share outside intrinsic |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `onebyte` | 0.05 | 19,531 | 1 | 51.00× | 3.12 | 15.59 | 2.73 | 78,431 / 78,432 (100%) | **85.5%** |
| `runs` | 37.1 | 9,766 | 1 | 39.30× | 2.75 | 10.01 | 1.50 | 28,614 / 50,771 (56%) | **80.7%** |
| `zeros_32m` | 0.04 | 32,768 | 1 | 51.00× | 2.92 | 44.11 | 5.13 | 131,585 / 131,586 (100%) | **94.4%** |
| `sparse_mixed` | 232.6 | 20,480 | 2 | 14.15× | 11.23 | 13.87 | 4.05 | 77,088 / 103,362 (75%) | **61.5%** |
| `multi_runs_4blk` | 159.4 | 40,960 | 2 | 41.16× | 8.13 | 43.07 | 6.05 | 125,074 / 203,420 (61%) | **85.8%** |
| `gen_runs_10m` | 36.5 | 10,240 | 1 | 42.26× | 1.81 | 7.39 | 1.22 | 32,949 / 49,544 (66%) | **82.6%** |
| `short_text_256k` | 52.2 | 256 | 1 | 1.14× | 1.42 | 0.09 | 0.02 | 0 / 5,649 (0%) | 7.0% (startup dominates) |
| `wikidata` | 11,577 | 204,785 | 431 | 1.00× | 399.35 | 37.27 | 16.51 | 0 / 12,029 (0%) | 11.9% |

## 2. Matched-Contract Baseline vs `pbz2` and `bz2ngrs` (5 rounds, `AB_SAMPLE_MS=0`)

### Streaming (`wall`, median RSS)
- `onebyte`: T=1 mibz2 **36.51 ms (29M)** vs pbz2 20.76 ms (8M) vs bz2ngrs 45.20 ms (29M); T=4 mibz2 **45.73 ms (29M)** vs pbz2 20.75 ms (5M)
- `runs`: T=1 mibz2 **22.94 ms (19M)** vs pbz2 14.84 ms (8M) vs bz2ngrs 26.81 ms (20M); T=4 mibz2 **31.29 ms (19M)** vs pbz2 14.54 ms (5M)
- `zeros_32m`: T=4 mibz2 **68.64 ms (44M)** vs pbz2 31.98 ms (7M)
- `sparse_mixed`: T=4 mibz2 **46.64 ms (35M)** vs pbz2 42.12 ms (11M)
- `multi_runs_4blk`: T=4 mibz2 **84.32 ms (60M)** vs pbz2 50.39 ms (9M)
- `gen_runs_10m`: T=4 mibz2 **35.56 ms (22M)** vs pbz2 13.14 ms (4M)
- `wikidata`: T=4 mibz2 **165.51 ms (30M)** vs pbz2 933.44 ms (30M)

### Whole Output (`api_s`, median RSS)
- `onebyte` T=1: `mibz2-whole` **50.40 ms (42M)** vs `mibz2-oneshot` **23.31 ms (25M)** vs `pbz2-whole` 33.33 ms (23M) vs `bz2ngrs-whole` 33.35 ms (24M)
- `runs` T=1: `mibz2-whole` **26.22 ms (23M)** vs `mibz2-oneshot` **13.27 ms (14M)** vs `pbz2-whole` 19.79 ms (13M) vs `bz2ngrs-whole` 18.82 ms (15M)
- `zeros_32m` T=1: `mibz2-whole` **83.40 ms (69M)** vs `mibz2-oneshot` **39.81 ms (40M)** vs `bz2ngrs-whole` 54.83 ms (39M)
- `multi_runs_4blk` T=1: `mibz2-whole` **110.89 ms (86M)** vs `mibz2-oneshot` **58.64 ms (50M)** vs `bz2ngrs-whole` 73.87 ms (48M)
- `gen_runs_10m` T=1: `mibz2-whole` **28.50 ms (24M)** vs `mibz2-oneshot` **13.68 ms (14M)** vs `bz2ngrs-whole` 16.92 ms (15M)
- `sparse_mixed` T=1: `mibz2-whole` **62.85 ms (50M)** vs `mibz2-oneshot` **36.27 ms (30M)** vs `bz2ngrs-whole` 53.72 ms (29M)
- `wikidata` T=4: `mibz2-whole` **232.11 ms (241M)** vs `pbz2-whole` 1075.42 ms (238M)

### Competitor Mechanisms (from source inspection)
- **`pbz2 0.2.0` (`pbz2-core::block::BlockOutput::read`)**: expands RLE1 incrementally directly into the caller's slice without materializing a 10–46 MiB intermediate block buffer (explains 4–9M vs 19–60M RSS and ~2× faster streaming). However, `pbz2` checks `BlockCrc` *after* delivering the block's bytes (`output.finish()`), which would violate `mibz2`'s exact-error contract (0 bytes delivered from a CRC-failing block).
- **`bz2ngrs 6a92590`**: single-buffer `emit_growing` avoids `decode_parallel`'s double output buffer and thread-spawn overhead at T=1; uses `fill_wide` (fixed 288 B stores for runs > 32). Still scans and hashes the fully expanded output.

## 3. Priced General Mechanisms (100% Safe Rust, Zero New `unsafe`)

General structural trigger: `expanded_len > raw_len.saturating_mul(2) && expanded_len >= (256 << 10)`.
Triggers on 0 blocks of `wikidata`, `text`, `records`, `random`, `pattern`, `short_text_*`, `concat_short_10`; triggers on every block of `onebyte`, `runs`, `zeros_32m`, `sparse_mixed`, `multi_runs_4blk`, `gen_runs_10m`.

### Mechanism 1: Algebraic GF(2) Run-CRC + Deferred Streaming RLE1 + Exact Single-Pass Coalesced Whole Expansion
- **GF(2) run-CRC** (`src/crc.rs::update_repeat`): affine polynomial update in GF(2)[x] mod `x^32 + 0x04C11DB7`, O(1) tables for `len < 260`, O(log len) binary exponentiation for coalesced runs. Verifies `RunUnfinished` and `BlockCrc` on the `<= 900 KiB` L2-hot unexpanded buffer *before* delivering any byte — preserving exact-error parity while eliminating the entire 10–46 MiB CRC read-back pass (**saves 1.2–6.1 ms**).
- **Coalesced RLE1 expansion**: merges consecutive same-byte runs (56–100% of all runs on high-expansion inputs!) into single `slice::fill` / `memset` calls instead of 50k–203k unaligned 259 B store loops (**expected savings 8–35 ms**).
- **Deferred streaming RLE1 (`DeferredRle`)** in `Seq` and `StreamDecoder`: expands directly into caller's `Read::read` slice, bounded 256 KiB reusable buffer for `BufRead::fill_buf`, and exact pre-sized single-pass `read_to_end`. Eliminates 10–46 MiB intermediate allocation, 2.4k–11.7k minor faults, intermediate write, and memcpy (**expected RSS drop 20–50 MiB** and **latency down to or below `pbz2`**).
- **Zero ordinary-path overhead**: `unrle_bounded` triggers the algebraic path only when growth exceeds `max(2 * raw_len, 256 KiB)`; `unrle_in_place` already computes `find_runs` and branches on `shift > n`.

### Mechanism 2: `decode_parallel` Single-Thread & Single-Block Fast Path + `whole::assemble` Hygiene
- When `!parallel::is_forced()`:
  - `threads <= 1`: dispatch directly to `decode(data)` (0 threads, 0 sysfs, 1 output buffer). **Priced saving on T=1 whole: 13–52 ms (45–53%!), RSS -10 to -36 MiB.**
  - `threads > 1 && data.len() <= 1 MiB`: probe for exact single-block stream with verified stream CRC; if single-block, decode directly on calling thread (0 worker/scanner/feeder/copier threads). **Priced saving on 1-block whole T=2/4: 10–40 ms and -10 to -29 MiB RSS.**
- In `whole::assemble`: cap `copiers` to `threads` (0 when `threads <= 1`), grow epoch `want` to cover `a.carry` remaining bytes, and expand `BlockOutput::Deferred` directly into `out` without a 20–46 MiB worker intermediate buffer.
- Note: deliberately does NOT modify `src/placed/contiguous.rs`, `src/open/out_tail_tour*` (C4), or `src/stream_composed.rs` (`#4233`).

## 4. Non-Goals / Deferred Unless Reassessment Justifies
- Changing `BzReader::parallel` thread-spawn lifecycle (`#4233` overlaps). Reassess after Mechanism 1 + 2 measurements at 60 min.
- Parallelizing single-block fill across `T` workers on huge RLE1 outputs (reassess if single-thread `memset` proves slower than desired at T=4).
