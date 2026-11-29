# Post-Walk Dissection of `#1312` (`chunk_permute` + `tail_stitch` + `A8`/`A9`) and Why `L6a-on-1312` (`050acb79`) Flattened Under `JCC-32B`

**Date:** 2026-11-28
**Base:** `origin/master` (`c3b8f708` / `#1312` `forward-anchor-lanes`, `SLAB = 4 KiB`, `ANCHORS = 16`, `<= 80 KiB/w` `Arena`) vs `050acb79` (`build/lanes-l6a-on-1312`) and local post-walk prototypes (`Walk::run<4>` 100% untouched)
**Environment:** 2-vCPU Xeon (`Intel(R) Xeon(R) CPU @ 2.30GHz`, Cascade Lake, 32 KiB L1d, 45 MiB L3, AVX2 + BMI1 + PCLMULQDQ), `CLOCK_THREAD_CPUTIME_ID` pinned to CPU 0 (`n = 11` alternating rounds), whole-decoder `examples/ab.rs` (`n = 11` alternating pairs, `base` and `JCC-32B` `-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`, warm & `64 MiB` L3-cold)
**Verdict:** **STOP** — `Walk::run<4>`-untouched post-walk fusion over `#1312` hits a tight memory-bandwidth and PCLMULQDQ CRC-32 floor (`~46.7 ms` zero-eviction disjoint vs `56.9 ms` `#1312` shipped on `200 MiB` L3-hot). Fixing all three bottlenecks in `050acb79` (`49,365×` hot `vzeroupper + memcpy@GLIBC`, 32B-stride speculative load, and `lane_buf` spills) recovers `-15.51% [-19.4%, -11.4%]` of post-walk (`-10.61 ms` L3-cold `JCC-32B`, within `2.4 ms` of the zero-eviction disjoint floor), but that caps whole-decoder E2E gain at `~1.0–1.2%` on `wikidata.bz2` (`JCC-32B` `1W` warm `-1.24%`, `1W` cold `+2.40%`, `8W` warm `-0.99%`, `8W` cold `-1.09%`, all 95% CIs straddling zero), below both the `>= 2.5%` E2E / `>= 3.0%` worker dissection bar and `lanes-zero-stitch-l6a-build`'s frozen Clause 2 `JCC-32B` VM gate (`CI upper <= 0.985`).

---

## 1. Exact Post-Walk Census (`233` Wikidata Open Blocks, `SLAB = 4 KiB`, `ANCHORS = 16`)

Across all `233 / 431` Open-admitted blocks of `wikidata.bz2`:

| Metric | Value | Notes |
|---|---:|---|
| Total BWT bytes (`n`) | `199.98 MiB` | Decoded bytes: `199.98 MiB` (`-0.00%` net RLE1 growth) |
| Full `4 KiB` chunks (`f`) | `49,365` | `49,365` on-cycle (`100.0%`) |
| Chunks already in cycle slot (`order[i] == i`) | `572` (`1.16%`) | `48,793` (`98.84%`, `190.60 MiB`) moved by `chunk_permute` |
| Segment tail bytes (`tails`) | `7.15 MiB` | `tail_stitch` backward `copy_within` moves `181.26 MiB` (`90.6%` of `n`) |
| RLE1 blocks (`0-runs` / `shift == 0` / `shift > 0`) | `0` / `174` (`74.7%`) / `59` (`25.3%`) | `0` blocks with `shift > n`; `12,026` total runs |
| RLE1 `4 KiB` chunks (`0-runs` / `>=1-run`) | `44,961` (`91.1%`) / `4,404` (`8.9%`) | `unrle_in_place` staging `copy_within` moves only `47.59 MiB` (`23.8%` of `n`) |
| `050acb79` `InPlaceChunkState` (max-heap) | `40,100` evictions (`81.2%` of `f`, `156.64 MiB`) | `6,524` `ensure_clear_raw` calls, `661` fresh-buffer `realloc`s, `6,114` `lane_buf` spills (`23.9 MiB`), `0 B` gap zeros |
| `Lean62` `InPlace` (`Vec` stack) | `45,993` evictions (`93.2%` of `f`, `179.66 MiB`) | Stack pops lower slots than max-heap, increasing double-evictions by `+12.0 pp` |

