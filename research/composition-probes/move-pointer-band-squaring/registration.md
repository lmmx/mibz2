# Pre-Data Registration: Zero-Sort Run-Space Interval Squaring & Direct Move-Pointer Band-Native Contraction

- **Investigation:** `decoder-composition--move-pointer-band-squaring`
- **Programme:** `decoder-composition` (drawing on `frontier/atlas/products/2026-12-01-labelled-band-composition.md`, `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md`, and `src/open.rs`)
- **Mechanism:** `runspace-band-squaring-move-pointer`
- **Base commit (`origin/master`):** `2f59b48b0020f68502809790d4c103fb0528069e`
- **Status:** FROZEN PRE-DATA (committed before any corpus census, prototype build, or timing measurement)

## 1. Question & Exact Contract

Can **zero-sort $O(M)$ run-space interval squaring** ($B_1 \to B_2 \to B_4 \to B_8 \to B_{16}$, plus adaptive width-gated squaring $B_{\text{adapt}}$) equipped with **direct Nishimoto–Tabei move pointers** `(dest_band, dest_off)`, **inline fixed/variable-width emitted words**, and **predecessor-guarded multi-lane stitching** construct and execute a paid inverse-BWT challenger directly from `mibz2::runs::Runs` (zero `4n` row array, zero last-column `ll` materialisation on run-route blocks) that:

1. Eliminates the shift-6 directory search obstruction observed in `v5_band_native_k8` (`transport-geometry-word-intervals.md` §5 item 3, where `E` inflated `3.3x` despite `3.22x` smaller memory), and
2. Approaches or beats shipped `mibz2::bwt::OpenCells` on paid `C+E` (and full worker `M+C+E+R`) on held-out Wikidata Open blocks while keeping memory in run-space (`<= 1.50x` `OpenCells`, avoiding `4n`)?

### Exact Semantics
- Input: either `mibz2::runs::Runs` (produced by `mibz2::runs::front`) plus `(n, orig_ptr)` or raw `(L, counts, orig_ptr)` for any finite byte array $L \in \Sigma^n$ ($n \ge 1$, `0 <= orig_ptr < n`), with **no** single-cycle, primitive, or valid-BWT assumption.
- Output: byte-for-byte identical to `mibz2::bwt::walk` (and `walk_back` with `repeat_cycle`) for every finite bijection, including multi-cycle, periodic, fixed-point, $n < k$, and $\gcd(n, k) > 1$ inputs.
- Full worker contract (`M+C+E+R`): `mibz2::runs::front` -> inverse BWT -> `mibz2::rle::unrle_in_place` -> `mibz2::crc::crc32_bzip2` must match `mibz2::decode` byte-for-byte and CRC-for-CRC on every block.
- Safety & isolation: `#![forbid(unsafe_code)]`, standalone crate under `research/composition-probes/move-pointer-band-squaring/` depending only on `mibz2` (`path = "../../.."`, `features = ["moonshot"]` to read `Runs::records()`), zero edits to root `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.

## 2. Matched Controls & Pinned Inputs

### Controls (real combined execution, never summed percentages)
1. `ctrl_mibz2_open_runs`: shipped `mibz2::bwt::OpenCells::invert_runs` (primary Open-regime production control; reads `Runs` directly).
2. `ctrl_mibz2_seg_runs` / `ctrl_mibz2_seg_col`: shipped `mibz2::bwt::Segmented::invert_runs` / `Segmented::invert` (dense & fallback production control).
3. `ctrl_shift_dir_k8`: shift-6 binary-search directory consumer running on the **exact same** $B_8$ bands as `mp_k8`, isolating the direct move-pointer vs shift-directory mechanism.

### Pinned Corpora (SHA-256 verified before running; identical to #2257 / #2264)
- **Primary (`wikidata.bz2`, `origin/bench-data` `a0692452`):** SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` — `233` production-admitted Open blocks split `117` train (Stage 1 dev) / `116` held-out (Stage 2 confirmation, `104,398,845` B).
- **Dense panel (`2fed5f18`, `bench/text_knee.py`):**
  - `docs_md-base.bz2`: `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks, `11,469,536` B)
  - `src_rs-base.bz2`: `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks, `8,174,142` B)
  - `repo_json-base.bz2`: `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks, `9,459,265` B)
- **Synthetic guards (`24` blocks, deterministic xorshift64 seed `20261202`):** `8` uniform random (`100 KB`), `8` long-run (`200 KB`), `8` periodic (`100 KB`).

## 3. Measurement Contract & Controls

- **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3). Local timings are diagnostic and never target-machine i9-10900K qualification.
- **Placement & timing:** Pinned to CPU 0 (`taskset -c 0`); nanosecond thread CPU time via `/proc/thread-self/schedstat` field 0 (`#![forbid(unsafe_code)]`) recorded alongside monotonic wall time in every raw TSV. Cell validity: control thread-CPU `max/min <= 1.25` (otherwise `VOID`, retained append-only).
- **Builds:**
  1. `baseline`: default `cargo build --release`
  2. `native`: `RUSTFLAGS="-C target-cpu=native"`
  3. `jcc32`: `RUSTFLAGS="-C target-cpu=native -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"` (Intel JCC-erratum alignment control)
