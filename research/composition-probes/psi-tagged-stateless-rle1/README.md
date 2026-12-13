# Bit-30 TVector Stateless RLE1 & Coarse-Slice Delivery (`psi-tagged-stateless-rle1`)

**Claim:** `decoder-composition--psi-tagged-stateless-rle1`  
**Mechanisms:** `psi-tvector-bit30-stateless-rle1-segments`, `psi-tagged-direct-rle1-crc-combine-delivery`, `lf-tvector-bit30-stateless-rle1-segments`  
**Safety:** `#![forbid(unsafe_code)]`, standalone crate, zero edits to `src/`, root `Cargo.toml`, or production defaults.  
**Verdict:** **STOP (scoped negative on total paid cost; exact primitives verified).** Both the frozen Stage 1 `Psi`-table design and the frozen Stage 2 post-#3178/#3183 sequential `LF`-table diagonal-interval rescue pass 100% of exactness, CRC, and malformed-input (`RunUnfinished`) gates across all 31,682 exhaustive small words, 227 adversarial/periodic/segmented/seam-torture cases, and all 4 real/synthetic corpora with 0 fallbacks, yet both fail their isolated mechanism gate (`>= 5%` CPU win vs matched safe control) and lose decisively to shipped `Segmented` (`1.73–4.72x`) and `OpenCells` (`3.15–3.19x` on Wikidata). No i9 workstation run and no `src/bwt.rs` port are justified.

---

## 1. Question & Context

PR #3053 / #3090 (`island-loans-i9`) demonstrated a low-traffic physical evaluation destination on the i9-10900K (44.18 ms preregistered grouped `P`; 26.21–28.89 ms exploratory `F`/`S`/`C` with 0.4515 GB DRAM traffic on `C` for 838.8 MB Wikidata ×4), while dense reference acquisition cost 2.88 s for one copy and 301.33 MB of persistent intermediate programme (`75.29 MB`/copy). Subsequent findings on `master` sharpened the question:
- **#3178 (`deferred-placement`, i9 SUPPORTED strict reversal):** coarse cuts (~64–193 pieces/block) make direct deferred slice delivery free to the reader (`W = 31.90 ms` vs `E = 31.75 ms`), whereas fine cuts cost 184 ms.
- **#3183 (implementation swarm):** construction/recovery must be delivered *during* already-paid acquisition rather than in a separate full pass.

This investigation tested two zero-extra-table (`0 B`) bit-30 `TVector` count-tagging constructions (`#3101`/T7 count acquisition + stateless 32-lane direct post-RLE1 emission + L2-hot per-segment PCLMULQDQ CRC-32 with GF(2) `crc_combine` + coarse 64-slice deferred delivery):
1. **Stage 1 (`PsiTag`, frozen protocol `5d7d64547`, results `results/stage1_frozen_all.txt`):** Forward `Psi` table (`build_psi_safe`) + T7 zero-index backward-extension count acquisition with virtual terminal-candidate `RunUnfinished` certification + bit-30 `COUNT`-tagged forward 32-lane walk (`walk_psi_tagged_direct`).
2. **Stage 2 Rescue (`LfTag`, frozen amendment `47fc2ae46`, results `results/stage2_lf_rescue_all.txt`):** Eliminates `build_psi` scatter and per-candidate `Psi` steps by building `LF` sequentially per `F`-bucket (`build_lf_and_acquire_counts`), collecting the per-symbol diagonal `D_c = { i in F_c : L[i] = c }` in a single reused L2-hot `Vec<u32>`, finding `I(c^4)` in 4 binary searches on `D_c` + O(1) `Psi(y) = D_c[y - lo2]` inversion to recover `r2 = row(p+2)`, cold-isolating the bit-30 backward 32-lane walk with a zero-quartet `START`-only fast path and rare `<0.2%` `pending_seam` repair, reversing each ~14 KiB segment in-place while L2-hot for immediate PCLMULQDQ CRC, and delivering 64 coarse forward-ordered slices directly to the ordered reader fold.

