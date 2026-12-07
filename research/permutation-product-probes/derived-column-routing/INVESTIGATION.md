# Investigation record: `derived-column-routing`

Frozen registration: [`registration.md`](registration.md) (frozen on `origin/master`
`e200bdcdd89e8db1b36cd63b4fc9e057143acb9b`, SHA-256 `93456c66b280c416...`).
Claim: [`frontier/claims/derived-column-routing.toml`](../../../frontier/claims/derived-column-routing.toml).
Product receipt: [`frontier/atlas/products/2026-12-06-derived-column-routing.md`](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md).

## 1. Environment and verified fixture

- **Base checkout:** `origin/master` `fcc84e6c` (standalone crate `#![forbid(unsafe_code)]`, public `mibz2` API only; zero edits to `src/`, root `Cargo.*`, `bench/`, `kgram-flat-frontier/`, or `frontier/atlas/catalog.json`).
- **Machine & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2/BMI2/POPCNT, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1 (5f94df478 2026-08-27)`. Full details in [`data/env.txt`](data/env.txt).
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` via `bench/wikidata.py`, SHA-256 verified before any run:
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; frozen held-out last 116 primary blocks (`104,398,845` B).

## 2. Exactness gate (completed before any timing)

### 2.1 Synthetic suite (`150 / 150 PASS`, `0` failures)

All 8 `kgram-flat-frontier` synthetic fixtures (`n1`, `n2`, `periodic_16`, `periodic_256`, `run_heavy`, `json_rep`, `dense_lcg`, `long_boundary`) plus 7 constructed fixtures covering all three primary-row cases, single-hit split, and multi-cycle extended-BWT blocks (`case1_inside`, `case2_outside_before`, `case2_outside_after`, `case2_single_hit`, `case3_multicycle_disjoint`, `multicycle_meeting`, `multicycle_both_hit`):

- Primary-row cases covered: `Inside = 8`, `OutsideMeeting = 6`, `OutsideDisjoint = 1`.
- Non-primitive periodic blocks (`periodic_16`, `periodic_256`, `json_rep`) and multi-cycle eBWT blocks (`case3_multicycle_disjoint`, `multicycle_meeting`, `multicycle_both_hit`): **0 mismatches**; the derived-BWT theorem (`LF_D` of `L_D` = first return of `LF` to `I(top_3gram)`) holds identically on all tested periodic and multi-cycle inputs because complete return words `r_j || w` form a prefix code and `LF` preserves relative order within identical rotations.
- All `15 × 10 = 150` arm decodes matched `mibz2::bwt::walk` byte-for-byte from `0xA5`-poisoned buffers.

### 2.2 Held-out Wikidata (`116 / 116` anchor-exact, `1,160 / 1,160` decode-exact)

- **Derived column + primary-row rule vs `FlatSpanMap` fixture:** `116 / 116` blocks (`2,832,044 / 2,832,044` anchors) reproduced the fixture's exact successor AND exact word code with `0` mismatches.
- **Cycle classes on held-out Wikidata:** `0` multi-cycle blocks, `0` non-primitive blocks (`116 / 116` primitive single-cycle).
- **Primary-row case counts on held-out Wikidata:**
  - `Inside` (`orig_ptr ∈ I(top_3gram)`): **`5` blocks** (nothing added).
  - `OutsideMeeting` (`orig_ptr ∉ I(top_3gram)`, cycle meets interval): **`111` blocks** (`2` with `orig_ptr < lo`, `shift = 1`; `109` with `orig_ptr >= hi`, `shift = 0`; in `110 / 111` blocks the unsplit return word `s_orig` had frequency 1 on `I(top_3gram)`). One split exception `(r_split, r_dest, s1_span, s2_span)` reproduces the fixture exactly.
  - `OutsideDisjoint` (`orig_ptr ∉ I(top_3gram)`, cycle never meets interval): **`0` blocks**.
- **Full decode exactness:** `1,160 / 1,160 PASS` (`116` blocks × `10` arms, `0xA5`-poisoned buffers, byte-identical to `mibz2::bwt::walk`).

## 3. Structural census of `L_D` (116 held-out Wikidata blocks)

Per-block table in [`data/census_blocks.tsv`](data/census_blocks.tsv):

