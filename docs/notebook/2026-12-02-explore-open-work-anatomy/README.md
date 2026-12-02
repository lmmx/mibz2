# OpenCells work anatomy: `memset`/`memcpy` attribution, four-lane walk micro-opt bounds, and endpoint instruction cost

*Explore, 2 December 2026. Cold primary-source attribution, disassembly, deterministic Callgrind instruction counts, and paired warm/L3-cold timings (default + JCC-32B) on a 2-vCPU Xeon VM. Zero `src/` edits.*

## Question

PR #2178 (`9d002003`, [machine-capacity notebook](../2026-12-02-explore-machine-capacity/README.md)) established that 10 GB/s on Wikidata x4 is a total-work problem (`18.75 Ir/B` → `<= 10.3 Ir/B`, `8.9 cyc/B` → `<= 4.9 cyc/B`), with OpenCells construction (`7.64 Ir/B`, 40.7%), the four-lane walk (`3.68 Ir/B`, 19.6%), unattributed libc `memset` (`0.88 Ir/B`, 4.77%), and libc `memcpy` (`0.53 Ir/B`, 2.87%) accounting for 68% of all instructions. It also left two open questions:

1. **What causes the unattributed `185.24 M Ir` (4.77%) `memset`, and how does the parallel `decode_owned` worker path differ from single-thread `decode_block`?**
2. **Where does instruction work inside the two biggest hot functions — `<Walk>::run::<4>` (`src/open/lanes.rs:249`) and `<Kernel>::induced_with::<Narrow>` (`src/open/endpoint.rs:647`) — actually sit, and how much can safe-Rust micro-refactoring remove on unchanged `m`?**

## Fixtures and method

All measurements run on `origin/master` (`9d002003`) using `rustup run stable rustc` (`rustc 1.99.1`, `opt-level=3`, `codegen-units=1`, `target-cpu=native`, plus paired `-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`), Valgrind Callgrind 3.22 (`Ir`, deterministic), `objdump -d -C`, and nanosecond `std::time::Instant` (`n = 11` interleaved repeats, both `WARM` and 64 MiB `COLD64M` L3-thrash; `/proc/thread-self/schedstat` on this VM kernel is quantized to 4 ms jiffies and was discarded).

Synthetic OpenCells-regime fixtures generated deterministically by [`gen_corpus.py`](gen_corpus.py):

| fixture | compressed B | decoded B | ratio | full Open blks | runts | `m / n` | `comp_sha256` (16) | `raw_sha256` (16) |
|---|---:|---:|---:|---:|---:|---:|---|---|
| `open_low_rn.bz2` | 336,403 | 10,801,432 | 32.11x | 12 (`10,104,602` B) | 0 (+1 tail) | 0.0820 | `fc7f2e76ff2114a1` | `2e55754921ac4a4d` |
| `open_low_rn_runts.bz2` | 339,127 | 10,805,272 | 31.86x | 12 | 12 (`<1 KiB`) | 0.0820 | `5320a1ab841ced78` | `b55aaaa884b97d67` |
| `open_mid_rn.bz2` | 898,765 | 10,801,676 | 12.02x | 12 (`10,799,772` B) | 0 (+1 tail) | 0.1695 | `b08af19c73f9b6c0` | `f7f997ce71dcbe57` |

We also profiled clean vs runt-interleaved high-entropy synthetic Wikidata (`synth_wikidata.bz2`, `synth_wikidata_runts.bz2`, 12 full blocks) via [`profile_driver.rs`](profile_driver.rs) across `1t-clear` (`decode_block::<OpenCells>`) and `par-open` (`StreamDecoder::workers_with::<OpenCells>`, 2 workers).

---

## Finding 1: PR #2178's unattributed `memset` solved, plus 1T vs parallel `decode_owned` divergence

### Root cause of the 4.77% `memset` in `decode_block`

In `src/lib.rs:495`, `decode_block` calls `s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k)` — passing **`&mut s.ll`**, *not* the caller's `out` buffer. That is why PR #2178's `KEEP_LEN=1` on caller `out` left `memset` completely unchanged at `185.24 M Ir`.

