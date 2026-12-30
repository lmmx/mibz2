# 7\. Spelling return words

[The tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/chase/index.md>) leaves behind a linear sequence of \\(m\\) sixteen-bit word codes stored across compact tour pages, with zero remaining pointer chasing. The pages belong to 96 segments that were walked out of order, so spelling visits the segments in the order that `trace_cycle` recovered, reads each one's pages in turn, and translates every code into its actual return word—either a single literal byte, a short inline word up to sixteen bytes, or a `LONG` slice copied off the flat tape—emitting all \\(n\\) pre-RLE1 bytes of the block into the output buffer. On the ten-thread streaming path, spelling also triggers L1-hot [settlement](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/settle/index.md>) after every 8 KiB chunk so the bytes are checked for RLE1 runs and folded into the block CRC before they ever leave L1 cache.

| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
| --- | --- |
| **Abstract count** | `m` — 26,567,581 total (mean 114,024/block, CV 0.288) |
| **Fitted unit price** | VM 0.98/row + 31.3/long; i9 +15.2/long (\\(R^2=0.963\\)) |
| **i9 cycle share (1T)** | **13.3%** (800.5 M cycles, 0.954 cyc/B, IPC 2.19) |
| **i9 cycle share (10T stream / direct)** | **22.4% (fused `spell_settle`)** / **30.0%** |
| **i9 Top-Down L1 (1T default)** | Ret 50.8% · BadSpec 35.0% · FE 4.0% · BE 10.2% |
| **i9 planner headroom** | **265.7 ms** 1T / **106.5 ms** 10T CPU (combined `spell_settle_bundle`: 3.59→1.09 ns/row 1T, 2.19→1.18 ns/row 10T; [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)) |
| **Atlas role** | **Edge (consumer output)** |

## What the stage does

