# Frozen Pre-Data Registration: `decoder-composition--tiled-lf2-segmented`

- **Investigation ID:** `decoder-composition--tiled-lf2-segmented`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `branchless-sentinel-lf2-segmented-fusion`
- **Session:** `ee0ed99f7ff7` (`antigravity`)
- **Base commit (`origin/master`):** `e571bd7a8569b5ad14a18cd455d46caa2c661ade`
- **Branch / checkpoint:** `research/tiled-lf2-segmented`
- **Owned path:** `research/composition-probes/tiled-lf2-segmented/` (zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`)
- **Draws on (pinned provenance):**
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade`
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade`
  - `src/bwt.rs@e571bd7a8569b5ad14a18cd455d46caa2c661ade`
- **Finite effort & compute budget:** `1.5` active work hours (hard departure cutoff `16:35Z`, well before the `16:52Z` run custody deadline), local 2-vCPU Xeon VM only, zero new spending, zero workstation queue actions.

## 1. Research Question & Cross-Stage Hypothesis

On dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`, `text`), `OpenCells` admits `0%` of blocks (`r/n = 0.28–0.37`) and `mibz2` executes `Segmented` (`src/bwt.rs`: sequential `build_lf` + 32-lane software-prefetched `room_segments` walk + `assemble` + `rle::unrle` + `crc::crc32`), issuing `n` random `T`-table loads per block. On the i9-10900K, concurrent dense `Segmented` walks saturate L2-fill bandwidth (`DECODER.md`, `fallback-walk-footprint`), blocking pinned-10T 8W Wikidata (`+14.6%` `text` regression).

Prior receipts established two halves of a potential cross-stage relief:
1. `#2257` (`selective-partial-contraction` Q2) proved prebuilt branchless `unified-tag16` selective contraction cuts dense consumer visits by `-68%..-71%` and consumer CPU `1.85x–2.43x` at `4n + 32..64 KiB/blk`.
2. `transport-geometry` (`v6b_lf2_runopt_8lane`) cut online constructor cost `15x–29x` via backward-gather `Hot-42` `LF^2` (`k <= 2`, `-44%..-45%` dense visits) and beat online 4-lane `FL` (`0.79–0.86x`), yet trailed shipped `Segmented` (`2.11x–2.77x` slower) for three coupled cross-stage reasons:
   - **Pass 2 branch misprediction:** `v6b` executes two data-dependent branches per byte (`if r1 < stride { ... if r2 < stride ... }`, `~15–20%` misprediction rate each on dense text);
   - **Consumer & post-walk mismatch:** `v6b` walked only `8` unprefetched lanes into `32` heap `Vec<u8>` buffers (`~2 MiB`), reversed them into `out`, and never fused `RLE1 + CRC32`, whereas `Segmented` uses `32` `TILE = 256` L1-staged lanes;
   - **Untested multi-worker contention & upstream `Runs` fusion:** neither `Runs -> lf1` fusion (eliminating `ll: [u8; n]`) nor concurrent multi-worker dense contention was measured.

**Question:** Can a `#![forbid(unsafe_code)]` cross-stage composition — (a) **branchless sentinel-guarded `Hot-H` (`H in {16, 24, 32, 42}`) / stream-tiled backward-gather `LF^2`** (using one L1-pinned sentinel `lf1[n] = (H << 20)` and `cmov` index/entry selection so cold bytes never touch cold bucket cache lines or TLB pages and Pass 2 has zero data-dependent branches), (b) **`L = 16/32`-lane `TILE = 256` room-buffered backward walk** over the `4n` table, and (c) **zero-copy segment-order fused `RLE1 + CRC32`** (eliminating `900 KiB` `ws.buf` assembly and cold L2/L3 CRC reads) — beat matched safe 32-lane `LF^1` + fused `RLE1+CRC` AND match or beat shipped `mibz2::bwt::Segmented` + `unrle` + `crc32` on dense non-Open corpora (1T warm/cold and 2T concurrent dense contention), or establish the exact mechanistic paid-cost ceiling?

## 2. Exact Semantics, Controls & Adversarial Contract

- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate (`research/composition-probes/tiled-lf2-segmented/src/`). Zero clippy warnings (`-D warnings`).
- **Exact output & error contract:** Every arm maps `(ll, counts, orig_ptr)` (and, for `Runs`-fused arms, `(runs, counts, orig_ptr)`) to `(decoded_rle1_output, bzip2_block_crc32)` — charging ALL paid stages: construction (`C`), emission (`E`), `RLE1` expansion, `CRC32`, allocation/scratch, and persistent memory.
  - Must match `mibz2::bwt::walk` + `mibz2::rle::unrle` + `mibz2::crc::crc32` byte-for-byte and CRC-for-CRC on:
    1. All `510` exhaustive binary `L` ($n = 1..8$, every `orig_ptr`) and `300` seeded random multicycle/periodic/fixed-point `L` ($n \in [2, 256]$) across `H in {16, 24, 32, 42}` and `L in {1, 8, 16, 32}`;
    2. Adversarial `RleCrcStream` boundary tests (4-byte identical runs crossing segment/tile boundaries, run-length `0, 1, 2, 255`, trailing run-length byte at EOF, single-cycle periodic blocks);
    3. All `34` pinned dense blocks (`13` `docs_md-base.bz2` `ae6b9f59...`, `10` `src_rs-base.bz2` `dd3329e2...`, `11` `repo_json-base.bz2` `d87064ec...`, commit `2fed5f18`), `116` held-out `wikidata.bz2` Open blocks (`82f65ace...`, `a0692452`), plus `5` synthetic guards (`guard_random`, `guard_runs`, `guard_periodic`, `guard_onebyte`, `guard_runt`);
    4. Explicit malformed-input rejection tests (`orig_ptr >= n`, `counts` sum != `n`, `n == 0` -> deterministic `Err`, zero panics).
