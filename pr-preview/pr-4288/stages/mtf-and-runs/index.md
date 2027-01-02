# 2\. MTF and runs

A bzip2 encoder does not feed the Burrows–Wheeler [last column](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/blog/2026-12-08-taking-a-bwt-apart/index.md>) \\(L\\) straight into Huffman coding. Because \\(L\\) contains long stretches of identical bytes and strong local recency bias, bzip2 first passes \\(L\\) through a move-to-front (MTF) transform, which turns every equal-byte run into a streak of zeros, and then encodes each streak of zeros in bijective base 2 using two special symbols, `RUNA` and `RUNB` (known as RLE2). Stage 2 undoes both transforms at once and, on compressible blocks, emits compact two-byte [run records](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/blog/2026-11-08-bwt-runs-from-mtf-codes/index.md>) `(byte, run_len)` directly—skipping the step of writing out a full 900 KiB byte column altogether.

**Since 0.5.38, `decode_parallel` usually goes one step further.** With AVX2, at least eight physical cores and at least as many threads as cores, this stage writes no run records either: it queues each run's ranks for the [Open kernel](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/blog/2026-11-19-open-returns/index.md>) itself, and [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/stages/pass-1/index.md>) is skipped ([\#3940](<https://github.com/lmmx/mibz2/pull/3940>)). Since 0.5.39 the readers do the same, with AVX2, whatever the number of threads or cores ([\#4027](<https://github.com/lmmx/mibz2/pull/4027>)). The rest of this page describes the stage that writes records, which every block the new front declines still uses.

| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
| --- | --- |
| **Abstract count** | `mtf_runs` — 16,320,934 total (mean 70,047/block, CV 0.305) |
| **Fitted unit price** | 4.62 ns/run (\\(R^2=0.978\\)) |
| **i9 cycle share (1T)** | **9.7%** (581.6 M cycles, 0.693 cyc/B, IPC 2.92) |
| **i9 cycle share (10T stream / direct)** | **11.9%** / **8.8%** |
| **i9 Top-Down L1 (1T default)** | Ret 80.3% · BadSpec 12.2% · FE 2.4% · BE 5.1% |
| **i9 planner headroom** | **27.0 ms** 1T (1.68→1.27 ns/mtf\_run) / **32.9 ms** 10T CPU (1.88→1.38 ns/mtf\_run; [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)) |
| **Atlas role** | **Minor (outside main BWT atlas)** |

## What the stage does

The stage reads the one-byte-per-symbol stream produced by [Huffman decoding](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/stages/huffman/index.md>) and maintains the active 256-entry symbol list in order of most recent use. Whenever it reads a streak of `RUNA` and `RUNB` tokens, it computes the exact run length \\(r\\) of the current front-of-list symbol `list[0]` in one bitmask pass without emitting individual bytes. Whenever it reads a non-zero index \\(s \\ge 1\\), it pulls `list[s]` to position `0`, shifts `list[0..s]` right by one slot, records `(byte, run_len)` in the compact run-record buffer, and increments that byte's total count for [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/stages/pass-1/index.md>).

On x86-64 with AVX2, the first 32 entries of the MTF list live permanently in two 16-byte vector registers (`f0` and `f1`). Because nearly every move on structured text lands within the top 32 symbols, the hot loop executes a branchless near-move with four `vpshufb` shuffles and two `vpor` instructions, falling out of line to a seven-row vector shift only on the rare far moves (\\(s \\ge 33\\)). Blocks that fail the run-record admission check (such as dense binary or random inputs) fall back to `mtf::mtf_compact`, which expands the full byte column for the multi-chain `Segmented` walker.

**Why MTF is the most retiring-bound stage in the decoder.** On the Intel Core i9-10900K, `mtf_rle2` retires roughly four fifths of all pipeline slots at nearly three instructions per cycle, with almost no backend stall. Unlike the pointer-chasing stages downstream, microarchitectural cleanup buys almost nothing here; moving its cost requires fewer instructions per run or processing more than one literal at a time.

## The mathematics

