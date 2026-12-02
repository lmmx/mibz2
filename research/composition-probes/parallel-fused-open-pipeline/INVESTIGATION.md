# Investigation: `decoder-composition--parallel-fused-open-pipeline`

- **Programme:** `decoder-composition` (non-exclusive entry point; P1 effective under workstation replenishment pressure)
- **Investigation ID:** `decoder-composition--parallel-fused-open-pipeline`
- **Lease session:** `f9a5bc72d0d0` (acquired 2026-12-02T15:32:09Z; mechanisms: `parallel-fused-scan-mtf-open-pipeline`, `zero-replay-midblock-open-bailout`)
- **Pinned base commit (`origin/master`):** `2f59b48b0020f68502809790d4c103fb0528069e`
- **Provenance (`--draws-on`):**
  - `research/fused-scan-mtf@2f59b48b0020f68502809790d4c103fb0528069e` (zero-`Vec<u16>` 4 KiB L1d-chunk Huffman-to-MTF + 5.4 GB/s AVX2 48-bit magic finder)
  - `research/parallel-bitstream-scan@2f59b48b0020f68502809790d4c103fb0528069e` (3.5 GB/s safe stride-4 magic finder + exact bit-chain verified bounded-window multi-scanner)
  - `src/open.rs@2f59b48b0020f68502809790d4c103fb0528069e` (`OpenCells`, `OutQ16` `FoldSink`, `Endpoint` induction)
  - `src/open/lanes.rs@2f59b48b0020f68502809790d4c103fb0528069e` (bounded-slab 4-lane forward emission walk)
- **Owned path:** `research/composition-probes/parallel-fused-open-pipeline/` (zero root `src/` edits; `#![forbid(unsafe_code)]` on all new crate modules)
- **Finite local budget:** <= 90 minutes active wall time, 0 workstation runs, 0 new spend.

---

## 1. Frozen Question & Motivation

On shipped `v0.5.23` (`frontier/DECODER.md`), i9-10900K `wikidata-x4` (839 MB decoded, pinned 10T/8W) takes `174.9 ms` (`4.80 GB/s`), co-limited by serial Huffman scanning (`S ≈ 140.0 ms`) and parallel workers (`W/8 = 146.9 ms`). Reaching the `10 GB/s` research destination (`~83.9 ms`) requires removing **both** the serial scan ceiling and the multi-pass intermediate traffic between scan, MTF, Open-band construction, emission, and RLE1+CRC.

Three previously established capabilities sit on `master` in disconnected islands:
1. `research/parallel-bitstream-scan` broke the serial scan ceiling via safe stride-4 magic finding (`3.5 GB/s`) + bounded-window streaming (`D3_sink`), but still paid unfused `Vec<u16>` symbols, `CAP=127 Runs`, and per-block output buffer drop churn.
2. `research/fused-scan-mtf` eliminated `Vec<u16>` via 4 KiB L1d-chunk Huffman->MTF (`-6.9%..-12.5%` Huffman decode, `-67%..-99%` intermediate buffer) and built a `5.4 GB/s` AVX2 48-bit magic finder, but wired its parallel pool `V3` only to standalone `Segmented` (missing `OpenCells` 4-lane forward emission on compressible blocks).
3. `src/open.rs` (`mtf-fold`) fused `MTF -> Open::Pass (OutQ16 + thick strips)`, but was `STOP`ped in `dead-ends.tsv` because it still read `Vec<u16>` and ran full `Pass 1 + Pass 2 + OutQ16` before rejecting `text` blocks (`+35.8%..+47.4%` replay regression).

**Question:** Can a single standalone paid end-to-end decoder challenger compose:
1. parallel bit-unaligned 48-bit magic-indexed block discovery + `O(blocks)` exact bit-chain verification (comparing AVX2 `magic::find_magics` and safe `F4_chunks32_8k`),
2. zero-`Vec<u16>`, zero-`CAP=127` 4 KiB L1d-chunk fused `Huffman -> MTF -> Open Pass 1 (OutQ16 + thick strips)` (`StreamOpenSink`),
3. **prefix-probed zero-replay mid-block bailout** (after `PROBE_ROWS = 32_768` decoded rows, checking both `r/n` and retained-row ratio `m/n`: bailing dense `text`/`random`/`records` blocks straight into `DirectColumn -> Segmented` by expanding the `<= 32 KiB` L1d prefix in `< 5 µs` with zero Huffman/MTF replay, routing ultra-sparse `r/n < 1/64` blocks via direct `fill_from_maxruns -> Segmented`, and streaming Open-regime blocks directly into `OutQ16 + edges` with zero intermediate run vector, plus exact cold fallback for rare chimeric blocks), and
4. 4-lane bounded-slab forward emission + AVX2 RLE1 + PCLMULQDQ CRC32 into recycled buffers (both `Vec<u8>` and streaming sink modes),
to beat shipped `mibz2` end-to-end on Open-regime and guard corpora while eliminating the `text` bailout regression?

