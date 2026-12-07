# Pre-Data Protocol: Zero-Memset Monotonic OutBuf, Strided Direct-Clamped Chase, and Unified Header-Routed Open Composition

- **Investigation:** `decoder-composition--zero-memset-clamped-direct-open`
- **Programme:** `decoder-composition` (entry base `origin/master` `1f1083a072e01fb0acadbf7d3b203788c9e55ca4`)
- **Mechanisms:**
  1. `monotonic-outbuf-swar-unrle-outq`
  2. `strided-direct-clamped-chase`
  3. `unified-u128-directp32-header-routed-open`
- **Draws on (provenance only):**
  - `research/composition-probes/zero-handover-header-routed-nonopen@1f1083a0` (#2483: pre-Huffman header routing `V3_rescue` `32%/21%/210pm` + `cap8 + SegGate` dual-route L3-bounded pool curing `text` `-30%`)
  - `research/composition-probes/packed32-limit-l2-overlay-open@1f1083a0` (#2485: compile-time-`BITS` `chase_batch_const::<K, BITS>`, `K=8`, `LIMIT ∈ {16, 24, 32}`, `SLAB=8 KiB`, `-12%..-15%` vs `#2391` and `-55.6%` `L3_2M` misses, `PARTIAL` solely from `+3.5..5.6 MiB` `VmHWM` at `8–12T`)
  - `research/composition-probes/aos4-packed32-direct-tape-open@1f1083a0` (#2487: `DirectPacked32NoPairs`, `DirectTapeChase`, `Aos4` vs `Aos6`, `NoClearOutqSmart` `460 KiB` floor exposing residual `7.89M` `memset` writes = `20.4%` of all `Dw`)
  - `research/composition-probes/a6b-selective-intern-and-overlay-compose@1f1083a0` (#2484: `Aos6Hot + 1 KiB u128 PerChFull` + persistent `0..256` literals eliminating `Orig24K` `24 KiB` `.fill(0)`)
  - `research/composition-probes/l2-tiled-frontend-outq-compose@1f1083a0` (#2486: exact `open_cap` sandwich `lo <= cap127 <= lo + (n - lo)/127` and causal D1/L2 attribution showing `Chase` `48.5%`, `Spell+RLE+CRC` `13.1%`, `Memset/Copy` `12.7%`, `Induced` `8.7%`)
  - `research/composition-probes/packed-word-emitter-interaction@1f1083a0` (#2489: cycle-tape direct emission anatomy)
- **Safety contract:** `#![forbid(unsafe_code)]` across 100% of the standalone probe crate (`research/composition-probes/zero-memset-clamped-direct-open/`). Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, `bench/cooperative/`, or `frontier/atlas/catalog.json`. Zero physical i9 workstation spend while `workstation-podman-housing` (PR #2482) is pending deployment.

---

## 1. Research Questions & Causal Hypotheses

Today's completed composition investigations (`#2483`–`#2489`) independently solved major slices of the zero-handover decoder, yet left three explicit obstructions and an uncomposed gap:

1. **The `OutQ16` `memset(0)` vs RSS Dilemma (`#2485` vs `#2487`):**
   - `#2485` eliminated per-block `OutQ16` `memset(0)` using an eager `560 KiB/worker` `shared_u16`, adding `+1.5..2.5 MiB` at `8–10T` (`VmHWM`).
   - `#2487` kept `OutQ16` inside `out` (`0 B` extra heap) and introduced `NoClearOutqSmart` (`460 KiB` floor), yet **still burned `7.89M` `__memset_avx2` writes (`20.4%` of all program writes)** because `out.clear()` + `mibz2::rle::unrle(&slab, out, k)` shrinks `out.len()` to `~486 KiB` after every Open block, forcing `out.resize(900_016, 0)` to re-zero `~414 KiB` on the next block.
   - **Q1 / H1 (`monotonic-outbuf-swar-unrle-outq`):** Does replacing `&mut Vec<u8>` output slots with `MonotonicOutBuf { buf: Vec<u8>, valid_len: usize }` (where `buf.len()` never shrinks once initialized to high-water mark `>= 900_000`) paired with a 100% safe SWAR `u64` 2×-unrolled exact 4-byte-run detector (`unrle_swar_into_slice` writing directly into `&mut buf[out_pos..]`) eliminate `>= 90%` of recycled-slot `__memset_avx2` writes at **`0 B` extra worker heap**, and how does its net Callgrind `Ir`/`Dw`/`L2`/`L3` and paired dual-build VM CPU compare against `NoClearOutqSmart + mibz2::rle::unrle` (`#2487`) and `SharedU16 + mibz2::rle::unrle` (`#2485`)?

2. **The `chase` Padding vs Bounds-Check & Copy Dilemma (`#2485` vs `#2487`):**
   - `#2485`'s `chase_batch_const::<8, BITS>` eliminated all `K` inner-loop bounds checks and replaced 3-uop `shr %cl` with 1-uop `shr $BITS`, but forced power-of-2 `edges` padding (`1,024 KiB` on any `m > 131,072` block -> `+1.0..1.5 MiB` at `8–10T`) AND still copied every batch through a `6 KiB` `chase_buf` (`+1.55M Ir`, `+2.5M Dw`, `+19K L2 DLmr`).
   - `#2487`'s `DirectTapeChase` eliminated `chase_buf`, but kept runtime `bits`/`mask`, `K=12` register spills, and `K` per-step bounds checks.
   - **Q2 / H2 (`strided-direct-clamped-chase`):** Does a compile-time-`BITS`, compile-time-stride-`256` direct-into-`tape` chase leaf (`chase_batch_stride256_clamped::<K, BITS>`) using branchless `table[jj[i].min(m1) as usize]` on exact-`m` `edges` (with `tape` slice `&mut tape[base..base + K*256]` addressed by ONE base register + immediate byte displacements `0, 512, ...`, compacting in-place only on the rare `<5%` anchor-hit batches) achieve **zero inner-loop panic bounds checks in `objdump`**, **zero `chase_buf` `memcpy`**, and **zero power-of-2 `edges` padding** (`-1.0..1.5 MiB` at `8–10T`) while matching or beating pow2-masked chase at `K ∈ {8, 10}`?

3. **Uncomposed A6b & Full-Workload Synergy (`#2483` + `#2484` + `#2485` + `#2486` + `#2487`):**
   - **Q3 / H3 (`unified-u128-directp32-header-routed-open`):** Composing `#2484`'s `1 KiB u128 PerChFull` (eliminating `Orig24K`'s `24 KiB` `.fill(0)`) with `#2487`'s `DirectPacked32NoPairs` (`Aos6` vs `Aos4`), `#2486`'s exact `open_cap` sandwich, `#2485`'s `LIMIT ∈ {16, 24, 32}` + `SLAB=8 KiB`, M1, M2, and `#2483`'s pre-Huffman header-routed dual-route L3-bounded pool (`cap8 + SegGate`, `32%/21%/210pm`):
     - Simultaneously beats `C0_ship`, `C1_2391`, `C2_2483_hdr`, `C3_2485_m3_ovl`, and `C4_2487_v7_smart` on real pinned `wikidata.bz2`?
     - Cures `#2485`'s `1.074–1.116×` `8–12T` `VmHWM` gap to `<= 1.02×` of `#2436`/`C2_2483_hdr` `v_pool` (`-35%..-40%` below `#2391`)?
     - Retains 100% of `#2483`'s `-30%` `text` cure (beating `C0_ship` at 1T and 2T) with `0 B` Open kernel heap on Non-Open corpora and `0` guard regressions?

---

## 2. Exact Semantic Contract & Corpora

- **Matched Build Profile:** `[profile.release] opt-level = 3, codegen-units = 1, lto = "fat", debug = "line-tables-only"` (matching root `mibz2` `Cargo.toml`).
- **Dual-Build Discipline:** Every timed comparison runs under BOTH:
  - `default`: standard `--release`
  - `JCC-32B`: `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`
- **Corpora:**
  - **Primary real corpus:** Pinned `wikidata.bz2` (`431` blocks, `11,854,933 B` compressed, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `209,700,196 B` raw, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; built deterministically from `origin/bench-data` via `bench/wikidata.py`).
  - **Deterministic Callgrind slice:** `w00.bz2` (`37` real Wikidata blocks, `19.8 MB` raw, first window of `bench/wikidata.json`) under both `L2_256K` (`I1=32768,8,64 D1=32768,8,64 LL=262144,8,64`) and `L3_2M` (`LL=2097152,16,64`).
  - **6 Guard corpora:** Deterministic `ab gen` scale=4 (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`), verified byte-for-byte against `mibz2::BzReader` / `bzip2 -dc`.
  - **Malformed-input parity:** `13/13` malformed/edge streams checked for exact `ErrorKind` parity on both `1T` and `4T` pool (`Empty`, `BadStreamMagic`, `BadLevel`, `Truncated`, `BadBlockMagic`, `StreamCrc`, `BlockCrc`, `OrigPtrOutOfRange`, `InvalidTables`, `InvalidSelectors`, `InvalidCodeLength`, `RunUnfinished`, `ConcatenatedMultiStream`).
  - **Edge-level differential exactness:** All streamed Open blocks of `wikidata.bz2` verified exact per-edge target indices AND expanded byte strings across all A6b variants (`Aos6+Orig24K`, `Aos6+u128`, `Aos4+u128`).

---

## 3. Experimental Arms (Controls & Factorial Ablations)

All arms share the exact same binary, matched `lto = "fat"` profile, and L3-bounded zero-handover pool (`cap8 + SegGate`, except `C0_ship` = `mibz2::BzReader` and `C1_2391` = legacy un-capped `#2391` baseline):

### Controls
- `C0_ship`: Shipped `mibz2::BzReader` (`1T` / `parallel(t)`).
- `C1_2391`: Reconstructed `#2391` baseline (`OverlaidAos6 + Orig24K`, `inline16` + `lens`, `Eager` `OutQ16` `memset(0)`, `chase_batch_plain::<12>`, `SLAB=16K`, un-header-routed).
- `C2_2483_hdr`: `#2483` winner (`V3_rescue` `32%/21%/210pm` pre-Huffman header routing + `cap8 + SegGate` + `#2391` Open kernel + `#2440` `NoClearOutq`).
- `C3_2485_m3_ovl`: `#2485` winner (`OverlaidAos6 + DirectP32`, eager `560 KiB` `shared_u16`, pow2-padded `edges`, `chase_batch_const::<8, BITS>` via `chase_buf`, `LIMIT=16`, `SLAB=8K`, `cap8 + SegGate`).
- `C4_2487_v7_smart`: `#2487` winner (`OverlaidAos6 + DirectP32NoPairs`, `NoClearOutqSmart` `460 KiB` floor + `mibz2::rle::unrle`, `DirectTapeChase::<12>`, `LIMIT=16`, `SLAB=16K`, `cap8 + SegGate`).

### Mechanism Ablations (Stage 1: Callgrind + `objdump` + 1T `COLD64M` Screen)
- `A1_mono_swar`: `C4_2487_v7_smart` + **M1** (`MonotonicOutBuf` + 2×-unrolled SWAR `u64` `unrle_swar_into_slice`, `0` recycled-slot `memset`, `0 B` extra heap) — isolates M1 cleanly!
- `A2_stride_clamp_k8`: `C4_2487_v7_smart` + **M2** (`chase_batch_stride256_clamped::<8, BITS>`, exact-`m` `edges`, `SLAB=8K`) — isolates M2 (`K=8`, clamped, 0 B pow2 padding) cleanly!
- `A2b_stride_clamp_k10`: Same as `A2` with `K=10` — tests whether freeing `K-1` tape pointers unlocks 10-LFB MLP without register spills!
- `A2c_stride_pow2_k8`: Same as `A2` with pow2-masked `edges` — measures exact CPU vs RSS trade-off of `jj.min(m1)` vs `jj & mask`!
- `A3_u128_aos6`: `A2_stride_clamp_k8` + **M3** (`Aos6Hot + 1 KiB u128 PerChFull + DirectPacked32NoPairs` + `#2486` exact `open_cap` sandwich) — isolates M3 (`Aos6+u128`) cleanly!
- `A3b_u128_aos4`: Same as `A3` with `Aos4` (`16 B/node` + `1 KiB u128 PerChFull`) — tests `Aos4` vs `Aos6` with `u128`!
- `U1_unified_smart_L16`: **Full M2 + M3 + M4** (`#2483` header routing + `Aos6+u128+DirectP32` + `stride256_clamped::<K_best>` + `NoClearOutqSmart` + `mibz2::rle::unrle` + `SLAB=8K` + `LIMIT=16`).
- `U2_unified_mono_L16`: **Full M1 + M2 + M3 + M4** (`U1` + `MonotonicOutBuf` + `unrle_swar_into_slice`, `0` recycled-slot `memset`!).
- `U3_unified_mono_L24` / `U4_unified_mono_L32` (and `U3b`/`U4b` with `Aos4` or `smart` depending on Stage 1 Callgrind/M1 outcome — frozen BEFORE Stage 2 confirmation!).

---

## 4. Frozen Decision Rules (Rules 0–4)

- **Rule 0 (Exactness & Safety — Hard Gate):** `#![forbid(unsafe_code)]`; `cargo test --release`, `cargo clippy --release --all-targets -- -D warnings`, `cargo fmt --check` clean; 100% SHA-256 parity across `wikidata.bz2`, `w00.bz2`, and all 6 guards (`seq` + `par2`, `default` + `JCC-32B`); `13/13` malformed `ErrorKind` parity (`1T` + `4T`); 100% bit-exact edge target & byte parity across all streamed Wikidata Open blocks.
- **Rule 1 (Causal Mechanism Verification):**
  - M1 (`MonotonicOutBuf + unrle_swar_into_slice`): eliminates `>= 90%` of recycled-slot `__memset_avx2` `Dw` writes vs `C4_2487_v7_smart` at `0 B` extra heap. Net Callgrind `Ir`/`Dw`/`L2`/`L3` and Stage 1 paired CPU decide whether M1 enters the Stage 2 winner or is recorded honestly as a scoped `unrle_swar` vs `unrle_avx2` trade-off.
  - M2 (`chase_batch_stride256_clamped::<K, BITS>`): `objdump` confirms `0` inner-loop panic bounds checks and `0` `chase_buf` `memcpy` at `0 B` pow2 `edges` padding.
  - M3 (`Aos6/Aos4 + 1 KiB u128 PerChFull + DirectPacked32NoPairs`): zero `24 KiB` `.fill(0)` and Callgrind `Dw`/`D1mr`/`L2 DLmr` reduction verified.
- **Rule 2 (Primary Paid Performance — Stage 2 Dual-Build `default` + `JCC-32B`, `COLD64M`, `n = 7` interleaved):**
  - Stage 2 winner beats `C0_ship` by `>= 30%`, beats `C1_2391` disjointly (`CI_hi < 0.900` on `1t_cold16` and `par2` in both builds), beats `C2_2483_hdr` disjointly (`CI_hi < 0.960` on `1t_cold16` and `par2` in both builds), and matches or beats `C3_2485_m3_ovl` (`<= 1.000×` median CPU) while strictly beating `C3_2485_m3_ovl` on `8–12T` `VmHWM`.
- **Rule 3 (L3-Bounded Parallel RSS & Guard Non-Regression):**
  - Isolated-process `VmHWM` on `wikidata.bz2` at `t ∈ {1, 4, 8, 10, 12}`: strictly below `C1_2391` (`-30%..`), strictly below `C3_2485_m3_ovl` at `8–12T`, and `<= 1.02×` of `C2_2483_hdr` (`v_pool`), with `0 B` Open kernel scratch on Non-Open corpora.
  - `text` 1T and 2T `COLD64M` (`n = 7`, both builds): retains `#2483`'s `-25%..-30%` cure vs `C1_2391` and beats `C0_ship` (`<= 0.98×` 1T, `<= 0.88×` 2T).
  - `0` `VALID` regressions (`CI_lo > 1.03`) across all 6 guards × both builds (`n = 5` interleaved).
- **Rule 4 (Podman Housing & Physical Transfer Honesty):**
  - Physical Core i9-10900K transfer remains explicitly `UNKNOWN` (VM timings are diagnostic only). Zero edits to root `src/`, `bench/workstation-queue.txt`, or `bench/cooperative/`. Deliver a ready-to-wire schema-2 cooperative physical i9 plan in `REPORT.md`.

---

## 5. Finite Effort & Compute Budget

- **Total budget:** Single autonomous session (`<= 90 min` wall-clock compute across build, Stage 0 verification, Stage 1 Callgrind/`objdump`/screen, Stage 2 dual-build confirmation + `VmHWM` + guards).
- **Stop rule:** Freeze Stage 2 candidates strictly from Stage 1 Callgrind/`objdump`/screen results; report every passed, partial, or falsified mechanism honestly with full raw TSVs and pinned SHAs.
