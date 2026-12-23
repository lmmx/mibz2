# Front half of 0.5.35 `decode_parallel`: three unfixed gaps removed (`-5.7%` Ir, `-4.0%` Bcm)

23 December 2026. Investigation `decoder-composition--front-half-0535-stages`, base `0164e72d`
(v0.5.35 default build). Predictions were committed before any timing in
[`PLAN.md`](../../research/composition-probes/front-half-0535-stages/PLAN.md) (`8a00c426`).
Everything here runs on the 4-vCPU Xeon VM with real Wikidata blocks (`wikidata.bz2`, exact
`bench/wikidata.json` SHA-256 `82f65ace...`, 431 blocks / 233 Open / 209.70 MB) and two disjoint
250-block slices of `origin/bench-data:prefix/wikidata-20261214/` (`c00.bin` 180.90 MB, `c07.bin`
214.20 MB). No output-buffer, `madvise`, huge-page, first-touch, or `decode_parallel_into` code
was touched. No i9 queue run was dispatched under this claim.

## 1. What 0.5.35 `decode_parallel` actually executes vs `par_fused` / streaming

Comparing exact Callgrind (`--branch-sim=yes`, `fnv1a` excluded) of the unmodified 0.5.35 direct
route (`decode_parallel` at the i9 cell: `Machine::of(10, 2, 20 << 20)`, `threads = 10`) against
the streaming route (`threads = 8`, which runs `retained-ranks` and `wire_fwd_edges_plain_avx2`)
on `wikidata.bz2` exposed three concrete front-half gaps in `decode_parallel` that the other
routes do not pay:

1. **M1 (`RankSkipProgram`, `src/open.rs:938`):** because `Program` capture sets
   `self.open.rle_meta.enabled = true`, `try_rank` was disabled on every Open block of
   `decode_parallel`. Instead of `retained-ranks` (`rank_nodes_from_edges`), it ran:
   - a `thick_seen` recomputation and random `image_order` scatter (`src/open.rs:1060-1082`:
     `+19.3M` Ir in `construct_capped`);
   - the old three-pass `induced_out_scratch_flat_with` with repeated `Strip::unpack`, random
     `image_order` gather, and 1,803,207 calls to `FlatSliceElim::<Narrow>::node` (`54.1M` Ir);
   - net `+81.8M` Ir in `induced_out_scratch_flat_with` self + `+54.1M` Ir in `node` + `+19.3M` Ir
     in `construct_capped` self against `STREAM`'s single-pass `retained.rs`.
2. **M2 (`src/open.rs:3602`):** `try_program` called `records_injective(recs)` unconditionally
   (32.6 MB `u16` scan on Wikidata x1) instead of `runs.is_injective() || records_injective(recs)`
   as `invert_runs` (`:2644`) and `invert_and_unrle_runs` (`:2708`) already do.
3. **M3 (`src/open.rs:1887`):** `collect_aa` sent `decode_parallel` into scalar
   `wire_fwd_edges_aa` (`queue.wire`), skipping Rank 7a `wire_band_avx2` (`VPMASKMOVD`).

## 2. Mechanisms implemented and tested

- **M2 (`src/open.rs:3602`):** one-line reuse of `runs.is_injective() || records_injective(recs)`.
  Zero new `unsafe`.
- **M1 (`src/open/endpoint/out_scratch_flat/retained.rs`, `out_scratch_flat.rs`, `open.rs`):**
  added `rank_nodes_from_edges_meta<const WITH_META: bool>` (still `#![forbid(unsafe_code)]`)
  computing `rle_meta.ret_start` inside the existing L-order domain strip loop when
  `WITH_META = true`, passed `first_opt = self.rle_meta.enabled.then(|| starts(all))` through
  `induced_rank_edges`, and removed `!self.rle_meta.enabled` from `try_rank`. Non-meta callers
  (`par_fused`, `StreamDecoder`) instantiate `WITH_META = false` with identical logic.
  Fallback on wide blocks or short scratch still resets `rle_meta` and leaves `strips_raw` intact.
- **M3 (`src/open.rs:1887, 2142`):** added `wire_fwd_edges_aa_avx2`, reusing the existing
  Rank 7a `wire_band_avx2` via safe `ReaderOf::wire_with` and recording `y_first` / `y_last`
  right after each band write. Identical `# Safety (B5)` contract to `wire_fwd_edges_plain_avx2`.
- **M1b (killed & reverted):** replaced `if x < from` (196k Bcm) and `if x < rank` (243k Bcm) in
  `retained.rs` with speculative gap writes and `cmov` index updates (`maybe_gap!`). Disassembly
  confirmed `cmova` replaced the branches, but register spills and extra speculative stores raised
  `induced_out_scratch_flat_with` by **+17.8M Ir** (`191.8M -> 209.6M`) while cutting `Bcm` by
  only **10k** (`1,043k -> 1,033k`). On `direct_i9` 16-round timing cells, `m123` had lower raw
  median ms on 6 of 6 cells (paired `m123/m123b` geometric means noisy: `0.9723`–`1.0220`,
  `m123` winning ≥9/16 rounds on 4 of 6 cells). Cleanly reverted and recorded in `frontier/dead-ends.tsv`.

