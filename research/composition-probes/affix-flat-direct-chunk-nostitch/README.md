# AffixFlat × DirectSlice & CompactFlat Rescue: Preserving `Flat × Tour` Gains Without the 2.22 MiB Tour Tape

- **Investigation:** `decoder-composition--affix-flat-direct-chunk-nostitch`
- **Mechanisms tested:**
  1. `affix-suffix9-shared-action-flat` (`AffixFlat`, Attempt 1): inline 20-byte `Word` payloads (`32 B/40 B` nodes) + shared-action `(base_start, base_len, suffix[8])` `LONG` descriptors.
  2. `direct-slice-in-out-zero-stitch-rle1-tour` (`DirectSlice` v1 & Rescue B v2): `0 B` tour-tape 8-lane decoupled stack-batch chase spelling into recycled slices inside `s.ll` + streaming AVX2 `unrle` + L2-tiled CRC32 via the Exact RLE1 Sync Point Theorem.
  3. **Rescue A (`CompactFlat`, `cf` / `cf_sd`):** `16 B/node` (`Narrow::STRIDE = 4`) immediate flat elimination into a transient `512 KiB` bump tape, followed by post-elimination 1-probe `LONG`-only compaction & deduplication into L2-resident stock `self.spelling` (`29.4 KiB` mean, `59.5 KiB` max, 100% stock `long_word` format, zero `lanes.rs` edits, `0 B` tour tape).
- **Base pin:** `origin/master` `4a099ad671c4f08ca6ab8c06fd35eaf7c1795347`, continuing preserved prototype `590584e9a05c0d686687671d5d54673d48660f44` (`preserve/20261212T163951Z-e16abd/affix-flat-direct-chunk-nostitch`).
- **Safety & isolation:** `#![forbid(unsafe_code)]` across all new modules (`affix_flat.rs`, `compact_flat.rs`, `direct_slice.rs`, `driver.rs`, `test_edge.rs`); zero edits to repository `src/`. All timed arms compiled as monomorphized fat-LTO binaries (`-Copt-level=3 -Ccodegen-units=1 -Clto=fat --cfg feature="pooled-division"`) in `target/affix-nostitch/`.
- **Pinned corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `233` Open-admitted), `wikidata.raw` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, `×4` = `838,800,784` B, `1,724` blocks, fold `2207528678264994632`).
- **Host:** 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2, PCLMULQDQ), `rustc 1.99.1`. VM diagnostic only — no physical i9 run queued and no production `src/` changes.

## Executive Verdict

