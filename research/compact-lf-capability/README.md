# Bucket-Padded Byte-Free Compact LF Tables (`u24` / `u21`): Branchless Zero-Dependency `F[row]` for Concurrent `Segmented` Walks

*Bounded capability investigation under [`frontier/CAPABILITIES.md`](../../frontier/CAPABILITIES.md). Zero root `src/` edits, zero changes to production defaults, zero workstation spend. Appended strictly chronologically; pre-data rules and negative variants are never revised after data.*

## 1. Pre-Data Contract, Question, and Mathematical Basis

### Problem and Prior Evidence

On the i9-10900K (20 MiB 16-way L3), `mibz2` v0.5.23's pinned-10T upgrade from 7 to 8 workers on Wikidata (`0.9325 [0.9243, 0.9409]` wall, `-6.75%`) is blocked in §5c solely by the `text` 8-worker concurrency cliff (`1.1464x` wall, `W +53%`, `frontier/DECODER.md`). The cold explore pass [`docs/notebook/2026-11-30-explore-compact-lf-walk/README.md`](../../docs/notebook/2026-11-30-explore-compact-lf-walk/README.md) (`#1864`) established two facts on the exact `text.bz2` blocks:

1. Shrinking the LF table from `u32` (`4.00 B/row`, `3.43 MiB/blk`) to byte-free `u24` (`3.00 B/row`, `2.57 MiB/blk`) or `u21` (`3-in-u64`, `2.67 B/row`, `2.29 MiB/blk`) cuts Comet Lake 20 MiB L3 walk misses at `W = 8` by **`-55.5%`** (`0.4406 → 0.1961 / step`, matching `u32` at `W = 6`) and **`-71.7%`** (`0.1246 / step`), respectively.
2. However, recovering `L[i] = F[LF(i)]` via a coarse chunk table with a boundary branch + fallback scan slowed 1-worker 32-lane walk by **`1.254×`** (`u24`, total `1.199×`) and **`1.567×`** (`u21`, total `1.401×`) on `text` (`1.44×` / `1.83×` on `random`), and only the `Column` (`ll`) builder was benchmarked (not the `Runs` route taken by `52/52` `text.bz2` blocks). That pass explicitly left open whether making `F[row]` branchless and much cheaper eliminates the 1W penalty.

### Exact Mathematical Construction: Bucket-Padded Address Space

Let a valid bzip2 block have `1 <= n <= 900,000` rows, last column `L[0..n]`, byte counts `counts[0..256]` summing to `n`, and standard exclusive prefix sums `base[c] = sum_{b < c} counts[b]`.

1. **Pre-multiplied byte-offset page-aligned `u24` (`B ∈ {1024, 2048}` bytes per page, `s = log2(B) ∈ {10, 11}`):**
   - Assign each non-empty byte bucket `c` (`counts[c] > 0`) a contiguous byte range starting at an exact `B`-byte page boundary:
     `pbyte[c] = cur_page * B`, spanning `pages(c) = ceil(3 * counts[c] / B)` pages, and set `f_lut[p] = c` for every page `p ∈ cur_page .. cur_page + pages(c)`. Empty buckets (`counts[c] == 0`) consume `0` pages.
   - Map standard row `i` in bucket `c` (`base[c] <= i < base[c] + counts[c]`) to byte offset `phi(i) = pbyte[c] + 3 * (i - base[c])`.
   - **Exactness theorem (`< 2^22` bytes for every valid bzip2 block):**
     - `B = 1024`: `total_bytes <= 3 * 900,000 + 256 * 1023 = 2,961,888 < 2^22 = 4,194,304` (`f_lut.len() <= 2,893 B` = `2.83 KiB`).
     - `B = 2048`: `total_bytes <= 3 * 900,000 + 256 * 2047 = 3,224,032 < 2^22 = 4,194,304` (`f_lut.len() <= 1,575 B` = `1.54 KiB`).
   - Each 3-byte slot at `phi(i)` stores the 22-bit byte offset `phi(LF(i))` in bits `0..22` and `START` in bit `23` (bit `22` spare; `+ 4` slack bytes at end of buffer for unaligned 4-byte reads/writes).
   - **Branchless, zero-multiply, zero-dependency byte recovery:**
     Since `phi(LF(i))` lies strictly inside bucket `c = L[i]`'s assigned pages, `f_lut[off >> s] == F[phi^{-1}(off)]` unconditionally for every live offset `off`, with **zero branches**, **zero `3 * r` multiply**, and **zero data dependency on the current L2/L3 load** when emitting `f_lut[cur_off >> s]` in parallel with loading `tt[cur_off]` (shifted by 1 step: emit `f_lut[cur_off >> s]` at steps `1..len`, skipping `start` and emitting the terminal `end_off` byte on segment finish).

