# `maxruns-fused-segmented`: Single-Base Co-Located `u24` Walk & `MaxRuns` AVX2 LF-Fill Composition

- **Investigation ID:** `decoder-composition--maxruns-fused-segmented`
- **Programme:** `decoder-composition`
- **Base `origin/master`:** `21061bd4b28ee0f57b494cbb06c6e9b7b68a8cfd`
- **Pre-data frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (commit `77ee52de6371b114dac83b651cc8c822bc59565c`, SHA-256 `e8413b1fd08aded455009abb918171d703ddae3d52784a75db2aa9d5096e0858`)
- **Mechanisms:** `colocated-singlebase-u24-walk`, `maxruns-avx2-lf-fill`
- **Results & Dissection:** [`RESULTS.md`](RESULTS.md)
- **Append-only findings:** [`findings.tsv`](findings.tsv)

## Summary

This bounded investigation designs, verifies, and dissects two cooperating decoder mechanisms on post-`#2341` `mibz2`:

1. **`colocated-singlebase-u24-walk` (`src/coloc_u24.rs`, `src/seg_arena.rs`, `src/safe_ref.rs`):**
   - Co-locates the `3,072 B` `f_lut` (`3` pages of `B = 1024 B`) directly at the front of the contiguous `tt_u24` byte allocation (`tt_u24` starts at byte offset `BASE_OFF = 3072`, `page 3`).
   - Because `3072 + 3 * 900_000 + 256 * 1023 = 2,964,960 < 2^22` and max page index `2,895 < 3,072`, `f_lut` and `tt_u24` are strictly disjoint and **one single base register (`r10`)** addresses `tt_u24[cur]`, `f_lut[cur >> 10]`, and `prefetcht0 [r10 + next]` with **0 `f_lut_ptr` stack reloads**.
   - Combined with `#[cold]` cycle-start outlining (`cold_mark()`, eliminating inline `jmp`s from the hot loop) and post-`#2341` `TILE = 256` / `512 B` flat-chunk `SegArena` (`1,155 KiB` scratch vs `3,715 KiB` in 2-pointer `Vec<Vec<u8>>` reference, `-68.9%`), pure branchless AVX2 `v8_1store` (`V2a_u24_coloc_v8_u8`) **beats shipped `u32` `mibz2::bwt::Segmented` on 4/4 `VALID` `text` cells (`0.9381–0.9847x`) and 8/8 `records`/`random` cells (`0.9315–0.9829x`) while cutting LF table footprint `-20.0%..-24.4%`** (`-859 KiB/worker` on `text`, `-6.87 MiB` at `8W`).
   - **Falsified sub-hypothesis:** short-run branching (`V1b`/`V2b`, scalar `u32`/`u64` stores for `len == 1, 2` vs AVX2 `len >= 3`) regressed build time **`+35%..+88%`** due to unpredictable run-length branches. Branchless AVX2 `v8_1store` strictly dominates.

2. **`maxruns-avx2-lf-fill` (`src/maxruns_u32.rs`, `src/pipeline.rs`):**
   - Connects `fused-scan-mtf`'s `V4L2Scratch` (`64 KiB` L2-tiled zero-`Vec<u16>`, zero-`CAP=127` `Huffman -> AVX2 MTF -> packed MaxRuns`) directly to AVX2 `u32` / `u24` LF-fill + `SegArena`, completely eliminating `#2316`'s `+19%..+39%` `text`/`docs_md`/`src_rs` bailout penalty (`E0_bailout_2316`).
   - In full paid end-to-end 1T decoding, `E2_l2_u24` matches or beats shipped `mibz2::decode` on `text` (`0.978–1.002x`), `src_rs` (`0.976–0.984x`), `records` (`0.977–0.987x`), `random` (`0.965–0.985x`), `pattern` (`0.973–1.004x`), and `keyed_r13` (`0.968–0.993x`) at `-20%..-24.4%` LF footprint.
   - Under frozen Rule 2's strict thresholds, `E1_l2_u32` (`1.006–1.017x` on `text`) does not clear `CI upper <= 0.98`, and `< 8 ms` RLE1-dominated guards (`runs`, `onebyte`) show `+6%..+12%` (`+0.25–0.70 ms`) from `rle::unrle` buffer-growth + `V4L2Scratch` wrapper overhead across all `V4L2`/`V2` arms (diagnosed and retained without post-hoc rule relaxation).

## Reproduction

```bash
cd research/composition-probes/maxruns-fused-segmented

# Exactness, safety, and lint gates
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release
./target/release/maxruns-fused-segmented verify

# JCC-32B confirmation build
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  CARGO_TARGET_DIR=target-jcc32 cargo build --release

# Stage 1 isolated inverse-BWT (pinned CPU 0, steal-free CLOCK_THREAD_CPUTIME_ID)
taskset -c 0 ./target/release/maxruns-fused-segmented bench-stage1 default 11 warm
taskset -c 0 ./target/release/maxruns-fused-segmented bench-stage1 default 11 cold
taskset -c 0 ./target-jcc32/release/maxruns-fused-segmented bench-stage1 jcc32 11 warm
taskset -c 0 ./target-jcc32/release/maxruns-fused-segmented bench-stage1 jcc32 11 cold

# Stage 2 paid end-to-end (1T CPU + 2T parallel wall)
taskset -c 0 ./target/release/maxruns-fused-segmented bench-e2e default 11 warm
taskset -c 0 ./target/release/maxruns-fused-segmented bench-e2e default 11 cold
taskset -c 0 ./target-jcc32/release/maxruns-fused-segmented bench-e2e jcc32 11 warm
taskset -c 0 ./target-jcc32/release/maxruns-fused-segmented bench-e2e jcc32 11 cold

# Verify archived data integrity
(cd data && sha256sum -c MANIFEST.sha256)
```