Whenever an interleaved multistream runt (`< 1 KiB`; Wikimedia's `wikidata.bz2` has 197 runts interleaved across 233 Open blocks) decodes via `Segmented` or `Column`, it truncates `s.ll` to `< 1 KiB`. The very next full Open block then enters `construct_capped` (`src/open.rs:394`):

```rust
if out.len() < n + INLINE {
    out.resize(n + INLINE, 0);
}
```

This zero-fills `~900 KiB` of `s.ll` purely to size the `outq::Queues` staging slice — **only for `lanes::walk` (`src/open/lanes.rs:341`) to immediately call `out.clear()`** after `construct_capped` finishes!

### Deterministic Callgrind proof (`results/profile_driver_cg.txt`, `results/mem_callers.txt`)

| run (`profile_driver`) | total Ir | `__memset_avx2` Ir | share | `invert_runs` / worker `resize` | `__memcpy_avx` Ir | share | `unrle_in_place` `memcpy` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `1t_full` (`synth_wikidata`, 1T) | 373,723,586 | 2,552,078 | 0.68% | ~1.7M | 6,339,289 | 1.70% | 0 |
| `1t_runts` (`synth_wikidata_runts`, 1T) | 384,432,650 | **12,426,777** | **3.23%** | **11,605,869 (93.4%)** | 6,456,971 | 1.68% | 0 |
| `paropen_full` (`synth_wikidata`, 2W) | 404,274,760 | 7,000,121 | 1.73% | 6,118,516 (pool warm-up) | **16,662,054** | **4.12%** | **10,116,850 (2.50%)** |
| `paropen_runts` (`synth_wikidata_runts`, 2W) | 403,274,311 | 5,162,131 | 1.28% | 4,312,970 (pool warm-up) | **16,768,231** | **4.16%** | **10,120,712 (2.51%)** |
| `low_1t` (`open_low_rn`, 1T) | 130,352,268 | 2,001,219 | 1.54% | 1,165,998 (cold ramp) | 6,269,524 | 4.81% | 0 |
| `low_1t_runts` (`open_low_rn_runts`, 1T) | 138,699,176 | **11,200,236** | **8.08%** | **10,362,354 (92.5%)** | 6,288,353 | 4.53% | 0 |
| `low_par` (`open_low_rn`, 2W) | 143,226,237 | 5,969,242 | 4.17% | 4,147,721 (pool warm-up) | **9,192,456** | **6.42%** | **2,544,592 (1.78%)** |
| `low_par_runts` (`open_low_rn_runts`, 2W) | 142,191,037 | 5,722,003 | 4.02% | 3,892,247 (pool warm-up) | **9,262,219** | **6.51%** | **2,545,371 (1.79%)** |

Key conclusions from the 1T vs parallel comparison:

- **~4 pp of PR #2178's 4.77% `memset` is a 1T-only runt-truncation artefact**, not steady-state 8W work: in `src/parallel.rs:82`, `POOLED_FROM = 64 KiB` keeps runt `Vec<u8>`s out of `free_out`, so `paropen_runts` (`5.16 M Ir`) and `low_par_runts` (`5.72 M Ir`) do *not* inflate with runts (unlike 1T, which jumps **4.87x–5.60x** to `3.23%–8.08%`).
- **Residual steady-state parallel `memset`** on `low_par` (`5.97 M Ir`, 4.17%) breaks down cleanly:
  1. Cold `free_out` slot ramp in `construct_capped`: `4.15 M Ir` (2.90%; `slots × ~900 KiB` zero-filled once per pool slot, amortized over long streams to `< 0.4%` on Wikidata x4).
  2. `rle::unrle_in_place` tail zero-fill + run fills: `0.96 M Ir` (`0.67%`).
  3. `<Kernel>::walk` `out.resize(cycle_bytes, 0)` (`src/open/lanes.rs:479`): `0.40 M Ir` (`0.28%`).
  4. `induced_with::<Narrow>` `cache[..6144].fill(0)` (`src/open/endpoint.rs:788`): `0.30 M Ir` (`0.21%`).
- **Exact `memcpy` attribution:**
  - On 1T (`low_1t_runts`, `6.29 M Ir`, 4.53%): **95%+** is in `src/open/lanes.rs` — `<Walk>::run::<1..4>` `LONG` word copies (`2.68 M Ir` across 190,838 calls, `14.1 Ir/call`), `<Kernel>::walk` stitch (`2.22 M Ir` / 2,948 calls), `flush_full_chunk` (`0.98 M Ir` / 2,365 calls), and `spill_word` (`0.09 M Ir`).
  - On parallel `OpenCells` (`decode_owned`), `rle::unrle_in_place` adds **`2.54 M Ir` (1.78% on `low_par`) to `10.12 M Ir` (2.50% on `paropen_full`)** of `copy_within` `memcpy` on `shift > 0` blocks — work that 1T `decode_block` avoids because `finish()` calls `#1703` `unrle_avx2_2load` directly into caller `out`.

---

## Finding 2: Safe-Rust micro-refactoring of `<Walk>::run::<4>` is a demonstrated dead end on unchanged `m`

Disassembling production `target/release/examples/ab` showed `<Walk>::run::<4>` (`src/open/lanes.rs:249`, 19.6% of Wikidata Ir) compiles to 502 instructions with 114 `(%rsp)` stack ops and **four `call memcpy@GLIBC_2.14` calls inside the 4-lane loop** (`lanes[i].slab[o..o+wlen].copy_from_slice(word)` at `lanes.rs:281`), forcing caller-saved spills and 8 bounds checks per 4-lane iteration.

To test whether eliminating those `memcpy` calls, spills, and bounds checks in 100% safe Rust (`#![forbid(unsafe_code)]`) cuts work, [`open_work_probe.rs`](open_work_probe.rs) extracts exact OpenCells blocks and compares six byte-exact walk variants (6/6 verified byte-identical to `mibz2::decode_block` across all 24 blocks / 20.9 MB):

- **`W0` (shipped verbatim):** `for i in 0..4` + `copy_from_slice(word)` for `LONG`.
- **`W1` (inline 16B `LONG` copy):** safe 16B-chunk + overlapping-tail loop eliminating all `call memcpy`.
- **`W2` (manual 4-lane unroll + inline 16B `LONG` + `u32` bitmask):** manually unrolled lanes with power-of-2 padded `edges`/`lens`/`inline`.
- **`W3` (unified 16B `Entry16`):** packs `len` into byte 15 of `inline16`, promoting `len == 16` words to `LONG` (`168` words in `low`, `154` in `mid`), dropping the separate `lens` slice.
- **`W4` (manual 4-lane unroll + `#[cold] #[inline(never)] copy_long_cold`):** outlines the `LONG` copy behind a cold helper.
- **`W5` (shipped `W0` + `usize` power-of-2 bitmasks):** keeps `copy_from_slice(word)` for `LONG`, uses `edges[(j[i] as usize) & emask]` and `lens[code & cmask]` after `assert!(is_power_of_two())`.

### Disassembly & deterministic Callgrind `Ir` (`results/probe_cg_and_asm.txt`)

| variant | insns (base) | `(%rsp)` ops | `jcc_u` | `memcpy` calls | `low` single-pass Ir (`m=828,627`) | vs `W0` | `mid` single-pass Ir (`m=1,830,870`) | vs `W0` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`W0` (shipped)** | 534 | 126 | 33 | 4 | **24,869,692** (30.01 Ir/step) | **1.0000x** | **48,966,095** (26.74 Ir/step) | **1.0000x** |
| `W1` (inline 16B) | 308 | 62 | 18 | 0 | 28,319,574 (34.18 Ir/step) | 1.1387x | 57,179,335 (31.23 Ir/step) | 1.1677x |
| `W2` (unroll+16B) | 715 | 119 | 49 | 0 | 28,461,836 (34.35 Ir/step) | 1.1444x | 56,873,781 (31.06 Ir/step) | 1.1615x |
| `W3` (Entry16) | 702 | 111 | 40 | 0 | 33,008,101 (39.83 Ir/step) | 1.3272x | 69,145,836 (37.77 Ir/step) | 1.4121x |
| `W4` (cold LONG) | 714 | 233 | 30 | 0 (4 cold) | 31,474,012 (37.98 Ir/step) | 1.2656x | 58,796,592 (32.11 Ir/step) | 1.2008x |
| `W5` (zero-BC `usize`) | 285 | 66 | 8 | 1 | 27,975,002 (33.76 Ir/step) | 1.1249x | 56,564,009 (30.89 Ir/step) | 1.1552x |

### Paired nanosecond wall timings (`results/probe_bench.txt`, median of `n = 11` interleaved repeats, `vs_W0`)

| variant | `low` base WARM | `low` base COLD64M | `low` JCC32 WARM | `low` JCC32 COLD64M | `mid` base WARM | `mid` base COLD64M | `mid` JCC32 WARM | `mid` JCC32 COLD64M |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`W0`** | **10.398 ms** (1.000x) | **10.293 ms** (1.000x) | **9.974 ms** (1.000x) | **9.774 ms** (1.000x) | **15.281 ms** (1.000x) | **15.869 ms** (1.000x) | **14.510 ms** (1.000x) | **14.821 ms** (1.000x) |
| `W1` | 1.051x | 1.050x | 1.044x | 1.026x | 1.076x | 1.060x | 1.032x | 1.030x |
| `W2` | 1.092x | 1.096x | 1.064x | 1.039x | 1.134x | 1.130x | 1.109x | 1.097x |
| `W3` | 1.234x | 1.229x | 1.181x | 1.237x | 1.446x | 1.431x | 1.488x | 1.456x |
| `W4` | 1.107x | 1.114x | 1.074x | 1.110x | 1.136x | 1.092x | 1.121x | 1.100x |
| `W5` | 1.084x | 1.093x | 1.104x | 1.124x | 1.122x | 1.094x | 1.129x | 1.130x |

### Why every single variant (`W1`–`W5`) loses to shipped `W0`

1. **Glibc AVX2 `memcpy` is remarkably cheap (`14.1 Ir/call`):** On `open_low_rn`, `W0` calls `__memcpy_avx_unaligned_erms` `150,184` times for only `2.11 M Ir` total (`14.1 Ir/call`, using 32B AVX2 `vmovdqu`). Replacing it with a safe 16B chunk loop (`W1`/`W2`) costs `~38 Ir/call` (`+3.6 M Ir`), and outlining to `copy_long_cold` (`W4`) costs `42 Ir/call` (`6.35 M Ir`) while *still* emitting 4 `call` instructions that clobber caller-saved registers (`(%rsp)` ops *doubled* from `126` to `233`).
2. **LLVM unroll-threshold cliff (`W1`, `W5`):** Adding either the inline 16B copy (`W1`) or the `usize` bitmasks (`W5` — which did eliminate all 8 hot bounds checks, cutting `jcc_u` from `33` to `8` and total size from `534` to `285` insns) tipped LLVM's cost model so `for i in 0..4` was **no longer unrolled** (`memcpy=1` instead of `4`), spilling `e[0..3]` to the stack and adding inner-loop overhead (`+12.5%..+16.8% Ir`, `+2.6%..+13.0%` wall).
3. **Split `lens` beats unified `Entry16` (`W3`) by `-24%..-29% Ir` (`-19%..-33%` wall):** Promoting `len == 16` words to `LONG` plus merging `lens` into the 16x larger `inline16` table hurts both instruction count (`+32.7%..+41.2% Ir`) and L1d locality.

**Consequence:** Shipped `Walk::run::<4>` (`src/open/lanes.rs:249`) is at a tight safe-Rust local optimum for fixed `m`. Cutting the walk's `3.68 Ir/B` toward the 10 GB/s budget requires reducing `m` (fewer steps), not micro-refactoring `lanes.rs`.

---

## Finding 3: `<Kernel>::induced_with::<Narrow>` instruction anatomy confirms `-18.5%..-20.3% Ir` from unpacked links

Four band-exact and spelling-exact variants (`E0`–`E3`, verified 4/4 identical to `src/open/endpoint.rs` across all 24 blocks) isolate the work inside `induced_with::<Narrow>`:

- **`E0` (shipped `Narrow` + `&mut Counts`):** packed `u32` `prev`/`next` in `a[id * 4 + side]`, plus `stats` updates (`endpoint.rs:824-837`).
- **`E1` (shipped `Narrow`, no `stats`):** compiles out the dead `&mut Counts` updates (LLVM cannot DCE them today because `induced_with` is not inlined into `try_run`).
- **`E2` (unpacked `[u16; 2]` SoA links, no `stats`):** separate `prev_l/next_l/prev_r/next_r: Vec<u16>` + `width/word/bottom: Vec<u32>` + `rules: Vec<[u32; 4]>`, keeping `pairs` and `contents` dedup.
- **`E3` (`E2` without `pairs` hash table):** skips the `pairs` lookup/insert and hashes directly in `contents`.

### Deterministic Callgrind `Ir` and paired nanosecond timings (`results/probe_cg_and_asm.txt`, `results/probe_bench.txt`)

| variant | `low` Ir | vs `E0` | `low` base WARM/COLD | `low` JCC32 WARM/COLD | `mid` Ir | vs `E0` | `mid` base WARM/COLD | `mid` JCC32 WARM/COLD |
|---|---:|---:|---|---|---:|---:|---|---|
| **`E0`** | 15,108,571 | 1.0000x | 2.575 / 2.627 ms | 2.313 / 2.290 ms | 13,710,742 | 1.0000x | 2.192 / 2.188 ms | 1.918 / 2.013 ms |
| `E1` (no stats) | 14,904,463 | 0.9865x | 0.977x / 0.976x | 0.982x / 0.982x | 13,530,143 | 0.9868x | 0.973x / 0.984x | 0.983x / 0.980x |
| **`E2` (SoA links)** | **12,046,556** | **0.7973x** | **0.846x / 0.852x** | **0.873x / 0.878x** | **11,171,706** | **0.8148x** | **0.889x / 0.910x** | **0.897x / 0.873x** |
| `E3` (no `pairs`) | 12,355,092 | 0.8178x | 0.861x / 0.867x | 0.898x / 0.897x | 11,484,361 | 0.8376x | 0.912x / 0.925x | 0.943x / 0.926x |

- Dead `&mut Counts` updates (`E1`) cost only **`1.32%–1.35% Ir`** (`~1.6%–2.7%` wall) — real, but small.
- Unpacked links (`E2`) cut **`-20.27% Ir` (`low`) / `-18.52% Ir` (`mid`)** and **`-8.8%..-16.0%` wall** consistently across both builds and both cache regimes. This corroborates the instruction-work reduction pursued by `a6b-overlay-dict-route-scoped-rescue` (which overlays the unpacked structures inside `edges` to avoid `#1053`'s `+524 KiB/worker` RSS / 20 MiB L3 cliff).
- Skipping `pairs` (`E3`) regresses **`+2.6%..+2.8% Ir`** over `E2` because repeated `(wid, a)` pairs re-expand their grammar rules before `contents` deduplicates them.

---

## Reproduction

```bash
# Build release library (requires stable toolchain with cargo)
RUSTUP_TOOLCHAIN=stable cargo build --release --lib

# Generate deterministic fixtures
python3 docs/notebook/2026-12-02-explore-open-work-anatomy/gen_corpus.py target/explore-corpora

# Build profiling driver & work-anatomy probe (default and JCC-32B)
rustup run stable rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=native \
  -L dependency=target/release/deps --extern mibz2=target/release/libmibz2.rlib \
  docs/notebook/2026-12-02-explore-open-work-anatomy/profile_driver.rs -o target/profile_driver

rustup run stable rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=native \
  -L dependency=target/release/deps --extern mibz2=target/release/libmibz2.rlib \
  docs/notebook/2026-12-02-explore-open-work-anatomy/open_work_probe.rs -o target/open_work_probe_base

rustup run stable rustc --edition 2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=native \
  -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp \
  -L dependency=target/release/deps --extern mibz2=target/release/libmibz2.rlib \
  docs/notebook/2026-12-02-explore-open-work-anatomy/open_work_probe.rs -o target/open_work_probe_jcc

# Verify 6/6 walk + 4/4 endpoint parity, then run benchmarks or callgrind
./target/open_work_probe_base verify target/explore-corpora/open_low_rn.bz2
./target/open_work_probe_base verify target/explore-corpora/open_mid_rn.bz2
./target/open_work_probe_base bench-walk target/explore-corpora/open_low_rn.bz2 11
./target/open_work_probe_base bench-end  target/explore-corpora/open_low_rn.bz2 11
```

## Caveats

- Measurements ran on a 2-vCPU Xeon VM (`2.30 GHz`, AVX2/BMI2/PCLMULQDQ, no PMU) on deterministic synthetic OpenCells fixtures (`m/n = 0.0820` and `0.1695`), not on the physical i9-10900K or the private `corpora/wikidata.bz2` dump.
- `E2` uses separate heap `Vec`s in the isolated probe; on 8W i9-10900K, any production adoption must keep zero extra RSS via `edges` overlay (`a6b-overlay-dict-route-scoped-rescue`).
- The 1T `decode_block` runt-truncation `memset` fix is *not* filed as a new claim: `POOLED_FROM = 64 KiB` already insulates the production parallel path from runt truncation, and parallel pool warm-up amortizes to `< 0.4%` on Wikidata x4.
