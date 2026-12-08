# Constructor Receipt: `BandBipartite` (`v1` & `v2`) — First Online Baseline for `f1a`

- **Date:** 2026-11-30
- **Claim:** `permutation-constructor-golf`
- **Target product:** `f1a` (`F1a_repair_inl16`: `tau = 2`, inline words `<= 16 B`, 0% one-use inline words on single-cycle blocks, exact production `Open` forward `emit` consumer at 1 lane and 4 lanes)
- **Kind:** `online` (unpriced receipt; **not** a price-linked `catalog.json` row — no fabricated current decoder price; `permutation-atlas-valuation` decides whether/when to price and import)
- **Frozen protocol:** `research/permutation-constructor-probes/band-bipartite-f1a/protocol.md` (committed `b0ac841f1dca479e75b37ebfb2d65d482fdc0a1b` prior to any timing data)
- **Implementation & raw provenance:** `research/permutation-constructor-probes/band-bipartite-f1a/` (`#![forbid(unsafe_code)]`, standalone crate, zero edits to `src/` or root `Cargo.toml`); raw logs `data/heldout_baseline.txt`, `data/heldout_native.txt`.

## 1. Method & Distinct Mechanism

**Band-Space Disjoint-Class Contraction (`BandBipartite`)** operates between `Open`'s `A6b` (`bands`) and `A6c`, replacing `A6c` edge wiring with **zero reads from `edges[0..m]`** and **zero row-graph pointer chasing** (distinct from `#992` `mat_f3b_post_open`, `#1013`/`#1038` post-A6c `F`-bucket chasing, and `O1`/`O2`):
1. 2-pass 10-bit radix sort of `A6b`'s `B` bands by `b.dst()`, partitioning `[0, m)` into contiguous `DstBand`s.
2. Sequential merge of thin runs (`L`-order) against `bands[cursors[a]]` (incoming word `w_in`) and `bands_by_dst[di]` (outgoing word `w_out`), counting `(w_in, w_out)` pairs (`len <= 16`, excluding `mark`).
3. Filter to `count >= 2` (`tau = 2`); run deterministic greedy weighted Max-Directed-Cut to partition word codes into disjoint `A` and `B` (`A ∩ B = ∅`). Because `w_in(next(j)) = w_out(j) in B` cannot lie in `A`, `S = {j != mark : (w_in(j), w_out(j)) in D_cut}` is guaranteed to be an **independent set** on every finite bijection.
4. Direct fused wiring with L1d-resident bitvector + prefix-sum `rank1` compaction (`m -> m' = m - |S|`).

**Constructor-golf progression (`v1 -> v2`, developed on `train[0..117]` only before held-out):**
- **`v1`:** 2-pass flat-Q `A6a`, 512 KiB flat `[u32; 65536]` tables, 3 `L`-order passes with 256-way scattered `edges` writes.
- **`v2`:** Production 1-pass `outq` `A6a` + compact `thin_runs` (post-gate sequential `Reader::wire` decode into `q_ranks`, skipped on fallback), active-byte remapping into L1d-resident `dense_counts`/`dense_fused (u16)`, and sequential `elim_v`/`elim_code` capture + **Band-Order sequential `edges` wiring**.

## 2. Exactness & Guard Verification