Every 16-bit code produced by the chase indexes two small lookup tables built during [induction's](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/induction/index.md>) sealing pass: a width table (`widths[code]`) and an inline 16-byte word table (`slots[code]`). When a code is short (`width <= 16`), spelling performs a single unaligned 16-byte load from `slots[code]`, writes all 16 bytes blindly into the output buffer (where trailing slack absorbs the overrun), and advances the output pointer by `width`. On Wikidata, more than four fifths of all codes are 1-byte literals and another eighth are short inline words—yet the remaining `LONG` codes (\> 16 bytes, averaging nearly 100 bytes each) emit over **81% of every output byte**.

Production executes spelling through two distinct hot paths:

- **In-place out-tail tour (`src/open/out_tail_tour.rs`, Track T):** used by single-thread `mibz2::decode` (`spell_direct_no_settle`) and ten-thread `StreamDecoder` (`spell_direct_settle`). Because the chased tour pages initially live in the tail of the block's own output buffer to save memory, the speller watches the gap between the growing output cursor and the remaining tour pages; once they approach each other (which happens on every Wikidata Open block, covering roughly 30.6% of codes), `evacuate_to_edges_u16` copies the remaining pages into `edges` before spelling continues.
- **Deferred-tour direct placement (`src/open/out_tail_tour/program.rs`, Track P):** used by ten-thread `decode_parallel` (`Program::emit`). Here the block's decoded length was found before the chase, and its tour pages wait in a buffer of their own, so the worker spells directly into its slice of the caller's contiguous destination buffer.

**Why spelling pays two completely different taxes at 1T and 10T direct.** On one thread, in the v0.5.33 counters below, spelling is a classic branch-misprediction stage: `LONG` exits happen on 6.4% of codes (10.9% of pairs), and copying variable-length `LONG` slices drives 35% Bad Speculation at 5.7% BrMiss%. On ten-thread `decode_parallel`, writing directly into a freshly allocated 838.8 MB buffer adds more than a billion kernel first-touch page-fault cycles, driving spelling's IPC down from 2.19 to 1.06 and making it 30% of the entire direct decode.

## The mathematics

Given a well-formed `WordIET` \\(S\\) representing \\((\\mathrm{LF}\_L, L)\\) on \\(\[0, m)\\) and the starting pair \\((p\_0, r\_0)\\) satisfying \\(p\_0 \< m\\), \\(r\_0 \< |S.\\mathrm{wordAt}(p\_0)|\\), and \\(\\mathrm{LF}\_L^{r\_0}(p\_0) = \\mathrm{origPtr}\\), [`LeanBwt/Inversion.lean`](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean>) ([Proving what unsafe Rust takes on trust](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust/index.md>)) defines the complete tour-and-spelling readout (`tourReadout`) over the stage's [return words](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/blog/2026-11-12-rauzy-technical-companion/index.md>):

\\\[ \\begin{aligned} \\mathrm{tourReadout}(S, p\_0, r\_0, n) &amp;:= \\Bigl(\\mathrm{drop}\\bigl(|S.\\mathrm{wordAt}(p\_0)| - r\_0,\\; S.\\mathrm{wordAt}(p\_0)\\bigr) \\\\ &amp;\\qquad \\mathbin{\\Vert} \\mathrm{tourWords}(S, p\_0, L\_{\\text{tour}})\\Bigr)\\big|\_{\[0,\\, n)}. \\end{aligned} \\\]

First, it emits the suffix of \\(S.\\mathrm{wordAt}(p\_0)\\) strictly after \\(\\mathrm{origPtr}\\); then it concatenates the return words of the \\(L\_{\\text{tour}}\\) retained rows visited by \\(\\Psi\_m\\); finally it truncates to \\(n\\) symbols. Two theorems in `LeanBwt/Inversion.lean` establish universal exactness:

- **`tourReadout_eq_walk`:** for *any* column \\(L\\) (valid or corrupt) and *any* representing state \\(S\\), `tourReadout` equals the \\(n\\)-symbol reference \\(\\Psi\\)-walk from \\(\\mathrm{origPtr}\\) byte for byte.
- **`tourReadout_bwt`:** for every non-empty block \\(t : \\mathrm{Fin}\\,n \\to \\Sigma\\) (primitive or periodic), `tourReadout` recovers `List.ofFn t`.

In `LeanBwt/Cost.lean`, `spelledLength` counts the total emitted bytes and `spelledLength_bwt` proves the output conservation law:

\\\[ L\_{\\text{spell}} = \\mathrm{spelledLength}(S, p\_0, r\_0, n) = n. \\\]

Because \\(n\\) is essentially constant across full Wikidata blocks (\\(\\text{CV} = 0.000\\)), block-to-block variation in spelling time is governed not by \\(n\\), but by the number of code dispatches \\(m\\) and the number of `LONG` word exits (`long_spells`).

## Formal statements in Lean

`LeanBwt/Inversion.lean` proves exact byte-for-byte agreement with both the reference \\(\\Psi\\)-walk and the original block \\(t\\), and `LeanBwt/Cost.lean` proves exact output-length conservation.

| Declaration | Kind | Source | Role |
| --- | --- | --- | --- |
| [`LeanBwt.tourReadout`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.tourReadout>) | `def` | [Inversion.lean:43](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L43>) | Emits the tail of `S.wordAt p` past `origPtr`, appends `tourWords`, and takes `n` symbols. |
| [`LeanBwt.tourReadout_eq_walk`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.tourReadout_eq_walk>) | `theorem` | [Inversion.lean:165](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L165>) | Proves spelling along the compressed tour reproduces the reference `Ψ`-walk on any column L (corrupt inputs included). |
| [`LeanBwt.tourReadout_bwt`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.tourReadout_bwt>) | `theorem` | [Inversion.lean:229](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L229>) | Proves `tourReadout` recovers the original block `t` byte for byte for every non-empty block. |
| [`LeanBwt.spelledLength`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.spelledLength>) | `def` | [Cost.lean:471](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L471>) | Abstract output byte count emitted by `tourReadout`. |
| [`LeanBwt.spelledLength_bwt`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.spelledLength_bwt>) | `theorem` | [Cost.lean:546](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L546>) | Output conservation law: `spelledLength S p r n = n` for every valid BWT block. |
| [`LeanBwt.CarriedFacts.copies`](<https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.copies>) | `def` | [CarriedFacts.lean:290](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L290>) | Count bounded PB6 copies with enough output slack for a forward-only final vector. |
| [`LeanBwt.CertifiedInterior.count_le_ideal`](<https://lmmx.github.io/mibz2/lean/LeanBwt/CertifiedInterior.html#LeanBwt.CertifiedInterior.count_le_ideal>) | `theorem` | [CertifiedInterior.lean:28](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CertifiedInterior.lean#L28>) | Bound grants aligned to the unsettled prefix by the number of complete interior groups. |

## Rust implementation

In-place spelling, pair loops, and evacuation live in `src/open/out_tail_tour.rs`; deferred-tour direct spelling lives in `src/open/out_tail_tour/program.rs`.

| Function | Source | Role |
| --- | --- | --- |
| [`Arena::spell_direct_no_settle`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1220>) | [src/open/out\_tail\_tour.rs:1220](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1220>) | Single-thread in-place speller writing directly into the block output buffer before separate RLE1/CRC. |
| [`Arena::spell_direct_settle`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1358>) | [src/open/out\_tail\_tour.rs:1358](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1358>) | 10T streaming speller fusing 8 KiB L1-resident page settlement (`PageSettlement::settle`) into spelling. |
| [`spell_codes_fast`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L808>) | [src/open/out\_tail\_tour.rs:808](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L808>) | Default inner loop since v0.5.35 (`spell-inline-long`): one code at a time, with `LONG` words copied in place, by AVX2 where the CPU has it. It replaced the 2x pair loop `spell_codes_until_long`. |
| [`evacuate_to_edges_u16`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1170>) | [src/open/out\_tail\_tour.rs:1170](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1170>) | Copies remaining tour code pages into `edges` when the growing spelled output approaches the tour tail. |
| [`Program::emit`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L260>) | [src/open/out\_tail\_tour/program.rs:260](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L260>) | Deferred-tour speller used by `decode_parallel` (`10t_direct`), writing straight into the contiguous output and folding the CRC over 32 KiB tiles. |
| [`interior::visit`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/interior.rs#L104>) | [research/composition-probes/carried-facts/trials/interior.rs:104](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/trials/interior.rs#L104>) | Research overlay. Map a clean LONG occurrence to complete groups outside both seams. |

## Cost decomposition

Notice the clean linear structure of spelling's cost map: `n` alone has almost zero cross-block \\(R^2\\) (`0.153`) because every full Wikidata block has \\(n \\approx 900{,}000\\), yet `m + long_spells` explains **\\(96.3\\%\\)** of VM direct spelling time (`0.98 ns/code + 31.3 ns/long`, intercept `−0.4%`). On physical i9 `m3` settled-walk timings, adding `long_spells` to `m` lifts \\(R^2\\) from `0.973` to **`0.987`**, pricing each `LONG` word at **\+15.2 ns** on top of the `2.13 ns/row` tour-and-short-code slope—and holding flat across 1T and 10T while the `m` slope rises `+15%` under L3 contention.

### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
| --- | ---: | ---: | ---: | ---: | --- |
| 1T `decode` (default) | 800.5 M (13.3%) | 2.09 | 2.19 | 15.63 | 50.8 / 35.0 / 4.0 / 10.2% |
| 1T `decode` (`jcc32`) | 788.8 M (13.3%) | 2.12 | 2.25 | 15.28 | 51.9 / 34.1 / 3.3 / 10.7% |
| 10T stream (fused `spell_settle`) | 1138.7 M (22.4%) | 2.98 | 2.19 | 16.78 | 52.2 / 25.8 / 4.0 / 18.0% |
| 10T direct (`spelling`) | 2174.4 M (30.0%) | 2.76 | 1.06 | 19.95 | 27.3 / 19.2 / 12.9 / 40.5% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | \\(R^2\\) | RMSE / Int | Fitted slopes |
| --- | --- | ---: | --- | --- |
| spelling (VM 1T direct) (340.0 µs) | `m (tour_len)` | **0.8763** | 26.0 µs (7.7%) · +29.1% | `m` 2.11 ns |
| spelling (VM 1T direct) (340.0 µs) | `m + long_spells` | **0.9626** | 14.3 µs (4.2%) · -0.4% | `m` 0.98 ns, `long_spells` 31.3 ns |
| settled\_walk (i9 1T min, \#m3) (358.1 µs) | `m + long_spells` | **0.9873** | 10.1 µs (2.8%) · +0.9% | `m` 2.13 ns, `long_spells` 15.2 ns |
| settled\_walk (i9 1T min, \#m3) (358.1 µs) | `m + long_spells + rle1_runs` | **0.9883** | 9.6 µs (2.7%) · +0.2% | `m` 2.11 ns, `long_spells` 15.7 ns, `rle1_runs` 31.7 ns |
| settled\_walk (i9 10T min, \#m3) (404.2 µs) | `m + long_spells + rle1_runs` | **0.9838** | 13.1 µs (3.2%) · +1.4% | `m` 2.58 ns, `long_spells` 14.1 ns, `rle1_runs` 26.6 ns |

**A direct price for the `LONG` visit (23 December 2026).** The `long_spells` slopes above are regression coefficients on settled-walk time at the pre-P6 pin, with `m` correlated 0.86 with the long count in the same fit; they are not a kernel price. A registered i9 PMU split of the 0.5.35 spelling kernel (233 Wikidata blocks plus two distinct 150-block chunks) prices one `LONG` visit at 46 cycles, 8.5 to 8.8 ns single-thread warm, or 15.1 to 15.7 short codes: 0.42 to 0.45 a 58-instruction floor, 0.44 to 0.49 extra mispredicts (about 25 cycles each), 0.06 to 0.15 the bytes. All visit work is 4.1 to 4.2% of the fresh x4 decode (journal `2026-12-22-long-visit-residual`, Round 4). Track T evacuation and settle are not in that figure.

### Inside the stage

From the 19 December spelling and branch-misprediction screens over all 233 Open Wikidata blocks (26,567,581 codes, 209,697,662 pre-RLE1 bytes; mean 7.89 B/code). The timings are from before the v0.5.35 spelling loop.

| Sub-stage / component | Count or share | Measured cost / mechanism |
| --- | --- | --- |
| 1-byte literals (single-byte return words) | 21,668,071 codes (81.56% of codes; 10.33% of bytes) | 0.98 ns/code on VM direct; 1.85 Skylake cycles/code in 2x pair loop |
| Inline non-literals (2–16 B words in inline slot table) | 3,191,459 codes (12.01% of codes; 8.38% of bytes) | Unaligned 16-byte load+store; same pair-loop fast path as literals |
| `LONG` words (\>16 B slices on flat tape) | 1,708,051 codes (6.43% of codes; **81.29% of output bytes**; mean 99.8 B; 61.3% ≤ 64 B) | \+15.2 ns/long on i9 `m3` (+31.3 ns on VM); drives 35.0% BadSpec on i9 1T |
| Edge evacuation (`evacuate_to_edges_u16`) | 233/233 Open blocks evacuate (8,139,476 codes = 30.64% of codes) | Moves remaining tour pages off the output buffer before in-place spelling overtakes them |
| 10T direct demand-zero page-fault tax | 2.174 G cyc (30.0% of decode, IPC 1.06, 40.5% BE) in `10t_direct` vs 1.139 G cyc fused `spell_settle` in `10t_stream` | First-touch kernel faults writing into fresh 838.8 MB output buffer add \>1.0 G BE cycles |

## Permutation atlas role

**Atlas role: Edge (consumer output).** Spelling traverses no permutation of its own; it consumes the flat code stream emitted by [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/chase/index.md>) and materialises the return words defined by [induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/induction/index.md>). Any atlas representation that changes inline word width (today 16 bytes), caps maximum word length, or alters how `LONG` words are stored changes spelling's `m` and `long_spells` slopes directly.

## Levers tried

Fusing 8 KiB L1-hot settlement into streaming spelling (`v0.5.32`) cut the combined cost of spelling, RLE1, and CRC by 44% against separate single-thread passes. On the spelling loops themselves, the 19 December hot-loop and branch-misprediction screens identified two strong, additive levers, and their combination has been the default since v0.5.35 (`spell-inline-long`, a 1x loop that copies `LONG` words in place): **`P6` / `T5`** (in-loop `LONG` handling with AVX2 32B/64B copying, removing `ChunkHit::Long` re-entry and `memcpy@PLT` register clobbers) and **`PB6` / `PB8`** (returning to a 1x loop to halve the `LONG` branch rate and adding branchless 4×16B copies for the 61.3% of `LONG` words in `16..=64` bytes).

| Lever | Status | Change | Measured outcome | Record |
| --- | --- | --- | --- | --- |
| L1-tiled fused `spell_settle` (8 KiB chunks in `10t_stream`, v0.5.32) | **Kept** | Runs RLE1 check and CRC-32 on each 8 KiB page while it is hot in L1 immediately after spelling. | 1.14 G cyc combined (`spell_settle`) vs 2.03 G cyc separate at 1T (−44%); −5.1% `decode_parallel` at 10T. | [v0.5.32 release](<https://github.com/lmmx/mibz2/releases/tag/v0.5.32>) |
| P6 in-loop `LONG` + AVX2 32B/64B copy (`#3721`; `spell-inline-long`, v0.5.35) | **Kept** | Eliminates `ChunkHit::Long` exit/re-entry and dead `memcpy@PLT` spills; doubles `LONG` copy bandwidth 16→32 B/cyc. | −18.6% def / −14.3% 32B vs `P0`; −14.5% def / −11.7% 32B vs `T0` (frames −53% to −63%). On i9 with PB6, whole-decode time ×0.949 at 10T (`par_fused`, Wikidata x4; ×0.970 in `jcc32`). The 2x variant T5 was dropped. | [i9 readback](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-overnight.md#earlier-i9-comparisons-used-to-choose-the-parent>) |
| PB6: 1x loop + branchless `16..=64` 4×16B `LONG` copy (`spell-inline-long`, v0.5.35) | **Kept** | Layered on P6: returns to 1x (LONG hit rate 10.86%→6.43%, zero 50/50 `l0!=LONG` branch) and copies 61.3% of LONGs branchlessly. | −5.2% def / −9.1% 32B additive on top of P6 (−22.9% Callgrind mispredicts, 2.97 GB/s). Shipped with P6; the row above has their i9 result. | [Branch misprediction journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-branch-misprediction.md>) |
| 4x unrolled pair loop (T2) and two-pass page-batched dispatch (PB2–4 / TB2–4) | **Killed** | Checked 4 codes per iteration (T2) or separated short/LONG in two passes over a page. | T2 slowed +4.3%/+5.0% (LONG hit rate \~23% of quads); two-pass slowed +28% to +102% (XMM→GPR cross-domain latency). | [Branch misprediction journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-branch-misprediction.md>) |
| SSSE3/AVX2 `pshufb` 16-code literal packing (P3–P5 / T3–T4) | **Killed** | Fixed `low` partial STLF inside `Program::spell`'s 16-code `while mask != 0` loop. | Recovered 4–5% in 32B build only; stayed pinned by uniform 1..8 mask-loop trip count and 6-cycle `tzcnt`/`blsr` chain. | [Spelling hot-loop journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-spelling.md>) |
| Charge copy guards and visit metadata | **Stopped** | S1–S3 move LONG flags, round a guarded copy or carry a page bound. R1 marks clean interiors at LONG exits. | The default S2 estimate improves by only 0.018 ms. Computing the R1 mask took 16.44 and 8.43 local ns per visit in the training ablation. | [Handoff screen](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs>) |

## External primitive catalogue

Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](<https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json>).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `repeat_ref` (`libdeflate_pshufb_repeat_copy`) | `scalar_ref` | libdeflate (MIT) | 2.458 (515.33) | 2.270 (476.03) | 1.409× (`crc_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `repeat_ssse3` (`libdeflate_pshufb_repeat_copy`) | `ssse3_pshufb` | libdeflate (MIT) | 0.025 (5.27) | 0.025 (5.25) | 0.014× (`crc_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `svb_ref` (`streamvbyte_unpack_vpshufb`) | `scalar_ref` | streamvbyte (Apache-2.0) | 4.381 (66.34) | 4.383 (66.36) | 12.290× (`psum_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `svb_ssse3` (`streamvbyte_unpack_vpshufb`) | `ssse3_pshufb_lut` | streamvbyte (Apache-2.0) | 0.240 (3.64) | 0.251 (3.80) | 0.675× (`psum_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `wildcopy_avx2` (`zstd_wildcopy_16_32`) | `avx2_wildcopy32` | zstd (BSD-3-Clause) | 0.059 (12.48) | 0.061 (12.77) | 0.034× (`crc_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `wildcopy_ref` (`zstd_wildcopy_16_32`) | `scalar_slice_copy` | zstd (BSD-3-Clause) | 0.057 (11.87) | 0.058 (12.10) | 0.033× (`crc_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |

## Open questions

1. **What is left of the spelling headroom since `P6` + `PB6` shipped (Rank 4 in [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)).** `spell_settle_bundle` had the largest per-stage fixed-count headroom in the `#3759` planner, priced on v0.5.33 (`106.5 ms` 10T CPU / `265.7 ms` 1T). In `v6-in-context` VM brackets, `T5` alone saved 9% of spelling, yet shifted from 0 mod 64 to 16 mod 64 inside the `v6b_t5` composite and lost most of that default-build gain until aligned. The kernel that shipped in v0.5.35 fixes its loop alignment at 64 bytes for that reason. The stage counters on this page have not been repeated on it.
2. **Eliminating `10t_direct`'s demand-zero page-fault tax.** Direct `spelling` spends 2.17 G cycles against streaming `spell_settle`'s 1.14 G cycles—an excess of over a billion backend-bound cycles caused by kernel first-touch zero-page faults on fresh 838.8 MB outputs. Transparent huge pages (`bench-direct-output-hugetlb-i9`) and recycled-buffer `10t_par_fused` (Rank 1 in `#3759`) directly target this gap.
3. **Inline word width (`INLINE = 16` confirmed 10T optimum in [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)).** A pure-count model mis-picks `INLINE = 64` (`−5.1%`), but once Skylake's 32 KiB L1d and SIMD copy width are priced, the `#3759` sweep (`INLINE ∈ {4..64}`) puts the exact 10T optimum back at shipped **`INLINE = 16`** (`inline+lens` mean `27.5 KiB` / median `18.0 KiB`, fitting beside the 8 KiB settle tile, vs `53.4 KiB` spilling L1d at `INLINE = 32`). Per-block 2D `(LIMIT, INLINE)` switching adds only `~0.8–1.2%` before dispatch tax.

---

Previous: [6\. The tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/chase/index.md>) · Next: [8\. Settle](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/settle/index.md>) · Back to [Decoder stages](<https://lmmx.github.io/mibz2/pr-preview/pr-4186/stages/index.md>)