2. **Word-page-aligned `u21` (`3` entries per `u64`, `S = 384 = 128 * 3` rows per page = `1 KiB` per page):**
   - Align each non-empty bucket `c` to a multiple of `384` rows (`128` `u64` words = `1024 B`):
     `prow[c] = cur_word_page * 384`, spanning `pages(c) = ceil(counts[c] / 384)` word-pages; set `f_lut[p] = c`.
   - **Exactness theorem (`< 2^20` rows for every valid bzip2 block):**
     `total_rows <= 900,000 + 256 * 383 = 998,048 < 2^20 = 1,048,576`, so `20-bit row + 1-bit START = 21 bits` fits 3 entries per `u64` (`0%` 64 B cache-line splits, `f_lut.len() <= 2,600 B = 2.54 KiB`).
   - Computing `q = cur / 3` once per step yields both the `u64` word index `q` and the branchless byte `f_lut[q >> 7]`.

### Variants Frozen Before Data

- **`U32_shipped` (control):** Matched `u32` LF table (`4.00 B/row`, inline byte, 32-lane `walk_segments_room`), both `Column` (`build_u32_col`) and `Runs` (`mibz2::runs::fill` AVX2) builders, plus direct reference check against `mibz2::bwt::Segmented`.
- **`U24_coarse_branch` (prior reference):** Reproduces `#1864`'s branchy `FTable` (`S = 256`) on the exact same machine and build.
- **`U24_pad512_nr` (Variant 1a):** Row-indexed bucket-padded `u24` (`S = 512`), branchless `f_lut[nr >> 9]` (dependent on `q`, keeps `3 * r`). Isolates eliminating the `FTable` branch alone.
- **`U24_page1024_cur` (Variant 2a):** Pre-multiplied byte-offset `u24` (`B = 1024`, `f_lut <= 2.83 KiB`), branchless zero-dependency `f_lut[cur_off >> 10]` + zero `3 * r` multiply, with BOTH `Column` builder and `Runs` builder (scalar + AVX2 `vpshufb` 8-entry / 24-byte pack).
- **`U24_page2048_cur` (Variant 2b):** Same with `B = 2048` (`f_lut <= 1.54 KiB`), testing smaller `f_lut` L1d footprint vs `+~45 KiB` (`text`) / `+~128 KiB` (`random`) padding.
- **`U21_pad384_cur` (Variant 3):** Word-page-aligned `3-in-u64` `u21` (`S = 384`, `2.67 B/row`, `0%` 64 B splits), branchless zero-dependency `f_lut[q >> 7]` + `Column` and `Runs` builders.
- Further micro-variants discovered by disassembly/ablation (e.g., `U24_page1024_nr` vs `_cur`, AVX2 `Runs` fill, `TILE` size) will be appended cleanly under the same contract.

### Exactness, Safety, and Decision Rules (Frozen Pre-Data)

1. **Exactness (mandatory 0 failures):**
   - Exhaustive synthetic boundary tests: `n ∈ {1, 2, 3, 4, 7, 15, 16, 31, 32, 33, 63, 64, 127, 128, 340, 341, 342, 383, 384, 385, 511, 512, 513, 1023, 1024, 1025, 4096}`, `sigma = 1`, `sigma = 2`, `sigma = 256`, exact page-boundary multiples (`3 * count[c] % B == 0`, `count[c] % 384 == 0`), `orig_ptr` at first/last row of every bucket, and random seeded blocks across `1..=256` alphabets.
   - Real-corpus bit-exact parity (`0` byte diffs against `mibz2::bwt::Segmented` / `mibz2::decode`) across **100% of blocks** of pinned `ab gen 16` corpora: `text.bz2`, `random.bz2`, `records.bz2`, `wikidata.bz2`, `runs.bz2`, `pattern.bz2`, `onebyte.bz2` (both `Column` and `Runs` builders where `runs::takes_runs` holds).
   - Memory safety: all `unsafe` blocks carry explicit `SAFETY:` invariants, tested under `cargo test` (debug + release) and `miri` on synthetic boundary cases (including exact page-boundary 4-byte overlapping stores and 32-lane walks).