## 3. Exact Callgrind verification (mechanism counters)

| Corpus / metric | 0.5.35 `base_default` | `m123_default` (M1+M2+M3) | Delta |
|---|---:|---:|---:|
| **`wikidata.bz2` (431 blk, 209.7 MB)** | | | |
| `induced_out_scratch_flat_with` (self) | 247.9M Ir, 1,095k Bcm | 191.8M Ir, 1,043k Bcm | **-56.1M Ir, -52k Bcm** |
| `FlatSliceElim::node` (1.80M calls) | 54.1M Ir, 1.1k Bcm | 0 | **-54.1M Ir** |
| `construct_capped` (self) | 19.4M Ir, 2.0k Bcm | <0.2M Ir | **-19.2M Ir** |
| `wire_fwd_edges_aa` -> `_aa_avx2` | 86.0M Ir, 1,365k Bcm | 66.1M Ir, 914k Bcm | **-19.9M Ir, -451k Bcm (-33.0%)** |
| `try_program` (self, `records_injective`) | 38.2M Ir, 15.3k Bcm | 16.0M Ir, 15.0k Bcm | **-22.1M Ir (-58.0%)** |
| **Sum of changed functions (of 3,030.7M decode Ir)** | — | — | **-171.4M Ir (-5.66%), -503k Bcm (-4.0%)** |
| **`distinct_c07_250.bz2` (250 distinct blk, 214.2 MB)** | | | |
| **PROGRAM TOTAL `Ir`** | 5,186.9M | **4,952.4M** | **-234.5M Ir (-4.52%)** |
| **PROGRAM TOTAL `Bc`** | 626.3M | **583.8M** | **-42.5M (-6.78%)** |
| **PROGRAM TOTAL `Bcm`** | 16,936k | **16,287k** | **-649k Bcm (-3.83%)** |
| `induced_out_scratch_flat_with` (self) | 323.9M Ir, 1,376k Bcm | 258.8M Ir, 1,231k Bcm | **-65.1M Ir, -145k Bcm** |
| `FlatSliceElim::node` | 62.7M Ir | 0 | **-62.7M Ir** |
| `construct_capped` (self) | 20.3M Ir | <0.2M Ir | **-20.1M Ir** |
| `wire_fwd_edges_aa` -> `_aa_avx2` | 140.0M Ir, 2,094k Bcm | 104.4M Ir, 1,495k Bcm | **-35.6M Ir, -599k Bcm (-28.6%)** |
| `try_program` (self) | 105.1M Ir | 62.7M Ir | **-42.4M Ir (-40.3%)** |

Remaining `try_program` self (`16.0M` Ir on Wikidata, `62.7M` Ir on `c07`) is `within_cap`
(`src/open.rs:2635`), kept intact because `frontier/dead-ends.tsv:78` shows high-`m/n` `text`
blocks in `[0.15, 0.21)` are 100% refused there. Other remaining `decode_parallel`-specific costs
are small: `scan_long_word_flags` (`22.4M` Ir = 0.68% WD, `17.2M` Ir = 0.35% `c07`, inside
`#![forbid(unsafe_code)]`) and `edited_length` (`13.0M` Ir = 0.40% WD, `17.2M` Ir = 0.35% `c07`).

## 4. Paired rotated VM timings (fresh `decode_parallel`, 16 rounds per cell)

Raw data: [`results/paired_timings.tsv`](../../research/composition-probes/front-half-0535-stages/results/paired_timings.tsv).
Every single run verified exact byte length and FNV-1a hash outside the timer (`wikidata.bz2`
209,700,196 B `7e03818a3b10adaa`; `c00` 180,900,000 B `40ac8ffdea33f649`; `c07` 214,200,000 B
`926b4e6e1db76117`).

| Build | Mode & corpus | `base` med | `m2` ratio [95% CI] | `m12` ratio [95% CI] | **`m123` ratio [95% CI]** (wins) | `m123b` (reverted) |
|---|---|---:|---|---|---|---|
| default | `direct_i9 t=10` `wikidata.bz2` | 277.79 ms | 0.9711 [0.8982, 1.0601] | **0.8946 [0.8242, 0.9779]** | **0.9077 [0.8340, 0.9870]** (10/16) | 0.9156 [0.8590, 0.9760] |
| jcc32 | `direct_i9 t=10` `wikidata.bz2` | 230.46 ms | 0.9902 [0.9545, 1.0300] | 0.9783 [0.9419, 1.0165] | **0.9468 [0.9039, 0.9925]** (11/16) | 0.9422 [0.9119, 0.9738] |
| default | `direct_i9 t=10` `distinct_c00_250` | 341.24 ms | 0.9965 [0.9176, 1.0610] | 0.9945 [0.8994, 1.0790] | 0.9626 [0.8873, 1.0407] (8/16) | 0.9490 [0.8642, 1.0318] |
| jcc32 | `direct_i9 t=10` `distinct_c00_250` | 492.42 ms | 0.9539 [0.8793, 1.0223] | **0.8923 [0.8314, 0.9537]** | **0.9390 [0.8829, 0.9966]** (10/16) | 0.9657 [0.8985, 1.0414] |
| default | `direct_i9 t=10` `distinct_c07_250` | 332.97 ms | 0.9965 [0.9538, 1.0440] | 0.9644 [0.9218, 1.0144] | 1.0040 [0.9548, 1.0639] (11/16) | 1.0017 [0.9649, 1.0406] |
| jcc32 | `direct_i9 t=10` `distinct_c07_250` | 364.94 ms | 0.9818 [0.9361, 1.0267] | 0.9914 [0.9520, 1.0309] | 1.0027 [0.9618, 1.0510] (8/16) | 0.9811 [0.9345, 1.0323] |

