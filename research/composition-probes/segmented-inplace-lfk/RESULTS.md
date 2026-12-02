# Investigation Results: In-Place `START`-Guarded `LF^2`/`LF^k` Contraction Fused with `Segmented`

- **Investigation ID:** `decoder-composition--segmented-inplace-lfk`
- **Base commit (`origin/master`):** `e571bd7a8569b5ad14a18cd455d46caa2c661ade`
- **Frozen pre-data protocol:** commit `e80c948f70f7c3912ac8ea14fd84f8cec56bb955` ([`PROTOCOL.md`](PROTOCOL.md), SHA-256 `1da3757f301c8902eae1b16e0fb4bc3bc4f4d99de68d4d18da65b4e9eb364566`)
- **Frozen implementation (`V1`–`V4`):** commit `28cb3caf0c3c3cb1b9e36f05ad474ea6d49c3a52` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 2/2 PASS; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`)
  - Baseline binary SHA-256: `data/binaries.sha256`
  - Native (`-C target-cpu=native`) binary SHA-256: `data/binaries.sha256`
  - JCC-32B aligned binary SHA-256: `data/binaries.sha256`
- **Raw evidence & SHA-256 manifest:** [`data/MANIFEST.sha256`](data/MANIFEST.sha256) (21 archived files) + [`summarize.py`](summarize.py)
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned CPU 0 (`taskset -c 0`), thread CPU time (`/proc/thread-self/schedstat`), `n = 7` interleaved rotating rounds for block-level confirmation (`n = 5` for full-stream `mibz2::decode_with`).

---

## 1. Strict C2 Verdicts Against Frozen `PROTOCOL.md`

| Rule | Verdict | Evidence |
|---|---|---|
| **Rule 0 (Exactness & Theorem 1)** | **PASS (`0` failures)** | `322,552` exhaustive finite-bijection checks (`n = 1..=7`, all `orig_ptr`, 4 `START` masks, forward & backward in-place order) + `2,000` seeded random multi-cycle/periodic bijections (`n = 8..=128`); `270/270` corpus×arm stream checks across 10 corpora (`docs_md`, `src_rs`, `repo_json`, `wikidata` 431 blocks `209.7 MB`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`) + `270/270` malformed `ErrorKind` parity checks + `100` native + `100` JCC-32B checks (`data/exact_*.log`). |
| **Rule 1 (Pass-2 `< 1.50 ns/B` via L1-dTLB `K1 <= 32`)** | **FAIL (SCOPED OBSTRUCTION)** | Pure thread-CPU `dissect` across `baseline`, `native`, `jcc32` (`K1 in {8, 16, 24, 28, 32, 42}`): even with zero-fill removed, branchless `r2_lut[4096]` + `cmov`, and run-chunked `r.records()` outer loops, Pass 2 costs **`4.39–6.39 ns/B`** in-place (`v4b`) and **`5.08–7.77 ns/B`** two-array (`v4c`), never approaching `1.50 ns/B`. |
| **Rule 2 (Paid `C+E+R` Block Break-Even)** | **FAIL (SCOPED OBSTRUCTION)** | In `VALID` `Native WARM` (`6/6` corpora valid, spread `1.027–1.176`), best zero-extra-`tt` challenger `v4b_16x112` runs **`1.452–1.625×`** `v4a_ctrl_safe` (`12.25–14.44` vs `8.06–9.21 ns/B`) and **`2.350–2.640×`** `prod_seg` (`4.77–5.58 ns/B`) across `docs_md`, `src_rs`, `repo_json`, `text`. Same order holds in `Baseline WARM`, `Baseline EVICT64`, and `JCC-32B WARM`. |
| **Rule 3 (Full-Stream `mibz2::decode_with` & Guards)** | **FAIL on dense; PASS on `random`/`records` guards & `VmHWM`** | In `VALID` `Full-Stream Native WARM` (`6/6` corpora), `v4b_28x64` runs `1.333–1.412×` `v4a_ctrl_safe` (`1.978–2.148×` `prod_seg`) on dense corpora, while entropy bailout (`hot1_sum < 55%`) keeps `random` at **`0.962×`** (`0.994×` baseline) and `records` at **`1.003×`** (`0.998×` baseline) with identical `VmHWM` (`43.2 MiB` vs `43.3 MiB`). |

---

## 2. Structural & Zero-Extra-Array Findings (Confirmed)

