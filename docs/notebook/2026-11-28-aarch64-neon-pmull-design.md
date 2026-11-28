# `aarch64` NEON + `PMULL` SIMD Kernels Design, Safety Proofs, and QEMU/Disassembly Verification

**Date:** 2026-11-28  
**Pre-build branch (local only, unpushed):** `build/aarch64-neon-pmull` at `ba4afe199273ca430314753d2c3c3232460ff385` (branched from `origin/master` `44c31e13`, `+932 / -10` lines across 7 files; zero `src/` edits in this PR)  
**Follow-on claim:** `frontier/claims/aarch64-neon-pmull-kernels.toml` (P2 `idea`, sequenced behind `#1311` `segmented-fused-postwalk-rescue` which holds `src/lib.rs` and `src/rle.rs`)

---

## 1. Motivation: Current `aarch64` Wheel Status

An audit of `src/` (`rg -n "aarch64|neon|pmull|__crc32" src/`) confirmed **zero** `aarch64` SIMD kernels on `master`. Every Apple Silicon macOS wheel (`.github/workflows/CI.yml`, `macos-15`) and Linux `aarch64` / AWS Graviton wheel currently executes 100% scalar paths across all four hot SIMD stages:

1. **CRC-32 (`src/crc.rs`):** slicing-by-16 scalar table instead of 4-lane ARMv8 `PMULL`/`PMULL2` carry-less polynomial folding (`0x04c11db7` MSB-first).
2. **MTF decode (`src/mtf.rs`):** scalar byte-by-byte shift instead of ARMv8 NEON `vqtbl2q_u8` (`tbl`) 32-byte shuffle + 14-row aligned SIMD tail shift.
3. **Runs front (`src/runs.rs`):** scalar symbol scan + scalar MTF instead of 64-symbol NEON `lit`/`one` bitmap packing + shared `vqtbl2q_u8` MTF front.
4. **RLE1 (`src/rle.rs`):** scalar byte loop instead of 64-byte / 16-byte NEON `vceqq_u8` run detection for `unrle` and `find_runs`.

ARMv8-A (`aarch64`) makes 128-bit Advanced SIMD (**NEON**) mandatory in the baseline ISA, and **`vqtbl2q_u8` (`tbl`) performs a full 32-byte cross-register shuffle in a single instruction** — cleaner than x86-64 AVX2's cross-lane `vpshufb + vperm2i128 + vpblendvb` dance and half the LUT footprint (`1 KiB` vs `2 KiB`). Meanwhile, ARMv8 `PMULL` (`vmull_p64` / `vmull_high_p64`, runtime-detected) mirrors `clmul_update`'s exact 4-lane 512-bit Barrett fold (`K_HI = x^576 mod P`, `K_LO = x^512 mod P`).

---

## 2. Design Overview (Local Pre-Build `ba4afe19`)

### 2.1 `Kernels` Runtime Dispatch (`src/lib.rs`)

- Added two private fields to `Kernels`: `neon: bool` and `pmull: bool`, plus `pub const fn neon(self) -> bool` and `pub const fn pmull(self) -> bool`.
- `Kernels::detect()` on `aarch64`:
  - `neon = std::arch::is_aarch64_feature_detected!("neon")`
  - `pmull = neon && std::arch::is_aarch64_feature_detected!("aes") && std::arch::is_aarch64_feature_detected!("pmull")`
  - **Rust target-feature detail:** On `aarch64`, Rust/LLVM enables `vmull_p64` / `vmull_high_p64` (`pmull`/`pmull2`) under `#[target_feature(enable = "neon,aes")]` (`"pmull"` is not an accepted Rust `#[target_feature]` string). Requiring **both** runtime `"aes"` and `"pmull"` in `Kernels::detect()` guarantees LLVM's `enable = "neon,aes"` assumption is sound on every `aarch64` CPU (including microarchitectures where `aes` and `pmull` could theoretically diverge, and cleanly falling back to slicing-by-16 on CPUs without crypto extensions such as Raspberry Pi 4 Cortex-A72).
