# Decoder stages

A compressed `.bz2` block arrives as a stream of canonical Huffman codes and leaves as verified, byte-exact output matching libbzip2. Between those two boundaries, mibz2's fastest route ([Open](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-11-19-open-returns/index.md>)) executes eight distinct stages: [Huffman decoding](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/huffman/index.md>), [MTF and runs](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/mtf-and-runs/index.md>), [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/pass-1/index.md>), [induction and elimination](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/induction/index.md>), [wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/wiring/index.md>), [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/chase/index.md>), [spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/spelling/index.md>), and [settle](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/settle/index.md>). Each stage has its own mathematical contract, its own Rust hot loop, and its own hardware bottleneck.

Understanding why mibz2 decodes Wikidata at nearly six gigabytes a second on ten cores—yet still sits short of its ten-gigabyte-a-second research destination—requires separating two questions that raw benchmarks conflate. The first is algorithmic: how many abstract units of work (symbols, runs, elimination steps, retained rows, or output bytes) does the input force any implementation of this algorithm to perform? The second is machine-level: how many nanoseconds or cycles does a given compiled loop and processor spend per unit? As [Costs defined by the proof](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-12-19-costs-defined-by-the-proof/index.md>) established by joining mibz2's [Lean 4](<https://lean-lang.org/>) formalisation with Intel Core i9-10900K hardware counters, within any fixed binary the abstract counts explain almost all block-to-block variation in stage time, so each stage's cost is its abstract count multiplied by a machine price per unit.

**Generated figures, never typed twice.** Herein every cycle share, abstract count, regression slope, source line link, and lever table across this section is rendered directly from data files under `research/cost-map/results/` by `docs/scripts/render_stages.py`. The documentation build checks that every page agrees with the data files and that every linked Lean declaration and Rust function still sits at its cited line, so new hardware measurements update the site mechanically rather than drifting apart.

## Stacked decomposition of a full decode