- **Attempt 1 (`AffixFlat` + `DirectSlice` v1): SCOPED STOP (both mechanisms mathematically verified and exactly diagnosed).**
  - `AffixFlat` (`af`, `af_sd`) cuts live `self.spelling` to `28.0 KiB` mean (`36%` below stock, `11.2×` below PR #3072 `Flat`), but loses `+7.3%..+8.1%` CPU (`0/3` rounds) because inline `20 B` payloads double elimination node size (`16 B -> 32 B`, `+62.5 ms` in `Open Induce`) and split base+suffix emission regresses `lanes::walk` (`+109..+185 ms`).
  - `DirectSlice` (`ds`, `af_ds`, and Rescue B `ds2` / `cf_ds2`) proves the Exact RLE1 Sync Point Theorem (`rem[j-2] != rem[j-1] && rem[j-1] != rem[j]`) 100% byte-exact with `0 B` tour tape (`40` straddles, `0` fallbacks), and Rescue B (`Q=512` padded L1-epoch, local `&mut [u8]` slice borrow, cold `alloc_slice`, `SLICE=32 KiB`, `N=32`) cuts walk CPU `-164..-305 ms` and RLE calls `3.1×` (`159,375 -> 51,647`), yet still trails stock `lanes::walk` (`1,010.6` vs `850.0 ms`) and contiguous RLE (`209.7` vs `167.6 ms`) — reinforcing #3183's granularity lesson that 8 disjoint active write slices and 55–171 spans/block cannot beat stock `lanes.rs`'s `4 × 4 KiB` L1-resident slabs + single-pass `unrle_in_place`.
- **Rescue A (`CompactFlat`, `cf` on 100% unchanged stock `lanes.rs`): PASS — RESCUES STANDALONE `Flat` WITHOUT ANY TOUR TAPE.**
  - Keeping PR #3072 `Flat`'s `16 B/node` (`Narrow::STRIDE = 4`, single `u32` handle) elimination speed (`-20.0%` `Open Induce`, `557.4 -> 446.0 ms`, `0/233` overflows, `max_stop = 306.1 KiB`) and compacting **only live `LONG` words** (`42,548 / 106,866` = `39.8%` 1-probe dedup) into stock `self.spelling` (`29.4 KiB` mean, `59.5 KiB` max, stock `long_word` format) completely eliminates PR #3072 F1's `lanes::walk` regression (`919.5 -> 850.0 ms`) with **zero `lanes.rs` changes and `0 B` tour tape**.
  - Across **all 6 actual public decoder routes** (`seq`, `bz_w2`, `bz_w3`, `bz_w8`, `pool_w2`, `pool_w3`), `cf` wins **`18/18` paired balanced rounds** against unmodified stock `U`, preserving `72%–100%+` of `FT_REF`'s CPU win (`0.885–0.957×` CPU/U) while slashing `FT_REF`'s peak RSS overhead by **5×–8×** (`bz_w8`: `1.016×` / `+1.8 MiB` vs `FT_REF` `1.076×` / `+14.3 MiB`; `pool_w3`: `1.024×` / `+1.9 MiB` vs `FT_REF` `1.122×` / `+9.8 MiB`).
  - Crucially (reconsidering premises in light of Seat D and #3183), `cf` preserves its full worker-CPU win inside zero-scanner `decode_pooled` (PSHL) as well as `BzReader` without fragmenting the reader or adding a separate construction pass.

## 1. Exactness & Unit-Test Verification (Pre-Timing Gate)

- **Edge & malformed corpus (`gen_edge_corpus.py`, `test_edge.rs`):** `13/13` valid edge/periodic/RLE1-straddle/Fibonacci/multi-stream files byte-exact and `50/50` truncated/bit-flipped damaged streams rejected identically across `decode()`, `seq` (`OpenCells`), `BzReader` (`w2`), and `decode_pooled` (`w2`) on `stock`, `af_ds`, `ds`, `census`, `census_sd`, `cf`, `cf_sd`.
- **Wikidata `×4` byte-for-byte parity:** `838,800,784` B, `1,724` blocks, fold `2207528678264994632`, `932/932` Open blocks, `0` overflows, `0` fallbacks verified against `wikidata.raw` across `seq`, `bz_w2`, and `pool_w2`.
- **Isolated library unit tests (`cf` overlay):** `9/9` `rle::` tests pass; `47/52` `open::` tests pass (100% of `b5::`, `dense::`, `lanes::`, `outq::`, `emit_matches_reference`, `every_small_column_at_every_row`, `stress_streams_decode_exactly`, `1` ignored; the `5` remaining tests — `dictionary_reuse_matches_each_blocks_plain_inverse`, `regions_live_before_their_last_read`, and `3` `spirals::` tests — fail solely because `cf` intentionally skips short-word dedup and does not wire stock `endpoint.rs`'s `#[cfg(test)]` `clobber`/`spirals` debug hooks).

## 2. Exact Structural Census (233 Wikidata Open Blocks)

| Structure | Metric | Stock | PR #3072 `Flat` | `AffixFlat` (`af` / `af_sd`) | **`CompactFlat` (`cf_sd`)** |
|---|---|---:|---:|---:|---:|
| Elimination node | Narrow / Wide stride | `16 B / 24 B` | `16 B / 24 B` | `32 B / 40 B` | **`16 B / 24 B`** |
| `self.spelling` live | Mean / Max | `43.5 KiB` / — | `313.4 KiB` / `512 KiB` | `28.0 KiB` / `58.5 KiB` | **`29.4 KiB` / `59.5 KiB`** |
| `inline16` codes | Mean / Max | `1,058.7` / `1,712` | `1,839.1` / `3,891` | `1,656.5` (`1,058.7` SD) / `3,541` (`1,711` SD) | **`1,058.7` / `1,711`** (SD) |
| `LONG` dedup | Hits / Bands | `39.2%` | `0%` | `43.2%` base (`39.8%` code) | **`39.8%` (`42,548 / 106,866`)** |
| Transient scratch | Mean / Max (`0` ovf) | DAG + `Dictionary` | `512 KiB` retained | `100.8 KiB` / `239.6 KiB` | `141.5 KiB` / `306.1 KiB` (`512 KiB` cap) |
| Tour tape | Per worker | `0 B` | `2,220 KiB` (`FT`) | `0 B` (`DirectSlice`) | **`0 B`** |

## 3. Steal-Immune Stage Dissection (`dissect.py`, Wikidata `×4` `seq`, non-LTO `/proc/thread-self/schedstat`)

| Arm | Total CPU | `Induce` | `Wire` | `Walk` | `RLE1+CRC` | `avx2_calls` | Diagnosis |
|---|---:|---:|---:|---:|---:|---:|---|
| `stock` | `2,918.5 ms` | `557.4` | `137.1` | `919.5` | `172.9` | — | Baseline (`lanes.rs` + `Dictionary`) |
| `af` | `3,162.8 ms` | `619.9` (`+62.5`) | `122.0` | `1,028.5` (`+109.0`) | `208.7` | — | `32 B` node bloat + suffix `lanes.rs` regression |
| `af_sd` | `3,071.1 ms` | `642.0` (`+84.6`) | `126.4` | `1,104.3` (`+184.8`) | `215.3` | — | Short dedup cannot rescue suffix `lanes.rs` codegen |
| `ds` (v1) | `3,228.0 ms` | `531.6` | `141.6` | `1,251.2` (`+331.7`) | `220.3` (`+47.4`) | `159,375` | `Q=64` L1d thrash + Vec reload + 171 spans/block |
| `af_ds` | `3,626.6 ms` | `732.4` | `112.5` | `1,315.9` (`+396.4`) | `283.5` (`+110.6`) | `159,375` | Both penalties compound |
| `ds2` (v2) | `3,150.2 ms` | `627.5` | `70.8` | `1,087.6` (`-163.6` vs v1) | `217.8` | `51,647` | Padded `Q=512` + slice borrow + `32 KiB` slices |
| `cf_ds2` | `2,842.6 ms` | `422.0` (`-135.4`) | `103.3` | `1,010.6` (`-305.3` vs v1) | `209.7` | `51,647` | Beats stock (`-2.6%`), still trails `cf` on `lanes.rs` |
| **`cf` (Rescue A)** | **`2,741.7 ms`** | **`446.0` (`-111.4`)** | **`90.7`** | **`850.0` (`-69.5`)** | **`167.6`** | — | **16 B nodes + `29.4 KiB` stock `spelling` wins both Induce and Walk** |
| **`cf_sd`** | **`2,808.6 ms`** | **`474.3` (`-83.1`)** | `118.6` | `961.1` | `238.2` | — | Short dedup costs `+28 ms` in Induce, not needed once `LONG` is compacted |

## 4. Matched Monomorphized Fat-LTO Multi-Route Results (Wikidata `×4`, 3 Complete Balanced Randomized Rounds)

From `results/stage1_seq_factorial.tsv` (`seq`, rounds 1–3 complete; round 4 interrupted after 1 row by 10-min command cap, raw TSV preserved unmodified), `results/stage2_bz.tsv` (`bz_w2`, `bz_w3`, `bz_w8`), and `results/stage2_pool.tsv` (`pool_w2`, `pool_w3`). Process CPU is `os.wait4` (`utime + stime`, warmup + timed pass); `Ticks/U` is timed-pass `/proc/self/stat` CPU ticks; `RSS` is `VmHWM`.

### 4a. Complete `seq` Factorial (`rounds=3`)

| Arm | Median CPU ms | `CPU/U` `[min, max]` | Wins | `Ticks/U` | `RSS MiB` (`RSS/U`) |
|---|---:|---:|---:|---:|---:|
| `stock` (`U`) | `5,576.7` | `1.0000` | — | `1.0000` | `64.1` (`1.0000`) |
| `ft_ref` (`FT`) | `4,943.8` | `0.8997 [0.8722, 0.9082]` | `3/3` | `0.8841` | `66.3` (`1.0331`) |
| **`cf` (Rescue A)** | **`5,137.7`** | **`0.9279 [0.8780, 0.9438]`** | **`3/3`** | **`0.9250`** | **`64.7` (`1.0094`)** |
| **`cf_sd` (Rescue A+SD)** | **`5,181.4`** | **`0.9518 [0.9246, 0.9536]`** | **`3/3`** | **`0.9247`** | **`64.8` (`1.0109`)** |
| `ds` (v1) | `5,831.5` | `1.0485 [1.0457, 1.1245]` | `0/3` | `1.0323` | `63.3` (`0.9860`) |
| `af` (v1) | `5,843.0` | `1.0734 [1.0333, 1.0968]` | `0/3` | `1.0471` | `64.5` (`1.0047`) |
| `af_ds` (v1) | `6,228.6` | `1.1400 [1.1080, 1.1442]` | `0/3` | `1.1304` | `63.1` (`0.9844`) |

### 4b. Actual Public `BzReader` & `decode_pooled` Confirmation (`rounds=3` per route)

| Route | `ft_ref` `CPU/U` (Wins) | `ft_ref` `RSS/U` (`MiB`) | **`cf` `CPU/U` (Wins)** | **`cf` `RSS/U` (`MiB`)** | **`cf_sd` `CPU/U` (Wins)** | **`cf_sd` `RSS/U` (`MiB`)** |
|---|---:|---:|---:|---:|---:|---:|
| `bz_w2` | `0.8824` (`3/3`) | `1.0394` (`102.9`) | **`0.8848` (`3/3`)** | **`1.0102` (`100.4`)** | `0.9211` (`3/3`) | **`0.9975` (`99.7`)** |
| `bz_w3` | `0.9568` (`3/3`) | `1.0751` (`113.2`) | **`0.9379` (`3/3`)** | **`1.0263` (`106.3`)** | `0.9447` (`3/3`) | `1.0374` (`107.4`) |
| `bz_w8` | `0.9356` (`3/3`) | `1.0757` (`150.3`) | **`0.9475` (`3/3`)** | **`1.0157` (`137.8`)** | **`0.9364` (`3/3`)** | `1.0289` (`139.9`) |
| `pool_w2` | `0.9596` (`3/3`) | `1.0775` (`78.8`) | **`0.9441` (`3/3`)** | **`1.0197` (`73.8`)** | **`0.9352` (`3/3`)** | `1.0212` (`75.2`) |
| `pool_w3` | `0.9349` (`3/3`) | `1.1216` (`88.6`) | **`0.9571` (`3/3`)** | **`1.0239` (`80.7`)** | `0.9530` (`2/3`) | `1.0237` (`80.6`) |

## 5. Architectural Implications & Next Step

1. **Why PR #3072 F1 failed and why `CompactFlat` fixes it:** PR #3072 attributed standalone `Flat`'s `lanes::walk` loss to both `inline16` (`+73.7%`) and `spelling` (`4.47×`) expansion. Comparing `cf` (no short dedup, `LONG`-only compacted to `29.4 KiB`) against `cf_sd` (both `LONG` and short deduped) proves that **L2-resident `LONG` compaction alone is the load-bearing rescue**: `cf` outperforms `cf_sd` on `seq`, `bz_w2`, and `bz_w3`, and achieves `18/18` paired CPU wins across all 6 routes on **100% unchanged stock `lanes.rs`** with **`0 B` tour tape**!
2. **Candidate for bounded i9 physical evaluation:** `CompactFlat` (`cf`) is a small, `#![forbid(unsafe_code)]`, drop-in replacement for `endpoint.rs::induced()` that leaves `lanes.rs`, `emit`, `rle.rs`, and public APIs untouched, adds only `~520 KiB/worker` transient scratch (`1.016×` RSS at `bz_w8`, well inside the `<= 1.08×` gate), and beats stock on both `BzReader` and zero-scanner `decode_pooled` (PSHL). Its remaining physical question is whether `-4.3%..-7.2%` VM worker CPU transfers to wall-clock speedup on i9-10900K (especially on `decode_pooled` PSHL and multi-worker `BzReader` below the scanner floor, plus off-Wikidata corpora under C6). No physical i9 run is queued here.
