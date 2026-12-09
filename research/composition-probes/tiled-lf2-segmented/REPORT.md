# Investigation Report: `decoder-composition--tiled-lf2-segmented`

- **Investigation ID:** `decoder-composition--tiled-lf2-segmented`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `branchless-sentinel-lf2-segmented-fusion`
- **Session:** `ee0ed99f7ff7` (`antigravity`)
- **Base commit (`origin/master`):** `e571bd7a8569b5ad14a18cd455d46caa2c661ade`
- **Frozen pre-data registration:** commit `0f6219c0bab2f5ca75e9b7c5d08435c353c4dfda` ([`registration.md`](registration.md), SHA-256 `6f06a1d83628ece3d03f41c65fb16485da2c60fadd5eb164ead9c70c92da3821`)
- **Frozen V1–V4 implementation:** commit `57d5c0c68a0318db9f3670014840358134184635` (`#![forbid(unsafe_code)]`, `cargo test --release` 4/4 PASS, `cargo clippy --release --all-targets -- -D warnings` 0 warnings)
  - `default` binary SHA-256: `1807eab45858500b9fc13fd491f851f137ef263f06ed82656bcffe37cf19193b`
  - `jcc32` binary SHA-256: `761647246a08fd59b1b192d2c1de02fcd4a08e817fcca3cccdcd5f2b61974d72`
- **Pinned corpora (SHA-256 verified before running):**
  - `docs_md-base.bz2` (`2fed5f18`): `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks, `11,469,536` B)
  - `src_rs-base.bz2` (`2fed5f18`): `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks, `8,174,142` B)
  - `repo_json-base.bz2` (`2fed5f18`): `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks, `9,459,265` B)
  - `wikidata.bz2` (`a0692452`): `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`116` held-out Open blocks)
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2/BMI2), `rustc 1.100.0 (0ef1bc386 2026-11-09)`, pinned CPU 0 (`taskset -c 0`) for 1T, unpinned 2-thread barriered pool for 2T concurrent dense contention. Local VM diagnostic measurements only; not i9-10900K adoption evidence.
- **Effort consumed:** ~1.3 active work hours (within the 1.5 h budget and before the 16:35Z cutoff).

## 1. Frozen Rule Dispositions (Strict C2 — No Retroactive Relaxation)

- **Rule 0 (Exactness & Safety): PASS (`0` failures).**
  - `#![forbid(unsafe_code)]`, `0` clippy warnings (`-D warnings`).
  - Unit tests `4/4 PASS`: `510` exhaustive binary `L` ($n=1..8$) across every `orig_ptr`, `300` seeded random multicycle/periodic `L`, `92 × 11` adversarial `RleCrcStream` split-boundary checks, `4/4` malformed-input rejections (`EmptyBlock`, `InvalidOrigPtr`, `CountsMismatch`).
  - Real-corpus + guard verification (`data/stage0_census_v4.tsv`): **`2,450 / 2,450` block-arm checks** (`34` dense + `116` held-out Wikidata + `25` synthetic guard blocks × `14` arms), `0` byte or CRC32 mismatches.
- **Rule 1 (Safe-vs-Safe Paid Composition Gate vs `c1_safe_lf1_32l_fused` / unhandicapped `c1b_safe_lf1_16l_fused`): FAIL — SCOPED OBSTRUCTION.**
  - Against originally registered `c1_safe_lf1_32l_fused`, `v4c_indep_h42_8l_fast` wins `4/4 VALID` `jcc32` cells (`0.931x–0.947x`, CI upper `< 0.98` on `3/4`: `docs_md WARM 0.935 [0.899, 0.971]`, `docs_md COLD 0.940 [0.913, 0.969]`, `repo_json COLD 0.931 [0.908, 0.956]`, `src_rs COLD 0.947 [0.905, 0.992]`), passes `guard_random` (`0.818x` via `4/4` entropy bailout), and keeps persistent table at `1.002x` of `4n`, **but misses `<= 0.95` on `default`** (`0.959x–1.017x`).
  - More decisively, **unhandicapping the safe `LF^1` control to ROB-matched `L = 16` lanes (`c1b_safe_lf1_16l_fused`)** cuts safe `LF^1` CPU `-20%..-24%` (`0.755x–0.805x` of `c1`) across all 12 cells down to `9.63–11.34 ns/B`, leaving `v4c_indep_h42_8l_fast` (`11.69–14.09 ns/B`) **`+17%..+28%` slower** than matched safe `LF^1` across every build and cache regime.