Non-regression on routes that already ran `retained-ranks` (`m123b` vs `base`, 16 rounds WD / 8 `c00`; `m123` executes identical `WITH_META = false` code): `par_fused t=4` WD `0.9938`/`1.0072`, `par_fused t=4` `c00` `0.9622`/`0.9761`, `stream_i9 t=8` WD `1.0257`/`0.9828`.

## 5. Honest i9-10900K estimate (no i9 run spent here)

On `par_fused` i9 (`#3786`, `docs/journal/2026-12-20-astra-codesign.md`), `retained-ranks` alone
saved **4.12 ms default** (`98.614 -> 94.494 ms`, `0.96288`) and **4.32 ms aligned**
(`99.295 -> 94.980 ms`, `0.95562`) on Wikidata x4. On `decode_parallel` (0.5.35 fresh `138.2 ms`,
repeat `116.9 ms` on i9 10T, `docs/journal/2026-12-23-decode-into-readback.md`), `M1+M2+M3` removes
`-686M` Ir and `-2.01M` Bcm across x4 (~`-4 to -6 ms` wall if worker CPU translates to wall;
**`-2.9% to -4.3%`** fresh, **`-3.4% to -5.1%`** repeat, with more Ir/Bcm removed on distinct
blocks). Only an i9 paired `ab` run confirms the real transfer against contended first touch.

## 6. Predictions scorecard (`PLAN.md`, `8a00c426`)

| ID | Prediction | Measured | Verdict |
|---|---|---|---|
| P1 | M1–M3 = 4–12% of front-half CPU | `-171.4M` Ir = **5.66%** of *entire* decode (~12% of front half), `-503k` Bcm (`-4.0%`) | **Held** |
| P2 | M1 cuts `elim_construct` 25–45%, exact | Cut `induced_out_scratch_flat_with` + `node` + `construct_capped` self by `129.4M` Ir; 931/931 blocks exact | **Held** |
| P3 | M2 eliminates `records_injective` | `try_program` self `38.2M -> 16.0M` Ir WD (`-22.2M`), `105.1M -> 62.7M` `c07` (`-42.4M`) | **Held** |
| P4 | M3 cuts `wiring` 15–35%, exact | `wire_fwd_edges_aa` `86.0M -> 66.1M` Ir (**-23.1%**), Bcm **-33.0%** WD; `140.0M -> 104.4M` Ir (**-25.4%**), Bcm **-28.6%** `c07` | **Held** |
| P5 | `long_table.fill(0)` ≤ 1%; `assign_bottom`+seal 12–22% | `long_table` `memset` 31k Ir (<0.01%); `assign_bottom` `12.2M` Ir (2.9% of `STREAM` induction) | **Held (upper half smaller)** |
| P6 | `rle_meta` + `edited_length` cost | `scan_long_word_flags` `22.4M` Ir + `edited_length` `12.8M` Ir = `35.2M` Ir WD (`34.4M` Ir `c07`) | **Held** |

## 7. Verification & next step

- `MIBZ2_WIKIDATA=wikidata.bz2 cargo test --release --features kernel-hits --test kernel_routes -- --nocapture --test-threads 1`:
  `shipped_routes_and_their_sstar_kernels` **PASS** (`decode_parallel`: `RankBuilt 233`,
  `RankSkipProgram 0`, `ElimBm8 233`, `ProgramCaptured 233`, `MagicAvx2 190`);
  `damaged_streams_match_the_sequential_decoder_at_the_cell` **PASS** (12/12).
- `cargo test --lib -- open:: placed::`: **109 passed, 0 failed, 5 ignored** (includes new
  `ret_start_matches_reference` and existing `miri_*` tests).
- `cargo clippy --lib -- -D warnings`: clean.
- 0.5.34 fallback (`--no-default-features --features out-scratch-flat,par-fused`): compiles cleanly.

Next action: independent **B5 review** of `wire_fwd_edges_aa_avx2` (mirrors the already-reviewed
`wire_fwd_edges_plain_avx2`), then a paired i9-10900K `decode_parallel` confirmation run
(Wikidata x4, distinct 1,200 blocks, and text/random guardrails; default and JCC-32B builds)
before merging. Also noted for a separate investigation: `within_cap` accounts for `1.27%` Ir on
`distinct_c07_250` (`62.7M` Ir) where high-`m/n` blocks enter `OPEN_BAND`.