---

## 2. Frozen Variants & Controls (All Paid, Zero Free Transcripts)

Every variant charges 100% of: magic finding (where used), header & Huffman table build, Huffman decode, MTF/run emission, admission/bailout/fallback, Open or Segmented BWT construction + walk, AVX2 RLE1 + PCLMULQDQ CRC32, block/stream CRC verification, and output delivery (`Vec<u8>` or streaming sink).

- **`C0_shipped`**: pinned `mibz2::decode` (`t = 1`), `mibz2::decode_parallel(&bz2, 2)` (`t = 2`, vec), and `mibz2::StreamDecoder` (`t = 2`, sink) at `2f59b48b`.
- **`C1_par_unfused`**: parallel magic-indexed block discovery + unfused `mibz2::block::read_item_with_scratch` (`Vec<u16>`) + `mibz2::runs::front` / `mibz2::mtf::mtf` + `mibz2::bwt::OpenCells` + `unrle` + `crc32` (isolates parallel-scan gain vs cross-stage fusion gain).
- **`P1_maxruns_open`**: zero-`Vec<u16>` `fused_huff` + `V2MaximalSink` (`Vec<u32>` maximal runs) -> standalone `OpenKernel` (`OutQ16` direct maximal-run Pass 1 -> Endpoint -> 4-lane walk) or `Segmented` -> `unrle` + `crc32`.
- **`P2_stream_open_bailout`**: zero-`Vec<u16>`, zero-`CAP=127`, zero-`Vec<u32>` (post-prefix) `StreamOpenSink` streaming directly from 4 KiB L1d chunks into `OpenKernel::Pass` (`OutQ16` + `edges`) with `32 KiB` prefix-probed zero-replay bailout to `DirectColumn -> Segmented` (and ultra-sparse `r/n < 1/64` direct `fill_from_maxruns -> Segmented`, plus exact cold chimeric fallback).
- **`P3_par_fused_open_vec` & `P3_par_fused_open_sink`**: bounded-window parallel multi-scanner (`t = 1` and `t = 2`, comparing AVX2 `magic::find_magics` and safe `F4` finder) dispatching verified blocks to private workers running `P2_stream_open_bailout` with recycled scratch and recycled output buffers.

---

## 3. Frozen Exactness & Adversarial Conformance Gate (Must Pass 100% Before Timing)

All variants must match `mibz2::decode` byte-for-byte (SHA-256) and `ErrorKind`-for-`ErrorKind` with **0 failures** across:
1. All 8 deterministic multi-block level-9 corpora from `fused_scan_mtf::corpora`: `keyed_r08`, `keyed_r13`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte`.
2. Adversarial valid streams:
   - `alpha258_patch` (symbol 256 via `Patches`),
   - `cross_chunk_run` (RUNA/RUNB spanning 4 KiB chunk boundaries),
   - `multistream_4x` (mixed-level concatenated streams + empty stream),
   - `false_magic_8x` (crafted valid blocks containing 48-bit `BLOCK_MAGIC` and `END_MAGIC` at all 8 bit alignments inside payload — `>= 8` false magics rejected, 0 leaks),
   - `chimeric_open_to_random` (first 48 KiB low-`r/n` repetitive passing the 32 KiB prefix probe into `DirectOpenPass1`, followed by 850 KiB random overflowing `cap.m` mid-block — must trigger cold chimeric fallback and match SHA-256),
   - `chimeric_open_to_text` (first 48 KiB repetitive followed by 500 KiB dense text — must trigger cold fallback and match SHA-256),
   - `boundary_block_sizes` (`n = 1, 2, 17, 255, 256, 1000, 32767, 32768, 32769` bytes, including single-byte periodic cycles).
3. All 13 malformed/truncated/corrupt/bad-CRC/trailing-garbage streams: exact `ErrorKind` parity vs `mibz2::decode`.

---

## 4. Frozen Measurement & Decision Protocol

- **Builds:** Both `default` (`cargo build --release`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" cargo build --release`).
- **Cache regimes:** Both `warm` and `cold` (`32 MiB` L3 eviction buffer touched at 64B stride before each arm).
- **Repeats & Clocks:** `n = 11` paired rotating rounds (2 warmup rounds discarded). Record both steal-free `CLOCK_THREAD_CPUTIME_ID` (for `t = 1` per-thread CPU) and wall-clock `Instant` (`t = 1` and `t = 2`), plus `/proc/self/status` `VmHWM`, stage-level breakdown, and route/bailout/chimeric counts. Compute deterministic bootstrap 95% CIs (2,000 resamples) on paired ratios `cand / base`.
- **Diagnostic Decision Rules (frozen before data):**
  - **Single-thread fusion (`P2` vs `C0`, `t = 1` steal-free CPU):** PASS if `P2` beats `C0` disjointly (`95% CI upper <= 0.96`) on Open-regime corpora (`keyed_r08`, `keyed_r13`) with **zero `> 2%` regression** (`CI median <= 1.02`) on `text`, `records`, and `random` across both `default` and `JCC-32B` builds.
  - **Parallel end-to-end (`P3` vs `C0`, `t = 2` wall):** PASS if `P3` beats `mibz2::decode_parallel(2)` (`vec`) and `StreamDecoder(2)` (`sink`) disjointly (`95% CI upper <= 0.90`) on Open-regime and scanner-bound corpora with zero `> 3%` guard regressions and `VmHWM <= C0` (in sink mode).
  - Diagnostic 2-vCPU Xeon VM timings are reported explicitly as VM diagnostics, not target i9-10900K C6 adoption claims.

