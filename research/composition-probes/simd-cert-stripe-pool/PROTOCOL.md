# Protocol: Zero-Barrier SIMD Boundary Discovery, Kraft-Certified Speculative Blocks, and Surgical Local Reconciliation

Investigation: `decoder-composition--simd-cert-stripe-pool`
Mechanisms:
- `avx2-8shift-vpshufb-magic-discovery`
- `stripe-on-demand-kraft-cert-pool`
- `surgical-local-bitchain-reconciliation`

Base commit: `6d091fe6e5d9` (`origin/master`)
Draws on:
- `research/composition-probes/pool-vs-reader-regime` (`#3070`)
- `research/composition-probes/flat-spelling-tour-factorial` (`#3072`)
- `research/composition-probes/tour-release` (`#3078`, `#3096`, `#3097`, `2026-12-12-1607-physical-issue.md`)

## 1. Question

Physical i9-10900K evidence (`#3097`, `2026-12-12-1607-physical-issue.md`) shows that absorbing-sentinel touring saves `145 core-ms` CPU yet only `1.27 ms` elapsed wall in public `BzReader` (vs `14.97 ms` when symbols are supplied) because `BzReader`'s single serial scanner thread saturates (`151.37 ms` i9 / `315–336 ms` VM) and transfers full `Vec<u16>` symbol buffers across threads. Meanwhile, `src/pooled.rs` removes the serial scanner and cross-thread `syms` handover, but pays four distinct architectural taxes:

1. **Scalar upfront discovery tax and barrier:** `pooled::block_magics` runs a blocking whole-input scalar stride-4 `8 KiB` `BITSET` scan across the entire compressed buffer before block 0 begins decoding.
2. **Uncertified false-magic decode waste:** any `BLOCK_MAGIC` appearing inside payload bytes (random collision or embedded `.bz2` data) enters full Huffman LUT construction (`24 KiB`/block), Huffman decoding, and full BWT inversion before the ordered chain discards it.
3. **Catastrophic whole-file fallback:** any level mismatch, gap, trailing garbage, or malformed block causes `pooled.rs` to discard all parallel work and re-decode the entire input from byte 0 via `decode_parallel`.
4. **Window/output RSS overhead:** `pooled.rs` defaults to `4*W` in-flight buffers (and in slice mode materialises output contiguously) rather than bounded `2*W` ordered delivery.

This investigation tests whether composing **exact 8-shift AVX2 `vpshufb` boundary discovery** (benchmarked alongside safe-Rust scalar and `2 KiB` L1-compact baselines), **header-only pre-LUT / Kraft-sum block certification**, **zero-barrier L2-hot stripe-on-demand parallel scheduling** (`2*W` bounded ordered delivery, zero serial scanner, zero cross-thread `Vec<u16>` handover), and **surgical local bit-chain reconciliation** (re-scanning only affected spans rather than the whole input) eliminates both `BzReader`'s serial-scanner ceiling and `pooled.rs`'s discovery, false-magic, fallback, and RSS taxes across `{Stock C, Flat+Tour FT}` on real, adversarial, multi-level, and malformed streams.

## 2. Frozen Hypotheses and Falsifiers

- **H1 (Discovery CPU reduction via exact 8-shift AVX2 `vpshufb`):**
  Every 48-bit `BLOCK_MAGIC` (`0x314159265359`) starting at bit `b = 8q + r` (`r in 0..8`) fixes four interior bytes `B_1(r)..B_4(r)` at `data[q+1..=q+4]`. Testing 32 bytes/iter with exact 8-bit `vpshufb` nibble LUTs (`1` bit per shift `r`, zero hash collisions) on `(B_1, B_2)` (`D2_avx2_2b`, `0.39%` chunk hit rate) or `(B_1, B_2, B_3)` (`D3_avx2_3b`, `0.0015%` chunk hit rate) cuts paid `BLOCK_MAGIC` discovery CPU by `>= 3.0x` vs shipped `pooled::block_magics` (`D0_f4_bitset`) and `>= 2.0x` vs safe `2 KiB` `M0&M1` (`D1_f4_m0m1_safe`) with `0` missed and `0` spurious magics across all 8 bit alignments and boundary edges.
  - *Falsifier:* Discovery CPU ratio `D2/D0 > 0.35` or `D3/D0 > 0.35` on 47.42 MB Wikidata ×4, or any mismatch against exhaustive bit-exact reference.
- **H2 (Header-only Kraft-sum certification rejects false magics before LUT build/BWT):**
  A zero-allocation header certificate checking `randomized == 0`, `orig_ptr <= 10 + 900_000`, `in_use != 0`, `n_groups in 2..=6`, `n_sel >= 1`, valid selector MTF unary codes, valid delta code lengths `1..=20`, and canonical Kraft feasibility (`sum 2^(20 - l_i) <= 2^20` for every used group, rejecting oversubscribed trees while never rejecting valid incomplete bzip2 trees) rejects `>= 99.9%` of planted random-payload `BLOCK_MAGIC` candidates in `< 200 ns/cand` with `0` false rejections on all 1,724 Wikidata blocks and edge-case valid blocks, eliminating false-magic Huffman/BWT waste.
  - *Falsifier:* Any valid block falsely rejected (`false_reject > 0`), or `< 99.9%` rejection on 10,000 planted random false magics, or `> 5%` overhead on clean Wikidata ×4.