| Metric | Total | Min | Median | Max | Notes |
|---|---:|---:|---:|---:|---|
| Interval anchors `k = \|I(top_3gram)\|` | `2,831,933` | `22,888` | `24,212.0` | `29,655` | `max_anchor_bits = 15` (all `< 2^15`, fits `u16`) |
| Fixture anchors `m` | `2,832,044` | `22,888` | `24,213.0` | `29,656` | `k + 111` (`OutsideMeeting`) |
| Derived alphabet `σ_D` | `422,571` | `2,726` | `3,166.5` | `8,538` | `code_bits ∈ [12, 14]`, mean `12.21 b/anc`; `H_0(L_D) = 7.71 b/anc` (`2.73 MB`) |
| Derived-column runs `r_D` | `741,399` | `4,733` | `5,699.5` | `13,544` | **`26.18%` of `k`** (mean run length **`3.820`**); band-representation measure only |
| Symbol skew | — | — | — | — | `freq=1`: `341,006` (`80.70%` of `σ_D`, `12.04%` of `k`); top 64 = `66.54%` of `k`; top 256 = `80.79%` |
| Shared dictionary `dict_B` | `25,498,728` | `153,996` | `191,988.5` | `444,946` | `8 * spans.len() + spelling.len()`, identical across all trigram arms |

## 4. Arms, layout iterations, and reverse-copy compatibility

### 4.1 Reverse 32-byte chunk copy (`derived_rank_rev`)

Reverse emission into a pre-sized buffer (`cycle_len`) **is** compatible with 32-byte chunk copies without clobbering already-written bytes and without any final `memmove` or extra dictionary bytes:
- Place the 32-byte zero pad at the **start** of `spelling` (`s >= 32`, keeping `spelling.len()` identical to `FlatSpanMap`).
- Emit right-to-left from `at = cycle_len` downward: while `at >= 32`, copy 32-byte chunks ending at `at` (`dst[at - 32..at].copy_from_slice(&src[q - 32..q])`), so any `< 32` B overshoot lands strictly below `at - len` in the unwritten prefix. Only the final `at < 32` tail (1–2 words per block) uses an exact slice copy.
- Verified exact on `15/15` synthetic (including periodic blocks via `repeat(n, out)`) and `116/116` Wikidata blocks.

### 4.2 Arm family and design iterations (append-only)

1. **Pure bitplaned rank/select without run-head checkpoints** (Arms 2b/2c/3b/3c):
   - `derived_rank_rev_wm2` & `derived_select_wm2`: Binary Wavelet Matrix over `L_D` (`12–14` levels, `256`-bit rank blocks + `64`-occ select samples + `B_F` bucket bitvector for forward select + `delta`/`wm_start` `u16` per symbol).
   - `derived_rank_rev_wm16` & `derived_select_wm16`: Mixed-radix 16-ary (`{1,2,4}`-bit) Wavelet Matrix cutting depth from `12.21` to `3.19` levels (`3` levels for `σ_D <= 4096`, `4` levels for `σ_D > 4096`), branchless 4-plane XOR-AND popcount.
   - Outcome: All four clear `<= 0.75×` routing bytes (`0.4819×–0.6084×`), but fail consumer speed by **`4.47×–101.39×`** (`4.2–26.4` dependent loads/anchor).
2. **Run-length / band-checkpointed derived column** (Arms 2a/2d/3a/3d):
   - Because `L_D` is a BWT (Derived-BWT theorem), every equal-symbol run in `L_D` (`r_D = 741,399 = 26.18% k`) maps with slope `+1` to a contiguous `F`-band of `FL_D`, so `rank_c(L_D, i) = base_lf[g] + (i - start[g])` and `select_c(L_D, i - C_D[c]) = l_start[h] + (i - f_start[h])`. Thus `73.82%` of anchors carry no stored successor; a single 16-bit checkpoint per run/band (`delta = (dest - start) as u16`) packed with the 16-bit word code in `runs[g]: u32` suffices, indexed by `g = rank_1(B_run, i)`.
   - **Iteration 1 (separate arrays):** `derived_select_rle` (`BitRank64`, `3.41 MB`, `0.301×`) hit `1.81×` warm on baseline (SWAR popcount without hardware `popcnt`) and `1.26×` warm / `0.94×` cold on native. Adding byte-aligned within-256-block `rank_1` (`derived_select_rle_u8`: `base_run256` + `off_run: Vec<u8>`, `5.83 MB`, `0.514×`) eliminated `popcnt` entirely and hit `1.21×` warm / `0.94×` cold on baseline and `1.22×` warm / `0.99×` cold on native.
   - **Iteration 2 (negative ablation — non-power-of-2 packed structs `RunBlk256` 258 B & `RankChunk256` 40 B):** Packing `base` + `[u8; 256]` into one 258-byte struct regressed `derived_select_rle_u8` warm time by `+2.28 ms` (`1.22× -> 1.36×` native) and `RankChunk256` regressed `derived_select_rle` by `+3.26 ms` (`1.26× -> 1.46×` native) due to non-power-of-2 indexing (`imul 258`) and loss of 193 B L1d pinning for `base_run256`. Reverted.
   - **Iteration 3 (unified power-of-2 `table: Vec<u32>`):** Storing `base_run256[blk] + nblocks` (or `rank64[wi] + nwords`) at `table[0..nblocks]` ahead of `f_runs` in one `Vec<u32>` (`+22 KB` for `rle_u8`, `+89 KB` for `rle`) freed two loop registers with power-of-2 indexing and hoisted the `OutsideMeeting` tail word outside the hot loop, bringing `derived_select_rle_u8` down to **`1.1676×` native warm / `0.9272×` native cold / `1.2111×` baseline warm / `0.9596×` baseline cold**.

