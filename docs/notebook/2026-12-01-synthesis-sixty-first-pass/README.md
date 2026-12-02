# Synthesis sixty-one: `FlatSpan` three-gram maps, band-indexed construction, and the `U_1` spelling wall

1 December 2026. This connects four primary results on the same 116 held-out primary Wikidata blocks (`104,398,845` B, `r = 7,508,693` runs) and 233 primary blocks: the newly merged `kgram-4lane-consumer-bench` (#2098, `e131368f`), `return-bands-consumer-bench` (#2060, `6c6cb151`, valued in #2072 `5bca20c1`), `return-bands-sparse-limits` (`95a9eed6`, `census.tsv`), and `BandBipartite` `v8` (#2064, `b7c881dc`, bounded in synthesis 60 `f5ea77ef`), together with the v0.5.23 worker-bound station balance (synthesis 59). No new timing run, catalogue edit, surface edit, or verdict relaxation is made.

## 1. Cold audit of PR #2098 (`e131368f`) and cross-probe replication

All ten archived files on `e131368f` match the SHA-256 digests in `frontier/atlas/products/2026-12-01-kgram-4lane-consumer-diagnosis.md` byte-for-byte. Pre-squash commit `9568ad07` (`registration.md`, identical SHA-256) strictly precedes `c6e53b13` (identical `src/main.rs` and all four TSVs), and `src/main.rs` declares `#![forbid(unsafe_code)]`.

- **Validity and exactness logs:** Across all 100 TSV rows (25 arms x 4 runs), `struct_B + dict_B == total_B`, `wide_blks == 0`, and all 600 reported ratios agree with the rounded medians within `0.00059`. Contention spreads reproduce the retained dispositions: valid baseline `1.0527x / 1.0808x`, valid native `1.0338x / 1.1441x` (`<= 1.25x`); VOID Run 1 `1.1815x / 1.6658x`, VOID Run 2 `1.2957x / 1.0538x`. All four logs carry `448/448 PASS`, `2900/2900 PASS`, 7 repeat markers, and identical `HIST` tables.
- **Strict C2 decisions hold:** Q1, Q2, and Q3 all FAIL on both valid builds. Separate from Q2, pre-registered `top_3gram_flat_1lane` (`36,825,048` B) beats `ref_f4a_orig_4lane` (`51,091,536` B) with zero repeat-range overlap in all four cells (`25.74` vs `29.18 ms` base warm, `40.20` vs `44.26 ms` base cold, `27.28` vs `30.31 ms` native warm, `41.30` vs `44.04 ms` native cold), and `top_2gram_inline32_4lane` beats `top_2gram_orig_1lane` with zero overlap in all four cells (`38.56` vs `46.76` / `60.94` vs `74.30 ms` base; `36.71` vs `45.33` / `59.98` vs `72.92 ms` native).
- **Exact byte accounting:** `top_3gram_flat_1lane` has `struct_B == 4 * 2,832,044 == 11,328,176` (`extra == 0` on all 116 blocks) and `dict_B == 25,496,872 == 8 * 422,682 + 22,113,558 + 16 * 116 + 2` (the `2` bytes reconcile `census.tsv`'s `422,680` words of length `> 1` with `422,682` total words). `top_2gram_flat_4lane` also has `extra == 0` on all 116 blocks (`struct_B - 4 * visits == 88 * 116`).
- **Seven-arm replication across `6c6cb151` and `e131368f`:** Every shared arm matches to the exact byte on `visits`, `struct_B`, `dict_B`, `payload_B`, and `total_B`. Across all 28 shared timing cells, median drift stays within `-2.16%` to `+4.59%` (`-2.94` to `+2.20 ms`; `top_3gram_orig_1lane` drifts `-0.18 / +0.74 ms` base and `+1.04 / +0.84 ms` native).
- **Same audit and comparability boundary as #2072:** `e131368f:src/main.rs` still runs standalone `Inline16Map` for `ctrl_open_fwd_4lane` (zero references to `mibz2::open::` or `lanes::walk`), and archives only per-arm medians/minima/maxima rather than 7 individual repeat rows. Its control is therefore **not** production `E0` and cannot yield a current decoder constructor budget without `#1943` `PhaseStats`.

## 2. Updated band-vs-direct-edge decomposition (refining synthesis 60)

Synthesis 60 compared `top_3gram_band_1lane` against `top_3gram_edge_1lane` while both paid `inline16` (`29,446,526` B dict, despite `90.99%` `> 16 B` visits). Keeping the two probes explicitly separated as two within-experiment steps (never pretending one paired run):

| Family & build | Step 1 within `6c6cb151` (`band - inline16 edge`) | Step 2 within `e131368f` (`inline16 - best direct`) | Two-step additive sum | Anchor drift (`e131368f - 6c6cb151`) |
|---|---:|---:|---:|---:|
| `top_3gram`, baseline | `+2.57 MB`, `+25.01 / +20.44 ms` | `+3.95 MB`, `+7.22 / +13.36 ms` (`flat_1lane`) | `+6.52 MB`, `+32.23 / +33.80 ms` | `-0.18 / +0.74 ms` |
| `top_3gram`, native | `+2.57 MB`, `+26.49 / +19.80 ms` | `+3.95 MB`, `+5.68 / +11.57 ms` (`flat_1lane`) | `+6.52 MB`, `+32.17 / +31.37 ms` | `+1.04 / +0.84 ms` |
| `top_2gram`, baseline | `-3.63 MB`, `+41.45 / +24.97 ms` | `+8.20 / +13.36 ms` (`inline32_4lane`) | `+49.65 / +38.33 ms` | `+2.05 / -0.67 ms` |
| `top_2gram`, native | `-3.63 MB`, `+40.14 / +25.04 ms` | `+8.62 / +12.94 ms` (`inline32_4lane`) | `+48.76 / +37.98 ms` | `+0.99 / -0.78 ms` |

Two consequences follow:
1. For `top_3gram`, `FlatSpan` removes `3,949,654` B (`3.95 MB`) of wasted `inline16` slots. Even if `top_3gram_band_1lane` also switched to `FlatSpan`, balanced bands still carry `+2,570,320` B (`+2.57 MB`) more structural bytes and still pay Step 1's `+19.80..+26.49 ms` fast-forward tax.
2. For `top_2gram`, replacing `inline16` with 1-lane-equivalent `FlatSpan` saves `3,389,059` B, erasing **93.3%** of synthesis 60's `-3,631,760` B band space advantage (leaving `-242,701` B = `-0.24 MB`), while `top_2gram_inline32_4lane` widens the speed gap against balanced bands to `~48.8–49.7 ms` warm / `~38.0–38.3 ms` cold.

## 3. L2 residency, band-indexed `FlatSpan`, and the online constructor trade-off

Joining `census.tsv` (`95a9eed6`), `kgram-4lane` (`e131368f`), and `BandBipartite v8` (`b7c881dc`) exposes why `top_3gram_flat_1lane` behaves so differently from both `Open` and `v8`:

| Family (`116` held-out; `233` primary in parens) | Anchors `m` (`bits`) | Comps `a` | Raw bands `B_0` (`B_0/r`) | `B_0` fits `u32` `edges` | `edges` med / max KiB (`>256K`) | `edges+B_0 spans` med / max KiB (`>256K`) | `dict` MB (`U_1%`) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `l_le_16` (`Open`) | `13.53 M` (`<=18`) | `279,453` | `7.16 M` (`0.953`) | **`0/116` (`1/233`)** | `413.9 / 798.0` (`116`) | `815.8 / 2180.7` (`116`) | `3.84` (`10.8%`) |
| `f1a_repair_inl16` | `4.56 M` (`<=17`) | `1,372,405` | `3.27 M` (`0.436`) | `108/116` (`219/233`) | `134.4 / 322.7` (`8`) | `317.5 / 945.2` (`116`) | `7.05` (`9.0%`) |
| `f1b_repair_unb` | `2.79 M` (`<=17`) | `1,309,180` | `2.78 M` (`0.371`) | `115/116` (`232/233`) | `77.2 / 292.7` (`1`) | `231.2 / 877.8` (`34`) | `31.69` (`18.4%`) |
| `top_2gram` | `4.75 M` (`<=16`) | `223` | `0.80 M` (`0.107`) | **`116/116` (`233/233`)** | `160.0 / 175.7` (`0`) | `206.8 / 285.1` (`5`) | `18.29` (`81.5%`) |
| `top_3gram` | `2.83 M` (`<=15`) | `227` | `0.74 M` (`0.099`) | **`116/116` (`233/233`)** | **`94.6 / 115.8` (`0`)** | **`138.5 / 208.4` (`0`, `0/233`)** | **`22.11` (`80.1%`)** |

Four structural consequences unify these lines:

1. **L2 residency explains the `Open` / `top_2gram` / `top_3gram` consumer split:** `Open`'s `edges` exceeds 256 KiB L2 on `116/116` held-out blocks (`413.9 KiB` median), so 4-lane hides L2-miss latency. `top_3gram`'s `edges` (`94.6 KiB` median), `edges + word-spans` (`119.2 KiB`), and `edges64` (`189.2 KiB`, max `231.7 KiB`) all fit inside 256 KiB L2 on `0/116` spills (explaining why 1-lane `direct64` wins warm at `23.01–23.82 ms` while losing cold from `22.66 MB` compulsory misses, and why 4-lane has no L2 edge-stall to hide on `top_3gram`). Conversely, `top_2gram` `edges64` (`319.9 KiB` median) spills L2 on `116/116` blocks.
2. **`top_3gram` removes the scattered-anchor phases behind `v8`'s `+134.40 ms` `ΔC`:** On native EVICT64 (`b7c881dc`), `v8_B4_lit_only` spends `C = 272.33 ms` vs `ctrl_fwd 137.93 ms` (`+134.40 ms`). Four phases exist solely because `f1a`'s anchor set is scattered: `rank` (`51.22 ms`), `wire` excess (`33.83 ms`), `census` (`30.23 ms`), and `sort` (`11.88 ms`) = **`127.16 ms`**. Because `top_3gram` has `a = 227` components (`<= 2/block`: one contiguous `F`-interval `[lo, hi)` plus `orig_ptr`), `x in A` is one range check and `rank_A(x) = x - lo` in O(1), with no `kept_bits`, `rank1_v5`, `thin_runs` elimination, `bsort`, `inline16`, `lens`, or 4-lane split.
3. **Zero-hash band-indexed `FlatSpan` fits `u32` `edges` and L2 on 233/233 primary blocks:** Because every raw return band `b in [0, B_0)` emits one constant return word, indexing `FlatSpan`'s `spans` by raw band id `b` instead of hash-interned `word_id` fits `code_cap = 1 << (32 - bits) >= 131,072` (`max B_0 = 13,545`, nearly 10x headroom) with `extra == 0` on **233/233 primary blocks**, keeps `edges + band-spans` at `139.4 KiB` median / `208.4 KiB` max (`0/233 > 256 KiB` L2), and eliminates `FlatSpanMap`'s `HashMap<Vec<u8>, u32>` interning over `341,114` one-use words (`80.7%` of `W_dist`). Every `U_1` word is a width-1 band (`0 B` duplication); only the `81,566` reused words (`4.39 MB`, `53.85 B` mean) span the remaining `B_0 - U_1 = 400,398` bands (`4.91` bands/reused word average).
4. **Two real online-constructor obstacles remain (do not assume them away):**
   - *Not a post-Open contraction:* Because `I(top_3gram)` avoids thin `L`-runs, `A_3g` is not a subset of `A_open` (`l_le_16`), so an online constructor cannot merely contract `Open`'s edge table; it must construct the `741,512` raw bands (`0.0988 r`) directly from BWT `Runs`.
   - *Irreducible `U_1` spelling mass + unmeasured cross-band reuse:* `top_3gram`'s `22.11 MB` spelling (`5.75x` `Open`'s `3.84 MB`, `17.72 MB` = `80.14%` irreducible `U_1`) must still be spelled without chasing `104.40 M` individual `FL` rows. And skipping cross-band deduplication on all `400,398` non-`U_1` bands would duplicate reused words across bands — a byte cost that `census.tsv` does not pin down and must be measured against width-`>=2` hashing or band-space prefix sharing.

## 4. Tie-back to v0.5.23 station balance and next actions

Synthesis 59 proved shipped v0.5.23 Wikidata is worker-bound at every shipped plan (`W/k - S = +54.2 ms` at pinned 8T/6W, `+30.0 ms` at pinned 10T/7W, `+12.5..+24.4 ms` at unpinned 8T–20T/8W), so a paid worker-side `C + E` cut converts directly into wall time. No new claim is created; existing claims carry the work:
- `permutation-constructor-golf`: build the first exact online `top_3gram_flat_1lane` baseline directly from `Runs` (comparing band-indexed `FlatSpan` without `U_1` hashing against width-`>=2` deduplication), measuring actual cross-band spelling bytes and full paid `C + E`.
- `permutation-atlas-valuation` (temporarily deferred at `idea` by #2096 while #2097 landed): re-admit once an open slot frees, audit/import `e131368f` (`top_3gram_flat_1lane`, `top_3gram_direct64_1lane`, `top_2gram_inline32_4lane`) and `v8`, and run a Rust-capable matched `C0/E0/E/g` cell using `#1943` `PhaseStats`.

## Audit and reproduction

```sh
python3 docs/notebook/2026-12-01-synthesis-sixty-first-pass/verify.py --check
```

Verifies 15 immutable SHA-256 blobs across `e131368f`, `6c6cb151`, `95a9eed6`, and `b7c881dc`, 100 `kgram-4lane` TSV rows + 4 logs, 30 `return-bands` TSV rows, 11,637 `census.tsv` rows, and 580 `v8` RAW rows, and byte-compares `summary.json` (`0c8b23b43ea8f5c21706cc8cb68f1abdce8459b29db3213c625ce31ab3c8484d`). Does not recompile or rerun Rust timings or certify production adoption.