---

## 2. Exactness & Malformed-Input Gate (100% PASS)

Host: 2-vCPU Intel Xeon @ 2.30 GHz (Linux), Rust 1.100.0, AVX2 + PCLMULQDQ enabled. Corpus pin: `corpora/wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (11,854,933 B compressed, 12 streams, 431 blocks, 209,706,557 pre-RLE1 B -> 209,700,196 decoded B, per-block wrapping LE `u64` fold `9775254206421024466`).

- **Stage 1 (`psi-tagged-stateless-rle1 verify`):**
  - Exhaustive small words (binary `1..=13`, ternary `1..=8`, `{0,1,4,255}` `1..=6`): `total=31682 direct=29979 run_unfinished=1321 fallback_periodic=393` — 0 mismatches.
  - Adversarial & segmented torture (`n` up to 16,200 crossing `MIN_SEGMENTED=4096`): `total=222 direct=177 run_unfinished=29 fallback=16` — 0 mismatches.
- **Stage 2 (`stage2 verify`):**
  - Exhaustive small words (`LfTag` + `Stock-Seg-LF-Safe`): `total=31682 direct=29979 run_unfinished=1321 fallback_periodic=399` — 0 mismatches.
  - Adversarial, periodic-terminal & segmented torture: `total=227 direct=177 run_unfinished=37 fallback=21` — 0 mismatches.
  - Explicit forced `pending_seam` torture (`START` forced onto `row(p+3)`, and simultaneously onto `row(p+4)` so `prev_seg.len() == 1`, across `v in {0, 1, 2, 17, 25, 255}`): `cases=12 total_forced_seams_repaired=136` — 0 mismatches.
- **Real & synthetic corpora (every arm verified byte-for-byte, per-block CRC-32/BZIP2, and wrapping LE `u64` fold before timing):**
  - `wikidata-x1` (431 blocks, 209,700,196 B, 12,029 counts, 196 zero-quartet blocks, 1 real `LfTag` seam repair, 0 fallbacks)
  - `records.bz2` (3 blocks, 2,400,000 B, 2 counts, 1 zero-quartet block, 0 fallbacks)
  - `random.bz2` (3 blocks, 2,000,000 B, 1 count, 2 zero-quartet blocks, 0 fallbacks)
  - `high-rle1-synth` (4 blocks, 3,041,472 pre -> 8,000,022 post B, 134,935 counts, 15 real `LfTag` seam repairs, 0 fallbacks)

---

## 3. Complete Acquisition-to-Delivery Cost Ledger

### 3.1 Stage 1 Frozen Results (`results/stage1_frozen_all.txt`, 7 paired shuffled warm rounds; 5 rounds on 2W)

| Corpus | Arm | Wall (ms) | CPU (ms) | Build | Acq | Walk | Gather | RLE | CRC | Fold | Paired CPU vs `Stock-Seg-Psi` | Paired CPU vs `Stock-Seg-Shipped` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| **wikidata-x1** (431 blk, 209.70 MB, scan+MTF 574.6 ms) | `Stock-Seg-Shipped` | 766.87 | 752.81 | — | — | 721.55 | — | 19.16 | 16.71 | 6.59 | — | 1.0000 |
| | `Stock-Seg-Psi` | 1363.03 | 1337.44 | 263.59 | 0.00 | 1052.68 | — | 23.52 | 19.12 | 6.76 | 1.0000 | — |
| | `PsiTag-Contig-PostCRC` | 1578.01 | 1475.76 | 275.94 | 7.16 | 1236.07 | 33.43 | 0.00 | 17.08 | 7.18 | 1.0699 `[0.7792, 1.1034]` (1/7) | 1.9218 (0/7) |
| | `PsiTag-Contig-FusedCRC` | 1539.67 | 1502.57 | 264.71 | 7.52 | 1231.68 | 27.73 | 0.00 | 0.00 | 9.41 | 1.0911 `[0.6217, 1.1341]` (1/7) | 1.9841 (0/7) |
| | `PsiTag-Slice-FusedCRC` | 1493.37 | 1479.66 | 267.62 | 7.38 | 1203.37 | 0.00 | 0.00 | 0.00 | 14.36 | 1.0988 `[0.5822, 1.1262]` (1/7) | 1.9472 (0/7) |
| | `Stock-Open` (383 Open) | 474.88 | 470.44 | — | — | 434.76 | — | 16.30 | 16.33 | 6.61 | 0.3480 (7/7) | 0.6171 (7/7) |
| | `Hybrid-Open-PsiTag-Slice` | 487.14 | 473.57 | 0.07 | 0.03 | 446.08 | 0.00 | 17.16 | 16.49 | 6.68 | 0.3541 (7/7) | 0.6275 (7/7) |
| | `Island-Supplied-C` (eval+CRC+fold ONLY) | 78.05 | 55.95 | — | — | — | — | — | — | — | *(Dense ref acq: 13,964.76 ms CPU; 75.29 MB prog)* | — |
| **records.bz2** (3 blk, 2.40 MB) | `Stock-Seg-Shipped` | 11.20 | 12.00 | — | — | 10.58 | — | 0.27 | 0.18 | 0.07 | — | 1.0000 |
| | `Stock-Seg-Psi` | 22.02 | 19.99 | 9.31 | 0.00 | 12.13 | — | 0.36 | 0.20 | 0.07 | 1.0000 | — |
| | `PsiTag-Slice-FusedCRC` | 23.57 | 23.85 | 9.20 | 0.22 | 13.86 | 0.00 | 0.00 | 0.00 | 0.18 | 1.1027 `[0.7775, 1.2477]` (3/7) | 1.9830 (0/7) |
| **random.bz2** (3 blk, 2.00 MB) | `Stock-Seg-Shipped` | 9.69 | 8.02 | — | — | 9.06 | — | 0.29 | 0.16 | 0.06 | — | 1.0000 |
| | `Stock-Seg-Psi` | 17.64 | 18.45 | 7.12 | 0.00 | 9.93 | — | 0.27 | 0.17 | 0.06 | 1.0000 | — |
| | `PsiTag-Slice-FusedCRC` | 19.64 | 19.99 | 7.54 | 0.19 | 11.54 | 0.00 | 0.00 | 0.00 | 0.14 | 1.0026 `[1.0000, 1.3759]` (1/7) | 2.4927 (0/7) |
| **high-rle1-synth** (4 blk, 3.04→8.00 MB, 134,935 counts) | `Stock-Seg-Shipped` | 17.18 | 20.00 | — | — | 12.96 | — | 3.13 | 0.64 | 0.33 | — | 1.0000 |
| | `Stock-Seg-Psi` | 30.72 | 32.00 | 10.24 | 0.00 | 16.12 | — | 3.11 | 0.71 | 0.33 | 1.0000 | — |
| | `PsiTag-Slice-FusedCRC` | 77.40 | 75.93 | 10.23 | 37.87 | 27.66 | 0.00 | 0.00 | 0.00 | 0.63 | 2.3735 `[2.1243, 3.4252]` (0/7) | 4.7204 (0/7) |

Stage 1 2-worker ordered loan delivery (`wikidata-x1`, 5 rounds): `Stock-Open` 520.56 ms, `Stock-Seg-Shipped` 991.81 ms, `Stock-Seg-Psi` 1956.82 ms, `PsiTag-Slice-FusedCRC` 2131.04 ms, `PsiTag-Contig-FusedCRC` 2174.44 ms.

### 3.2 Stage 2 Rescue Results (`results/stage2_lf_rescue_all.txt`, 7 paired shuffled warm rounds; small corpora repeated 10×/round to eliminate 4 ms tick quantization; per-pass ms shown)

| Corpus | Arm | Wall/p (ms) | CPU/p (ms) | BldAcq/p | Walk/p | Gather/p | RLE/p | CRC/p | Fold/p | Paired CPU vs `LF-Safe` | Paired Wall vs `LF-Safe` | Paired CPU vs `Shipped` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|
| **wikidata-x1** (431 blk, 196 zero-Q, 12,029 cnt, 1 seam) | `Stock-Seg-Shipped` | 1632.39 | 815.62 | — | 1520.98 | — | 44.26 | 29.31 | 10.76 | — | — | 1.0000 |
| | `Stock-Seg-LF-Safe` | 2986.95 | 1491.50 | 399.40 | 2453.24 | — | 66.99 | 45.71 | 14.41 | 1.0000 | 1.0000 | 1.8214 (0/7) |
| | `LfTag-Contig-FusedCRC` | 3056.38 | 1528.79 | 439.98 | 2518.40 | 80.96 | 0.00 | 0.00 | 16.96 | 1.0251 `[0.9701, 1.0968]` (2/7) | 1.0194 (2/7) | 1.8427 (0/7) |
| | `LfTag-Slice-FusedCRC` | 3257.09 | 1517.17 | 484.01 | 2736.63 | 0.00 | 0.00 | 0.00 | 35.85 | 1.0259 `[0.9457, 1.1121]` (1/7) | 1.0255 (3/7) | 1.8092 (0/7) |
| | `Stock-Open` (383 Open) | 958.69 | 475.22 | — | 879.77 | — | 30.25 | 33.90 | 10.98 | 0.3187 (7/7) | 0.3187 (7/7) | 0.5846 (7/7) |
| | `Hybrid-Open-LfTag-Slice` | 950.04 | 471.72 | 0.10 | 875.38 | 0.00 | 30.76 | 33.30 | 10.13 | 0.3181 (7/7) | 0.3102 (7/7) | 0.5778 (7/7) |
| **records.bz2** (3 blk, 10×/rnd, 1 zero-Q, 2 cnt) | `Stock-Seg-Shipped` | 14.58 | 10.02 | — | 14.06 | — | 0.56 | 0.21 | 0.07 | — | — | 1.0000 |
| | `Stock-Seg-LF-Safe` | 32.62 | 17.83 | 5.76 | 25.27 | — | 0.35 | 0.63 | 0.08 | 1.0000 | 1.0000 | 1.7237 (0/7) |
| | `LfTag-Contig-FusedCRC` | 27.01 | 18.42 | 6.71 | 19.87 | 0.47 | 0.00 | 0.00 | 0.11 | 1.0488 `[0.9488, 1.1178]` (2/7) | 1.1351 (2/7) | 1.8077 (0/7) |
| | `LfTag-Slice-FusedCRC` | 29.02 | 17.91 | 6.92 | 22.08 | 0.00 | 0.00 | 0.00 | 0.20 | 1.0081 `[0.9981, 1.0434]` (2/7) | 0.9990 (4/7) | 1.7627 (0/7) |
| **random.bz2** (3 blk, 10×/rnd, 2 zero-Q, 1 cnt) | `Stock-Seg-Shipped` | 8.26 | 8.00 | — | 7.84 | — | 0.18 | 0.15 | 0.06 | — | — | 1.0000 |
| | `Stock-Seg-LF-Safe` | 13.50 | 13.20 | 2.78 | 10.22 | — | 0.21 | 0.18 | 0.06 | 1.0000 | 1.0000 | 1.6454 (0/7) |
| | `LfTag-Contig-FusedCRC` | 14.39 | 14.40 | 3.71 | 10.37 | 0.23 | 0.00 | 0.00 | 0.08 | 1.0901 `[1.0556, 1.1559]` (0/7) | 1.0783 (0/7) | 1.7973 (0/7) |
| | `LfTag-Slice-FusedCRC` | 14.05 | 13.97 | 3.68 | 10.26 | 0.00 | 0.00 | 0.00 | 0.12 | 1.0590 `[1.0140, 1.0910]` (0/7) | 1.0441 (1/7) | 1.7315 (0/7) |
| **high-rle1-synth** (4 blk, 10×/rnd, 134,935 cnt, 15 seam) | `Stock-Seg-Shipped` | 23.03 | 16.79 | — | 17.72 | — | 4.29 | 0.73 | 0.35 | — | — | 1.0000 |
| | `Stock-Seg-LF-Safe` | 36.29 | 25.04 | 5.74 | 23.61 | — | 3.95 | 0.78 | 0.35 | 1.0000 | 1.0000 | 1.5751 (0/7) |
| | `LfTag-Contig-FusedCRC` | 84.51 | 63.01 | 41.72 | 39.75 | 2.30 | 0.00 | 0.00 | 0.46 | 2.4400 `[2.3250, 2.6081]` (0/7) | 2.4017 (0/7) | 3.7322 (0/7) |
| | `LfTag-Slice-FusedCRC` | 69.65 | 59.30 | 35.17 | 33.82 | 0.00 | 0.00 | 0.00 | 0.64 | 2.3614 `[2.2160, 2.4935]` (0/7) | 2.4027 (0/7) | 3.5984 (0/7) |

Stage 2 2-worker ordered delivery (5 rounds, per-pass median wall):
- `wikidata-x1`: `Stock-Open` 779.68 ms, `Stock-Seg-Shipped` 1526.07 ms, `Stock-Seg-LF-Safe` 2214.03 ms, `LfTag-Slice-FusedCRC` 2644.37 ms (`0.9938x` paired `[0.9623, 1.2381]`, 3/5), `LfTag-Contig-FusedCRC` 2847.55 ms (`1.1043x`, 1/5).
- `records.bz2` (×10): `Stock-Seg-Shipped` 18.94 ms, `Stock-Open` 19.77 ms, `Stock-Seg-LF-Safe` 33.84 ms, `LfTag-Contig-FusedCRC` 34.78 ms (`1.0322x`, 2/5), `LfTag-Slice-FusedCRC` 34.94 ms (`1.0369x`, 1/5).
- `random.bz2` (×10): `Stock-Seg-Shipped` 9.45 ms, `Stock-Seg-LF-Safe` 15.42 ms, `LfTag-Contig-FusedCRC` 17.36 ms (`1.1441x`, 2/5), `LfTag-Slice-FusedCRC` 19.47 ms (`1.2234x`, 1/5).

*(Note: During Stage 2's `wikidata-x1` and `records.bz2` runs, sibling swarm peers shared the 2-vCPU VM, raising wall/CPU ratios to ~2.0x; all conclusions rest on paired within-round thread-CPU ratios, which agree tightly with wall ratios across all 7 rounds.)*

---

## 4. Which Computational Obligations Disappear vs Remain Irreducible

### Obligations that genuinely disappear (0 B extra table, 100% exact)
- **Persistent 301.33 MB (×4) / 75.29 MB (×1) island programme:** replaced by `0 B` extra count table (bit 30 of `TVector`) and `~1.0 MiB`/worker L2-hot segment buffers (process peak RSS 572.55 MiB vs 668.57 MiB with supplied `Island-Supplied-C` tapes).
- **Dense `rle::unrle` pass & 209.7 MB pre-RLE1 intermediate buffer:** 0.00 ms post-walk RLE1 and 0 B pre-RLE1 materialization.
- **5-state cross-lane RLE1 automaton:** replaced by stateless bit-30 vertex replacement; backward `LF` mode needs only a `<0.2%` `pending_seam` repair on `bufs[prev_seg][0]` (1× across 431 Wikidata blocks, 15× across 134,935 counts on `high-rle1-synth`).
- **Cold post-walk `crc::crc32` scan & contiguous `assemble` gather:** relocated to L2-hot per-segment PCLMULQDQ + GF(2) `crc_combine`, with 64-slice coarse deferred delivery (`0.00 ms` gather).
- **`Psi` scatter (`build_psi`) & non-quartet `Psi` probes:** eliminated in Stage 2 via sequential `build_lf` + per-symbol diagonal-interval binary search + O(1) `Psi(y) = D_c[y - lo2]` inversion.

### Irreducible obstructions that defeat total paid speedup (STOP boundary)
1. **Per-byte `TVector` pointer chasing dominates 92–96% of `Segmented` decode (`721.6 / 752.8 ms` shipped):** eliminating `rle::unrle` (`19.2 ms`, 2.5%) + cold `crc32` (`16.7 ms`, 2.2%) + `assemble` (~35–45 ms, ~5%) caps the theoretical saving on `Segmented` at ~10%, and cannot approach `#3053`'s `55.95 ms` VM / `26–44 ms` i9 island-evaluation destination (`Island-Supplied-C` reduces 209.7M transitions to 9.0M literal-island commands).
2. **Even minimal in-pass acquisition + 64-slice fold tax exceeds AVX2 `rle::unrle` in every density regime:**
   - **Low count density (`random.bz2`, `records.bz2`, `wikidata-x1`):** shipped AVX2 `rle::unrle` runs sequentially at ~10 GB/s (`0.18 ms/pass` on `random.bz2`, `19.2 ms` on `wikidata-x1`). Splitting `build_lf` into 256 per-bucket loops with SWAR diagonal detection (`+0.90 ms/pass` on `random.bz2`, `+42 ms` CPU on `wikidata-x1`) plus the 64-slice fold locality penalty (`+0.06 ms` on `random.bz2`, `+10 ms` CPU on `wikidata-x1`) strictly exceeds the eliminated `rle::unrle + cold-CRC + gather` work (`LfTag-Slice-FusedCRC` vs matched `Stock-Seg-LF-Safe`: `1.008–1.059x` CPU, 0–2/7 wins).
   - **High count density (`high-rle1-synth`, 4.4% counts):** backward-`LF` chaining of `134,935` quartets (`~29.4 ms/pass` random DRAM lookups + `sort`/`binary_search`) plus walk tile interrupts (`+10.2 ms/pass`) costs ~10× more than shipped AVX2 `rle::unrle` (`3.95 ms/pass`), yielding `2.36x` slowdown vs `LF-Safe` and `3.60x` vs shipped `Segmented`.