**Key structural insight:** `74.7%` of Wikidata Open blocks have `shift == 0` (net non-positive RLE1 growth), so `#1312`'s `unrle_in_place` only shifts `47.59 MiB` across all 233 blocks and runs fast contiguous `memmove` + `64 KiB` tiled PCLMULQDQ CRC-32 (`24.2 ms` total on `JCC-32B`). Meanwhile, `050acb79`'s in-place eviction loop still copies **`156.64 MiB`** (`81.2%` of all chunks) via `copy_slab_avx2` because interleaved 4-lane chunk flushes place live chunks from later cycle segments across slots `0..f`, causing cascading evictions when the output write head advances from byte `0`.

---

## 2. Sub-Stage Dissection (`#1312` vs `050acb79` vs Clean 128B Fusion vs `SLAB = 8K/16K`)

All arms share the exact untouched `#1312` `Walk::run<4>` (`walk_to_chunks::<4096, 16>`, except `SLAB = 8K/16K` ablations), isolating pure post-walk cost with zero `Walk::run<4>` code-layout confounding (`233/233` byte-exact & CRC32-exact across all arms, pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`, `n = 11` alternating rounds).

### 2a. Exact Sub-Stage Breakdown of `#1312` (`P0_split`)

| Sub-stage (`233` Wikidata Open blocks) | `base` warm (ms) | `base` L3-cold (ms) | `JCC-32B` warm (ms) | `JCC-32B` L3-cold (ms) | Share of `JCC` cold postwalk (`A7+A8+A9`) |
|---|---:|---:|---:|---:|---:|
| 1. `Walk::run<4>` (`W0`, untouched) | `286.50` | `271.91` | `213.51` | `211.18` | — (`74.8%`) |
| 2. `chunk_permute` (`4 KiB`, `190.6 MiB`) | `27.44` | `26.12` | `22.89` | `21.44` | `30.2%` (`7.6%`) |
| 3. `tail_stitch` (backward `181.3 MiB`) | `12.97` | `11.91` | `10.71` | `10.24` | `14.4%` (`3.6%`) |
| 4. `find_runs` (shipped 4-load AVX2) | `16.76` | `16.33` | `15.34` | `15.16` | `21.3%` (`5.4%`) |
| 5. `unrle_expand + crc32` (`64K` tiled) | `26.06` | `25.33` | `24.23` | `24.19` | `34.1%` (`8.6%`) |
| **Post-walk sum (`2..5`)** | **`83.22`** | **`79.70`** | **`73.17`** | **`71.04`** | **`100.0%` (`25.2%`)** |
| **Combined `P0_comb` post-walk (single timer)** | **`77.66`** | **`73.23`** | **`69.60`** | **`67.07`** | — |

### 2b. Paired Comparison on `JCC-32B` (`n = 11`, warm & `64 MiB` L3-cold)

| Arm (`Walk::run<4>` untouched except `8K/16K`) | `JCC` warm `walk4` | `JCC` warm `post` (paired `%` `[min, max]`) | `JCC` cold `walk4` | `JCC` cold `post` (paired `%` `[min, max]`) | Cold postwalk delta |
|---|---:|---:|---:|---:|---:|
| `P0_comb` (`#1312` shipped) | `216.07` | `69.60` (`+0.00%`) | `213.87` | `67.07` (`+0.00%`) | `0.00 ms` |
| `P1a_050_inplace` (`050acb79` in-place) | `215.76` | `66.73` (`-3.25% [-10.6, +5.0]`) | `215.38` | `65.70` (`-6.14% [-10.2, +5.2]`) | `-1.37 ms` |
| `P1b_050_disjoint` (`050acb79` disjoint) | `215.11` | `65.74` (`-3.37% [-15.4, +7.0]`) | `221.56` | `64.39` (`-6.46% [-20.9, +4.2]`) | `-2.68 ms` |
| `P2a_unfused_opt` (AVX2 permute + `e82a7785` 2-load `find_runs`) | `208.61` | `63.69` (`-8.40% [-16.7, -2.6]`) | `209.53` | `62.40` (`-8.57% [-15.3, -3.8]`) | `-4.67 ms` |
| `P2b_disjoint_62B` (62B-stride disjoint) | `210.74` | `65.44` (`-6.31% [-24.9, +1.4]`) | `209.19` | `62.33` (`-7.23% [-12.9, -2.3]`) | `-4.74 ms` |
| `P2c_inplace_lean62` (62B-stride in-place stack) | `215.91` | `63.86` (`-7.13% [-11.5, -1.3]`) | `206.77` | `59.80` (`-10.70% [-16.1, -4.7]`) | `-7.27 ms` |
| **`P2h_clean128_inplace` (0-`memcpy` 126B in-place, `<= 80 KiB/w`)** | **`216.70`** | **`61.25` (`-13.44% [-18.3, -4.9]`)** | **`206.61`** | **`56.46` (`-15.51% [-19.4, -11.4]`)** | **`-10.61 ms`** |
| `P2i_clean128_disjoint` (0-`memcpy` 126B disjoint, `+900 KiB/w`) | `210.43` | `62.80` (`-10.25% [-22.6, -3.3]`) | `207.18` | `58.35` (`-12.22% [-20.7, -9.1]`) | `-8.72 ms` |
| `P2d_8k_a8_shipped` (`SLAB=8K, ANCHORS=8`, `96 KiB/w`) | `219.11` | `71.11` (`+0.28% [-3.3, +8.3]`) | `211.84` | `67.33` (`-6.11% [-10.6, +6.5]`) | `+0.26 ms` |
| `P2g_16k_a4_shipped` (`SLAB=16K, ANCHORS=4`, `128 KiB/w`) | `230.85` | `64.16` (`-6.83% [-15.2, -1.0]`) | `231.65` | `63.49` (`-6.66% [-12.0, -2.9]`) | `-3.58 ms` |

On `base` (`n = 11`), `SLAB = 8 KiB` and `16 KiB` regressed `Walk::run<4>` sharply from `278.37 ms` warm / `272.31 ms` cold (`SLAB=4K, A=16`) to:
- `P2d` (`SLAB=8K, A=8`, `96 KiB/w`, `4 × 8 KiB = 32 KiB` filling all of L1d): `293.91 ms` warm (`+15.5 ms`) / `285.97 ms` cold (`+13.7 ms`);
- `P2e` (`SLAB=8K, A=6`, `80 KiB/w`): `309.81 ms` warm (`+31.4 ms`) / `295.33 ms` cold (`+23.0 ms`);
- `P2g` (`SLAB=16K, A=4`, `128 KiB/w`, `64 KiB` active slabs > L1d + heavy `K < 4` drain): `339.73 ms` warm (`+61.4 ms`) / `322.49 ms` cold (`+50.2 ms`).
`SLAB = 4 KiB, ANCHORS = 16` (`16 KiB` active slabs = half of 32 KiB L1d) is strictly optimal.

---

## 3. Root Cause of `050acb79`'s Collapse Under `JCC-32B` + L3-Hot Hardware Floor

### 3a. Why `050acb79` Only Saved `1.4–2.9 ms` (`~0.3%` E2E) Under `JCC-32B`

1. **`~90%` `Walk::run<4>` code-layout artifact on `base` (`#1365`):** `050acb79` shifted `Walk::run<4>` from `0x12d030` (`mod 32 = 16`) to `0x132d20` (`mod 32 = 0`), creating a `-3.2..-4.3%` illusion on `base`. Under `JCC-32B` (holding `Walk::run<4>` fixed), `P1a_050_inplace` saved only `-1.37 ms` L3-cold / `-2.87 ms` warm (`CI` crossing zero).
2. **Hidden `49,365×` `vzeroupper + call memcpy@GLIBC_2.14` in `050acb79`:** `objdump -d` revealed that LLVM idiom-recognized the 4-byte `seam` copy loop (`for (j, slot) in seam.iter_mut().enumerate().take(rem)`) inside `decode_slice_avx2` into `vzeroupper` + `call memcpy@GLIBC_2.14` on every `4 KiB` chunk!
3. **32B-stride hot loop + speculative extra load:** `050acb79`'s `decode_slice_avx2` processed 32B/iter with an extra speculative `vmovdqu` load for byte 32 and a `m1 & (1 << 31)` false-positive check.
4. **81.2% in-place eviction traffic:** `40,100` `copy_slab_avx2` evictions (`156.64 MiB`) nearly matched `chunk_permute`'s `190.60 MiB`.

### 3b. Isolated Hardware Floor (`postwalk_floor_probe`, `n = 9`, `200 MiB`, `0` Hot `memcpy`)

Unrolling the `<= 8 B` / `<= 4 B` seam copies eliminated every hot `memcpy@GLIBC` (`0` occurrences in `objdump -d` across `unrle_crc_inplace_128b_clean` and `unrle_crc_disjoint_128b_clean`), and a 126B-unrolled 2-load AVX2 loop (+ 30B secondary loop) cut scalar tail bytes to `<= 31 B`/chunk. Measuring isolated L3-hot hardware floors on pre-walked snapshots (`233` blocks, `199.98 MiB`):

| Isolated Floor / Kernel (`200 MiB`, `n = 9`) | `base` (ms) | `JCC-32B` (ms) | `JCC-32B` Throughput | Delta vs `F6a` (`JCC-32B`) |
|---|---:|---:|---:|---:|
| `F0c` pure `crc32` PCLMULQDQ (L3-hot) | `19.96` | `20.32` | `9.61 GiB/s` | (`35.7%` of `F6a` alone) |
| `F1c` pure `e82a7785` 2-load `find_runs` (L3-hot) | `15.35` | `15.83` | `12.34 GiB/s` | — |
| `F4c` clean 128B disjoint RLE1, NO CRC (L3-hot) | `29.99` | `29.10` | `6.71 GiB/s` | — |
| **`F4d` clean 128B disjoint + 64K tiled CRC (L3-hot, 0 evictions, `+900 KiB/w`)** | **`47.53`** | **`46.70`** | **`4.18 GiB/s`** | **`-10.20 ms` (`-17.9%` postwalk)** |
| **`F5` clean 128B IN-PLACE + 64K tiled CRC (L3-hot, `<= 80 KiB/w`)** | **`51.16`** | **`49.10`** | **`3.98 GiB/s`** | **`-7.80 ms` (`-13.7%` postwalk)** |
| `F6b` `#1312` + AVX2 prefetch permute + 2-load `find_runs` (L3-hot) | `52.20` | `52.47` | `3.72 GiB/s` | `-4.43 ms` (`-7.8%` postwalk) |
| **`F6a` `#1312` shipped post-walk (L3-hot)** | **`56.64`** | **`56.90`** | **`3.43 GiB/s`** | **`0.00 ms` (baseline)** |
| `F7` `unrle_in_place` 2-load on contiguous BWT (no permute/stitch) | `38.30` | `38.46` | `5.08 GiB/s` | (theoretical in-order floor) |

**The ceiling proof:** Even with **zero evictions, zero `chunk_permute`, zero `tail_stitch`, zero `find_runs`, zero `memcpy@GLIBC`, and `+900 KiB/w` extra RSS (`F4d`)**, single-pass 128B AVX2 chunked RLE1 + L2-hot PCLMULQDQ CRC-32 takes **`46.70 ms`** (`29.10 ms` gather+RLE1 + `17.60 ms` L2-hot CRC-32) versus `#1312`'s **`56.90 ms`** — a hard ceiling of **`10.20 ms`** (`~1.1–1.2%` of whole-decoder CPU). Our zero-extra-RSS in-place `F5` (`49.10 ms`) is already within `2.40 ms` of the zero-eviction disjoint floor (and actually beats disjoint by `1.89 ms` right after `Walk::run<4>` in `P2h` vs `P2i` due to single-buffer L3 locality).

---

## 4. Whole-Decoder `examples/ab.rs` Verification (`A2_clean128` vs `A1` `#1312`)

We integrated our clean 0-`memcpy` 126B-stride kernel (`A2_clean128`) strictly locally on top of `#1312`, keeping `Walk::run<4>` **100% bit-for-bit unchanged** (`2,112 B` `base` / `2,240 B` `JCC-32B` in both `A1` and `A2`; `0` hot `memcpy@GLIBC` in `unrle_crc_chunks_in_place_avx2`).

- **Correctness & parity:** `5/5` `rle` unit tests PASS (including `miri_chunked_rle_seams_permutations_and_expansion`); **`84 / 84` exact `AB_SHA256=1` parity vs `bzcat` (C `libbzip2`)** across all 7 corpora (`wikidata`, `text`, `runs`, `onebyte`, `records`, `pattern`, `random`) × 4 binaries (`A1`/`A2` × `base`/`JCC-32B`) × 3 modes (`1W mibz2`, `1W mibz2-workers-lazy`, `8W mibz2`).
- **Standalone Peak RSS (`wikidata.bz2`, fresh process without parent flush buffer):**
  - `JCC-32B`: `1W lazy` `24.41 -> 24.22 MiB` (`0.992×`), `1W mibz2` `27.13 -> 26.73 MiB` (`0.985×`), `8W mibz2` `52.58 -> 52.48 MiB` (`0.998×`).
  - `base`: `1W lazy` `24.12 -> 24.44 MiB` (`1.013×`), `1W mibz2` `26.70 -> 26.97 MiB` (`1.010×`), `8W mibz2` `55.23 -> 54.09 MiB` (`0.979×`).
- **Paired alternating `examples/ab.rs` (`n = 11` rounds, `wikidata.bz2`, CPU ms):**

| Cell (`wikidata.bz2`, `n = 11`) | `A1` `#1312` (ms) | `A2_clean128` (ms) | Paired Median Delta | Approx 95% CI `[ord 2, 8]` | Wins (`A2 < A1`) |
|---|---:|---:|---:|---:|---:|
| **`JCC-32B` \| `1W lazy` \| warm** | `874.00` | `874.00` | **`-1.24%`** | `[-3.50%, +2.28%]` | `7/11` |
| **`JCC-32B` \| `1W lazy` \| L3-cold** | `867.50` | `869.30` | **`+2.40%`** | `[-0.88%, +4.68%]` | `4/11` |
| **`JCC-32B` \| `1W mibz2` \| warm (disjoint)** | `1145.00` | `1146.00` | **`+0.25%`** | `[-1.70%, +3.03%]` | `4/11` |
| **`JCC-32B` \| `8W mibz2` \| warm** | `898.40` | `892.60` | **`-0.99%`** | `[-3.80%, +2.12%]` | `7/11` |
| **`JCC-32B` \| `8W mibz2` \| L3-cold** | `898.40` | `895.70` | **`-1.09%`** | `[-5.87%, +1.51%]` | `7/11` |
| `base` \| `1W lazy` \| warm | `910.40` | `913.70` | `-0.12%` | `[-1.43%, +0.99%]` | `6/11` |
| `base` \| `1W lazy` \| L3-cold | `904.30` | `911.10` | `+1.99%` | `[-0.14%, +4.79%]` | `3/11` |
| `base` \| `1W mibz2` \| warm | `1154.90` | `1163.50` | `+0.71%` | `[-2.98%, +1.27%]` | `5/11` |
| `base` \| `8W mibz2` \| warm | `923.80` | `948.30` | `+2.19%` | `[+0.40%, +4.70%]` | `2/11` |
| `base` \| `8W mibz2` \| L3-cold | `943.40` | `953.30` | `+0.43%` | `[-3.73%, +3.44%]` | `5/11` |

*(Symmetric alignment confirmation: on `base`, `A1`'s `Walk::run<4>` sat at `0x12db00` (`mod 32 = 0`) while `A2`'s shifted to `0x133b70` (`mod 32 = 16`) — the exact mirror image of `#1365`, reversing the `base` sign from `-3.2..-4.3%` to `+0.4..+2.2%`, while `JCC-32B` isolated the true `~-1.0%` E2E effect.)*

---

## 5. Verdict (`STOP`)

1. **`#1312` post-walk fusion (`L6a` / `clean128` in-place or disjoint) is CLOSED (`STOP`):** Even after eliminating every codegen defect in `050acb79` and reaching within `2.4 ms` of the zero-eviction disjoint hardware floor (`49.10` vs `46.70 ms` on `200 MiB` L3-hot), the maximum recoverable post-walk headroom over `#1312` (`56.90 ms`) is only `~8–10 ms` (`~1.0–1.2%` E2E on `wikidata.bz2`), and all `5/5` `JCC-32B` whole-decoder cells straddle zero (`-1.24%` to `+2.40%`, failing `lanes-zero-stitch-l6a-build`'s frozen Clause 2 `CI upper <= 0.985` gate).
2. **Slab sizing (`SLAB = 8 KiB / 16 KiB`) is CLOSED (`STOP`):** Enlarging `SLAB` above `4 KiB` regresses `Walk::run<4>` (`+14..+61 ms` on `base`, `+3..+17 ms` on `JCC-32B`) by exhausting 32 KiB L1d and reducing `ANCHORS`.
3. **Standalone `#1312` (`SLAB = 4 KiB, ANCHORS = 16`, `#![forbid(unsafe_code)]`, `<= 80 KiB/w`)** already sits near the post-walk floor as well as the `Walk::run<4>` 16-GPR Pareto optimum (`#1384`); do not spend physical i9 time on `050acb79` or `L6a` chunked post-walk fusion. (Does not close standalone `rle1-2load-filter` `e82a7785` or non-Open/scanner levers.)