- **Rule 2 (Production `Segmented` Paid Gate vs `c0_ship_seg_rle_crc`, 1T & 2T Concurrent): FAIL — DECISIVE SCOPED OBSTRUCTION.**
  - 1T (`default` & `jcc32`, `WARM` & `COLD_64M`): `v4c_indep_h42_8l_fast` runs **`2.12x–2.40x` slower** than `c0_ship_seg_rle_crc` (`5.29–6.13 ns/B`, `unsafe` 32-lane `_mm_prefetch` `room_segments`).
  - 2T concurrent dense contention (`default`, `n = 7`, `3/3` dense corpora): `v4c_indep_h42_8l_fast` remains **`2.33x–2.39x` slower on summed CPU** and **`2.15x–2.39x` slower on wall** than `c0_ship_seg_rle_crc` (identical `92.5–95.8 MiB` `VmHWM`), proving `-45.2%` fewer walk visits does not offset the Pass 2 gather cost under 2-worker memory contention on this VM.
- **Rule 3 (Mechanistic Progression & Paid-Cost Ceiling):** Established quantitatively below.

## 2. Append-Only Variant Progression (`V1` → `V4`)

1. **Run 1 bug & diagnosis (`data/dev_run1_buggy_drain_partial.tsv`):** When `SEGMENTS_DEFAULT == L == 32`, the shortest of 32 random segments finished after ~3% of the block, exiting `while active == L` into a 1-lane serial drain (`57.6 ns/B`). Fixed immediately by setting `SEGMENTS_DEFAULT = 64` and replacing the tail drain with compacted parallel swap-remove (`while live_len > 0`). Even in Run 1, branchless sentinel `lf1[n]` `cmov` already cut Pass 2 `C` by `-21.4%..-25.3%` vs branched `c2_v6b`.
2. **Stage 1 fixed `V1–V3` screen (`data/dev_v1_v3_warm_default.tsv`, `repo_json` `VALID`):**
   - Branchless sentinel `Hot-42` + 32L + `RleCrcStream` (`v2_sent_h42_32l_fused`) cut total CPU **`-30.0%`** vs `c2_v6b_8l_sep_rle_crc` (`637.4 -> 446.2 ms`).
   - **2-sweep `<= 16`-stream tiling (`v3_tiled16_32l_fused`) falsified:** Pass 2 `C` worsened `+53%` over single-sweep sentinel (`1,176.2` vs `769.2 ms` wall) because the extra `ll` + `base` pass outweighed stream reduction.
   - **`H` sweep (`16/24/32/42`) refuted L1-dTLB as the sole Pass 2 bottleneck:** `C` stayed nearly flat across `16..42` streams (`754.6` vs `799.6 ms` wall), isolating the floor to `2x` `4n` (`3.6 MB`) L3 write bandwidth + `bpos[c1]` store-forwarding chains + scattered `lf1[x]` L3 fills.
   - **ROB-matched lane discovery:** `L = 16` beat `L = 32` by `-14.7%` on `E+R` (`1,031` vs `1,209 ms`) because safe Rust without `_mm_prefetch` cannot keep 32 loads in flight inside Haswell's 192-uop ROB and 10 LFBs.
3. **Stage 1b `V4` rescue (`data/dev_v4_warm_default.tsv`, `3/3 VALID`):**
   - `build_sentinel_indep<42>` eliminated the Pass 2 `bpos[c1] += 1` store-forwarding chain by reading `e1 = lf1[y]` sequentially (4-way unrolled, 100% data-independent across `y`, zero branches), cutting `C` another **`-25%..-33%`** vs `v2`.
   - `consume_lf2_fast<8>` eliminated inner bounds checks (`dict[wid & 2047]`, `tile[k][off & 255]` on `[u8; 258]`) and matched Haswell's ROB (`L = 8`), cutting total CPU **`-44.7%` to `-48.7%` (`1.81x–1.95x` faster)** vs `c2_v6b_8l_sep_rle_crc` (`docs_md` `566.9 -> 301.6 ms`, `repo_json` `422.0 -> 233.5 ms`, `src_rs` `416.1 -> 213.4 ms`).