The figure below decomposes a complete decode of the four-copy Wikidata benchmark (`wikidata-x4.bz2`) across the three execution paths measured in [the i9 stage-counter readback](<https://github.com/lmmx/mibz2/pull/3718>). At one thread, `mibz2::decode` runs every stage sequentially on the calling thread, including separate RLE1 expansion and CRC-32 passes over the decoded block. At ten threads on the streaming path (`StreamDecoder`), one dedicated scanner thread decodes Huffman symbols while eight workers finish blocks in parallel and fuse RLE1 checking with CRC-32 inside L1-resident tiles during spelling (`spell_settle`). At ten threads on the direct whole-output path (`decode_parallel`), workers spell straight into the contiguous destination buffer through the deferred interval tour, paying kernel first-touch page faults inside `spelling` while eliminating per-block copies.

Full-decode cycle decomposition on Intel Core i9-10900K (Wikidata x4, 838.8 MB, v0.5.33 default build)

Cycle shares summed across all threads from `bench-stage-counters-i9` (PR \#3718, SMT-corrected Top-Down L1, median of 7 runs on `wikidata-x4.bz2`). At 10T streaming, L1-tiled fused `spell_settle` drops spelling + RLE1 + CRC from 2.032 G cycles to 1.139 G cycles (−44%).

Comparing the three bars immediately exposes the two largest structural contrasts in the shipped v0.5.33 decoder. First, fusing RLE1 and CRC into L1-resident tiles cuts the combined cycle cost of spelling, RLE1, and CRC by nearly half between the single-thread calling path and the ten-thread streaming path, even though the streaming workers share L3 cache across cores. Second, moving from streaming to direct contiguous placement shifts more than a billion backend-bound cycles into `spelling` and `wiring` because first-touch kernel zero-page faults land on whichever thread first writes each destination page.

## Stage-by-stage cost map and atlas roles

Every stage page follows the same eight-part template: a plain-language account, the formal mathematics in KaTeX derived from [`research/lean-bwt/`](<https://github.com/lmmx/mibz2/tree/master/research/lean-bwt>), the Lean definitions and theorems linked to their source lines, the Rust functions linked to `src/`, the measured cost decomposition at one and ten threads, the stage's role in the permutation atlas, the levers tried (kept, parked, candidate, and killed), and the open questions that remain.

| \# | Stage | Abstract count | Fitted price (VM / i9) | i9 1T share | i9 10T stream | i9 10T direct | Dominant bound (1T) | Atlas role |
| ---: | --- | --- | --- | ---: | ---: | ---: | --- | --- |
| 1 | [Huffman](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/huffman/index.md>) | `huff_syms` | 2.63 ns/sym (\\(R^2=0.978\\)) | 11.2% | 13.9% | 9.6% | Backend (32%) | None |
| 2 | [MTF &amp; runs](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/mtf-and-runs/index.md>) | `mtf_runs` | 4.62 ns/run (\\(R^2=0.978\\)) | 9.7% | 11.9% | 8.8% | Retiring (80%) | Minor (outside main BWT atlas) |
| 3 | [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/pass-1/index.md>) | `mtf_runs` | 1.53 ns/run + 22.5 ns/strip (\\(R^2=0.714\\)) | 10.6% | 11.9% | 9.4% | BadSpec (18%) | Edge (defines the permutation implicitly) |
| 4 | [Induction](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/induction/index.md>) | `steps` | 38.2 ns/step total; 21.5 elim (\\(R^2=0.959\\)) | 15.0% | 18.2% | 14.4% | BadSpec (28%) | Constructor |
| 5 | [Wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/wiring/index.md>) | `bands` | 0.39 ns/row + 17.0 ns/band (\\(R^2=0.984\\)) | 3.7% | 4.6% | 5.5% | BadSpec (42%) | Constructor |
| 6 | [Chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/chase/index.md>) | `m` | i9 2.69 (1T) / 3.09 (10T) ns/row (\\(R^2=0.973\\)) | 12.6% | 14.2% | 11.5% | Backend (55%) | Consumer |
| 7 | [Spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/spelling/index.md>) | `m` | VM 0.98/row + 31.3/long; i9 +15.2/long (\\(R^2=0.963\\)) | 13.3% | *22.4% fused* | 30.0% | BadSpec (35%) | Edge (consumer output) |
| 8 | [Settle](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/settle/index.md>) | `n` | VM 0.83 RLE1 + 0.10 CRC ns/B (constant \\(n\\)) | 20.5% | *0.1% sep (+fused)* | 4.5% | Backend (43%) | None |
| — | Fallback BWT, magic scan &amp; overhead | — | — | 3.5% | 2.8% | 6.4% | BE-bound | None |
| **Total** | **Full Wikidata x4 decode (838.8 MB)** | **`n` = 838.8M B** | — | **6.010 G cyc** | **5.094 G cyc** | **7.248 G cyc** | **0.74 / 5.59 / 4.33 GB/s** | — |

## Where the permutations live

A recurring question in mibz2's research—and the one that originally motivated rebuilding these pages around the pipeline—is where the permutation atlas belongs inside the decoder. Looking down the table above gives an unambiguous answer.

- **No permutation** enters [Huffman decoding](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/huffman/index.md>) or [settle](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/settle/index.md>): Huffman unpacks a prefix code from bits to byte indices, and settle expands four-byte RLE1 quartets and folds a linear CRC-32 checksum.
- **A small dynamic permutation** sits in [MTF and runs](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/mtf-and-runs/index.md>), which rotates a prefix of a 256-entry symbol list at every non-zero code. That permutation is tiny and updated millions of times per block; it lies outside the main BWT permutation atlas, though dense-rank alternatives have been tried and killed there.
- **The BWT permutation itself**—the Last-to-First map \\(\\mathrm{LF}\\) and its inverse \\(\\Psi\\)—is defined implicitly in [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/pass-1/index.md>) when the column is split into thin retained rows and thick strips, compressed into a smaller [first-return permutation](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-12-19-costs-defined-by-the-proof/index.md>) by [induction and elimination](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/induction/index.md>) (**atlas constructor**), materialised as a flat navigable link array by [wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/wiring/index.md>) (**atlas constructor**), followed around its cycle by [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/chase/index.md>) (**atlas consumer**), and turned back into bytes by [spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/spelling/index.md>) (**consumer output**).

Together, induction, wiring, and the chase are the core of the [permutation atlas](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-12-01-letting-go-3-the-shape-of-the-work/index.md>), with Pass 1 and spelling at its two boundaries: roughly half to two thirds of a decode's cycles. Today's Open decoder is a single point inside that atlas—the [first-return map](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-12-19-costs-defined-by-the-proof/index.md>) onto the rows left after eliminating runs wider than sixteen, with [return words](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-11-12-rauzy-technical-companion/index.md>) inlined up to sixteen bytes—and every alternative atlas product is a different choice of which rows to retain, how to order them in memory, and how to represent their return words.

## Abstract counts and proved conservation laws

In [`LeanBwt/Cost.lean`](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean>), the abstract cost quantities are defined directly on the mathematical state machine (`WordIET.step` and `tourReadout`), so the algebraic identities linking them are machine-checked theorems rather than empirical fits. On Open's auxiliary state—which starts with the \\(m\\) retained thin rows alongside the \\(n\\) block rows and halts at width \\(m\\)—every block obeys four exact conservation laws:

\\\[ N\_{\\text{steps}} = N\_{\\text{self}} + N\_{\\text{bot}} + N\_{\\text{top}} + N\_{\\text{eq}}, \\qquad \\sum\_{t=1}^{N\_{\\text{steps}}} \\min(w\_x^{(t)}, w\_y^{(t)}) = n, \\\]

\\\[ N\_{\\text{self}} + N\_{\\text{eq}} = r\_{\\text{init}} - r\_{\\text{final}}, \\qquad L\_{\\text{spell}} = n \\quad (\\text{and } L\_{\\text{tour}} = m \\text{ on every single-cycle block}). \\\]

The table below summarises these proof-defined counts alongside the front-end and outer-layer counts across all 233 Open blocks of a single Wikidata copy (`research/cost-map/results/block-costs.tsv`).

| Quantity | Origin | Sum (233 blocks) | Mean | Median | Min – Max | CV |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `n` (`spelled_len`) | Lean `Cost` | 209,697,662 | 899,990 | 900,000 | 899,809 – 900,000 | 0.000 |
| `out_bytes` (post-RLE1) | bzip2 outer | 209,691,304 | 899,963 | 899,985 | 898,817 – 900,000 | 0.000 |
| `m` (`tour_len`, retained rows) | Lean `Cost` | 26,567,581 | 114,024 | 101,980 | 65,112 – 231,600 | 0.288 |
| `n / m` (mean word length, B) | derived | — | 8.39 | 8.83 | 3.89 – 13.82 | 0.216 |
| `steps` (elimination steps) | Lean `Cost` | 2,668,970 | 11,455 | 11,636 | 3,557 – 21,295 | 0.214 |
| `self_close` (`x = y`) | Lean `Cost` | 0 | 0 | 0 | 0 – 0 | 0.000 |
| `bot_wins` (`aw < bw`, Type 0) | Lean `Cost` | 632,144 | 2,713 | 2,632 | 865 – 5,932 | 0.258 |
| `top_wins` (`bw < aw`, Type 1) | Lean `Cost` | 1,049,954 | 4,506 | 4,419 | 1,519 – 9,240 | 0.237 |
| `equal` (`aw = bw`) | Lean `Cost` | 986,872 | 4,236 | 4,590 | 401 – 7,045 | 0.265 |
| `zorich_batches` | Lean `Cost` | 1,644,697 | 7,059 | 7,395 | 954 – 11,807 | 0.228 |
| `strips` (thick runs \> 16) | Pass 1 / aux | 755,021 | 3,240 | 3,433 | 568 – 5,264 | 0.233 |
| `bands` (`bands_long` \> 16 B) | Seal / wiring | 827,858 | 3,553 | 3,540 | 1,072 – 6,788 | 0.214 |
| `long_spells` (\> 16 B words) | Spelling | 1,707,792 | 7,330 | 7,107 | 3,774 – 12,763 | 0.188 |
| `huff_syms` (Huffman symbols) | Front-end | 24,970,771 | 107,171 | 96,414 | 70,294 – 199,769 | 0.251 |
| `mtf_runs` (MTF run records) | Front-end | 16,320,934 | 70,047 | 61,108 | 53,132 – 185,251 | 0.305 |
| `rle1_runs` (RLE1 quartets) | Settle | 12,026 | 52 | 29 | 1 – 1,234 | 1.787 |

Across all 233 Open Wikidata blocks, every proved conservation identity holds with maximum absolute residual **0**: `steps = self_close + bot_wins + top_wins + equal`, `removed_sum = n` (209,697,662), `self_close + equal = init_nodes - final_nodes` (986,872), `tour_len = m` (26,567,581), and `spelled_len = n`.

## Formal verification boundary

mibz2's two machine-checked Lean 4 proofs ([Proving what unsafe Rust takes on trust](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust/index.md>)) attach to the middle of this pipeline:

1. **Mathematical correctness (`research/lean-bwt/`):** Six zero-`sorry` Lean 4 modules over [Mathlib](<https://github.com/leanprover-community/mathlib4>) prove that `WordIET.ofColumn` implements \\(\\mathrm{LF}\\), that every right-end `WordIET.step` preserves the discrete Poincaré first-return map and forward return words, that `tourReadout` recovers every non-empty block (periodic and malformed inputs included), and that the conservation laws above hold unconditionally. Upstream stages ([Huffman](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/huffman/index.md>) and [MTF and runs](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/mtf-and-runs/index.md>)) deliver the column \\(L\\) that enters `ofColumn`, while [settle](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/stages/settle/index.md>) composes strictly outside `invertBWT_bwt`.
2. **Unsafe Rust memory safety (Anneal):** Eleven extracted helpers of the rewritten Narrow elimination kernel are verified against Rust MIR for bounds safety, alignment, panic freedom, and arena invariants. A full refinement proof connecting the linked-list Rust loop to `WordIET.step` remains open.

For how threads, queues, and fallback routes (`Cells`, `LazyCells`, and `Segmented`) wrap these eight stages across one to twenty threads, see [How it works](<https://lmmx.github.io/mibz2/pr-preview/pr-3714/concepts/how-it-works/index.md>).
