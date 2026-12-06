# Pre-Data Protocol: `decoder-composition--aos4-packed32-direct-tape-open`

- **Investigation ID:** `decoder-composition--aos4-packed32-direct-tape-open`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Base commit (`origin/master`):** `15b8d1b3`
- **Mechanisms:**
  - `aos4-u16link-overlay-endpoint` (M1a)
  - `direct-packed32-dict-emit` (M1b)
  - `direct-tape-zero-copy-chase` (M2)
- **Draws on (provenance only):**
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool` (`#2391`, physical i9 anchor: `1,059 ms` 1T / `0.821×` shipped in `#2422`)
  - `research/composition-probes/rle-certified-packed-direct-out` (`V3B_p32_chunklong_s16`, `-31%..-33%` total `Bcm`, `-81%..-86%` indirect calls)
  - `research/composition-probes/zero-outq-forward-dense-anchor` (`C2_defoutq`, `V6c_out_nomemset`, `V6_priv_hot_outq`, eliminating `1.55 GB` per-block `memset(0)`)
  - `research/composition-probes/zero-handover-high-concurrency-pipeline` (`M2` L3-bounded zero-handover pool curing `#2422`'s 8–12T collapse and 8T guard HARM)
  - `docs/journal/2026-12-03-composition-transfer/results.md` (`#2422` physical i9-10900K transfer screen)
- **Safety & Scope:** 100% `#![forbid(unsafe_code)]` across our entire crate; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

---

## 1. Research Question

Physical i9-10900K evidence (`#2422`, `results.md`) showed that `#2391` (`V2MaximalSink` + `dense-anchor` + `dual2inl` + overlapping pool) already beats shipped `BzReader` by **`-17.9%` at 1T (`1,059 ms` vs `1,289 ms`)** and **`-6.9%` at 4T**, while exposing why its research pool collapsed at 8–12T. Reaching 10 GB/s (`<= 83.9 ms` on 10 physical cores of i9-10900K for 839 MB decoded Wikidata ×4) requires cutting per-block CPU well below `#2391`'s `1,059 ms` while keeping every worker L2/L3-lean for 8–10 core scaling.

Three concrete paid costs remain inside `#2391` + prior Dec 3 compositions (`#2391 + V6c + V3B`):
1. **Cache-line-straddling 24B `Aos6` endpoint arena (`A6b`):** `#2391`'s `AosElim` stores `[u32; 6]` = `24 B/node` (`p50 = 7,996`, `max = 12,836` -> up to `308 KiB > 256 KiB` i9 L2, straddling 64B cache lines), runs `38.3%` empty joins, and zeros/probes an `8 KiB` `pairs` cache that hits only `1.06%`. Packing `u16` links `(p0 | (n0 << 16), p1 | (n1 << 16), wd, wr)` into **`[u32; 4]` = `16 B/node` (`Aos4`)** inside the existing `&mut [u32]` `edges` overlay (automatic fallback to `Aos6` if `most > 65_535`) cuts node arena bytes `-33.3%` (`<= 205 KiB`, 100% L2-resident, 4 nodes/64B cache line, zero straddling).
2. **Duplicate `inline16` + `lens` + post-pass `PackedWord32` dictionary construction:** `rle-certified-packed-direct-out` (`V3B`) proved `PackedWord32` (`[u8; 32]` covering `1..=31 B` + inline 32B-chunk `LONG`) cuts end-to-end `Bcm` `-31%..-33%`, but had to materialize `inline16` + `lens` + `spelling` (including `17..=31 B` words) and post-convert to `words32`. Emitting **`PackedWord32` directly inside `induced_aos4_packed32`** (expanding `17..=31 B` words directly into `[u8; 32]` without `spelling` appends/truncations, padding `spelling` by `+32` zero bytes once per block) removes `inline16`, `lens`, and the `O(nw)` post-pass completely while shrinking worker heap.
3. **Double-copy `chase_buf -> tape` in Phase A (`cycle_tape.rs`):** `#2391`'s `chase_batch` writes all `26.57M` Wikidata codes into `chase_buf: Box<[[u16; 256]; 16]>` (`8 KiB`) and then copies every code via `tape.extend_from_slice` (`~53.1M` wasted memory ops + `Vec` realloc/bounds overhead). **`DirectTapeChase`** chases `K = 12` lanes directly into contiguous `K × CHASE_BATCH` slices of pre-sized `arena.tape`, compacting lanes `1..K` in place inside the L1d-hot `6 KiB` slice only on the ~7% anchor-hit batches (`0` slack, `tape.len() == m`, `-8 KiB` heap, `#![forbid(unsafe_code)]`).

**Question:** Under `#![forbid(unsafe_code)]`, do `M1a` (`Aos4`), `M1b` (direct `PackedWord32` emission), and `M2` (`DirectTapeChase`), individually and jointly composed with `V6c`/`V6` zero-memset `OutQ16`, `V3B` inline-32B-chunk `PackedWord32` spelling, and L3-bounded zero-handover pooling, reduce deterministic `Ir`/`Dw`/`L2` misses and paired CPU time on real pinned `wikidata.bz2` against BOTH `#2391` (`C1_2391`) AND prior-best (`C2_prior_best = #2391 + V6c + V3B`), at `<= 1.00×` worker heap and `0` guard regressions?

---

## 2. Frozen Arms & Ablations

All arms share the identical paid end-to-end contract (discovery/framing, scan+MTF, construction, walk, RLE1, CRC-32, ordered delivery, full output SHA-256 verification):

| Arm | Description | What It Isolates |
|---|---|---|
| `C0_ship` | Shipped `mibz2::BzReader` | Production baseline |
| `C1_2391` | Exact `#2391` (`Aos6`, `inline16`/`lens`, `chase_buf`, `V2_a32_k12_dual2inl`, eager `out.resize`) | Physical i9 `#2422` anchor (`1,059 ms` 1T) |
| `C2_prior_best` | `#2391` + `C2_defoutq` + `V6c_out_nomemset` + `V3B_p32_chunklong` post-pass + `chase_buf` | Strongest prior Dec 3 composition |
| `V1_aos4_only` | `C2_prior_best` + **M1a (`Aos4` 16B node layout)** | Isolates `Aos4` alone |
| `V2_aos4_directp32` | `C2_prior_best` + **M1a + M1b (`induced_aos4_packed32`, zero `inline16`/`lens`/post-pass)** | Isolates direct `PackedWord32` induction |
| `V3_direct_tape_only` | `C2_prior_best` + **M2 (`DirectTapeChase`, zero `chase_buf`/full-batch copy)** | Isolates `DirectTapeChase` alone |
| `V4_composed_nomemset` | **M1a + M1b + M2 + `V6c_out_nomemset` + `V3B` + L3-bounded pool** | Full zero-extra-heap composition |
| `V5_composed_privoutq` | **M1a + M1b + M2 + `V6_priv_hot_outq` + `V3B` + L3-bounded pool** | Private L2-hot `outq_buf` interaction |

Stage 2 (at most one refinement pass based on Stage 1 Callgrind/ablation findings): may ablate `pairs`-cache ON vs OFF, `CHASE_BATCH` (`128` vs `256`), and fast empty-join / link-update optimizations inside `Aos4`, frozen before confirmation measurement.

---

## 3. Corpora, Builds & Measurement Tracks

- **Builds (both mandatory):**
  - `default`: `cargo build --release` (`opt-level = 3, codegen-units = 1`)
  - `jcc32b`: `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" cargo build --release`
- **Corpora:**
  - Primary real data: pinned `wikidata.bz2` (`431` blocks, `11,854,933 B` compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `209,700,196 B` raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
  - 6 Guard corpora (`examples/ab gen ... 4`): `text`, `records`, `random`, `runs`, `pattern`, `onebyte`.
  - Secondary synthetic Open corpora (for Callgrind/regime coverage): `keyed_r08`, `open_mid_rn`.
- **Track 0 (Exactness & Safety):** `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, unit tests (`Aos4` vs `Aos6` bit-exact parity including `most > 65_535` fallback and `16/17/31/32 B` word boundaries, `DirectTapeChase` anchor-hit/corrupt-edge exactness, `13/13` malformed `ErrorKind` parity seq + parallel), and 100% SHA-256 byte parity vs `mibz2::BzReader` across all corpora × arms × builds.
- **Track A (Deterministic Callgrind):** Valgrind `--cache-sim=yes --branch-sim=yes` at BOTH `L2_256K` (`--I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64`) AND `L3_2M` (`--LL=2097152,16,64`, 1/10th Comet Lake 20 MiB L3 slice), on real `wikidata.bz2` (first 20 blocks / Open subset) and `keyed_r08`/`open_mid_rn`, plus per-function `Ir` attribution.
- **Track B (Paired 1T `COLD64M` & `1t_cold16` on real `wikidata.bz2`, `n = 9` interleaved rounds, `default` + `jcc32b`):** Reports steal-free thread CPU (`CLOCK_THREAD_CPUTIME_ID`) and elapsed wall (`CLOCK_MONOTONIC`) separately, with paired median ratio, 95% bootstrap CI, wins, and IQR.
- **Track C (Paired `par2` L3-Bounded Pool on real `wikidata.bz2` + 6-guard panel, `n = 7` rounds, `default` + `jcc32b` + exact per-worker heap & isolated-process `VmHWM` at `t ∈ {1, 2, 8, 10, 12}`):** Reports process CPU, elapsed wall, peak worker heap (`KiB`), and `VmHWM` (`MiB`).

---

## 4. Frozen Decision Rules

- **Rule 0 (Safety & Exactness):** 100% SHA-256 parity, `13/13` malformed `ErrorKind` parity, `0` unsafe, clippy/fmt clean. Mandatory.
- **Rule 1 (Incremental Gain Over `C2_prior_best` on Real `wikidata.bz2`):** Composed candidate (`V4` or `V5`) achieves:
  1. Deterministic Callgrind reduction in `Ir` (`>= 2.0%`) OR `Dw`/`L2 DLmr` (`>= 5.0%`) vs `C2_prior_best` with `L3_2M DLmr <= 1.02×` and `Bcm <= 1.01×`; AND
  2. `jcc32b` 1T `COLD64M` paired CPU ratio `CI_hi < 0.995` vs `C2_prior_best` (and `<= 0.92` vs `#2391` `C1_2391`).
- **Rule 2 (Memory & L3 Discipline):** `V4_composed_nomemset` peak worker heap `<= 1.00×` `C2_prior_best` (`<= 1.00×` `C1_2391`), and `par2`/`8..12T` isolated `VmHWM` strictly below `#2391` `C1_2391`.
- **Rule 3 (Guard Cleanliness):** Zero `VALID` (`IQR <= 0.08`) regressions with `CI_lo > 1.03×` vs `C2_prior_best` across all 6 guard corpora on both `default` and `jcc32b`.
- **Physical Transfer Scope:** This 2-vCPU Haswell VM is diagnostic only. Physical i9-10900K wall-time transfer remains explicitly **`UNKNOWN`** until a registered physical i9 experiment runs. On PASS, specify an exact, ready-to-wire cooperative schema-2 i9 transfer plan in `REPORT.md` without modifying `bench/workstation-queue.txt` or root `src/`.

---

## 5. Finite Budget

- Wall budget: `<= 90` minutes; compute budget: `<= 120` minutes.
- At most one Stage-2 refinement pass informed by Stage-1 Callgrind and ablation data; zero unchanged retries.