## 3. Stage 2 Confirmation Results (`n = 11` Interleaved 1T, `n = 7` Concurrent 2T)

### 1T Paid End-to-End `C + E + RLE1 + CRC32` (thread CPU median ms and `ns/B`, `reps = 2` dense / `24` guards)

| Build / Cache | Corpus (`valid`) | `c0_ship_seg` (`ns/B`) | `c1_safe_32l` (`ns/B`) | `c1b_safe_16l` (`ns/B`) | `c2_v6b_8l` (`ns/B`) | `v4c_indep_h42_8l` (`ns/B`) | `v4c/c0 [95% CI]` | `v4c/c1 [95% CI]` | `v4c/c1b` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default WARM` | `docs_md` (`VALID`) | 127.9 (`5.57`) | 304.0 (`13.25`) | 231.4 (`10.09`) | 567.0 (`24.72`) | 305.8 (`13.33`) | 2.397 `[2.346,2.449]` | 0.997 `[0.979,1.016]` | 1.322x |
| `default WARM` | `src_rs` (`VALID`) | 92.0 (`5.63`) | 215.8 (`13.20`) | 171.4 (`10.48`) | 404.2 (`24.72`) | 216.2 (`13.23`) | 2.356 `[2.299,2.413]` | 1.017 `[0.992,1.042]` | 1.261x |
| `default WARM` | `repo_json` (`VOID`*) | 103.8 (`5.48`) | 252.0 (`13.32`) | 193.2 (`10.21`) | 421.2 (`22.27`) | 239.6 (`12.67`) | 2.356 `[2.275,2.439]` | 0.991 `[0.926,1.061]` | 1.240x |
| `default COLD` | `repo_json` (`VALID`) | 109.4 (`5.78`) | 258.3 (`13.66`) | 192.6 (`10.18`) | — | 250.3 (`13.23`) | 2.306 `[2.202,2.415]` | 0.988 `[0.954,1.023]` | 1.300x |
| `default COLD` | `src_rs` (`VALID`) | 100.2 (`6.13`) | 233.5 (`14.28`) | 185.5 (`11.34`) | — | 230.3 (`14.09`) | 2.258 `[2.158,2.362]` | 0.990 `[0.944,1.038]` | 1.242x |
| `default COLD` | `docs_md` (`VOID`*) | 132.1 (`5.76`) | 312.1 (`13.60`) | 234.8 (`10.24`) | — | 305.1 (`13.30`) | 2.290 `[2.261,2.320]` | 0.959 `[0.914,1.006]` | 1.299x |
| `jcc32 WARM` | `docs_md` (`VALID`) | 127.4 (`5.55`) | 299.4 (`13.05`) | 230.6 (`10.05`) | — | 284.6 (`12.41`) | 2.201 `[2.120,2.285]` | **0.935 `[0.899,0.971]`** | 1.234x |
| `jcc32 COLD` | `docs_md` (`VALID`) | 128.2 (`5.59`) | 298.7 (`13.02`) | 225.0 (`9.81`) | — | 277.1 (`12.08`) | 2.190 `[2.112,2.271]` | **0.940 `[0.913,0.969]`** | 1.232x |
| `jcc32 COLD` | `repo_json` (`VALID`) | 106.1 (`5.61`) | 240.1 (`12.69`) | 182.3 (`9.63`) | — | 221.1 (`11.69`) | 2.118 `[2.049,2.189]` | **0.931 `[0.908,0.956]`** | 1.213x |
| `jcc32 COLD` | `src_rs` (`VALID`) | 92.5 (`5.66`) | 221.6 (`13.55`) | 177.9 (`10.88`) | — | 207.8 (`12.71`) | 2.250 `[2.168,2.334]` | **0.947 `[0.905,0.992]`** | 1.168x |
| `default WARM` | `guard_random` (`VALID`) | 75.6 (`3.94`) | 135.9 (`7.08`) | 109.8 (`5.72`) | 108.3 (`5.64`) | 114.1 (`5.94`) | 1.517 `[1.476,1.560]` | **0.818 `[0.794,0.843]`** | 1.039x |
| `default WARM` | `guard_runs` (`VALID`) | 150.9 (`3.93`) | 395.7 (`10.30`) | 341.0 (`8.88`) | 371.5 (`9.67`) | 380.7 (`9.92`) | 2.523 `[2.459,2.589]` | 0.958 `[0.937,0.979]` | 1.116x |

*\*Three cells (`default WARM repo_json`, `default COLD docs_md`, plus `jcc32 WARM repo_json/src_rs` in `confirm_1t_jcc32.tsv`) exceeded `spread <= 1.25` from a single shared-VM preemption spike; all matched `VALID` companions agree within 2%.*

### 2T Concurrent Dense Contention (`default`, `n = 7`, `2` simultaneous workers, `data/confirm_2t_default.tsv`)

| Corpus (`total MB`) | `c0_ship_seg` cpu / wall | `c1b_safe_16l` cpu / wall (`vs c0`) | `v4c_indep_h42_8l` cpu / wall (`vs c0`) | `VmHWM` |
|---|---:|---:|---:|---:|
| `docs_md` (`45.88`) | `244.4 / 377.8 ms` (`5.33 ns/B`) | `422.8 / 662.5 ms` (`1.729x / 1.605x`) | `584.7 / 886.2 ms` (`2.354x / 2.145x`) | `95.8 MiB` |
| `repo_json` (`37.84`) | `200.5 / 304.0 ms` (`5.30 ns/B`) | `357.1 / 550.5 ms` (`1.755x / 1.747x`) | `489.8 / 750.8 ms` (`2.389x / 2.385x`) | `93.7 MiB` |
| `src_rs` (`32.70`) | `192.5 / 295.6 ms` (`5.89 ns/B`) | `345.8 / 532.2 ms` (`1.796x / 1.769x`) | `443.3 / 676.4 ms` (`2.331x / 2.281x`) | `92.5 MiB` |

## 4. Mechanistic Paid-Cost Proof & Scope Boundary

1. **Why two-pass `4n` `LF^2` cannot beat `Segmented` on dense corpora:** On `repo_json`/`docs_md`/`src_rs`, even after removing Pass 2's branches (`lf1[n]` sentinel `cmov`) AND removing Pass 2's `bpos` store-forwarding chain (`build_sentinel_indep`), `C` alone (`~1.9 ns/B` Pass 1 + `~3.0–3.2 ns/B` Pass 2 = **`~4.9–5.1 ns/B`**) consumes **90%–96% of shipped `Segmented`'s entire end-to-end `C + E + RLE1 + CRC32` budget (`5.3–5.8 ns/B`)** before a single walk step or RLE1/CRC byte executes. Meanwhile, `-45.2%` fewer walk visits saves only `~0.5–0.9 ns/B` in `E + R` over unhandicapped safe `LF^1` (`c1b_safe_lf1_16l_fused`) because `dict_u32` indirection + `off[k]` bookkeeping + 2-byte stores shrink effective ROB lookahead while `RleCrcStream` + segment reversal is visit-invariant.
2. **Scope boundary (what is NOT ruled out):** This scoped obstruction applies to two-pass `4n` `LF^2` (`k <= 2`) safe-Rust backward-gather composition on dense non-Open blocks. It does not rule out: (a) higher-compression products (`k >= 4–8`, e.g., `uni_16b_4k` `-70%` visits) if a sub-`1.5 ns/B` constructor avoiding a `4n` random gather pass is discovered; (b) `OpenCells`-regime selective contraction on primary Wikidata (`decoder-composition--selective-open-contraction`); or (c) `unsafe` `_mm_prefetch` + `RleCrcStream` segment fusion on `Segmented` (`decoder-composition-capability`).