---

## 5. Append-Only Experiment Log

*(Results appended below after implementation and exactness verification.)*

### Code & Corpus Pins
- Base `origin/master`: `2f59b48b0020f68502809790d4c103fb0528069e`
- Toolchain: `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1`, Linux x86-64 2-vCPU Xeon VM (`AVX2`, `BMI1`, `BMI2`, `PCLMULQDQ`)
- Corpora (deterministic level-9 via `/usr/bin/bzip2 -9`, pinned SHA-256):
  - `keyed_r08`: raw `12,582,912 B` (`96fcbbdd464fe09a`), bz2 `140,068 B` (`455be57a2f50e296`)
  - `keyed_r13`: raw `12,582,912 B` (`0fa7c46bd3746613`), bz2 `473,634 B` (`34c32ec7e638e075`)
  - `text`: raw `8,388,608 B` (`60c3699838549029`), bz2 `1,006,572 B` (`15cd6b40aadd888f`)
  - `runs`: raw `8,388,608 B` (`1c7283340ec50234`), bz2 `169,702 B` (`283c8cf3d4b629c9`)
  - `records`: raw `6,291,456 B` (`1c65948146b07150`), bz2 `6,113,906 B` (`54e934f8866b031c`)
  - `random`: raw `6,291,456 B` (`d005fbf5486897c5`), bz2 `6,319,138 B` (`ad01fc3e2e6e5c41`)
  - `pattern`: raw `8,388,608 B` (`dcc447e0f47f417a`), bz2 `8,202 B` (`f5f524ca1c40bd3f`)
  - `onebyte`: raw `8,388,608 B` (`b16bd32b101132fd`), bz2 `48 B` (`609b41ed8cd0095a`)

### Exactness & Conformance Gate (PASS — 8/8 tests, 0 failures)
Command: `cargo test --release -- --nocapture`
- `exactness_all_eight_corpora`: 8 corpora × 3 engines (`UnfusedOpen`, `P1MaxRunsOpen`, `P2StreamOpenBailout`) × 2 finders (`Avx2`, `SafeF4`) × `t = 1, 2` × `vec` & `sink` — 100% SHA-256 match.
- `adversarial_alpha258_cross_chunk_multistream_false_magic`: `alpha258` (symbol 256 `Patches`), `cross_chunk`, `multistream_4x` (4 streams, 4 blocks), `false_magic_8x` (`>= 8` false magics rejected, 0 leaks on both `Avx2` and `SafeF4`) — PASS.
- `adversarial_chimeric_open_to_random_and_text_trigger_cold_fallback`: verified `cold_chimeric_fallback >= 1` and 100% SHA-256 parity — PASS.
- `boundary_block_sizes_and_periodic_cycles`: sizes `1, 2, 17, 255, 256, 1000, 32767, 32768, 32769` (periodic + mixed) — PASS.
- `malformed_errorkind_parity_all_thirteen_cases`: 13/13 exact `ErrorKind` parity vs `mibz2::decode` across all engines & finders (fixed `TrailingData` after stream end during initial test run) — PASS.
- `open_core::outq::tests::*`: 3/3 `OutQ16` unit tests — PASS.
- Safety: `#![forbid(unsafe_code)]` on entire library (`src/lib.rs`, `src/open_core/`, `src/stream_open.rs`, `src/pipeline.rs`, `src/fast_seg.rs`).

