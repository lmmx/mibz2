# Synthesis sixty-two: cold audits of #2109/#2102/#2106, the `BandBipartite` break-even chasm, and the shared `r/n < 0.21` regime boundary

**Scope correction, 2 December 2026:** the later
[independent guard reconstruction and source audit](../2026-12-02-open-admission-and-return-cost/README.md)
shows that `r/n < 0.21` plus frequent three-gram anchors does not imply return-word
reuse: eight guards pass those count predicates with 80.99% singleton bytes.
The two-regime discussion below is a four-corpus observation, not a universal
product-feasibility law. Production also checks a structural cap; count admission
alone does not establish that a block actually takes the Open path. Historical
measurements and frozen verdicts below are unchanged.

1 December 2026. This pass cold-audits three newly merged primary contributions from their immutable artefacts — `kgram-flat-frontier` (#2109, `da562928`), `BandBipartite v9` (#2102, `6bfab702`), and the five-factor `S/C/M/R/D` `ideal-screen` upgrade (#2106, `a74ecf52`) — and connects them with syntheses 59–61, the `#1943` `performance_input_fingerprint` shift, and the active `12/12` open-claim queue. No `src/`, `catalog.json`, `surface.tsv`, claim-status, or frozen-verdict edits are made.

## 1. Cold audit of PR #2109 (`da562928`, `kgram-flat-frontier`)

All 14 archived files under `research/permutation-product-probes/kgram-flat-frontier/` match the receipt's SHA-256 digests (`registration.md` `935d909c...`, `src/main.rs` `d784045e...`, `baseline.tsv` `2b4f9164...`, `native.tsv` `7c57d525...`, both Run 1 VOID TSVs, all 4 logs, and all 4 per-repeat TSVs). Pre-squash PR commits confirm strict pre-data ancestry (`2b02bc31` registration at `21:01:01Z` -> `2ef74b50` probe + data at `21:21:51Z` -> `90667eda` receipt/delta at `21:23:38Z`), and `src/main.rs` enforces `#![forbid(unsafe_code)]` with zero other `unsafe` tokens.

- **Complete per-repeat recomputation:** Recomputing all `148` summary rows (`37 × 4` runs) directly from the `2,072` archived raw repeat rows (`518 × 4` in `*_repeats.tsv`) matches every reported median, minimum, and maximum within `<= 0.0005 ms`, with `struct_B + dict_B == total_B` on all `148/148` rows. Control spreads confirm `8/8` valid Run 2 passes (`<= 1.25x`) and both retained Run 1 contended VOIDs (`1.28–1.75x` baseline text panel, `1.42–1.64x` native). Both valid logs carry `2,100/2,100` exactness PASS and `564/564` Q3 CSR byte-identity PASS.
- **New paired 7-repeat 95% Student-`t` CIs (`df = 6, t = 2.4469`) on held-out Wikidata (`116` blocks, `104,398,845` B):** Unlike #2060 and #2098, #2109 archived all 7 per-repeat timings, allowing exact paired intervals:

| Comparison (`wikidata`, `n = 7` paired) | Base warm (`wins`, gmean `[95% CI]`) | Base cold (`wins`, gmean `[95% CI]`) | Native warm (`wins`, gmean `[95% CI]`) | Native cold (`wins`, gmean `[95% CI]`) |
|---|---|---|---|---|
| `flat_c32` / `flat_c16` | `7/7`, `0.8408 [0.8235, 0.8585]` | `7/7`, `0.9098 [0.9013, 0.9183]` | `7/7`, `0.8631 [0.8125, 0.9168]` | `7/7`, `0.9101 [0.8960, 0.9243]` |
| `flat_c32` / `ref_f4a` | `7/7`, `0.7025 [0.6891, 0.7162]` | `7/7`, `0.8082 [0.7968, 0.8198]` | `7/7`, `0.7829 [0.7279, 0.8421]` | `7/7`, `0.8210 [0.7798, 0.8644]` |
| `flat_c32` / `csr32_c32` | `7/7`, `0.8343 [0.8268, 0.8419]` | `7/7`, `0.9311 [0.9181, 0.9442]` | `6/7`, `0.9658 [0.9058, 1.0298]` | `6/7`, `0.9874 [0.9738, 1.0012]` |
| `flat_c32` / `ctrl_open_fwd_4lane` | `7/7`, `0.2192 [0.2138, 0.2247]` | `7/7`, `0.2653 [0.2632, 0.2673]` | `7/7`, `0.2565 [0.2407, 0.2732]` | `7/7`, `0.2874 [0.2815, 0.2933]` |

  Two new statistical facts follow without relaxing strict C2 (Q1a literal FAIL on `+1,856 B` pad and `0.0954 ms` native warm range overlap stands):
  1. Repeat 5's `0.0954 ms` range overlap (`flat_c32` `25.7958 ms` vs `flat_c16` min `25.7004 ms` on repeat 6) was a single-arm spike in which `flat_c32` still beat `flat_c16` (`26.0558 ms`) by `-0.2600 ms` on repeat 5 (`7/7` paired wins across all 4 cells, upper 95% CI `0.9168`).
  2. **Build asymmetry between `FlatSpan` and `FlatCsr32`:** On baseline x86-64, `flat_c32` beats `csr32_c32` decisively (`-16.6%` warm, `-6.9%` cold, `7/7` wins). On `-C target-cpu=native`, however, both paired 95% CIs span `1.0` (`0.9658 [0.9058, 1.0298]` warm, `0.9874 [0.9738, 1.0012]` cold) — so under native AVX2/BMI2, `FlatCsr32`'s `-1.69 MB` directory halving is statistically indistinguishable from `FlatSpan` in cold mode (`-1.26%` geometric mean).
- **Source-diagnosed `ref_f4a_orig_4lane` discrepancy vs #2098 (`e131368f`):** Four shared Wikidata arms (`ctrl_open_fwd_4lane`, `top_3gram_flat_c16_1lane`, `top_3gram_direct64_c16_1lane`, `top_2gram_inline32_4lane`) match #2098 to **0 bytes and 0 visits**. By contrast, `ref_f4a_orig_4lane` differs by **`-8,466` visits (`2,783,499` vs `2,791,965`) and `+904,652 B` (`51,996,188` vs `51,091,536 B`, `52.00` vs `51.09 MB`)**. Diffing `build_repair_mask` in both `src/main.rs` files isolates the exact cause: #2060/#2098 used a doubly-linked `PairRec` list + `BinaryHeap<(count, pid)>` (tie-breaking on sequential `pid`), whereas #2109 replaced it with `HashMap<u64, HashSet<u32>>` + `BinaryHeap<(count, pair_key)>` + `occs.sort_unstable()` (tie-breaking on packed `(a << 32) | b`). This changes no verdict (`top_3gram_flat_c32_1lane` beats both F4a builds by `20–30%`), but `permutation-atlas-valuation` must record the distinct RePair tie-breaking variant when importing #2098 and #2109 together.

## 2. Cold audit of PR #2102 (`6bfab702`, `BandBipartite v9`) & the constructor break-even chasm

All 13 audited immutable blobs under `research/permutation-constructor-probes/band-bipartite-f1a/` (`protocol-v9.md`, `src/band_bipartite.rs`, `src/main.rs`, and `data/v9/*`) pass SHA-256 checks; `src/main.rs` enforces `#![forbid(unsafe_code)]` with zero `unsafe` tokens in `src/band_bipartite.rs`; pre-squash PR commits confirm `5d5ca19f` (`20:49:35Z`) -> `d11ec41d` (`20:50:00Z`) -> `16e2aef4` (`21:03:11Z`); and `parity-{baseline,native}.txt` each log `4,550/4,550` exact `v8/v9` comparisons. Recomputing all `580` RAW lines (`290` baseline + `290` native) reproduces all `16` rows of `data/v9/summary.csv` to `<= 1e-6 ms` and confirms strict C2 STOP (`Rule 1`: `6/8` primary, `Rule 2`: `5/8` primary, `CE9 < CE8`: `8/8`).

Joining `#2102`'s raw phase rows against `#2109` on the **exact same 116 held-out Wikidata blocks** exposes a structural break-even chasm that neither receipt quantifies alone:

| Arm (held-out Wikidata `116` blks, `EVICT64` / cold) | Build | Control | `ΔC` (ms) | `ΔE_save` (ms) | `ΔC / ΔE_save` | Largest single `ΔC` phase (`vs ΔE_save`) |
|---|---|---|---:|---:|---:|---|
| `v9_B4_lit_only_4l` (`11.03 M` vis, `50.7 MB`) | native | `ctrl_fwd_4lane` | `+105.38` | `+11.71` | **`9.00x`** | `rank` `32.62 ms` (`2.79x`), `cens+cut` `32.19 ms` (`2.75x`), `Δwire` `+29.24 ms` (`2.50x`), `bsort` `11.60 ms` (`0.99x`) |
| `v9_B4_lit_only_4l` | baseline | `ctrl_fwd_4lane` | `+152.47` | `+7.15` | **`21.34x`** | `rank` `47.92 ms` (`6.71x`), `Δwire` `+45.66 ms` (`6.39x`), `cens+cut` `33.84 ms` (`4.74x`), `bsort` `13.10 ms` (`1.83x`) |
| `v9_B3_compact_4l` (`10.64 M` vis, `49.3 MB`) | native | `ctrl_fwd_4lane` | `+130.06` | `+12.10` | **`10.75x`** | `rank` `43.01 ms` (`3.55x`), `cens+cut` `41.09 ms` (`3.40x`) |
| `v9_B4_lit_only` (1-lane) | native | `ctrl_fwd` | `+105.35` | `+20.90` | **`5.04x`** | `rank` `32.52 ms` (`1.56x`), `cens+cut` `31.78 ms` (`1.52x`) |
| `top_3gram_flat_c32_1lane` (`2.83 M` vis, `36.83 MB`, prebuilt) | native | `ctrl_open_fwd_4lane` | — | **`+90.76`** | — | **`7.75x` larger `ΔE_save` than `v9_B4_lit_only_4l`** |
| `top_3gram_flat_c32_1lane` (prebuilt) | baseline | `ctrl_open_fwd_4lane` | — | **`+97.69`** | — | **`13.67x` larger `ΔE_save` than `v9_B4_lit_only_4l`** |

Three engineering consequences follow directly:
1. **Why micro-optimising `BandBipartite` (`v10`) cannot reach `C+E` break-even on `B4_lit_only_4l`:** Even after nine generations of engineering (`v1` -> `v9`), `B4_lit_only_4l` trims visits by only `-18.4%` (`13.53 M -> 11.03 M`), yielding just `+11.71 ms` native / `+7.15 ms` baseline of 4-lane emission saving (`EVICT64`). Every individual `v9` phase (`cens+cut`, `rank`, `Δwire`) exceeds `2.5x` the entire emission saving, and `bsort` alone (`11.60 ms`) consumes `99.1%` of it. (In addition, baseline `v8`/`v9` pay `+8.4..+9.5 ms` extra in `a6a` vs `ctrl_fwd`, whereas native `v9` runs `-1.5..-2.7 ms` faster in `a6a`.) Eliminating baseline `%cl` shifts or trimming `cens+cut` can move `v9` as an isolated constructor benchmark, not close a `9–21x` `ΔC / ΔE_save` gap.
2. **Why `top_3gram_flat_c32_1lane` changes the constructor game:** On the same blocks, `top_3gram_flat_c32_1lane` cuts visits `-79.1%` (`2.83 M`), delivering **`7.75x` (native) to `13.67x` (baseline) larger cold emission headroom (`+90.8..+97.7 ms`)** at `36.83 MB`, while its `a <= 2/block` contiguous interval bypasses `bsort`, `cens+cut`, `rank`, and `Δwire` completely (synthesis 61).
3. **`FlatSpan` + `c32` directly unlocks synthesis 61's zero-hash band-indexed constructor:** Because `FlatSpan` (`u64` `(len, start)`) beats `FlatCsr32` decisively on baseline and ties/leads on native without requiring monotone CSR packing (`off[w] <= off[w+1]`), a single-pass band-indexed constructor from `Runs` can emit `spans: Vec<u64>` into arbitrary or prefix-shared `spelling` slices and directly reuse the `c32` 32-byte chunk emitter.

## 3. Cold audit of PR #2106 (`a74ecf52`), the shared `r/n < 0.21` regime boundary, and the `12/12` claim cap

- **Cold verification of #2106:** Both `research/ideal-screen/src/main.rs` and `real-control/src/main.rs` enforce `#![forbid(unsafe_code)]`; both `Cargo.lock` files pin `mibz2 0.5.23`; `frontier.performance_input_fingerprint` confirms `v0.5.23` (`76f3a3ae`) hashes to `fd39ab7da67d46c7` while `#1943` (`cc2dfab6`) and current `master` hash to `a3608a9babf26a8b`; and `unittest discover` runs `23/23` `research/ideal-screen/test_screen.py` unit tests `OK` (`0.38 s`). `bench-ideal-screen` is not yet in `.just/bench.just` or `bench/workstation-queue.txt`, and `frontier/model/receipt.json` stays `historical` (`STALE`).
- **Unified `r/n < 0.21` regime-alignment law:** Combining `#2109` Q2 (`docs_md`, `src_rs`, `repo_json`: `0/34` Open-admitted blocks, `0/12` `corpus × k` cells pass, `tot/n = 0.936–2.116`, `U_1/n = 76.6–98.2%` for `k >= 2`), `post-1080-open-admission` (`surface.tsv`), `#2106` (`renewal-s5-registration.md` §1: `C` oracle covers `OpenCells`-admitted blocks only), and synthesis 59 (`v0.5.23` Wikidata worker-bound at every shipped plan; pinned `10T` held at `7W` to avoid `8W` `Segmented` text cliff `+14.6%`) establishes a clean two-regime split:
  - **`r/n < 0.21` (`Open` regime, Wikidata):** Both `OpenCells` and single-interval `k`-gram return maps (`k = 3` unique compact optimum before `k = 4`'s `29.15%` `U_1/n` wall) live strictly in this regime, where `v0.5.23` is worker-bound and paid `C+E` cuts convert to wall time.
  - **`r/n >= 0.21` (`Segmented` regime, prose/code/JSON):** Single-interval `k`-gram maps are structurally dead (`0/12` pass); improvements here belong to `Segmented` walk/concurrency control (`fallback-walk-footprint`, `segmented-scratch-rss-trim-rescue`) or genuinely distinct dense-permutation families.
- **Shared `12/12` `max_open_claims` queue bottleneck & swarm-series readiness:** On `9f11086c`, `open` claims sit at `12/12` (after `702f8bb0` admitted `recovery-projection-parity`), simultaneously trapping three converging follow-ons at `idea`:
  1. `take-review-parked-consolidation` (P1, unblocking 4 deadlocked parked consolidation PRs `#2003/#2016/#2031/#2039`);
  2. `ideal-parts-model-renewal-run` (P2, opened in `#2106` to add `bench-ideal-screen` and queue the post-`#1943` 5-factor i9 run);
  3. `permutation-atlas-valuation` (P2, deferred in `#2096`, now owing canonical import for `#2098`, `#2102`, `#2109`, and `#2064` + `#1943` `PhaseStats` pricing).
  Two open claims (`blog-card-admission-shaped` `#2107`, `recovery-projection-parity` `#2112`) are actively in integration; as they merge, slots open cleanly in priority order without inventing new claims. Independently, `#2110` and `#2113` converged PR `#2024` rev 3 (`autonomous-swarm-article-draft`) to verified ready-for-owner-review with the hold cleanly exposed in `needs_louis` (`59684e6c`).

## Audit and reproduction

```sh
python3 docs/notebook/2026-12-01-synthesis-sixty-second-pass/verify.py --check
```

Verifies 33 immutable SHA-256 blobs across `#2109`, `#2102`, and `#2106`, recomputes `148` summary rows from `2,072` `#2109` raw repeats + `580` `#2102` RAW rows (`16/16` `summary.csv` cells), verifies `23/23` `ideal-screen` unit tests and immutable `performance_input_fingerprint` values (`76f3a3ae`, `cc2dfab6`), and byte-compares `summary.json` (`98ccb8b278affb8d8fd018631e2610ebd7af33c604f8f2a7176eeb01dcd51cae`). Does not recompile or rerun Rust timings; standalone `ctrl_open_fwd_4lane` remains a prebuilt consumer control rather than production `lanes::walk` `E0`.
