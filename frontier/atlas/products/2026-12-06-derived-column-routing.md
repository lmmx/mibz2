# Derived-column routing representation for the trigram return map (`top_3gram_flat_c32_1lane`)

**Target / lever:** `derived_select_rle_u8` (forward band-run-coded derived column with byte-aligned within-256-block `rank_1` on `F`-band starts and 16-bit band-head select checkpoints) alongside bit-packed `derived_select_rle`, reverse LF `derived_rank_rev_rle(_u8)`, and un-checkpointed binary / 16-ary Wavelet Matrices (`derived_select_wm{2,16}`, `derived_rank_rev_wm{2,16}`), all on `A = I(top_3gram) U {orig_ptr}` with fixed word dictionary (`spans`, `spelling`).

**Verdict (frozen gate in [`registration.md`](../../../research/permutation-product-probes/derived-column-routing/registration.md)): PASS (`derived_select_rle_u8`, 4 / 4 valid cells) — WITH SHARP MECHANISM SEPARATION.**
- **`derived_select_rle_u8` PASSES both frozen gates in all 4 valid cells:**
  - **Routing bytes:** **`5,847,585 B`** vs `packed_edges` `11,328,176 B` = **`0.5162×`** (`-48.38%`, `-5.48 MB`, clearing `<= 0.75×` = `8,496,132 B` by `2.65 MB`; full footprint `31,346,313 B` vs `36,826,904 B` = `0.8512×`, identical `dict_B = 25,498,728 B`).
  - **Baseline warm (VALID, control spread `1.2057`):** `25.924 ms` `[25.466..28.430]` vs `21.405 ms` `[20.052..24.176]` = **`1.2111×`** (`<= 1.25×`).
  - **Baseline cold (VALID, control spread `1.1296`):** **`38.859 ms` `[37.608..39.575]`** vs `40.495 ms` `[39.505..44.627]` = **`0.9596×`** (`-4.04%` faster than `packed_edges`, `6/7` paired repeats faster).
  - **Native warm (VALID, control spread `1.2472`):** `24.520 ms` `[23.542..26.157]` vs `21.001 ms` `[20.499..25.567]` = **`1.1676×`** (`<= 1.25×`, `7/7` paired repeats `<= 1.25×`).
  - **Native cold (VALID, control spread `1.0748`):** **`38.216 ms` `[36.719..39.833]`** vs `41.215 ms` `[40.408..43.429]` = **`0.9272×`** (`-7.28%` faster than `packed_edges`, strictly disjoint `[max 39.833 < min 40.408]`, `7/7` paired repeats faster).
- **Sharp mechanism separation (both halves reported transparently):**
  1. **Un-checkpointed bitplaned rank/select (`wm2`, `wm16`) FAILS speed decisively:** all four Wavelet Matrix arms clear the `<= 0.75×` byte gate (`0.4819×–0.6084×`), but pay `4.2–26.4` dependent loads/anchor over `σ_D ∈ [2726, 8538]` and run **`4.47×–101.39×` slower** than `packed_edges`.
  2. **Derived-BWT run clustering (`r_D = 741,399 = 26.18%` of `k`, mean run length `3.820`) is what unlocks the PASS:** because `L_D` is a BWT, every equal-code run in `L_D` and dual `F`-band of `FL_D` maps with exact slope `+1`, removing `73.82%` of per-anchor successors (`2,090,534 / 2,831,933`) and replacing them with one 16-bit band-head checkpoint per band (`1.48 MB`) indexed by `rank_1` on band starts. Bit-packed 1-bit `derived_select_rle` reaches **`3.50 MB` (`0.3092×`)** and beats `packed_edges` by `8.0%` on native cold (`37.923 ms`, `0.9201×`), but misses warm (`1.816×` baseline due to SWAR popcount, `1.283×` native). Replacing the bit-packed `popcnt` with a byte-aligned within-256-block `rank_1` column (`derived_select_rle_u8`, `5.85 MB`, `0.5162×`, `0` `popcnt`, `2` dependent loads/anchor) passes all 4 valid cells.
  3. **Reverse LF 32-byte chunk copy (`derived_rank_rev_*`) is exact and compatible** (32-byte leading pad on `spelling`, zero extra bytes, zero final `memmove`), reaching `1.054×–1.118×` cold on `derived_rank_rev_rle_u8`, but trails forward `derived_select_rle_u8` in warm mode (`1.361×–1.445×`) due to the `p >= 32` leading-edge guard and higher register pressure (`88` vs `40` `(%rsp)` spills).

This is a **representation-only prebuilt consumer witness**, not a constructor, decoder-adoption, or production claim. No `src/`, root `Cargo.*`, `bench/`, `kgram-flat-frontier/`, or `frontier/atlas/catalog.json` edits were made.

## Exact contract, pins, and manifest