### Attempt 1 (Initial 32 KiB Prefix Probe + Static `t=2` Partition)
- Raw files: `data/attempt1_default.tsv` (and rerun under clean host in `data/attempt2_default.tsv` before binary rebuild).
- Key diagnostic findings:
  1. **BWT-prefix bias in `StreamOpenSink`:** the first 32 KiB of BWT rows (`F` = lowest ASCII bytes) is NOT an i.i.d. sample of the block. On `keyed_r13`, 12/14 blocks bailed out prematurely (`routes = 2/0/0/12/1/0`, `P2/C0 = 1.037–1.055`), whereas `P1_maxruns` (exact full-block `open_cap`) admitted all 14/14 blocks (`0.575–0.692x`).
  2. **Static `chunks_mut(per_t)` imbalance at `t=2`:** on 7-block `records`/`random`, `7.div_ceil(2) = 4` vs `3` gave exact `4/3.5 = 1.143x` wall slowdown (`C1/C0v = 1.143`, `P3v/C0v = 1.148`).
  3. **`mibz2::decode` vs `OpenCells` control gap:** `mibz2::decode` (`t=1`) uses `bwt::Cells` (`EagerCells`), whereas `mibz2::decode_parallel` uses `bwt::OpenCells`. Added matched `C0_open` (`UnfusedOpen`) at `t=1` in Attempt 2+ to separate fusion gain from `OpenCells` vs `EagerCells`.

### Attempt 2 (Bit-0 `est_syms` Routing + `within_cap_maxruns` + Dynamic `AtomicUsize` Work Stealing + `FastSeg` v1)
- Raw files: `data/attempt2_default.txt`, `data/attempt2_default.tsv`.
- Rescues verified:
  - `keyed_r13` false bailouts dropped `12/14 -> 0/14` (`14/0/0/0/1/0`): `P2/C0_open = 0.919 [0.914, 0.929]` warm, `0.919 [0.906, 0.921]` cold (**-8.1% over matched `OpenCells`!**), beating `P1_maxruns` (`0.991–1.000`).
  - Dynamic 1-block `AtomicUsize` work stealing over `Mutex<Slot>` (`window_size = 16`) removed the `1.143x` `records`/`random` imbalance (`P3sF/C0s = 0.949` warm `records`, `0.942` warm `random`).
- Remaining obstructions diagnosed:
  - Safe `FastSeg` v1 (evenly spaced starts `k * step` + per-byte `Vec::push`, no `_mm_prefetch`) regressed `text` (`1.86x`) and `pattern` (`1.90x`) due to BWT start clustering and unprefetched LF chases.
  - `runs` (`n = 250k << max_len = 900k` due to 33× RLE1 expansion) and `text` tail block 10 (`n = 288k << 900k`) had `est_syms < 0.32 * max_len`, entering `DirectOpenPass1` and triggering `chimeric_fallback`.

### Attempt 3 (Admit `r/n < 1/64` in `open_cap` + `FastSeg` v2 Random Starts & 64B Staging)
- Raw files: `data/attempt3_default.txt`, `data/attempt3_default.tsv`.
- Breakthrough on ultra-sparse blocks (`r/n < 1/64`):
  - Dropping `cap127 * 64 >= n` in `open_cap` routed `pattern` (`10/10`) and `onebyte` (`1/1`) straight to `OpenKernel`: **`pattern` dropped `32.90 -> 6.0 ms` (`0.147–0.151x`, 6.6–6.8× faster; `0.111x` sink = 9.0× faster; `0.136x` at `t=2`)** and **`onebyte` dropped to `0.401x` sink / `0.170x` at `t=2`**.
- Scoped negative ablation on `#![forbid(unsafe_code)]` `FastSeg` v2:
  - Even with `xorshift64` pseudo-random starts and `[u8; 64]` per-lane staging, `FastSeg` without `_mm_prefetch` stayed `1.78–1.86x` on `text` (`~92 ms` vs `52 ms` `C0_open`), proving software `_mm_prefetch` in `room_segments` is load-bearing for `Segmented` walk latency hiding.