## 5. Routing-byte decomposition (116 held-out Wikidata blocks)

Denominator: `packed_edges` `struct_B = 4 * edges.len() + 4 * extra.len() = 11,328,176 B` (`32.00 b/anc` = `14.96` successor bits + `12.21` code bits + `4.83` 32-bit packing slack; `wide_blks = 0`). `0.75×` gate = `8,496,132 B`. Shared `dict_B = 25,498,728 B` across all trigram arms.

| Arm | Routing B | Ratio vs `packed` | Code B (`b/anc`) | Support B | Exc/meta B | Full B (`+dict_B`) | Dep loads / anc | Byte gate (`<=0.75×`) |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `packed_edges` (control) | `11,328,176` | `1.0000×` | — | — | — | `36,826,904` | `1.00` | control |
| `derived_select_rle` | `3,502,848` | **`0.3092×`** | `1,837,254` (`5.19`) | `1,660,026` | `5,568` | `29,001,576` | `2.00` | PASS |
| **`derived_select_rle_u8`** | **`5,847,585`** | **`0.5162×`** | **`4,314,731` (`12.19`)** | **`1,527,286`** | **`5,568`** | **`31,346,313`** | **`2.00`** | **PASS** |
| `derived_select_wm16` | `6,892,084` | `0.6084×` | `4,344,840` (`12.27`) | `2,516,896` | `30,348` | `32,390,812` | `8.40` | PASS |
| `derived_select_wm2` | `6,443,840` | `0.5688×` | `4,327,464` (`12.22`) | `2,104,220` | `12,156` | `31,942,568` | `26.42` | PASS |
| `derived_rank_rev_rle` | `3,503,776` | `0.3093×` | `1,837,254` (`5.19`) | `1,660,026` | `6,496` | `29,002,504` | `2.00` | PASS |
| `derived_rank_rev_rle_u8` | `5,848,513` | `0.5163×` | `4,314,731` (`12.19`) | `1,527,286` | `6,496` | `31,347,241` | `2.00` | PASS |
| `derived_rank_rev_wm16` | `6,305,032` | `0.5566×` | `4,344,840` (`12.27`) | `1,929,844` | `30,348` | `31,803,760` | `4.20` | PASS |
| `derived_rank_rev_wm2` | `5,459,162` | `0.4819×` | `4,327,464` (`12.22`) | `1,119,542` | `12,156` | `30,957,890` | `13.21` | PASS |
| `ctrl_open_fwd_4lane` (ref) | `54,114,912` | `4.7770×` | — | — | — | `59,792,625` | `1.00` | reference |

*Byte breakdown note:* In `derived_select_rle_u8`, `code_B` = `2,831,933 B` byte-aligned within-256-block band-rank column `off_run` + `1,482,798 B` 16-bit band codes (`2 * r_D`); `support_B` = `44,488 B` `u32` 256-anchor block bases + `1,482,798 B` 16-bit band-head select checkpoints (`2 * r_D`, replacing `73.82%` of per-anchor successors); `exc_meta_B` = `5,568 B` (`48 B/block`).

## 6. Same-run timing results (7 interleaved order-reversed repeats, CPU 0)

All 4 cells passed the frozen `packed_edges` validity gate (`max / min <= 1.25`) on the first attempt:
- Baseline (`loadavg 0.79 -> 0.95`): warm spread `1.2057` (`20.052..24.176 ms`), cold spread `1.1296` (`39.505..44.627 ms`) — **2/2 VALID**.
- Native (`loadavg 0.97 -> 0.99`): warm spread `1.2472` (`20.499..25.567 ms`), cold spread `1.0748` (`40.408..43.429 ms`) — **2/2 VALID**.