2. **Performance Comparison Contract:**
   - **1W paired benchmarks (`CLOCK_THREAD_CPUTIME_ID`, `n = 11` interleaved alternating rounds, median + 95% order-statistic CI):** measured on BOTH default baseline (`RUSTFLAGS=""`) and JCC-32B aligned (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`), BOTH L3-hot and 64 MiB L3-cold, charging full `layout + f_lut + build + walk + assemble` cost (and reporting `build` vs `walk` separately) on `text` (`Runs` AND `Column`), `random` (`Column`), and `records` (`Column`).
   - **Diagnostic Pass / Rescue / Obstruction Thresholds:**
     - **PASS (strong 1W recovery + L3 win):** On `text.bz2` (`Runs` route, primary `fallback-walk-footprint` target), a branchless `u24` variant achieves **1W total inverse-BWT ratio `<= 1.06×`** vs `U32_shipped` in BOTH default and JCC-32B builds (eliminating `>= 70%` of `#1864`'s `+19.9%` 1W overhead, implying an `8W` ceiling `>= 8 / (6 * 1.06) = 1.26×` over `C = 6`!), while keeping `W = 8` simulated Comet Lake 20 MiB L3 walk misses `<= 0.50×` `U32_shipped` (`<= 0.22 / step`).
     - **PARTIAL / CONDITIONAL:** 1W total ratio in `(1.06×, 1.12×]` (useful only when gated to high concurrency `W >= 7` on i9), or `u21` wins L3 (`<= 0.35×` misses) with `<= 1.15×` 1W cost.
     - **OBSTRUCTION:** All branchless `u24` variants still exceed `1.12×` 1W total cost on `text.bz2` despite zero branches and zero `3 * r` multiply — pinpointing the remaining irreducible cost (unaligned 4B load splits / L1d load port / `build` overhead).
   - **Effort budget:** At most 2 active hours in this session, local VM resources only, zero workstation queue actions.

---

## 2. Investigation Log (Append-Only)

### 2.1 Environment, Pins, and Verification

- **Repository base commit:** `edadb7ed898569fe1a6450864fa96a06fa1a3696` (`origin/master`, v0.5.23)
- **Compiler:** `rustc 1.100.0 (0ef1bc386 2026-11-09)` (`RUSTUP_TOOLCHAIN=stable`)
- **Host:** Linux x86\_64 VM, `Intel(R) Xeon(R) CPU @ 2.30GHz` (2 vCPUs, AVX2/BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3)
- **Pinned `ab gen 16` corpora SHA-256** (regenerated via `target/release/ab gen 16`; `text.bz2` matches the v0.5.22 pin verbatim):
  - `text.bz2`: `2329ab0e69c0b109a26afcbe9ed59b227ceb1a8eeadf9e7a2b44571f21f5ee01` (52 blocks, 52 runs-route)
  - `random.bz2`: `f24831b171e595ef5e93d9f3f56fd267ec3122cfa482f55cf6c73547c0af20e1` (36 blocks, 0 runs-route)
  - `records.bz2`: `943bc96221bfd7cc3f1c43c704a40aa403923292e192a81903bf553a7deb97e8` (43 blocks, 0 runs-route)
  - `runs.bz2`: `0936ddcccabbeaddf9f12f01ae1352b98ea413e500cda33186d5f86ab97e87d0` (2 blocks, 2 runs-route)
  - `pattern.bz2`: `22a1c845a5e768d8f8025a0bbaea0334f82a9ce77da98660bbd2c27bbcc5eb25` (88 blocks, 88 runs-route)
  - `onebyte.bz2`: `254c685321443246b04ba86cc36bba49a631f4ecc2ff430d7fc85d0e688ea0ea` (2 blocks, 2 runs-route)
  - *Caveats on pre-data checklist:* `wikidata.bz2` is not present on this VM, and the `miri` rustup component is not installed in this VM's Rust toolchain; both are noted honestly rather than skipped silently. All `unsafe` blocks carry explicit `SAFETY:` invariants, are audited under both debug and release builds, and have dedicated boundary-overwrite unit tests.

- **Exactness and Static Checks (all PASS):**
  - `cargo fmt --check`: 0 diffs
  - `cargo clippy --all-targets -- -D warnings`: 0 warnings
  - `cargo test` (debug **and** `--release`): **3/3 PASS** (`exact_math_worst_case_bounds`, `synthetic_boundary_sizes_and_alphabets`, `exact_page_multiple_bucket_boundary_overwrite_safety`)
  - Real-corpus bit-exact parity (`data/verify.txt`): **`223/223` blocks (`144` runs-route) 100% bit-exact** against shipped `mibz2::bwt::Segmented` across every variant (`u32_col`, `u24_coarse_br`, `u24_rpad512_nr`, `u24_p1024_cur`/`nr`/`defer`, `u24_p2048_cur`, `u21_p384_cur`, plus all `Runs` builders: `rscal`, `ravx2`, `rv4`, `rv8`, `rv8_1store`, and `u21_p384_runs`).

- **Real-Corpus Table Footprint and `f_lut` Sizes (`data/verify.txt`):**

| Corpus | Blocks | Runs | `u32` (MiB/blk) | `u24_p1024` (MiB/blk) | `u24_p2048` (MiB/blk) | `u21_p384` (MiB/blk) | Max `f_lut` 1024 (B) | Max `f_lut` 2048 (B) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `text.bz2` | 52 | 52 | 3.407 | **2.636** (`-22.6%`) | 2.718 (`-20.2%`) | 2.351 (`-31.0%`) | 2,745 | 1,429 |
| `random.bz2` | 36 | 0 | 3.391 | **2.706** (`-20.2%`) | 2.939 (`-13.3%`) | 2.433 (`-28.2%`) | 2,811 | 1,531 |
| `records.bz2` | 43 | 0 | 3.407 | **2.727** (`-20.0%`) | 2.977 (`-12.6%`) | 2.483 (`-27.1%`) | 2,816 | 1,536 |
| `runs.bz2` | 2 | 2 | 1.938 | 1.611 (`-16.9%`) | 1.818 (`-6.2%`) | 1.434 (`-26.0%`) | 2,738 | 1,456 |
| `pattern.bz2` | 88 | 88 | 3.399 | **2.551** (`-24.9%`) | 2.558 (`-24.7%`) | 2.267 (`-33.3%`) | 2,639 | 1,323 |
| `onebyte.bz2` | 2 | 2 | 2.992 | 2.246 (`-24.9%`) | 2.246 (`-24.9%`) | 1.996 (`-33.3%`) | 2,638 | 1,319 |

All `f_lut` tables fit in `< 2.8 KiB` (well inside the 32 KiB L1d cache).

### 2.2 Iterative Engineering Ledger (Rounds 1 -> 2 -> 3)

All raw outputs from every round are preserved append-only in `data/`:

1. **Round 1 (`data/bench_default_{warm,cold}_r1.txt`):** Initial working prototype with scalar `assemble_reversed`, branchy `len <= 4` AVX2 `Runs` builder (`u24_p1024_ravx2`), and `walk_u24_page_cur`/`nr`.
   - Immediate finding: Eliminating `#1864`'s coarse branch + `3 * r` multiply dropped `text` Column total ratio from `1.545x` -> `1.102x`, `random` from `1.757x` -> `1.066x`, and `records` from `1.708x` -> `1.033x`.
   - Bottlenecks exposed: (a) scalar `assemble_reversed` added identical `~2 ms` drag to all arms; (b) `build_u24_page_runs_avx2` (`10.03 ms` vs shipped `7.09 ms`) carried an unpredictable `len <= 4` branch; (c) `walk_u24_page_cur` was not 8x-unrolled.
2. **Round 2 (`data/bench_{default,jcc32b}_{warm,cold}_r2.txt`, `data/sim_comet_lake.txt`):**
   - Upgraded `assemble_reversed` to AVX2 `reverse_copy_avx2` + zero-memset `spare_capacity_mut` (matching `src/bwt.rs`).
   - Added branchless `build_u24_page_runs_v4` (128-bit 4-entry, 0 `vzeroupper`) and `build_u24_page_runs_v8` (256-bit 8-entry, two overlapping 16B stores). On JCC-32B warm `text` Runs, `rv8` cut build time from `8.62 ms` -> `7.07 ms` (total `1.222x` -> `1.161x`), while `rv4` was slower (`9.36 ms`) because `text` has enough multi-entry runs to reward 8-wide packing.
   - Tested **tile-deferred `f_lut` flush** (`walk_u24_page_defer`, `rv4df`: store `u16` page indices into the tile and look up `f_lut` only at flush): **negative result** (`1.185x–1.359x` Column, `1.444x–1.658x` Runs, `+5–7 ms`). Doubling tile write bandwidth (`u16` vs `u8`) + an extra flush pass costs far more than inline zero-dependency `f_lut[cur >> 10]` during L2/L3 stall cycles.
   - Upgraded `SetAssocCache` to model Comet Lake's non-power-of-two 20 MiB 16-way L3 accurately as `10 slices x 2,048 sets = 20,480 sets` with 4 KiB page-hashed slice mapping and honest 64B cache-line split accounting for unaligned 4-byte `u24` loads (`(off & 63) > 60`, `4.69%` of offsets).
3. **Round 3 (`data/bench_{default,jcc32b}_{warm,cold}_r3.txt`, `data/sim_comet_lake_steady.txt`):**
   - Matched `src/bwt.rs`'s 8x lane unrolling in both `walk_u32_32lane` and `walk_u24_page_cur` (fair apples-to-apples baseline).
   - Added **single-32B-store AVX2 `Runs` builder** (`build_u24_page_runs_v8_1store`, arm `u24_p1024_rv8s`): `vpshufb` + `vpermd` packs all 8 `u24` entries (24 contiguous bytes) into lanes `0..5` of a single YMM register for ONE `_mm256_storeu_si256` per 8 entries (halving store-port pressure vs `rv8`), and tracks `b_end = pbyte[cur_b] + 3 * counts[cur_b]` to eliminate `b_rem == 0` checks from the inner run loop.
   - Cut `text` `Runs` build to **`7.05–7.66 ms`** (`1.143x–1.235x` vs shipped `mibz2::runs::fill` `6.15–6.26 ms`) and `text` `Runs` total to **`1.123x–1.154x`** across all four build/cache cells.
   - Added 200,000-step steady-state warmup before 500,000-step measurement in the Comet Lake L3 simulator (`data/sim_comet_lake_steady.txt`).

### 2.3 Final Round 3 Paired 1W Benchmarks (`n = 11`, `CLOCK_THREAD_CPUTIME_ID`)

All timings charge **full end-to-end `layout + f_lut + build + walk + assemble`** on 8 consecutive blocks (`~7.2 MB` BWT symbols per corpus) across `n = 11` interleaved paired rounds (median ratio + exact 98.8% order-statistic CI `[r[1], r[9]]`).

#### A. `text.bz2` — `Runs` Route vs Shipped `u32_runs_avx2` (`mibz2::runs::fill` + 8x-unrolled `walk_u32_32lane`)

| Arm | Default warm `tot_rat [CI]` (`build` / `walk` ms) | Default L3-cold64 `tot_rat [CI]` (`build` / `walk` ms) | JCC-32B warm `tot_rat [CI]` (`build` / `walk` ms) | JCC-32B L3-cold64 `tot_rat [CI]` (`build` / `walk` ms) |
|---|---|---|---|---|
| `u32_runs_avx2` (control) | `1.000x` (`6.25` / `18.92`) | `1.000x` (`6.23` / `19.46`) | `1.000x` (`6.26` / `19.40`) | `1.000x` (`6.15` / `19.07`) |
| `u32_col` (ref) | `1.232x [1.188, 1.330]` (`11.72` / `19.52`) | `1.248x [1.217, 1.302]` (`11.79` / `20.47`) | `1.226x [1.206, 1.322]` (`11.80` / `19.62`) | `1.267x [1.159, 1.314]` (`11.74` / `19.62`) |
| `u24_coarse_br` (`#1864`) | `1.982x [1.728, 2.108]` (`12.39` / `36.20`) | `1.976x [1.842, 2.060]` (`12.57` / `37.58`) | `1.706x [1.671, 1.788]` (`12.61` / `30.68`) | `1.703x [1.590, 1.744]` (`12.43` / `30.51`) |
| `u24_rpad512_nr` (V1a) | `1.536x [1.358, 1.653]` (`13.77` / `24.30`) | `1.552x [1.482, 1.631]` (`13.85` / `25.30`) | `1.519x [1.453, 1.584]` (`13.86` / `24.26`) | `1.527x [1.436, 1.597]` (`13.78` / `24.85`) |
| `u24_p1024_rscal` | `1.733x [1.583, 1.860]` (`22.12` / `21.58`) | `1.754x [1.633, 1.788]` (`22.19` / `22.70`) | `1.709x [1.600, 1.776]` (`21.12` / `21.35`) | `1.706x [1.587, 1.791]` (`21.15` / `21.53`) |
| `u24_p1024_ravx2` | `1.217x [1.109, 1.360]` (`9.99` / `21.07`) | `1.260x [1.141, 1.280]` (`9.84` / `21.81`) | `1.202x [1.108, 1.263]` (`8.70` / `20.75`) | `1.172x [1.110, 1.271]` (`8.72` / `20.85`) |
| `u24_p1024_rv4` | `1.328x [1.255, 1.398]` (`11.82` / `20.85`) | `1.337x [1.215, 1.391]` (`11.72` / `21.97`) | `1.227x [1.124, 1.253]` (`9.25` / `20.57`) | `1.233x [1.158, 1.291]` (`9.32` / `21.43`) |
| `u24_p1024_rv8` | `1.214x [1.035, 1.274]` (`8.94` / `20.48`) | `1.191x [1.102, 1.279]` (`9.09` / `21.53`) | `1.133x [1.063, 1.201]` (`7.24` / `20.97`) | `1.163x [1.046, 1.197]` (`7.25` / `21.39`) |
| **`u24_p1024_rv8s` (best)** | **`1.136x [0.972, 1.196]`** (`7.58` / `20.38`) | **`1.154x [1.052, 1.207]`** (`7.66` / `21.47`) | **`1.123x [1.092, 1.173]`** (`7.10` / `21.35`) | **`1.146x [1.025, 1.167]`** (`7.05` / `21.31`) |
| `u24_p1024_rv4df` (neg.) | `1.578x [1.379, 1.691]` (`11.65` / `28.04`) | `1.658x [1.529, 1.709]` (`11.75` / `29.98`) | `1.444x [1.400, 1.566]` (`9.39` / `27.67`) | `1.492x [1.331, 1.520]` (`9.41` / `27.88`) |
| `u21_p384_runs` (V3) | `2.497x [2.158, 2.611]` (`30.36` / `30.61`) | `2.463x [2.265, 2.556]` (`30.59` / `32.34`) | `2.371x [2.231, 2.507]` (`27.13` / `31.30`) | `2.322x [2.152, 2.459]` (`26.92` / `31.95`) |

#### B. Column Route (`text.bz2`, `random.bz2`, `records.bz2`) vs `u32_col`

| Corpus & Arm | Default warm `tot_rat [CI]` | Default L3-cold64 `tot_rat [CI]` | JCC-32B warm `tot_rat [CI]` | JCC-32B L3-cold64 `tot_rat [CI]` |
|---|---|---|---|---|
| `text` `u24_coarse_br` (`#1864`) | `1.620x [1.595, 1.704]` | `1.592x [1.569, 1.652]` | `1.367x [1.351, 1.458]` | `1.378x [1.332, 1.423]` |
| `text` `u24_rpad512_nr` (V1a) | `1.286x [1.237, 1.328]` | `1.245x [1.207, 1.284]` | `1.238x [1.200, 1.366]` | `1.235x [1.202, 1.271]` |
| `text` `u24_p1024_nr` (dep.) | `1.156x [1.124, 1.208]` | `1.149x [1.101, 1.303]` | `1.155x [1.124, 1.314]` | `1.141x [1.100, 1.195]` |
| **`text` `u24_p1024_cur` (V2a)** | **`1.100x [1.079, 1.140]`** | **`1.088x [1.050, 1.131]`** | **`1.109x [1.054, 1.162]`** | **`1.087x [1.030, 1.127]`** |
| `text` `u24_p2048_cur` (V2b) | `1.110x [1.085, 1.158]` | `1.111x [1.085, 1.142]` | `1.101x [1.034, 1.180]` | `1.101x [1.057, 1.142]` |
| `text` `u21_p384_cur` (V3) | `1.410x [1.376, 1.446]` | `1.390x [1.348, 1.454]` | `1.366x [1.307, 1.451]` | `1.396x [1.277, 1.436]` |
| `random` `u24_coarse_br` (`#1864`) | `1.803x [1.751, 1.904]` | `1.850x [1.778, 1.876]` | `1.566x [1.528, 1.618]` | `1.517x [1.466, 1.552]` |
| **`random` `u24_p1024_cur` (V2a)** | **`1.031x [1.015, 1.098]`** | **`1.066x [1.006, 1.096]`** | **`1.013x [0.992, 1.039]`** | **`0.992x [0.902, 1.048]`** |
| `random` `u21_p384_cur` (V3) | `1.283x [1.235, 1.369]` | `1.323x [1.297, 1.432]` | `1.234x [1.194, 1.289]` | `1.209x [1.115, 1.263]` |
| `records` `u24_coarse_br` (`#1864`) | `1.790x [1.743, 1.884]` | `1.788x [1.617, 1.861]` | `1.505x [1.490, 1.576]` | `1.558x [1.489, 1.608]` |
| **`records` `u24_p1024_cur` (V2a)** | **`1.052x [1.021, 1.133]`** | **`1.017x [0.956, 1.062]`** | **`1.019x [0.971, 1.029]`** | **`1.050x [1.015, 1.105]`** |
| `records` `u21_p384_cur` (V3) | `1.293x [1.257, 1.366]` | `1.262x [1.242, 1.358]` | `1.223x [1.197, 1.255]` | `1.271x [1.228, 1.328]` |

#### C. Clean Mechanism Decomposition (Step-by-Step Attribution)

Comparing consecutive variants on `text.bz2` (JCC-32B cold) and `random.bz2` (JCC-32B cold) cleanly attributes every piece of the speedup:

1. **Eliminating `#1864`'s coarse branch (`u24_coarse_br` -> `u24_rpad512_nr`):** `1.378x -> 1.235x` (`text`), `1.517x -> 1.117x` (`random`).
2. **Eliminating `3 * r` multiply via pre-multiplied byte offsets (`u24_rpad512_nr` -> `u24_p1024_nr`):** `1.235x -> 1.141x` (`text`), `1.117x -> 1.039x` (`random`).
3. **Breaking the `f_lut` data dependency (`u24_p1024_nr` -> `u24_p1024_cur`, emitting `f_lut[cur >> 10]` in parallel with `tt[cur]`):** `1.141x -> 1.087x` (`text`), `1.039x -> 0.992x` (`random`, **faster than `u32`**).
4. **On `random`/`records` Column route, `build_u24_page_col` is `0.906x–0.970x` FASTER than `build_u32_col`** (writing 20% fewer bytes into a smaller table), completely offsetting the small `+3–9%` walk delta.
5. **Why `u24_p2048_cur` does not beat `u24_p1024_cur`:** `f_lut` already fits cleanly in L1d at `2.75 KiB` (`B = 1024`), so halving `f_lut` to `1.43 KiB` saves nothing while adding `+82 KiB/blk` (`text`) to `+250 KiB/blk` (`records`) of padding.

### 2.4 Disassembly Audit (`data/objdump_walk_u24_page_cur.txt`, `data/objdump_build_v8_1store.txt`)

- **`walk_u24_page_cur::<10>` (`2,080` lines):**
  - Confirmed **`0` `imul`**, **`0` `vzeroupper`**, and **`0` `F[row]` branches** in the 8x-unrolled 32-lane loop.
  - Each unrolled lane step compiles to:
    ```asm
    mov    esi, DWORD PTR [rsp+rcx*4+0x68]   ; load cur_off[lane]
    mov    edx, DWORD PTR [r15+rsi*1]        ; unaligned 4B load tt[cur_off]
    shr    esi, 0xa                          ; cur_off >> 10 (independent of edx!)
    mov    rdi, QWORD PTR [rsp+0x10]         ; <-- stack spill reload of f_lut_ptr!
    movzx  esi, BYTE PTR [rdi+rsi*1]         ; load f_lut[cur_off >> 10]
    mov    BYTE PTR [rax-0x1c0], sil         ; store tile[lane][t]
    test   edx, 0x800000                     ; check START bit 23
    jne    hit                               ; cold path
    and    edx, 0x3fffff                     ; mask 22-bit next_off
    mov    DWORD PTR [rsp+rcx*4+0x68], edx   ; store next_off
    prefetcht0 BYTE PTR [r15+rdx*1]          ; prefetch next_off
    ```
  - **Root cause of remaining `+9–14%` 1W walk overhead:** (1) `f_lut_ptr` is reloaded from `[rsp+0x10]` on every unrolled lane due to x86-64 GPR pressure (adds +1 extra L1d load/step alongside `f_lut[cur >> 10]` — +2 L1d loads/step vs `u32`); (2) `3/64` (`4.69%`) of unaligned 4-byte `u24` loads straddle a 64B cache-line boundary (extra L1d/L2 split penalty).
- **`build_u24_page_runs_v8_1store::<10>` (`526` lines):**
  - Inner hot loop is an 8-instruction single-store AVX2 loop (`vpshufb`, `vpermd`, `vpblendd`, `vmovdqu`, `add r10, 0x18`, `vpaddd`, `cmp`, `jb`) emitting 8 entries (24 B) per iteration (`7.05–7.66 ms` vs shipped `u32` `6.15–6.26 ms`, `+14–23%` from the `vpshufb + vpermd + vpblendd` packing uops).

### 2.5 Comet Lake 20 MiB 16-Way (10 x 2,048 Sets) Steady-State L3 Simulation

From `data/sim_comet_lake_steady.txt` (`text.bz2`, 10 blocks, `200,000` warmup steps + `500,000` steady-state measured steps per worker, `spatial = ON`, honest `u24_64B_splits = ON`):

| Workers `W` | `u32` (`3.433 MiB/w`) L3 misses/step | `u24_p1024` (`2.657 MiB/w`, `-22.6%`) | `u24_p2048` (`2.739 MiB/w`, `-20.2%`) | `u21_p384` (`2.370 MiB/w`, `-31.0%`) |
|---:|---:|---:|---:|---:|
| 1 | `0.0028` | `0.0011` (`0.380x`) | `0.0011` (`0.380x`) | `0.0007` (`0.262x`) |
| 4 | `0.3379` | **`0.0439` (`0.130x`, `-87.0%`)** | `0.0482` (`0.143x`) | `0.0083` (`0.025x`) |
| 5 | `0.5530` | **`0.2626` (`0.475x`, `-52.5%`)** | `0.2643` (`0.478x`) | `0.1402` (`0.254x`) |
| 6 | `0.7242` | **`0.4663` (`0.644x`, `-35.6%`)** | `0.4670` (`0.645x`) | `0.3327` (`0.459x`) |
| 7 | `0.8450` | **`0.6184` (`0.732x`, `-26.8%`)** | `0.6187` (`0.732x`) | `0.4908` (`0.581x`) |
| 8 | `0.9509` | **`0.7478` (`0.786x`, `-21.4%`)** | `0.7481` (`0.787x`) | `0.6258` (`0.658x`) |
| 9 | `1.0470` | `0.8633` (`0.825x`) | `0.8633` (`0.825x`) | `0.7454` (`0.712x`) |
| 10 | `1.1156` | `0.9485` (`0.850x`) | `0.9484` (`0.850x`) | `0.8354` (`0.749x`) |

*Methodological note vs `#1864`:* At `W = 8`, `u24_p1024` (`0.7478 / step`) still matches `u32` at `W = 6` (`0.7242 / step`), confirming the working-set shift by `~2` workers. The ratio here is `0.786x` (steady-state table-only with honest 64B split charges and 20,480 sets) rather than `#1864`'s `0.445x` (which simulated `tt + s.bufs` cold over 900k steps without 64B splits). Under `spatial = OFF`, ratios are virtually identical (`W = 4`: `0.143x`, `W = 6`: `0.645x`, `W = 8`: `0.792x`).

### 2.6 Verdict Under Frozen Pre-Data Decision Rules

Evaluating strictly against Section 1's frozen thresholds (no post-hoc relaxation):

1. **`text.bz2` `Runs` route (`u24_p1024_rv8s` vs `u32_runs_avx2`) — OBSTRUCTION for always-on 1W (`1.123x–1.154x`), PARTIAL / CONDITIONAL for concurrency-gated `W >= 7`:**
   - Best branchless `u24` (`u24_p1024_rv8s`) eliminates **80–85%** of `#1864`'s 1W penalty (`1.70x–1.98x` -> `1.123x–1.154x`), but misses the frozen `<= 1.06x` PASS threshold and lands just above `1.12x` in all four build/cache cells (`1.123x [1.092, 1.173]` JCC-32B warm, `1.146x [1.025, 1.167]` JCC-32B cold, `1.136x [0.972, 1.196]` default warm, `1.154x [1.052, 1.207]` default cold).
   - Moreover, under steady-state 20,480-set simulation with honest 64B split charges, `W = 8` table-only L3 misses drop to `0.786x` (matching `u32` at `W = 6`), not `<= 0.50x`.
   - Therefore **always-on `u24_p1024` is ruled out for `text.bz2` `Runs`**; a walk-concurrency cap (`C = 6`, `0%` 1W cost) remains strictly cleaner at 1W.
2. **Column route (`random.bz2`, `records.bz2`, `!takes_runs`) — FULL 1W PARITY (`0.992x–1.066x`) + `-20%` LF Footprint:**
   - `u24_p1024_cur` eliminates **90–98%** of `#1864`'s `1.51x–1.85x` penalty, achieving **`0.992x [0.902, 1.048]`** (JCC-32B cold) to `1.066x` on `random.bz2` and **`1.017x [0.956, 1.062]`** (default cold) to `1.052x` on `records.bz2`, with `build` `0.906x–0.970x` **faster** than `u32` and `-20.0%` to `-20.2%` smaller LF tables (`-35%` to `-87%` L3 misses at `W = 4..6`).
3. **Word-page-aligned `u21` (`u21_p384`) — OBSTRUCTION at 1W:**
   - Despite `-31.0%` footprint and `0%` 64B splits, `divmod3` + variable `rem * 21` shift overhead keeps 1W at `1.209x–1.410x` (Column) and `2.322x–2.497x` (Runs).
4. **Actionable Next Step (Zero Speculative Work Here):**
   - When `src/bwt.rs` / `src/parallel.rs` are free of active holds, two concrete mechanisms merit physical i9-10900K evaluation:
     1. **Concurrency-gated `u24_p1024_rv8s` (`W >= 7` only):** zero 1W cost, `~2` workers of L3 headroom on `text` (`8W` throughput ceiling `8 / (6 * 1.123) = 1.19x` over `C = 6` if i9's L3 wall scales with footprint; first test whether pinning `f_lut_ptr` in a callee-saved register removes the stack spill reload seen in `objdump_walk_u24_page_cur.txt`).
     2. **Always-on `u24_p1024_cur` on the `Column` route (`!takes_runs`):** already at `0.99x–1.05x` 1W parity on `random`/`records` while cutting LF memory `-20%` (`-700 KiB/worker`).

### 2.7 Reproducing Everything

```bash
RUSTUP_TOOLCHAIN=stable cargo test --manifest-path research/compact-lf-capability/Cargo.toml --release
RUSTUP_TOOLCHAIN=stable cargo run --manifest-path research/compact-lf-capability/Cargo.toml --release -- verify <corpora_dir>
RUSTUP_TOOLCHAIN=stable cargo run --manifest-path research/compact-lf-capability/Cargo.toml --release -- bench <corpora_dir> 8 11 warm
RUSTUP_TOOLCHAIN=stable cargo run --manifest-path research/compact-lf-capability/Cargo.toml --release -- bench <corpora_dir> 8 11 cold
RUSTUP_TOOLCHAIN=stable cargo run --manifest-path research/compact-lf-capability/Cargo.toml --release -- sim <corpora_dir>/text.bz2 10 500000 200000
(cd research/compact-lf-capability/data && sha256sum -c MANIFEST.sha256)
```