Verified 100% exact in **both** baseline x86-64 and `-C target-cpu=native` builds:
- **Exhaustive generic finite permutations (`n = 1..=6`, all 873 bijections × all marks):** `5,039 / 5,039` exact orbit reconstructions + `5 / 5` invalid-input rejections (`n=0`, `mark>=n`, length mismatch, out-of-range, non-bijection).
- **Synthetic BWT & non-BWT multicycle (`13` cases × `8` arms):** `104 / 104` byte-identical to `mibz2::bwt::walk` (including `n=1`, `n=2`, constant, periodic, de Bruijn `B(2,6)`, JSON-like, non-BWT multicycle `64` and `4096`).
- **Wikidata (`corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, built from `origin/bench-data`):**
  - `233` Open-admitted blocks × `8` arms: **`1,864 / 1,864` exact**, **`0` one-use inline fused words** (`0.0%`).
  - `198` forced non-admitted blocks × `8` arms: **`1,584 / 1,584` exact**.
- **Deterministic guard corpora (`guard_runs`, `guard_text`, `guard_random`):** `192 / 192` exact.

## 3. Held-Out Comparison Cell (`wikidata[117..233]`, 116 blocks, `104,398,845` rows)

- **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), single thread pinned to CPU 0 (`taskset -c 0`), `7` interleaved repeats, `min_cut_frac = 0.15` (selected on `train[0..117]`).
- **Contention disclosure:** Baseline x86-64 `[WARM]` experienced ~2× VM peer CPU contention (`ctrl_fwd C = 325.99 ms`, ratios unchanged at `3.56×` / `0.88×`); baseline `[COLD]` and both native `[WARM]` and `[COLD]` were quiet (`ctrl_fwd C = 151.21 / 144.38 / 144.11 ms`). All four tables are preserved verbatim in `data/`.

### Held-out `-C target-cpu=native` (COLD, 7 interleaved repeats, median & `min..max`)

| arm | `C` ms (`min..max`) | `E` ms | `C+E` ms (`min..max`) | `ΔC` vs `ctrl_fwd` | visits (M) | `lit%` | `edg` KiB/b | `rep` KiB/b | `1use` | `pk_scr` KiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 144.11 (`143.43..148.50`) | 119.99 | 263.91 (`262.49..275.76`) | +0.00 | 13.525 | 81.2% | 455.5 | 518.0 | 0 | 798.0 |
| `ctrl_fwd_4lane` | 145.60 (`144.57..148.30`) | 111.94 | 257.67 (`255.59..262.91`) | +1.49 | 13.525 | 81.2% | 455.5 | 518.0 | 0 | 798.0 |
| `v1_B2_compact` | 688.82 (`682.97..698.86`) | 101.50 | 790.32 (`782.19..804.42`) | +544.71 | 10.083 | 50.4% | 339.5 | 416.8 | 0 | 2047.9 |
| `v2_B1_uncompact` | 525.76 (`522.58..543.44`) | 106.11 | 631.87 (`627.26..650.63`) | +381.65 | 10.083 | 50.4% | 455.5 | 532.7 | 0 | 1998.9 |
| `v2_B2_compact` | 557.61 (`550.22..567.64`) | **97.18** | 654.82 (`645.27..664.82`) | +413.50 | **10.083** | **50.4%** | **339.5** | **416.8** | **0** | 1998.9 |
| `v2_B3_compact_4l` | 556.77 (`554.28..564.38`) | 100.08 | 657.33 (`652.83..667.32`) | +412.66 | 10.083 | 50.4% | 339.5 | 416.8 | 0 | 1998.9 |
| **`v2_B4_lit_only`** | **490.63** (`487.22..513.31`) | 101.34 | **591.98** (`587.78..629.72`) | **+346.52** | 10.883 | 52.3% | 366.5 | 434.6 | **0** | **1619.8** |
| `v2_B4_lit_only_4l` | 492.03 (`488.32..495.43`) | 102.65 | 596.07 (`588.99..600.32`) | +347.92 | 10.883 | 52.3% | 366.5 | 434.6 | 0 | 1619.8 |

*(Native WARM medians agree within 1.5%: `ctrl_fwd` `144.38 + 120.00 = 264.46 ms`, `v1_B2_compact` `690.80 + 99.95 = 790.75 ms`, `v2_B2_compact` `558.44 + 96.53 = 654.05 ms`, `v2_B4_lit_only` `498.01 + 102.73 = 599.21 ms`. Baseline x86-64 COLD medians: `ctrl_fwd` `151.21 + 117.84 = 268.29 ms`, `v1_B2_compact` `707.09 + 98.21 = 805.30 ms`, `v2_B2_compact` `600.41 + 94.68 = 694.43 ms`, `v2_B4_lit_only` `538.54 + 99.58 = 638.13 ms`.)*

### Phase Breakdown (native COLD, median ms)

| arm | `a6a` | `a6b` | `bsort` | `cens+cut` | `dict` | `rank+elim` | `wire` | `emit` | `isect/blk` | `fused_codes/blk` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 62.31 | 63.93 | 0.00 | 0.00 | 0.00 | 0.00 | 18.05 | 119.99 | — | 0 |
| `v1_B2_compact` | 125.81 | 64.93 | 7.18 | 136.62 | 6.80 | 110.39 | 238.05 | 101.50 | 61,932 | 885 |
| `v2_B2_compact` | 69.17 | 64.91 | 7.03 | 133.43 | 7.12 | 168.98 | 105.76 | 97.18 | 61,932 | 885 |
| `v2_B4_lit_only` | 69.51 | 64.17 | 6.80 | 99.98 | 2.43 | 146.57 | 101.01 | 101.34 | 61,932 | 340 |

## 4. Guard Corpora & Recorded Guard Failure

- **`guard_runs` (`8 × 200k`):** 8/8 clean fallback (`fb_blk = 8`). `v2_B4_lit_only` `C = 8.87 vs 8.61 ms` native (`+3.0%`, passes `<= 5%`), `9.32 vs 8.63 ms` baseline (`+8.0%`).
- **`guard_text` (`8 × 40k` BWT):** `v2_B2_compact` cuts visits `-31.3%` (`64k -> 44k`), `lit% 57.0% -> 25.5%`, `E 0.32 -> 0.23 ms`, `C+E 3.86 vs 0.88 ms`; `v2_B4_lit_only` fell back cleanly on 8/8 blocks.
- **`guard_random` (`8 × 100k` forced, GUARD FAILURE):** `min_cut_frac = 0.15` did **not** trigger fallback (`fb_blk = 0`). Uniform random bytes over 256 symbols have Poisson `λ ≈ 1.52` collisions per digram across all cycles (`7,866` digrams/blk with count `>= 2`), cutting `21%` of rows, bloating `rep` (`394.9 -> 443.6 KiB/b`), creating `18,949` 1-use marked-cycle fused visits (from multicycle off-cycle counts), and regressing `C+E` `4.3×` (`80.4 vs 18.4 ms`). A future guard must require high mean reuse per minted code (`elim_total / #fused_codes >= 8..16`; Wikidata is `~34×`, random is `~1.8×`).

## 5. Comparator & Disposition

- **First online baseline established for `f1a`:** `v2_B4_lit_only` (`C = 490.63 ms` native / `538.54 ms` baseline COLD, `E = 101.34 / 99.58 ms`, `0` 1-use, `434.6 KiB/b`) and `v2_B2_compact` (`C = 557.61 / 600.41 ms`, `E = 97.18 / 94.68 ms`, `416.8 KiB/b`) are **16–18× faster** than `#992`'s offline RePair build (`8,335–8,772 ms`) and cut `v1`'s constructor cost by **`-19.1%` to `-28.8%`** (`-131` to `-198 ms`).
- **H1 & H2 Verdict — NO PAID DECODER GAIN / SCOPED BAND-INTERSECTION OBSTRUCTION:**
  - `ΔC = +346.5..+449.2 ms` fails H1 (`< 30.6 ms` bare chase floor / `< 95.9 ms` `#1038` post-A6c `r1_clean1_2part`) and H2 (paid `C+E = 592–694 ms` vs `ctrl_fwd` `264–268 ms` and `ctrl_fwd_4lane` `258–259 ms`).
  - **Root cause quantified:** Thin runs shatter `Open`'s `~7,100` bands/blk into **`61,932` intersection intervals/blk** (`1.88` rows/interval), making `L`-order band intersection `O(R_thin + B) ≈ 0.54 m` rather than `O(B)` (`100–134 ms` for `census+cut` alone). Meanwhile, single-round disjoint-class contraction hits a structural ceiling (`-25.5%` visits, `edges = 339.5 KiB/b > 256 KiB` L2, `ΔE = +18..+23 ms` 1-lane, `+9..+12 ms` 4-lane).
  - **Prior STOPs preserved intact:** `#992`, `#1013`, `#1038`, `O1`/`O2` remain unchanged. No decoder adoption claim.