- **H3 (Zero-barrier stripe-on-demand `StripeCert` vs `BzReader` and `pooled.rs` across `C` and `FT`):**
  Eliminating the upfront whole-file `block_magics` barrier (discovering 256 KiB–512 KiB L2-hot stripes on demand with 6-byte overlap), replacing `BzReader`'s serial scanner + `Vec<u16>` handover, and bounding ordered delivery to `2*W` slots:
  1. Preserves `FT`'s full worker CPU win (`FT/C <= 0.92`) with `0 ms` serial scanner floor and eliminates `BzReader`'s worker starvation (`Work wait` / `JobRecv` empty-queue collapse).
  2. Cuts paid discovery CPU and first-block latency `t_first_block` by `>= 5x` vs `pooled.rs` while keeping peak RSS `<= 1.02x` of `pooled.rs` (and substantially below `BzReader` at `W = 1..8`).
  - *Falsifier:* `StripeCert` total paid CPU `> 1.01x` of `pooled.rs` on clean Wikidata ×4, or `t_first_block` not reduced by `>= 3x`, or `FT/C` CPU gain attenuated vs `pooled.rs`.
- **H4 (Surgical local reconciliation beats whole-file fallback under adversarial & multi-level streams):**
  On multi-level concatenated streams (`BZh1` + `BZh5` + `BZh9` with unpredicted level shifts), planted-false-magic streams (`100` and `1,000` planted fake `BLOCK_MAGIC`s), and late-stream corrupt blocks, surgical local bit-chain reconciliation avoids whole-file re-decode (`<= 1.10x` clean CPU vs `~2.0x` for `pooled.rs` whole-file fallback) while matching `mibz2::decode` / `BzReader` byte-for-byte on all valid streams and error-for-error on all malformed streams.
  - *Falsifier:* Any byte or error mismatch on the malformed/adversarial suite, or surgical reconciliation failing to beat `pooled.rs` whole-file fallback by `>= 1.4x` on multi-level/late-gap workloads.

## 3. Exactness, Safety (B5), and Build Contract

- **Production tree untouched:** Zero edits to repository `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`. All overlay builds happen inside `target/simd-cert-stripe-pool/`.
- **Compiler & flags:** `rustc` pinned by `rust-toolchain.toml`, `--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat`, generic x86-64 target with runtime `is_x86_feature_detected!("avx2")` dispatch (plus scalar fallback).
- **B5 safety discipline:** All orchestration, header certification, reconciliation, and safe finders (`D0`, `D1`) compile with `#![forbid(unsafe_code)]`. Only the isolated AVX2 `vpshufb` inner loops (`D2`, `D3`) use `unsafe` inside `#[target_feature(enable = "avx2")]` functions with explicit slice-length pre-checks (`p + 34 <= data.len()`), zero raw pointer arithmetic outside checked bounds, zero `vzeroupper` penalty in scalar loops, and exhaustive bit-alignment unit tests.
- **Pinned corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B, 431 blocks, 209,700,196 raw B). Timed workload: `×4` concatenated (`47,419,732 B` compressed, `1,724` blocks, `838,800,784 B` decoded, ordered LE `u64` fold `2207528678264994632`).
- **Adversarial & malformed suite:**
  1. All 8 bit-shifts (`r = 0..7`) + 32B/64B/stripe-seam boundary-straddling `BLOCK_MAGIC`s.
  2. `100` and `1,000` planted false `BLOCK_MAGIC`s inside valid streams (both random-payload and valid-header-prefix false magics).
  3. Multi-level concatenated stream (`BZh1` + `BZh5` + `BZh9` + `BZh2`, including streams without byte-aligned `BZh` predictability or mid-stream level changes).
  4. Malformed suite: 9 truncation cuts, corrupted block CRC, corrupted combined stream CRC, randomized bit set, bad `orig_ptr`, `n_in_use == 0`, `n_groups == 7`, oversubscribed Huffman tree, trailing garbage bytes, empty stream, 0-byte block, single-block stream.
- **Measurement contract:**
  - Fresh process per trial with 1 untimed warmup + 1 timed pass (checking exact byte count, block count, and ordered `u64` fold every trial).
  - Balanced randomized paired rounds (`seed = 2026121215`) across architectures `{BZ_4W, BZ_2W, POOL_4W, SIMD_POOL_2W, STRIPE_CERT_2W}` × kernels `{C, FT}` × workers `W ∈ {1, 2, 3, 8}`.
  - Primary VM metric: steal-immune paired process CPU (`ru_utime + ru_stime` via `wait4`), paired `/proc/thread-self/schedstat` per-thread execution/wait attribution, `VmHWM` peak RSS, `minflt`, `t_first_block_us`, discovery CPU `ms`, and certificate stats (candidates found, rejected, accepted, reconciled).
  - **Host & budget caveat:** Runs on a 2-vCPU Xeon VM (`nproc = 2`). VM timings establish CPU, instruction/discovery ratio, RSS, starvation, and reconciliation mechanics; physical i9-10900K wall speedup requires a separate physical run under existing queue authority. Finite budget: `<= 25 min` VM compute total.