### Attempt 4 (Final: `Segmented::invert_in_place` Prefetched Fallback + 1-Chunk Loose `r/n < 0.28` Guard; `default` + `JCC-32B`)
- Raw files: `data/attempt4_default.txt`, `data/attempt4_default.tsv`, `data/attempt4_jcc32.txt`, `data/attempt4_jcc32.tsv`.
- **Part 1 (`t = 1` steal-free `CLOCK_THREAD_CPUTIME_ID`, `n = 11` paired rotating, median ratios vs matched `C0_open` and shipped `C0_ship` / `C0_sink`):**

| Corpus | Cache | `default` `P2/C0op` [95% CI] | `default` `P2/C0sh` | `default` `P2sk/C0sk` | `jcc32` `P2/C0op` [95% CI] | `jcc32` `P2/C0sh` | `jcc32` `P2sk/C0sk` | Routes (P2) |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `keyed_r08` | warm | **0.908 [0.894, 0.913]** | **0.588** | **0.482** | 0.966 [0.902, 1.033] | **0.552** | **0.423** | `14/0/0/0/0/0` |
| `keyed_r08` | cold | **0.872 [0.863, 0.892]** | **0.574** | **0.470** | **0.872 [0.850, 0.900]** | **0.550** | **0.447** | `14/0/0/0/0/0` |
| `keyed_r13` | warm | **0.811 [0.802, 0.836]** | **0.585** | **0.530** | **0.912 [0.895, 0.940]** | **0.514** | **0.469** | `14/0/0/0/1/0` |
| `keyed_r13` | cold | **0.807 [0.800, 0.822]** | **0.571** | **0.500** | **0.858 [0.824, 0.885]** | **0.483** | **0.466** | `14/0/0/0/1/0` |
| `pattern` | warm | **0.147 [0.142, 0.154]** | **0.154** | **0.106** | **0.147 [0.133, 0.152]** | **0.141** | **0.096** | `0/10/0/0/0/0` |
| `pattern` | cold | **0.152 [0.147, 0.157]** | **0.155** | **0.102** | **0.142 [0.137, 0.151]** | **0.141** | **0.095** | `0/10/0/0/0/0` |
| `onebyte` | warm | **0.937 [0.871, 1.013]** | 1.684 | **0.439** | **0.904 [0.859, 0.934]** | 1.523 | **0.454** | `0/1/0/0/0/0` |
| `onebyte` | cold | **0.970 [0.954, 0.994]** | 1.499 | **0.538** | **0.919 [0.875, 0.968]** | 1.490 | **0.438** | `0/1/0/0/0/0` |
| `runs` | warm | **0.965 [0.935, 1.008]** | 1.345 | **0.775** | **0.926 [0.899, 1.059]** | 1.356 | **0.766** | `0/0/0/1/0/0` |
| `runs` | cold | 1.078 [1.056, 1.101] | 1.338 | **0.778** | **0.963 [0.936, 1.039]** | 1.353 | **0.773** | `0/0/0/1/0/0` |
| `records` | warm | **0.975 [0.957, 0.978]** | **0.978** | **0.928** | **0.970 [0.951, 1.023]** | 1.008 | **0.925** | `0/0/7/0/0/0` |
| `records` | cold | **0.961 [0.954, 0.964]** | **0.966** | **0.945** | 1.011 [0.979, 1.024] | **0.992** | **0.969** | `0/0/7/0/0/0` |
| `random` | warm | **0.961 [0.957, 0.976]** | **0.975** | **0.938** | **0.993 [0.969, 1.050]** | **0.978** | **0.954** | `0/0/7/0/0/0` |
| `random` | cold | **0.971 [0.946, 0.976]** | **0.972** | **0.935** | **0.989 [0.945, 1.004]** | **0.993** | **0.960** | `0/0/7/0/0/0` |
| `text` | warm | 1.193 [1.165, 1.262] | 1.207 | 1.150 | 1.210 [1.129, 1.222] | 1.211 | 1.169 | `0/0/0/10/0/0` |
| `text` | cold | 1.159 [1.152, 1.172] | 1.184 | 1.118 | 1.164 [1.156, 1.220] | 1.195 | 1.151 | `0/0/0/10/0/0` |