Raw per-repeat data: [`data/baseline_repeats.tsv`](data/baseline_repeats.tsv), [`data/native_repeats.tsv`](data/native_repeats.tsv).
Summaries: [`data/baseline_summary.tsv`](data/baseline_summary.tsv), [`data/native_summary.tsv`](data/native_summary.tsv).

| Arm | Base warm ms (`vs packed`) | Base cold ms (`vs packed`) | Native warm ms (`vs packed`) | Native cold ms (`vs packed`) | Time gate (`<=1.25×` all 4) |
|---|---:|---:|---:|---:|---|
| `packed_edges` (control) | `21.405` `[20.05..24.18]` (`1.000×`) | `40.495` `[39.51..44.63]` (`1.000×`) | `21.001` `[20.50..25.57]` (`1.000×`) | `41.215` `[40.41..43.43]` (`1.000×`) | control |
| **`derived_select_rle_u8`** | **`25.924` `[25.47..28.43]` (`1.211×`)** | **`38.859` `[37.61..39.58]` (`0.960×`)** | **`24.520` `[23.54..26.16]` (`1.168×`)** | **`38.216` `[36.72..39.83]` (`0.927×`)** | **PASS (4/4)** |
| `derived_select_rle` | `38.866` `[37.62..42.10]` (`1.816×`) | `51.213` `[49.71..54.54]` (`1.265×`) | `26.949` `[25.96..28.85]` (`1.283×`) | `37.923` `[35.90..45.26]` (`0.920×`) | FAIL (1/4) |
| `derived_rank_rev_rle_u8` | `30.931` `[28.78..32.54]` (`1.445×`) | `45.290` `[44.88..52.45]` (`1.118×`) | `28.572` `[27.70..40.79]` (`1.361×`) | `43.448` `[41.83..51.14]` (`1.054×`) | FAIL (2/4) |
| `derived_rank_rev_rle` | `43.033` `[41.66..46.52]` (`2.010×`) | `55.887` `[53.92..58.40]` (`1.380×`) | `30.709` `[29.58..31.83]` (`1.462×`) | `43.826` `[42.06..56.39]` (`1.063×`) | FAIL (1/4) |
| `derived_rank_rev_wm16` | `232.555` (`10.865×`) | `246.608` (`6.090×`) | `169.304` (`8.062×`) | `184.086` (`4.466×`) | FAIL (0/4) |
| `derived_rank_rev_wm2` | `653.569` (`30.533×`) | `668.570` (`16.510×`) | `512.669` (`24.412×`) | `533.113` (`12.935×`) | FAIL (0/4) |
| `derived_select_wm16` | `693.685` (`32.408×`) | `705.840` (`17.430×`) | `571.003` (`27.190×`) | `586.756` (`14.236×`) | FAIL (0/4) |
| `derived_select_wm2` | `2170.177` (`101.386×`) | `2196.952` (`54.252×`) | `1661.450` (`79.114×`) | `1684.899` (`40.880×`) | FAIL (0/4) |
| `ctrl_open_fwd_4lane` (ref) | `88.060` (`4.114×`) | `148.903` (`3.677×`) | `83.875` (`3.994×`) | `140.933` (`3.419×`) | reference |

## 7. Verdict

**PASS under the frozen decision rule** via **`derived_select_rle_u8`** (`0.5162× <= 0.75×` routing bytes; `1.2111×`, `0.9596×`, `1.1676×`, `0.9272× <= 1.25×` across 4/4 valid cells; `0` hot-loop `memcpy` calls, pure AVX2 `20 ymm / 0 xmm` on native).

**Essential nuance recorded transparently:** Pure non-RLE bitplaned rank/select (`wm2`, `wm16`) fails consumer speed decisively (`4.5–101×`). The passing arm succeeds because the Derived-BWT theorem's run clustering (`r_D = 26.18%` of `k`) collapses per-anchor successors into one 16-bit band-head select checkpoint per run/band (`1.48 MB`) indexed by a byte-aligned `rank_1` table (`2.83 MB`), halving routing bytes and beating `packed_edges` by `4.0–7.3%` in cold-cache mode.

Per `registration.md`, no constructor is built here; a separate constructor question is opened at `status = "idea"` in [`frontier/claims/derived-column-rle-constructor.toml`](../../../frontier/claims/derived-column-rle-constructor.toml).

## 8. SHA-256 manifest

Verified in [`data/SHA256SUMS`](data/SHA256SUMS).