- **Cache states:** `WARM` (reused buffers across blocks) and `COLD_64M` (64 MiB streaming buffer flush before every arm-round).
- **Repeats:** Stage 1 dev screens `n = 5` interleaved order-rotating rounds on `117` train blocks; Stage 2 confirmation `n = 7` interleaved order-rotating rounds on `116` held-out blocks + dense + guards.
- **Full cost accounting:** Charge every stage (`C`: run-coalescing + all squaring passes + anchor guard splitting + move-pointer pass; `E`: multi-lane walk + stitching; `R`: RLE1 + CRC-32; peak live allocated bytes of band tables + scratch vs `OpenCells` scratch/tables).

## 4. Planned Variant Progression (Append-Only Within This Investigation)

1. **Stage 0 (Proof verification & run-space census):** Exhaustive finite verifier for Theorems 1–4 (`510` binary $n=1..8$, `363` ternary $n=1..5$, `1,000` seeded multi-cycle/periodic $n \in [1, 256]$) + structural census of $M_k / r_1$, chase-step distribution, $d$-balancing overhead, and adaptive width-gated band reduction across `k in {1, 2, 4, 8, 16, 32}`.
2. **Stage 1 (Dev arms on `117` train blocks):**
   - `v1_mp_k8_1lane` / `v1_mp_k8_4lane` / `v1_mp_k8_8lane`: uniform $k=8$ (`u64` inline word), zero-sort $O(M)$ squaring $B_1 \to B_2 \to B_4 \to B_8$, direct move pointers, predecessor-guarded multi-lane stitching.
   - `v2_mp_k16_4lane` / `v2_mp_k16_8lane`: uniform $k=16$ (`u128` inline word).
   - `v3_mp_soa_k8` / `v3_mp_soa_k16` + $d$-balancing ablation: SoA layout separating compact navigation records `(dest_band, dest_off, len)` from inline words + compact `u32`-indexed squaring (reducing cache footprint during both `C` and `E`).
   - `v4_mp_adapt`: Theorem 4 adaptive width-gated squaring ($B_4 \to B_{\text{adapt}(4,8)}$ or $B_8 \to B_{\text{adapt}(8,16)}$ keeping narrow bands $\ell < \tau$ unsplit while doubling wide bands).
   - Additional distinct rescue variants motivated by Stage 1 `C`/`E` cost pricing (e.g., $k=4$ / $k=12$ / hybrid band-coalescing / prefetch-friendly lane count) recorded append-only in `LOG.md` before timing.
3. **Stage 2 (Frozen confirmation):** Best candidate(s) + controls on `116` held-out Wikidata blocks, `34` dense blocks, and `24` guard blocks across `baseline`, `native`, and `jcc32`, both `WARM` and `COLD_64M`, measuring `C`, `E`, `C+E`, full `M+C+E+R`, and exact memory footprint.

## 5. Frozen Decision Rules (Strict C2)

- **Rule 0 (Exactness — mandatory):** `0` failures across all `510` binary + `363` ternary + `1,000` seeded random finite bijections; `0` byte or CRC mismatches across all `233` Wikidata + `34` dense + `24` guard blocks.
- **Rule A (Mechanism confirmation — Move-pointer vs shift-directory):** On `116` held-out Wikidata Open blocks at matched depth ($k=8$), direct move-pointer `E` achieves `<= 0.50x` (`>= 2.0x` faster) of `ctrl_shift_dir_k8` with zero repeat overlap in `4/4` valid `{baseline, native} x {WARM, COLD_64M}` cells.
- **Rule B (Paid decoder challenger vs `OpenCells`):** Selected champion's paid `C+E` achieves `<= 0.95x` of `ctrl_mibz2_open_runs` with zero repeat overlap in `4/4` valid `{baseline, native} x {WARM, COLD_64M}` cells (corroborated on `jcc32`), with peak allocated bytes `<= 1.50x` `ctrl_mibz2_open_runs`.
  - If Rule B fails while `E < OpenCells_E`, record the exact `C` vs `E` break-even gap and scoped obstruction honestly (never relabeling `E`-only as a paid win).
- **Rule C (Full `M+C+E+R` & guard safety):** Report exact full-worker `M+C+E+R` ratio vs `OpenCells` on held-out Wikidata, and verify dense + guard corpora incur `0` mismatches and clean fallback/admission behaviour.

## 6. Finite Budget

- **Time budget:** 90 minutes active wall time from acquisition (`15:32Z` to at latest `17:02Z`, ensuring clean integration, departure, and custody verification before the batch's `17:18Z` deadline).
- **Resource budget:** Local 2-vCPU VM only; zero paid cloud runs, zero workstation queue entries, zero root-default changes.