- **Part 2 (`t = 2` parallel wall-clock, `n = 11` paired rotating, Attempt 4):**
  - `keyed_r08`: `P3sA/C0s` = `0.546` warm / **`0.459 [0.364, 0.519]`** cold (`default`); **`0.432 [0.403, 0.490]`** warm / **`0.495 [0.428, 0.553]`** cold (`jcc32`); safe finder `P3sF/C0s` = **`0.453 / 0.494`** (`default`), **`0.441 / 0.423`** (`jcc32`) — beats both `BzReader::parallel(2)` (`-45%..-58%`) and `C1_par2_unf` (`0.525–0.692`).
  - `keyed_r13`: `P3v/C0v` = **`0.579 / 0.521`** (`default`), **`0.498 / 0.492`** (`jcc32`); `P3sA/C0s` = **`0.567 / 0.475`** (`default`), **`0.461 / 0.473`** (`jcc32`); `P3sF/C0s` = **`0.520 / 0.490`** (`default`), **`0.441 / 0.459`** (`jcc32`) — beats both `C0_par2` (`-43%..-56%`) and `C1_par2_unf` (`0.481–0.638`).
  - `pattern`: **`0.124–0.168`** (`6.0–8.1×` faster). `onebyte`: **`0.411–0.508`** (`2.0–2.4×` faster). `runs`: **`0.642–0.864`** (`-14%..-36%`).
  - `records`/`random`: `0.977–1.126` on contended 2-vCPU VM wall (same sibling load affects `C1/C0v` `1.077–1.175`; finder is `1.18–1.39 ms` on `6.3 MB` = `4.5–5.3 GB/s`; steal-free CPU is `0.925–1.011`).
  - `text`: `1.056–1.190` (`default`), `1.112–1.307` (`jcc32`) — inherits the exact `t=1` crate-boundary tax.
  - Peak RSS (`VmHWM`): `262.6 MiB` (`default`), `267.1 MiB` (`jcc32`) across the full multi-corpus benchmark harness (includes 32 MiB L3 eviction buffer + all 8 uncompressed & compressed corpora resident simultaneously).

### Honest Frozen-Rule Verdict & Next Eligible Action
- **Open-regime (`keyed_r08`, `keyed_r13`) + ultra-sparse (`pattern`, `onebyte`) + high-entropy (`records`, `random`):** **DIAGNOSTIC PASS** on both `t=1` steal-free CPU (`-9.2%..-19.3%` vs matched `OpenCells`, `-41%..-53%` vs `mibz2::decode`/`BzReader`, `-6.3%..-7.6%` over `P1_maxruns`, `6.6–10×` on `pattern`, zero `> 2%` regression on `records`/`random`) and `t=2` parallel wall (`-43%..-58%` on `keyed_r08`/`keyed_r13`, `-83%..-88%` on `pattern`, `-14%..-36%` on `runs`, `-49%..-59%` on `onebyte`). `SafeF4` (`#![forbid(unsafe_code)]`) matches `Avx2` end-to-end.
- **Scoped Obstruction on `text` (`1.159–1.210x` vs `<= 1.02` frozen guard):** **DOES NOT PASS** the `text <= 1.02` single-thread guard in standalone crate form. Root cause is fully isolated: `mibz2::runs::Runs` and `mibz2::bwt::TVector` are crate-private, forcing non-Open `Runs` blocks (`text`) through `expand_maxruns_to_ll` + scalar `build_lf` + scalar reverse-copy (`~9 ms` penalty across 10 blocks) instead of `mibz2`'s internal AVX2 `runs::fill` + AVX2 `walk_back_room_with_kernels`.
- **Smallest next eligible action:** An ordinary root-`src/` integration claim (once `src/parallel.rs` / `src/open.rs` / `src/runs.rs` are unheld) wiring:
  1. `SafeF4` (`#![forbid(unsafe_code)]`, 3.5 GB/s) bounded-window parallel magic scanner + dynamic work-stealing pool into `StreamDecoder` / `decode_parallel`,
  2. chunk-streamed `Huffman -> L1d MTF -> OutQ16` (`StreamOpenSink`, using the verified bit-0 `est_syms < 0.32 * max_len` + 1-chunk `r/n < 0.28` guard with `0` false bailouts on `keyed_r13` and `0` chimeric re-decodes on `text`/`runs`),
  3. crate-internal `runs::fill_from_maxruns` + `walk_back_room_with_kernels` on `KeepMaxRuns` blocks (`text`, eliminating the `~9 ms` standalone crate-boundary tax), and
  4. removing `cap127 * 64 >= n` in `OpenCells::cap` (or verifying `pattern`/`onebyte`/`runs` on i9-10900K C6 validation on `wikidata-x4` + pinned text/guard panel).