1. **Theorem 1 (In-Place `START`-Guarded `LF^k` Contraction):** Marking `START` (bit 31) on all segment starts (including `orig_ptr`) before Pass 2 and refusing contraction when `tt[j] & START != 0` or `j == i` preserves exact segment boundaries and byte-identical reversed output for any traversal order, any cascade depth `W_max <= 7`, multi-cycle/periodic strings, and fixed points — at **`+0 B` extra `4n` table memory** (`7,557 KiB` vs `7,533 KiB` control, saving **`-3.52 MiB/worker`** vs two-array `11,056.5 KiB`).
2. **Theorem 2 (Asymmetric `K1 × K2` Stream Packing):** Packing `K1 * K2 <= 1,792` (`28×64`, `32×56`) matches or beats symmetric `42×42` in contraction rate (`src_rs`: `1.792` vs `1.783` B/step; `text`: `1.785` vs `1.768` B/step; `docs_md`: `1.821` vs `1.828` B/step) with `24%–33%` fewer gather streams.
3. **In-Place Beats Two-Array at Matched Safe 32-Lane Codegen:** In `Native WARM` (all `VALID`), zero-extra-`tt` `v4b_16x112` beats two-array `v4c_32x56` and `v4c_42x42` across all 4 dense corpora by **`-14.5%` to `-17.9%`** (`docs_md` `14.44` vs `17.59/16.98 ns/B`; `src_rs` `13.69` vs `16.58/16.34`; `repo_json` `12.59` vs `14.73/14.42`; `text` `12.25` vs `14.57/14.74`) while eliminating the `3.52 MiB` second `4n` buffer.
4. **Non-Open Wikidata Census:** Of `431` blocks in `wikidata.bz2`, the `198` non-Open blocks total only `8,895` rows (`45 B/blk` mean, all `< MIN_SEGMENTED`); all `233` full Wikidata blocks take `OpenCells`.

---

## 3. Causal Dissection: Why Online Full-Table `LF^2`/`LF^k` Fails Against 32-Lane `Segmented`

Pure thread-CPU stage isolation (`dissect_native.tsv`, `n = 2` full passes, zero OS preemption):

| Corpus | Mode | `pass1` (ns/B) | `pass2` (ns/B) | `walk+asm` (ns/B) | `walk_saved` | `pass2 / saved` | `B/step` |
|---|---|---:|---:|---:|---:|---:|---:|
| `src_rs` | `v4a_ctrl_safe` | `3.65` | `0.00` | `9.53` | `0.00` | — | `1.000` |
| `src_rs` | `v4b_inplace_16x112` | `3.61` | **`5.65`** | `7.34` | `2.19` | **`2.58×`** | `1.593` |
| `src_rs` | `v4b_inplace_28x64` | `3.67` | **`5.86`** | `7.35` | `2.18` | **`2.69×`** | `1.642` |
| `src_rs` | `v4c_twoarr_28x64` | `3.84` | **`6.17`** | `7.31` | `2.22` | **`2.78×`** | `1.787` |
| `src_rs` | `v4c_twoarr_42x42` | `4.13` | **`6.35`** | `7.57` | `1.96` | **`3.25×`** | `1.783` |
| `repo_json` | `v4a_ctrl_safe` | `3.38` | `0.00` | `9.62` | `0.00` | — | `1.000` |
| `repo_json` | `v4b_inplace_16x112` | `3.30` | **`5.16`** | `8.03` | `1.59` | **`3.25×`** | `1.528` |
| `repo_json` | `v4b_inplace_32x56` | `3.39` | **`5.29`** | `6.96` | `2.66` | **`1.99×`** | `1.662` |
| `repo_json` | `v4c_twoarr_32x56` | `3.38` | **`5.49`** | `6.98` | `2.64` | **`2.08×`** | `1.815` |
| `repo_json` | `v4c_twoarr_42x42` | `3.37` | **`5.58`** | `7.45` | `2.17` | **`2.58×`** | `1.825` |

### Paired Block-Level Confirmation (`blocks_native_warm.tsv`, `n = 7`, `6/6` VALID)