3. **Architectural implication for reaching the `#3053` island floor:** Sparse RLE1 count elimination cannot pay for itself on top of an `n`-step dense `Psi`/`LF` walk. Economically reaching the `#3053` low-traffic destination requires eliminating the `n`-step BWT pointer chase itself—constructing coarse multi-byte literal islands or thick-strip operands directly *during* already-paid MTF/`Runs` acquisition, rather than chasing `TVector` per byte.

---

## 5. Reproduction

```sh
# Unit tests (Stage 1 GF(2) CRC combine + Stage 2 LF-tag exactness, RunUnfinished, periodic fallback, forced pending_seam)
cargo test --manifest-path research/composition-probes/psi-tagged-stateless-rle1/Cargo.toml --release

# Stage 1 exhaustive verification & full 4-corpus benchmark (frozen unmodified binary)
cargo run --release --manifest-path research/composition-probes/psi-tagged-stateless-rle1/Cargo.toml --bin psi-tagged-stateless-rle1 -- verify
cargo run --release --manifest-path research/composition-probes/psi-tagged-stateless-rle1/Cargo.toml --bin psi-tagged-stateless-rle1 -- bench all

# Stage 2 LF-table rescue exhaustive verification & full 4-corpus benchmark
cargo run --release --manifest-path research/composition-probes/psi-tagged-stateless-rle1/Cargo.toml --bin stage2 -- verify
cargo run --release --manifest-path research/composition-probes/psi-tagged-stateless-rle1/Cargo.toml --bin stage2 -- bench all
```