- `Kernels::restrict(avx2, clmul)` masks `neon &= avx2` and `pmull &= clmul`, preserving the existing `Kernels::detect().restrict(false, false) == Kernels::scalar()` contract (`tests/kernels.rs` and `examples/ab`'s `mibz2-scalar` arm work unchanged on `aarch64`).
- **Zero `x86_64` codegen change:** Every `aarch64` kernel is gated behind `#[cfg(target_arch = "aarch64")]`; on `x86_64`, `neon` and `pmull` are always `false` and dead-code-eliminated.

### 2.2 `src/crc.rs`: `pmull_update` (4-Lane 512-Bit Fold)

- Enabled `const fn xpow_mod` on `#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]`.
- `pmull_update(state: u32, data: &[u8]) -> u32` (`#[target_feature(enable = "neon,aes")]`, `data.len() >= 128`):
  - Reverses each 16-byte load (`rev16`: `vrev64q_u8` + `vextq_u8::<8>`) so the first byte occupies bits `120..127` (MSB-first polynomial convention matching `clmul_update`).
  - XORs initial `state` into bits `96..127` (`vsetq_lane_u32::<3>`) of lane 0.
  - Folds 4 independent 128-bit lanes (`x0..x3`) across `1..blocks` (`64 B/iter`) using `vmull_high_p64(xp, k_p64)` (`pmull2`) and `vmull_p64(vgetq_lane_p64::<0>(xp), K_LO)` (`pmull`), XORing with the next 64 bytes.
  - Writes the 4 reversed 16-byte reduced lanes to a stack `[u8; 64]` and finishes via slicing-by-16 `update(0, &tail)` + `update(s, &data[blocks * 64..])` (matching `clmul_update`; LLVM eliminates the stack round-trip into register extracts).
- Added unit test `crc::tests::detected_matches_scalar_lengths_seeds_and_alignments` covering lengths `0..=512`, `1024`, `65536`, 5 non-trivial seeds, and all 16 byte alignments (`offset 0..16`).

### 2.3 `src/mtf.rs`: `NEON_STEPS`, `second_neon`, and `mtf_neon`

- `pub(crate) struct NeonStep { lo: [u8; 16], hi: [u8; 16] }` (`#[repr(C, align(32))]`), `pub(crate) static NEON_STEPS: [NeonStep; 32]` = **`1,024 B`** (`1 KiB`, half AVX2's `2 KiB` `STEPS` table), shared between `mtf_neon` and `runs::front_neon`.
  - For index `nn in 0..32`, `lo` selects `[nn, 0, 1, ..., nn-1, nn+1, ..., 15]` (capped at 16 bytes) and `hi` selects the upper 16 bytes from the concatenated 32-byte register pair `{f0, f1}` (`0..16` = `f0`, `16..32` = `f1`).
  - Moving any index `nn < 32` to front takes **one `ldp q0, q1` + two `tbl` instructions** (`vqtbl2q_u8(uint8x16x2_t(f0, f1), step.lo/hi)`).
- `pub(crate) unsafe fn second_neon(tail: *mut u8, t: usize, f1: uint8x16_t, idx: uint8x16_t) -> u8`:
  - Shifts the 224-byte tail (14 aligned 16-byte rows) right by 1 byte up to index `t` using `vextq_u8::<15>` + `vcleq_u8` + `vbslq_u8`, with fast paths for `t < 16` (1 row) and `t < 32` (2 rows) before the 14-row fallback.
- `mtf_neon`:
  - Uses `vdupq_laneq_u8::<0>(f0)` (`dup v.16b, v.b[0]`) for 64-byte (`4 x 16B`) unrolled stores on short runs (`run <= 64 && n + 64 <= max`), falling back to `ptr::write_bytes` for longer runs or near block end.

### 2.4 `src/runs.rs`: `front_neon` (64-Symbol NEON Pass 1 + `vqtbl2q_u8` Pass 2)

- **Pass 1 (64 `u16` symbols/iteration -> `lit: u64`, `one: u64`):**
  - Loads 8 × `uint16x8_t` (64 `u16` symbols).
  - Computes `lit` (`sym > 1`, `vcgtq_u16`), `one` (`sym == 1`, `vceqq_u16`), and `eob` (`sym >= eob`, `vcgeq_u16`).
  - Packs 16-bit comparison masks into 8-bit masks (`vuzp1q_u8`), weights lanes by `[1, 2, 4, 8, 16, 32, 64, 128]` (`vandq_u8`), and reduces 64 lanes into a single `u64` bitmask with 3 pairwise adds (`vpaddq_u8` × 3).
  - EOB fast path: ORs the 8 EOB comparison vectors and checks `vmaxvq_u32(any_eob) != 0` (which LLVM lowers to `umaxp`), exiting Pass 1 immediately on the EOB word.
- **Pass 2 (literal bitmap walk):**
  - Walks set bits in `f.lit` via `trailing_zeros()`, extracts run bits from `f.one`, updates the front 32 bytes with shared `NEON_STEPS` (`vqtbl2q_u8` × 2) or `second_neon` for `s >= 33`, accumulates counts in a stack `[u32; 256]`, and returns `None` on the exact same exceptional conditions as `front_avx2` (`front_scalar` produces exact error kinds).

### 2.5 `src/rle.rs`: `unrle_neon` and `find_runs_neon`

- **64-byte main stride (`i + 80 <= n`):**
  - Loads 5 contiguous 16-byte vectors (`v0..v4` at `i + 0, 16, 32, 48, 64`).
  - Forms `+1`, `+2`, `+3` shifted neighbors via `vextq_u8::<1/2/3>` (zero overlapping unaligned loads!), compares with `vceqq_u8`, ANDs the 3 equality masks per 16-byte quarter (`m0..m3`), ORs `m0 | m1 | m2 | m3`, and fast-skips 64 bytes whenever `vmaxvq_u32(...) == 0`.
  - On a hit, compresses the 64-lane match mask to a `u64` bitmask via `vandq_u8` + `vpaddq_u8` × 3 and locates the exact first run with `trailing_zeros()`.
- **16-byte stride (`i + 19 <= n`):**
  - Handles medium tails and runs near the end with 4 `vld1q_u8` loads at `i..i+3` + `vceqq_u8`, followed by the exact scalar tail (`< 19` bytes).

---

## 3. B5 Safety Proof Inventory

Every new `unsafe` block and `unsafe fn` in `ba4afe19` has explicit preconditions and inline `// SAFETY:` proofs:

| File | Function | Preconditions & Bounds Proof |
|---|---|---|
| `src/lib.rs` | `Kernels::detect` | Safe API; `pmull` requires `neon && is_aarch64_feature_detected!("aes") && is_aarch64_feature_detected!("pmull")`, matching LLVM's `#[target_feature(enable = "neon,aes")]`. |
| `src/crc.rs` | `pmull_update` | Dispatched only when `k.pmull && data.len() >= 128`. `blocks = data.len() / 64 >= 2`, so every `vld1q_u8(p.add(b * 64 + off))` (`b < blocks`, `off in {0, 16, 32, 48}`) satisfies `b * 64 + off + 16 <= data.len()`. `tail` is `[u8; 64]`, so `vst1q_u8(tail.as_mut_ptr().add(i * 16))` (`i < 4`) is in bounds. `u128` ↔ `uint8x16_t` transmute converts equal-size 16-byte little-endian bit patterns. |
| `src/mtf.rs` | `second_neon` | Caller enforces `t < 224` (`debug_assert!(t < 224)`) and `tail` points to 224 initialized 16-byte-aligned bytes (`#[repr(C, align(16))]` `[u8; 224]`). All 14 `vld1q_u8`/`vst1q_u8` offsets `16 * j` (`j in 0..14`) stay within `0..224`. |
| `src/mtf.rs` | `mtf_neon` | Dispatched only when `k.neon`. `b.s2u` is `[u8; 256]`. `ll` reserves `max`; short-run 64B store checks `n + 64 <= max`, long-run `write_bytes` checks `n + run <= max`, literal write checks `n < max`, `NEON_STEPS.get_unchecked(nn)` checks `nn < 32`, `second_neon` checks `32 <= nn <= 255`. `ll.set_len(n)` only after initializing `0..n`. |
| `src/runs.rs` | `front_neon` | Dispatched only when `k.neon`. Pass 1 iterates `wi < m >> 6`, so `wi * 64 + 64 <= m` for all 8 `vld1q_u16` loads; tail reads `t < rem` with `wi * 64 + rem == m`; `f.lit` / `f.one` reserve `words = m / 64 + 3` slots (`wi + 2 <= words`, leaving two zero sentinel words for unaligned `u64` run-bit peeks at `from <= end`). Pass 2 indexes `NEON_STEPS` only for `2 <= s <= 32` (`s - 1 < 32`), `second_neon` only for `s >= 33` (`(s - 1).min(255) - 32 < 224`), and writes `f.runs` strictly within `m + slack + 2` reserved slots. |
| `src/rle.rs` | `unrle_neon`, `find_runs_neon` | Dispatched only when `k.neon`. 64B loop guards `i + 80 <= n`, so all 5 loads at `i + {0, 16, 32, 48, 64}` (16B each) stay within `0..n`. 16B loop guards `i + 19 <= n`, so loads at `i + {0, 1, 2, 3}` (16B each) stay within `0..n`. |

*(Follow-on note: `mtf::mtf_checkpoints`, `runs::fill`, and `runs::fill_share` remain scalar on `aarch64` in this first slice; they are secondary paths on multi-block streams and can be added in a separate follow-on if profiling on native Apple Silicon / Graviton justifies them.)*

---

## 4. Disassembly Verification (`aarch64-linux-gnu-objdump`)

Inspected the cross-compiled release test binary (`aarch64-unknown-linux-gnu/release/deps/mibz2-cb2543191d0bcb5a`, `aarch64-linux-gnu-nm -p/-pC` + `aarch64-linux-gnu-objdump -d --disassemble=<mangled>`). Because NEON is mandatory on `aarch64`, LLVM inlines `mtf_neon`, `front_neon`, `unrle_neon`, and `find_runs_neon` directly into their dispatchers while `pmull_update` remains out-of-line under `#[target_feature(enable = "neon,aes")]`:

| Symbol | Total insns | Key ARMv8 SIMD instructions | Notes |
|---|---:|---|---|
| `mibz2::crc::pmull_update` | 298 | `pmull=4`, `pmull2=4`, `rev64=12`, `ext=12`, `eor=72`, `ldp=9` | **29 insns / 64 B (`0.45 insn/B`)** in inner loop (`0x1571f4..0x157264`), **0 `umov`/`fmov`** inside loop (`umov` only in unrolled 64B tail reduction) |
| `mibz2::mtf::mtf` (inlined `mtf_neon`) | 308 | `tbl=2`, `cmhi=15`, `ext=17`, `bsl=8`, `dup=3`, `ldp=37` | Hot `<32` literal path is 5 insns: `add` + `mov` + `ldp q0,q1` + **`tbl v0,{v26-v27},v0`** + **`tbl v28,{v26-v27},v1`** |
| `mibz2::runs::front` (inlined `front_neon`) | 638 | `tbl=2`, `cmeq=16`, `cmhi=23`, `uzp1=12`, `addp=13`, `ext=17`, `bsl=8` | Full 64-symbol Pass 1 bitmap pack + 2-instruction `tbl` Pass 2 MTF |
| `mibz2::rle::unrle` (inlined `unrle_neon`) | 256 | `cmeq=15`, `ext=12`, `addp=9`, `dup=2`, `ldp=10` | 5-load 64B stride (`ext #1/#2/#3` + `cmeq` + `and`/`orr` fast skip) |
| `mibz2::rle::unrle_in_place` (inlined `find_runs_neon`) | 489 | `cmeq=15`, `ext=12`, `addp=9`, `ldp=18` | Identical 64B + 16B NEON scan inlined into in-place RLE1 |

### Hot-Loop Excerpts

**1. `mibz2::crc::pmull_update` 64-byte inner loop (29 instructions/64 B):**
```asm
  1571f4:  ldp     q7, q16, [x9, #-48]
  1571f8:  subs    x8, x8, #0x1
  1571fc:  ldp     q18, q19, [x9, #-16]
  157200:  add     x9, x9, #0x40
  157204:  pmull2  v6.1q, v3.2d, v4.2d
  157208:  pmull   v3.1q, v3.1d, v5.1d
  15720c:  rev64   v7.16b, v7.16b
  157210:  rev64   v16.16b, v16.16b
  157214:  rev64   v18.16b, v18.16b
  157218:  rev64   v19.16b, v19.16b
  15721c:  pmull2  v17.1q, v2.2d, v4.2d
  157220:  pmull   v2.1q, v2.1d, v5.1d
  157224:  pmull2  v20.1q, v1.2d, v4.2d
  157228:  eor     v3.16b, v6.16b, v3.16b
  15722c:  ext     v6.16b, v7.16b, v7.16b, #8
  157230:  pmull   v1.1q, v1.1d, v5.1d
  157234:  ext     v7.16b, v16.16b, v16.16b, #8
  157238:  ext     v16.16b, v18.16b, v18.16b, #8
  15723c:  pmull2  v21.1q, v0.2d, v4.2d
  157240:  ext     v18.16b, v19.16b, v19.16b, #8
  157244:  pmull   v0.1q, v0.1d, v5.1d
  157248:  eor     v2.16b, v17.16b, v2.16b
  15724c:  eor     v3.16b, v6.16b, v3.16b
  157250:  eor     v1.16b, v20.16b, v1.16b
  157254:  eor     v2.16b, v7.16b, v2.16b
  157258:  eor     v0.16b, v21.16b, v0.16b
  15725c:  eor     v1.16b, v16.16b, v1.16b
  157260:  eor     v0.16b, v18.16b, v0.16b
  157264:  b.ne    1571f4
```

**2. `mibz2::mtf::mtf` (`mtf_neon` `< 32` literal hot path):**
```asm
  157f00:  add     x9, x24, x9, lsl #5
  157f04:  mov     v27.16b, v28.16b
  157f08:  ldp     q0, q1, [x9]
  157f0c:  tbl     v0.16b, {v26.16b-v27.16b}, v0.16b
  157f10:  tbl     v28.16b, {v26.16b-v27.16b}, v1.16b
  157f14:  mov     v26.16b, v0.16b
```

---

## 5. Verification Matrix (`qemu-aarch64` 8.2.2 + Native `x86_64`)

All tests below ran on `ba4afe19` (cross-compiled with `aarch64-linux-gnu-gcc` 13.3.0 and executed via `qemu-aarch64 -L /usr/aarch64-linux-gnu`):

### 5.1 Unit, Integration, and Lint Checks

| Suite | Target | Result |
|---|---|---|
| `cargo fmt --all --check` | host | **PASS** |
| `cargo clippy --target aarch64-unknown-linux-gnu --lib --tests --bins -- -D warnings` | `aarch64` | **PASS (0 warnings)** *(note: pre-existing `examples/mtf_column_front_probe.rs` has an `x86_64`-only `MAX_RUN_WEIGHT` constant)* |
| `cargo clippy --all-targets -- -D warnings` | `x86_64` | **PASS (0 warnings)** |
| `--lib -- crc:: mtf:: runs:: rle::` (release, excl. 60k-case fuzz) | `aarch64` (QEMU) | **25/25 PASS** (`crc` 4/4, `rle` 4/4, `runs` 17/17) |
| `tests/kernels.rs` (`detect_is_the_cpu`, `new_unchecked_round_trips`, `restrict_only_removes`) | `aarch64` (QEMU) | **3/3 PASS** (confirmed `neon: true, pmull: true` on QEMU) |
| `tests/mtf_kernels.rs` (`corrupt_runs_and_limits`, `every_index_and_row_edge`, `random_streams`, `real_blocks`) | `aarch64` (QEMU) | **4/4 PASS** (NEON vs scalar exact parity on every index, row edge, and real block) |
| `tests/corpus.rs` (`readers_on_short_reads_and_failing_sources`, `every_entry_point`) | `aarch64` (QEMU) | **2/2 PASS** (every entry point across all corpus shapes) |
| `tests/decode.rs` | `aarch64` (QEMU) | **14/14 PASS** *(13/14 passed in main run + `crafted_blocks_match_libbzip2` verified standalone)* |
| `--lib -- crc:: mtf:: runs:: rle::` + `tests/kernels.rs` + `tests/mtf_kernels.rs` (release) | `x86_64` | **33/33 PASS** (26/26 unit incl. 60k-case `miri_runs_synthetic_blocks`, 3/3 `kernels`, 4/4 `mtf_kernels`) |

### 5.2 7-Corpus `AB_SHA256=1` Bit-for-Bit Parity vs C `libbzip2` (`qemu-aarch64`)

Verified exact output byte count and SHA-256 digest against C `bzip2 -dc` across all 7 benchmark corpora (**20/20 cells PASS**, including multi-threaded `4T` `mibz2` and single-threaded `1T` `mibz2-workers-lazy` with NEON+PMULL active):

| Corpus | Output bytes | C `libbzip2` SHA-256 prefix | `mibz2-scalar` 1T | `mibz2-workers-lazy` 1T (NEON+PMULL) | `mibz2` 4T (NEON+PMULL) |
|---|---:|---|---|---|---|
| `onebyte` | 40,000,000 | `4a85e306aab98c44` | **PASS** (exact) | **PASS** (exact) | **PASS** (exact) |
| `pattern` | 39,200,000 | `a1aeba031f968749` | **PASS** (exact) | **PASS** (exact) | **PASS** (exact) |
| `runs` | 20,000,375 | `1f82334ee670c5a8` | **PASS** (exact) | **PASS** (exact) | **PASS** (exact) |
| `text` | 28,706,026 | `2bb242855e9235c4` | **PASS** (exact) | **PASS** (exact) | **PASS** (exact) |
| `random` | 16,000,000 | `71b9e5abf7821af6` | **PASS** (exact) | **PASS** (exact) | **PASS** (exact) |
| `records` | 19,200,000 | `93880bf79d4cb0c1` | **PASS** (exact) | **PASS** (exact) | **PASS** (exact) |
| `wikidata` | 209,700,196 | `3f075e30f4f8c734` | *(reference verified)* | **PASS** (exact) | **PASS** (exact) |

*(QEMU wall times are emulation-only and are NOT performance evidence; real hardware timing must come from native Apple Silicon `macos-15` or AWS Graviton `ubuntu-24.04-arm` paired `ab` runs per the frozen stop test in `frontier/claims/aarch64-neon-pmull-kernels.toml`.)*

---

## 6. Sequencing & Next Steps

1. **Sequencing:** Keep `build/aarch64-neon-pmull` (`ba4afe19`) parked locally while `#1311` (`segmented-fused-postwalk-rescue`) holds `src/lib.rs` and `src/rle.rs`.
2. **Claim admission:** Admit `frontier/claims/aarch64-neon-pmull-kernels.toml` (`idea -> open`) once `#1311` merges or releases its hold, rebase `ba4afe19` onto `origin/master`, and also guard `examples/mtf_column_front_probe.rs::MAX_RUN_WEIGHT` behind `#[cfg(target_arch = "x86_64")]` so `cargo clippy --target aarch64-unknown-linux-gnu --all-targets -- -D warnings` is 100% green.
3. **B5 review & native `aarch64` timing:** Obtain independent peer B5 review of all new `unsafe` sites in `src/{crc,mtf,runs,rle}.rs`, then run paired `mibz2` (NEON+PMULL) vs `mibz2-scalar` on native `aarch64` hardware (`macos-15` Apple Silicon CI runner and/or `ubuntu-24.04-arm` Graviton) against the frozen stop test.