| Corpus | `prod_seg` (ns/B) | `v4a_ctrl_safe` (ns/B) | `v4b_16x112` (`vs_safe` / `vs_prod`) | `v4b_28x64` (`vs_safe`) | `v4c_32x56` (`vs_safe`) | `v4d_cascade1280` (`vs_safe`) |
|---|---:|---:|---:|---:|---:|---:|
| `docs_md` | `5.58` | `8.89` | `14.44` (`1.625×` / `2.590×`) | `16.02` (`1.803×`) | `17.59` (`1.980×`) | `20.73` (`2.333×`) |
| `src_rs` | `5.48` | `9.21` | `13.69` (`1.486×` / `2.496×`) | `14.76` (`1.603×`)† | `16.58` (`1.800×`) | `20.01` (`2.173×`) |
| `repo_json` | `4.77` | `8.06` | `12.59` (`1.561×` / `2.640×`) | `13.75` (`1.705×`) | `14.73` (`1.826×`) | `17.75` (`2.202×`) |
| `text` | `5.21` | `8.44` | `12.25` (`1.452×` / `2.350×`) | `13.68` (`1.621×`) | `14.57` (`1.728×`) | `18.58` (`2.203×`) |
| `records` | `4.16` | `5.82` | `5.77` (`0.991×` / `1.386×`) | `5.72` (`0.982×`) | `5.93` (`1.019×`) | `6.10` (`1.048×`) |
| `random` | `4.31` | `5.66` | `5.67` (`1.001×` / `1.314×`) | `5.66` (`1.001×`) | `5.66` (`1.000×`) | `6.00` (`1.060×`) |

*(† `v4b_28x64` on `src_rs` had spread `1.259` vs `1.25` threshold; all other cells in `blocks_native_warm.tsv` are `VALID` `1.027–1.233`. `blocks_baseline_evict64.tsv` had single-repeat VM load spikes on `prod_seg` causing `VOID` spreads `1.26–1.41` on dense corpora while preserving identical rankings `v4b 1.41–1.59× ctrl_safe` / `2.60–2.95× prod_seg`.)*

### Three Independent Mechanisms Behind the Obstruction
1. **Irreducible `3×` Pass-2 L3 memory traffic (not L1-dTLB thrashing):** Sweeping `K1` from `42` down to `8` (far below the 64-entry L1 dTLB) leaves Pass 2 at `5.1–6.6 ns/B` (~`1.5–1.8×` Pass 1), because any full-table `O(n)` contraction reads `tt[i]` (`3.6 MB`), gathers `tt[j]` (`~2.5–3.6 MB`), and writes `tt[i]` (`3.6 MB`) in L3.
2. **Per-step consumer overhead caps `LF^2` walk savings at `-20%..-31%`:** Cutting steps by `-44%` only cuts 32-lane walk time by `-20%..-31%` (`1.6–2.7 ns/B` safe; projected `~1.0–1.4 ns/B` on `unsafe`+prefetched `prod_seg`) due to dependent `dict_u32` load, 2-byte store, and variable `o += len` offset bookkeeping.
3. **11-bit ID saturation in one-pass in-place cascade (`V3`/`V4d`):** Allocating `768–1,280` cascade slots greedily or via a 1-bit seen filter fills early on 900k-byte dense blocks, yielding only `+6–13%` cascade rows while adding cache/dictionary overhead (`v4d` `1.75–2.33×` slower than `v4a_ctrl_safe`).

---

## 4. Scope Boundary & Next Actionable Research Directions

- **Scoped to:** single-thread online full-table `O(n)` Pass-2 `LF^2`/`LF^k` contraction over `3.6 MB` `tt` targeting `Segmented` on dense non-Open corpora (`r/n = 0.28–0.37`) on a 2-vCPU Haswell VM (`#![forbid(unsafe_code)]`).
- **Not ruled out:**
  1. **Sub-linear (`O(r)`) band/run-space contraction** (never touching `O(n)` `tt` entries in Pass 2 — e.g., Open-regime selective induction or move-pointer band-native consumers where `r << n`);
  2. **Multi-core L3/ring-contended `text` walks (`8–10T` i9-10900K):** `DECODER.md` shows `Segmented` walk slows `3.45×` under 8–10 concurrent `text` walks; an `O(n)` contraction only needs to be reconsidered there if Pass 2 scales better than the walk under L3 contention, whereas the already-tracked `fallback-walk-footprint` concurrency cap (`C ≈ 6`) directly relieves that cliff at zero Pass-2 cost;
  3. **Safe-vs-production `Segmented` gap (`1.59–1.69×`):** `v4a_ctrl_safe` (`8.06–9.21 ns/B`) vs `prod_seg` (`4.77–5.58 ns/B`) quantifies the exact value of `Segmented`'s `_mm_prefetch` + `sstep!` 32-lane unrolling + `runs::fill_avx2` (`~3.3–3.7 ns/B`).