- **Matched Paid Controls (all computing real RLE1-decoded bytes + block CRC32):**
  - `C0_ship_seg_rle_crc`: Shipped `mibz2::bwt::Segmented` (`build_lf` + `walk_back_room` 32-lane prefetched + `assemble` + `mibz2::rle::unrle` + `mibz2::crc::crc32`).
  - `C1_safe_lf1_32l_fused`: Matched `#![forbid(unsafe_code)]` 32-lane `TILE=256` `LF^1` room-buffered walk + identical zero-copy `RleCrcStream` (isolates `LF^2` contraction vs `LF^1` under identical safe Rust codegen).
  - `C2_v6b_8l_rle_crc`: Reconstructed `transport-geometry` `v6b_lf2_runopt_8lane` (branched Pass 2 + 8-lane consumer + `assemble` + `unrle` + `crc32`) as a direct progression reference.

## 3. Measurement Controls

- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2/BMI2), `rustc 1.100.0`. Local VM timings are diagnostic only (not i9-10900K adoption measurements).
- **Builds:** Both `default` x86-64 and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), plus `-C target-cpu=native` on confirmation.
- **Placement & cache:** 1T pinned to CPU 0 (`taskset -c 0`) in both `WARM` and `COLD_64M` (`64 MiB` cache-eviction sweep between iterations); 2T concurrent dense stress runs 2 worker threads on independent copies of the dense corpus simultaneously, reporting both aggregate wall and summed thread CPU.
- **Timing & quantization control:** Record both thread CPU time (`/proc/thread-self/schedstat` field 0) and monotonic wall time (`Instant`). Because Linux `schedstat` quantizes at `~4 ms`, dense corpus timing batches run `4x` repetitions per sample (bringing every sample to `>= 120 ms`, quantization `< 3%`) and tiny guard corpora run `32x` repetitions per sample (`>= 120 ms`).
- **Validity:** `n = 11` interleaved rotating rounds per cell (`valid` iff control `max/min <= 1.25` on thread CPU time); report median, `[min..max]`, paired ratio with 95% t-CI, zero-overlap status, exact phase split (`C_pass1`, `C_pass2`, `E_walk`, `R_rle_crc`), persistent bytes, peak scratch bytes, and process `VmHWM`.

## 4. Planned Variant Progression (append-only; freeze before each timing)

- **`V1` (`v1_sentinel_hot32_32l`):** Branchless sentinel `lf1[n]` `Hot-32` (`5 KiB` `dict_u32`) + 32-lane `TILE=256` room-buffered walk + zero-copy `RleCrcStream`.
- **`V2` (`v2_sentinel_hot42_32l`):** Branchless sentinel `lf1[n]` `Hot-42` (`8 KiB` `dict_u32`) + 8-byte run-chunk Pass 1/2 + 32-lane `TILE=256` walk + `RleCrcStream`.
- **`V3` (`v3_hot_sweep` & `v3_tiled16`):** `H in {16, 24, 32, 42}` Pareto sweep + 2-sweep `<= 16`-stream tiled gather (strictly inside L2 hardware prefetcher stream capacity) + `L in {16, 32}` lane sensitivity.
- **`V4` (`v4_rescue` — conditional on `V1..V3` phase ledger):** Distinct mechanistic rescue targeting the measured bottleneck (e.g., `Runs`-fused `lf1` skipping `ll: [u8; n]`, packed 2-byte inline / zero-dict `k=2`, or `C0`-matched safe/fused `LF^1` vs `LF^2` crossover).

## 5. Frozen Decision Rules

- **Rule 0 (Exactness & Safety):** `#![forbid(unsafe_code)]`, `0` clippy warnings, `0` byte/CRC mismatches across all exhaustive, adversarial, real-corpus (`34` dense + `116` Wikidata), guard, and malformed tests. Any failure = `STOP`.
- **Rule 1 (Safe-vs-Safe Paid Composition Gate vs `C1_safe_lf1_32l_fused`):** Selected `LF^2` challenger achieves paired thread-CPU ratio `<= 0.95` (95% CI upper `< 0.98`) across all 3 dense corpora (`docs_md`, `src_rs`, `repo_json`) in both `default` and `JCC-32B` (`WARM` & `COLD_64M`), persistent table `<= 1.03x` of `4n`, and `guard_random <= 1.05x`.
- **Rule 2 (Production `Segmented` Paid Gate vs `C0_ship_seg_rle_crc`):** Selected safe challenger achieves paired ratio `<= 0.98` across dense corpora in 1T (`default` & `JCC-32B`), OR reduces 2T concurrent dense multi-worker wall/CPU inflation vs `C0` by `>= 5%` (CI upper `<= 0.95`).
- **Rule 3 (Scoped Obstruction & Mechanistic Ledger):** If Rule 1 or Rule 2 fails after distinct rescue attempts within budget, preserve all raw runs append-only, report the exact phase-by-phase paid cost balance (`C_extra` vs `E_saved` vs `RLE1+CRC_saved`) and exact memory/concurrency observations, and name the smallest next eligible action (or scoped STOP) without relaxing any frozen threshold.