Let \\(\\Sigma\_0 = (a\_0, a\_1, \\dots, a\_{k-1})\\) be the initial ordered list of active bytes declared in the block header's symbol bitmap. Move-to-front maintains a state permutation \\(\\sigma\_t \\in S\_k\\) (represented as the list \\(M\_t = (\\sigma\_t(0), \\dots, \\sigma\_t(k-1))\\)) updated at each non-zero index \\(s\_t \\in \\{1, \\dots, k-1\\}\\) by right-composing with the cyclic prefix rotation \\(\\rho\_s = (0\\; 1\\; \\dots\\; s)\\):

\\\[ M\_{t+1}\[0\] = M\_t\[s\_t\], \\qquad M\_{t+1}\[j\] = M\_t\[j-1\] \\quad (1 \\le j \\le s\_t), \\qquad M\_{t+1}\[j\] = M\_t\[j\] \\quad (j \> s\_t). \\\]

Consecutive zeros between two non-zero moves do not change \\(M\_t\\); they merely repeat \\(M\_t\[0\]\\). bzip2 encodes a streak of \\(r \\ge 1\\) zeros as a word \\(d\_0 d\_1 \\dots d\_{q-1} \\in \\{\\mathrm{RUNA}, \\mathrm{RUNB}\\}^q\\) in bijective base 2:

\\\[ r = \\sum\_{j=0}^{q-1} (1 + d\_j)\\, 2^j, \\qquad d\_j \\in \\{0, 1\\}, \\\]

where \\(\\mathrm{RUNA} \\mapsto 0\\) and \\(\\mathrm{RUNB} \\mapsto 1\\). Grouping each leading zero-run with the symbol that precedes it yields the exact run-length decomposition of the BWT last column:

\\\[ L = c\_1^{\\,r\_1} \\, c\_2^{\\,r\_2} \\cdots c\_\\rho^{\\,r\_\\rho}, \\qquad \\sum\_{i=1}^{\\rho} r\_i = n. \\\]

Because maximal equal-byte runs are precisely the pieces that `WordIET.ofColumn` builds from `List.splitBy` in `LeanBwt/IET.lean`, emitting `(c_i, r_i)` directly from MTF/RLE2 delivers the mathematical input to BWT inversion without ever materialising the \\(n\\)-byte array \\(L\\).

## Formal statements in Lean

As with Huffman decoding, MTF and RLE2 sit immediately upstream of `research/lean-bwt/`. The Lean formalisation begins at `WordIET.ofColumn`, which splits \\(L\\) into maximal equal-byte runs—the exact representation `runs::front_compact` constructs directly.