- **Operation:** Exact first-return map of `FL` (and inverse `LF`) on `A = I(top_3gram) U {orig_ptr}`, holding anchors, excursions, emitted words, and word dictionary (`spans`, `spelling`) fixed against `top_3gram_flat_c32_1lane` (`FlatSpanMap`), verified byte-identical to `mibz2::bwt::walk`.
- **Frozen registration:** `origin/master` `e200bdcdd89e8db1b36cd63b4fc9e057143acb9b`, [`research/permutation-product-probes/derived-column-routing/registration.md`](../../../research/permutation-product-probes/derived-column-routing/registration.md) (SHA-256 `93456c66b280c416217447e24f9d807ee9502c35c273a7112cdc430bfc3d7cd4`).
- **Base commit:** `origin/master` `fcc84e6c`; standalone probe crate [`research/permutation-product-probes/derived-column-routing/`](../../../research/permutation-product-probes/derived-column-routing/) (`#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean):
  - `src/main.rs`: SHA-256 `223ebe580eadba66b7177b43b8a89b3b2122116edadde2194a3ccaf05177c16e`;
  - `data/census_blocks.tsv`: SHA-256 `1c01e32243b5cc1244050bdacb97c6edafbc9ede58c25460787a22307fe1a103`;
  - `data/baseline_summary.tsv` (`e0fabf13...`), `data/baseline_repeats.tsv` (`9225c85a...`), `data/baseline.log` (`fe300152...`);
  - `data/native_summary.tsv` (`007e97a9...`), `data/native_repeats.tsv` (`8e896270...`), `data/native.log` (`3037a7d3...`);
  - `data/env.txt` (`836d7bf6...`), full manifest in `data/SHA256SUMS`.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` via `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`116` held-out primary blocks, `104,398,845` B).
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned to CPU 0 (`taskset -c 0`), 7 interleaved order-reversed repeats, warm and 64 MiB-evict (cold) cells, baseline x86-64 and `-C target-cpu=native`.

## Exactness gate, primary-row cases, and structural census

- **Synthetic exactness (`150 / 150 PASS`):** `15` fixtures (all 8 `kgram-flat-frontier` fixtures including periodic `periodic_16`, `periodic_256`, `json_rep`, plus constructed `case1_inside`, `case2_outside_before`, `case2_outside_after`, `case2_single_hit`, `case3_multicycle_disjoint`, `multicycle_meeting`, `multicycle_both_hit`) × `10` arms, `0xA5` poison prefill (`Inside = 8`, `OutsideMeeting = 6`, `OutsideDisjoint = 1`). Derived-BWT LF/FL identity held with `0` mismatches on all primitive, periodic, and multi-cycle blocks.
- **Held-out Wikidata exactness (`116 / 116` anchor-exact, `1,160 / 1,160` decode-exact):**
  - `2,832,044 / 2,832,044` anchors exact on both successor and fixture word code; `116 × 10 = 1,160` byte-exact decodes vs `mibz2::bwt::walk`.
  - **Cycle classes:** `0` multi-cycle blocks, `0` non-primitive blocks (`116 / 116` primitive single-cycle).
  - **Primary-row cases:** `Inside = 5`, `OutsideMeeting = 111` (`2` with `orig_ptr < lo`, `109` with `orig_ptr >= hi`; `110` where `s_orig` has freq `1` on `I(top_3gram)`), `OutsideDisjoint = 0`.
- **Derived column `L_D` band-representation statistics (116 blocks, descriptive only):**
  - `k = 2,831,933` (`min 22,888`, `med 24,212`, `max 29,655`, `max_anchor_bits = 15`);
  - `σ_D = 422,571` (`min 2,726`, `med 3,166.5`, `max 8,538`, `code_bits ∈ [12, 14]`, mean `12.21 b/anc`, `H_0(L_D) = 7.71 b/anc`);
  - `r_D = 741,399` runs (`26.18%` of `k`, mean run length `3.820`, `min 4,733`, `med 5,699.5`, `max 13,544`).
- **Disassembly audit (`objdump -d`):** `consume_derived_select_rle_u8` emits `0` `memcpy` calls, `0` `popcnt`, `40 xmm` (baseline) and `20 ymm / 0 xmm` (native); `consume_derived_select_rle` emits `0` `memcpy`, `0 popcnt` (baseline SWAR) vs `2 popcnt` (native), `20 ymm / 0 xmm` (native).

## Routing-byte decomposition and same-run timings (116 held-out Wikidata blocks)

Control: `packed_edges` (`11,328,176 B` = `32.00 b/anc`; `0.75×` gate = `8,496,132 B`; shared `dict_B = 25,498,728 B`, `full_B = 36,826,904 B`). Validity (`packed_edges` `max / min <= 1.25`): **4 / 4 VALID** (base `1.2057 / 1.1296`, native `1.2472 / 1.0748`).

| Arm | Routing B (`vs packed`) | Code B (`b/anc`) | Support B | Exc/meta B | Full B | Dep loads | Base warm (`vs p`) | Base cold (`vs p`) | Native warm (`vs p`) | Native cold (`vs p`) | Gate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `packed_edges` | `11,328,176` (`1.000×`) | — | — | — | `36,826,904` | `1.00` | `21.41` (`1.000×`) | `40.50` (`1.000×`) | `21.00` (`1.000×`) | `41.22` (`1.000×`) | control |
| **`derived_select_rle_u8`** | **`5,847,585` (`0.516×`)** | **`4,314,731` (`12.19`)** | **`1,527,286`** | **`5,568`** | **`31,346,313`** | **`2.00`** | **`25.92` (`1.211×`)** | **`38.86` (`0.960×`)** | **`24.52` (`1.168×`)** | **`38.22` (`0.927×`)** | **PASS** |
| `derived_select_rle` | `3,502,848` (`0.309×`) | `1,837,254` (`5.19`) | `1,660,026` | `5,568` | `29,001,576` | `2.00` | `38.87` (`1.816×`) | `51.21` (`1.265×`) | `26.95` (`1.283×`) | `37.92` (`0.920×`) | FAIL (time) |
| `derived_rank_rev_rle_u8` | `5,848,513` (`0.516×`) | `4,314,731` (`12.19`) | `1,527,286` | `6,496` | `31,347,241` | `2.00` | `30.93` (`1.445×`) | `45.29` (`1.118×`) | `28.57` (`1.361×`) | `43.45` (`1.054×`) | FAIL (time) |
| `derived_rank_rev_rle` | `3,503,776` (`0.309×`) | `1,837,254` (`5.19`) | `1,660,026` | `6,496` | `29,002,504` | `2.00` | `43.03` (`2.010×`) | `55.89` (`1.380×`) | `30.71` (`1.462×`) | `43.83` (`1.063×`) | FAIL (time) |
| `derived_rank_rev_wm16` | `6,305,032` (`0.557×`) | `4,344,840` (`12.27`) | `1,929,844` | `30,348` | `31,803,760` | `4.20` | `232.56` (`10.865×`) | `246.61` (`6.090×`) | `169.30` (`8.062×`) | `184.09` (`4.466×`) | FAIL (time) |
| `derived_rank_rev_wm2` | `5,459,162` (`0.482×`) | `4,327,464` (`12.22`) | `1,119,542` | `12,156` | `30,957,890` | `13.21` | `653.57` (`30.533×`) | `668.57` (`16.510×`) | `512.67` (`24.412×`) | `533.11` (`12.935×`) | FAIL (time) |
| `derived_select_wm16` | `6,892,084` (`0.608×`) | `4,344,840` (`12.27`) | `2,516,896` | `30,348` | `32,390,812` | `8.40` | `693.69` (`32.408×`) | `705.84` (`17.430×`) | `571.00` (`27.190×`) | `586.76` (`14.236×`) | FAIL (time) |
| `derived_select_wm2` | `6,443,840` (`0.569×`) | `4,327,464` (`12.22`) | `2,104,220` | `12,156` | `31,942,568` | `26.42` | `2170.18` (`101.39×`) | `2196.95` (`54.252×`) | `1661.45` (`79.114×`) | `1684.90` (`40.880×`) | FAIL (time) |
| `ctrl_open_fwd_4lane` | `54,114,912` (`4.777×`) | — | — | — | `59,792,625` | `1.00` | `88.06` (`4.114×`) | `148.90` (`3.677×`) | `83.88` (`3.994×`) | `140.93` (`3.419×`) | reference |

## Caveats and smallest distinct next question

- **Caveats:** Standalone 2-vCPU Haswell VM prebuilt-consumer witness only; no constructor cost charged, no i9-10900K evidence, no decoder change. Full footprint drops `-14.9%` (`36.83 -> 31.35 MB`) because the shared word dictionary (`25.50 MB`) dominates. Un-checkpointed Wavelet Matrix rank/select failed speed decisively (`4.5–101×`); the pass comes specifically from exploiting the Derived-BWT run clustering (`r_D = 26.18% k`) with byte-aligned band-start `rank_1` + 16-bit band-head checkpoints.
- **Smallest distinct next question (opened at `status = "idea"` in [`frontier/claims/derived-column-rle-constructor.toml`](../../claims/derived-column-rle-constructor.toml)):** Can a code-only constructor producing the `r_D` runs of `L_D` plus one counting pass build `derived_select_rle_u8` (`5.85 MB`, `-4.0..-7.3%` faster cold than `packed_edges`) cheaper than `v4d_endpoint_direct7` (`2.07–2.12×` Open) and competitive with four-lane Open, charging all construction, mapping, emission, and memory?