| Declaration | Kind | Source | Role |
| --- | --- | --- | --- |
| [`LeanBwt.WordIET.ofColumn`](<https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.ofColumn>) | `def` | [IET.lean:280](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L280>) | Consumes maximal equal-symbol runs (`List.splitBy`) of L — the exact objects `front_compact` emits directly. |
| [`LeanBwt.WordIET.ofColumn_totalWidth`](<https://lmmx.github.io/mibz2/lean/LeanBwt/IET.html#LeanBwt.WordIET.ofColumn_totalWidth>) | `theorem` | [IET.lean:377](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/IET.lean#L377>) | Proves that summing run widths recovers block length n. |
| [`LeanBwt.RankGaps.split`](<https://lmmx.github.io/mibz2/lean/LeanBwt/RankGaps.html#LeanBwt.RankGaps.split>) | `def` | [RankGaps.lean:190](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/RankGaps.lean#L190>) | Retains the primary singleton without reclassifying shortened thick fragments. |
| [`LeanBwt.RankGaps.scatter_rank`](<https://lmmx.github.io/mibz2/lean/LeanBwt/RankGaps.html#LeanBwt.RankGaps.scatter_rank>) | `theorem` | [RankGaps.lean:156](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/RankGaps.lean#L156>) | A thin byte prefix plus the thin count so far gives the exact retained rank in stable byte order. |
| [`LeanBwt.CarriedFacts.certified`](<https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.certified>) | `def` | [CarriedFacts.lean:55](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L55>) | Detect whole thin-only bitmap interiors with a separate last literal. |
| [`LeanBwt.CarriedFacts.packets`](<https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.packets>) | `def` | [CarriedFacts.lean:62](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L62>) | Count groups of four front swaps, retaining the actual fourth width. |

## Rust implementation

Compressible blocks pass through `runs::front_compact` into `runs::front_avx2_u8` (with NEON and scalar twins); blocks that require a full byte column use `mtf::mtf_compact`.

| Function | Source | Role |
| --- | --- | --- |
| [`runs::front_compact`](<https://github.com/lmmx/mibz2/blob/master/src/runs.rs#L925>) | [src/runs.rs:925](<https://github.com/lmmx/mibz2/blob/master/src/runs.rs#L925>) | Dispatches compact 1-byte symbol streams directly to run records `(byte, run_len)` plus symbol counts. |
| [`runs::front_avx2_u8`](<https://github.com/lmmx/mibz2/blob/master/src/runs.rs#L1153>) | [src/runs.rs:1153](<https://github.com/lmmx/mibz2/blob/master/src/runs.rs#L1153>) | AVX2 hot loop: 2-register 32-byte MTF front, `RUNA`/`RUNB` decoding via 64-bit masks, and run-record emission. |
| [`runs::front_scalar_compact_with_syms`](<https://github.com/lmmx/mibz2/blob/master/src/runs.rs#L1025>) | [src/runs.rs:1025](<https://github.com/lmmx/mibz2/blob/master/src/runs.rs#L1025>) | Portable scalar twin for non-AVX2/NEON hosts and Miri verification. |
| [`mtf::mtf_compact`](<https://github.com/lmmx/mibz2/blob/master/src/mtf.rs#L782>) | [src/mtf.rs:782](<https://github.com/lmmx/mibz2/blob/master/src/mtf.rs#L782>) | Fallback MTF/RLE2 expander emitting full byte columns for dense blocks routed to `Segmented`. |
| [`finish_rank`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/finish.rs#L4>) | [research/composition-probes/rank-gap-streams/finish.rs:4](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/rank-gap-streams/finish.rs#L4>) | Research probe. Correct the split primary and retain the raw within-byte thin ranks. |
| [`count::symbols`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L43>) | [research/composition-probes/carried-facts/count.rs:43](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L43>) | Research census. Count interior certificates, same-rank packets and exceptional final widths. |

## Cost decomposition

`mtf_runs` alone explains nearly all cross-block time variation (\\(R^2 = 0.978\\)), rising to \\(R^2 = 0.982\\) when `huff_syms` is added to capture the zero-run scan work between literals. On the i9-10900K, `mtf_rle2` is the cleanest retiring-bound stage in the entire pipeline: high IPC, negligible backend stalls, and modest branch misprediction.

### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
| --- | ---: | ---: | ---: | ---: | --- |
| 1T `decode` (default) | 581.6 M (9.7%) | 2.03 | 2.92 | 5.16 | 80.3 / 12.2 / 2.4 / 5.1% |
| 1T `decode` (`jcc32`) | 580.7 M (9.8%) | 2.03 | 2.93 | 5.19 | 80.6 / 12.2 / 2.5 / 4.7% |
| 10T stream (default) | 605.8 M (11.9%) | 2.03 | 2.81 | 5.26 | 77.7 / 12.0 / 3.2 / 7.2% |
| 10T direct (default) | 639.6 M (8.8%) | 2.04 | 2.68 | 5.18 | 74.9 / 11.0 / 3.0 / 11.1% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | \\(R^2\\) | RMSE / Int | Fitted slopes |
| --- | --- | ---: | --- | --- |
| mtf\_rle2 (VM 1T) (316.5 µs) | `mtf_runs` | **0.9780** | 14.8 µs (4.7%) · -2.3% | `mtf_runs` 4.62 ns |
| mtf\_rle2 (VM 1T) (316.5 µs) | `huff_syms + mtf_runs` | **0.9822** | 13.3 µs (4.2%) · -8.9% | `huff_syms` 0.97 ns, `mtf_runs` 3.44 ns |

### Inside the stage

The 19 December audit of `runs::front_avx2_u8` showed zero stack spills, zero partial store-to-load forwarding hazards, and zero reloaded loop state on the 25-instruction hot path covering nearly all Wikidata literals. On Skylake, `llvm-mca` places the bottleneck on port 5 (the four `vpshufb` shuffles per near move), while on two-shuffle-port cores (Golden Cove) the bitmask walk (`tzcnt`/`blsr`/`bzhi`/`shrx`) dominates.

From the 19 December screen of `runs::front_avx2_u8` on 383 records-route Wikidata blocks (15,147,621 literals, all 233 Open blocks included) and 52 text blocks (10,240,638 literals).

| Sub-stage / component | Count or share | Measured cost / mechanism |
| --- | --- | --- |
| Near moves (`s < 33`, two 16-byte XMM registers `f0, f1`) | 98.48% of Wikidata literals (94.86% on text\_x4) | 25 instructions / 31 uOps / 8.74 Skylake cycles/iter (4 `vpshufb` on port 5) |
| Far moves (`s >= 33`, 224-byte second-level SIMD rows) | 1.52% of Wikidata literals (5.14% on text\_x4) | Out-of-line vector shift across 7 × 32 B rows |
| Run-length continuation (`RUNA`/`RUNB` \> 127 rows) | 1.14% of Wikidata literals (0.37% in 128–254, 0.77% \> 254) | Split into continuation 2-byte run records |
| Next literal in same 64-bit bitmask word | 97.42% of Wikidata literals (2.58% word crossings) | `tzcnt` + `blsr` + `bzhi` + `shrx` walk (\~65% of front time on Golden Cove) |

## Permutation atlas role

**Atlas role: Minor (outside the main BWT permutation atlas).** Move-to-front maintains a small 256-entry permutation updated at every non-zero symbol by rotating a prefix `[0..s]` right by one position. Unlike the BWT's \\(n\\)-element permutation downstream, this list fits in two vector registers for 98.5% of moves, and an earlier attempt to replace it with a dense-rank representation was tried and killed.

## Levers tried

Direct run-record emission and the two-register `vpshufb` front are kept. Ten exact variants across eight mechanisms in the 19 December hot-loop screen—covering base-plus-displacement loads, `cold_path()` hints, three-shuffle updates, deferred count summation, and tile-expanded literal walks—produced zero keepers on the VM, leaving only two Skylake-specific microarchitectural leads (`V3b` three-shuffle update and a `tzcnt` false-dependency breaker) untested on the i9 itself. Across all 452 blocks in the six-corpus census, no cheap pre-MTF predictor cleanly separates Open from non-Open blocks without sacrificing recall or relying on a fragile boundary (`rle2_exact` reaches 0 FP/0 FN at 316.6 ms ×4 CPU, while `sym_open_hmin_16384` clears `runs` only 3.8% above its 15,785-symbol count and still hits `text#7`), so applying `retained-ranks` after `OpenCells::cap` on the merged worker stack achieves exact admission (0 FP, 0 FN, 0 pre-MTF cost).

| Lever | Status | Change | Measured outcome | Record |
| --- | --- | --- | --- | --- |
| Direct MTF-to-run-records front (`front_avx2_u8`) | **Kept** | Emits compact 2-byte `(symbol, run_len)` records directly from MTF/RLE2 without materialising the 900 KiB column L. | Retiring-bound at 80.3% Ret, IPC 2.92 on i9 1T (77.7% Ret at 10T stream). | [BWT runs from MTF codes](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/blog/2026-11-08-bwt-runs-from-mtf-codes/index.md>) |
| 16-byte SSE/AVX2 `vpshufb` two-register front (`s < 33`) | **Kept** | Keeps top 32 MTF symbols in two XMM registers (`f0`, `f1`), covering 98.5% of Wikidata moves branchlessly. | Shipped baseline; 2.68 ns/literal on VM, 2.03 insns/B on i9. | [MTF front hot-loop journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-mtf-front.md>) |
| 3-shuffle near-move update (V3 / V3b: `alignr` + mask / `vpblendvb`) | **Parked** | Cuts port-5 shuffles per near move from 4 to 3 (llvm-mca Skylake 8.74→7.24 cyc/iter, −17%). | Neutral on 2-shuffle-port Golden Cove VM (0.997x–1.014x); untested on Skylake i9 (\~1.2% projected 1T max). | [MTF front hot-loop journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-mtf-front.md>) |
| Deferred count pass (V4) and tile-expanded literal walk (V5 / V5w) | **Killed** | Removed per-literal count RMW into a post-pass (V4) or expanded literal indices per 16/64-word tile (V5). | V4 slowed +10–17% (lost OoO overlap); V5 slowed +24–34% (added stores &amp; shifted loads). | [MTF front hot-loop journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-mtf-front.md>) |
| Base+displacement `STEPS` loads (V1 / V1f) &amp; `cold_path()` hints (V2) | **Killed** | Replaced indexed `vpshufb` loads to avoid Skylake un-lamination; added `cold_path()` hints. | V1/V1f +0.6% to +8.1% slower on VM; V2 emitted byte-identical assembly. | [MTF front hot-loop journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-hot-loop-chain-mtf-front.md>) |
| L1d-batched MTF fold into Pass 1 | **Killed** | Fused MTF emission directly into Open construction queues. | Stopped under gate; `mtf-fold-batch-measure` could not overcome gating overhead. | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Retained ranks at the split front | **Kept** | Carry the thin count before each strip into induction. Only a split primary changes subsequent same-byte ranks. | 7 primary splits in 233 blocks. On the 117 training blocks with Rust 1.99.1 the default finalisation cost fell from 7.06 to 1.53 ns per strip. See induction for the paid worker. | [Retained ranks](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md>) |
| Thin interiors and four front swaps | **Stopped** | M1 uses the RUNA and RUNB pattern to omit thick checks. M2 cancels four identical swaps and combines histogram updates. | The mask costs 1.75 ns per word. Even deleting all four moves on 36,819 packets would save only 0.143 ms on Wikidata ×4. | [Handoff screen](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs>) |
| Pre-MTF Open predictors vs post-`OpenCells::cap` admission | **Kept** | Evaluated 9 intrinsic pre-MTF predictors across all 452 blocks (6 corpora) against running `retained-ranks` after `OpenCells::cap` on the merged worker stack without `split-flatq`. | `rle2_exact`: 0 FP/0 FN but 316.6 ms ×4 CPU; `sym_open_hmin_16384`: 0 WD/runs/pattern FP but only 3.8% above `runs#0` (`huff_syms=15,785`) and still FP on `text#7`. Post-`OpenCells::cap` admission: 0 FP, 0 FN, 0 pre-MTF cost. | [open-predictor-eval.json](<https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/open-predictor-eval.json>) |

## External primitive catalogue

Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](<https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json>).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `b2i_bmi1` (`simdjson_bitmask_to_index_tzcnt`) | `bmi1_tzcnt_blsr` | simdjson (Apache-2.0) | 26.265 (6.22) | 26.505 (6.27) | 44.893× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `b2i_ref` (`simdjson_bitmask_to_index_tzcnt`) | `scalar_ref` | simdjson (Apache-2.0) | 35.694 (8.45) | 32.918 (7.79) | 61.014× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `count0_avx2` (`avx2_vpsadbw_byte_hist_reduce`) | `avx2_popcnt` | AVX2 idiom (clean-room idiom) | 0.050 (10.40) | 0.050 (10.40) | 0.142× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `count0_ref` (`avx2_vpsadbw_byte_hist_reduce`) | `scalar_ref` | AVX2 idiom (clean-room idiom) | 0.117 (24.45) | 0.116 (24.35) | 0.333× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `mtf_ref` (`avx2_mtf_front_shift_32`) | `scalar_copy_within` | AVX2 idiom / repo (clean-room idiom) | 4.847 (73.39) | 4.924 (74.56) | 1.000× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `mtf_ssse3` (`avx2_mtf_front_shift_32`) | `ssse3_3shuffle_near32` | AVX2 idiom / repo (clean-room idiom) | 2.839 (42.98) | 2.846 (43.09) | 0.585× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `nib_avx2` (`simdjson_nibble_vpshufb_classify`) | `avx2_vpshufb` | simdjson (Apache-2.0) | 0.062 (13.12) | 0.062 (12.94) | 0.178× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `nib_ref` (`simdjson_nibble_vpshufb_classify`) | `scalar_ref` | simdjson (Apache-2.0) | 0.403 (84.55) | 0.403 (84.47) | 1.152× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `pdep_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pdep` | Intel BMI2 ISA (clean-room idiom) | 0.443 (0.10) | 0.453 (0.11) | 0.756× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `pdep_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.455 (9.58) | 40.509 (9.59) | 69.143× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `pext_bmi2` (`avx2_pdep_pext_scatter_extract`) | `bmi2_pext` | Intel BMI2 ISA (clean-room idiom) | 0.444 (0.10) | 0.454 (0.11) | 0.759× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `pext_ref` (`avx2_pdep_pext_scatter_extract`) | `scalar_ref` | Intel BMI2 ISA (clean-room idiom) | 40.918 (9.69) | 40.942 (9.69) | 69.926× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `pxor_clmul` (`simdjson_prefix_xor_clmul`) | `pclmulqdq_sse2` | simdjson (Apache-2.0) | 0.273 (0.07) | 0.280 (0.07) | 0.468× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `pxor_ref` (`simdjson_prefix_xor_clmul`) | `scalar_ref` | simdjson (Apache-2.0) | 0.585 (0.14) | 0.586 (0.14) | 1.000× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `sel64_bmi2` (`succinct_select64_pdep_tzcnt`) | `bmi2_pdep_tzcnt` | paper (Pandey et al. 2017) (clean-room from paper) | 1.906 (0.45) | 1.716 (0.41) | 3.247× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `sel64_ref` (`succinct_select64_pdep_tzcnt`) | `scalar_ref` | paper (Pandey et al. 2017) (clean-room from paper) | 0.745 (0.18) | 0.806 (0.19) | 1.272× (`pxor_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `zr_avx2` (`avx2_rle2_zero_run_scan`) | `avx2_bmi1` | AVX2/BMI1 idiom (clean-room idiom) | 0.053 (11.07) | 0.053 (11.10) | 0.151× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `zr_ref` (`avx2_rle2_zero_run_scan`) | `scalar_ref` | AVX2/BMI1 idiom (clean-room idiom) | 0.399 (83.70) | 0.399 (83.69) | 1.141× (`mtf_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |

## Open questions

1. **Multi-literal MTF decoding.** Because `mtf_rle2` already retires at 80% on the i9, scalar per-literal micro-optimisations have almost no room left. Substantially cutting its share requires an algorithm that resolves two or more consecutive small-index moves in one composed shuffle rather than one literal per iteration.
2. **Skylake port-5 test of `V3b` and `tzcnt` breaking.** On Skylake's single shuffle port, `V3b` drops simulated hot-path cycles from 8.74 to 7.24 (−17%, roughly 1.2% of 1T decode at best), and adding a zero-idiom `xor` breaks Skylake's 3-cycle false output dependency on `tzcnt`. Both need an i9 port-5 kernel check to see whether they clear the noise floor.
3. **Connecting MTF/RLE2 to `LeanBwt`.** Formalising the bijective base-2 run decoder and prefix rotation in Lean would prove end-to-end that `front_compact`'s run records equal `List.splitBy (· == ·) L`.

---

Previous: [1\. Huffman decoding](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/stages/huffman/index.md>) · Next: [3\. Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/stages/pass-1/index.md>) · Back to [Decoder stages](<https://lmmx.github.io/mibz2/pr-preview/pr-4288/stages/index.md>)
