---
description: "How a bzip2 block travels through mibz2's eight decoding stages, where every cycle goes on an Intel Core i9-10900K at one and ten threads, and where permutations and proofs meet."
---

# Decoder stages

A compressed `.bz2` block arrives as a stream of canonical Huffman codes and leaves as verified, byte-exact output matching libbzip2. Between those two boundaries, mibz2's fastest route ([Open](../blog/2026-11-19-open-returns.md)) executes eight distinct stages: [Huffman decoding](huffman.md), [MTF and runs](mtf-and-runs.md), [Pass 1](pass-1.md), [induction and elimination](induction.md), [wiring](wiring.md), [the tour's chase](chase.md), [spelling](spelling.md), and [settle](settle.md). Each stage has its own mathematical contract, its own Rust hot loop, and its own hardware bottleneck.

Understanding why mibz2 decodes Wikidata at nearly six gigabytes a second on ten cores—yet still sits short of its ten-gigabyte-a-second research destination—requires separating two questions that raw benchmarks conflate. The first is algorithmic: how many abstract units of work (symbols, runs, elimination steps, retained rows, or output bytes) does the input force any implementation of this algorithm to perform? The second is machine-level: how many nanoseconds or cycles does a given compiled loop and processor spend per unit? As [Costs defined by the proof](../blog/2026-12-19-costs-defined-by-the-proof.md) established by joining mibz2's [Lean 4](https://lean-lang.org/){ .il-ref } formalisation with Intel Core i9-10900K hardware counters, within any fixed binary the abstract counts explain almost all block-to-block variation in stage time, so each stage's cost is its abstract count multiplied by a machine price per unit.

For a first look without the machinery, [the film](../concepts/film.md) follows one small text from its packed block to the finished letters in twenty narrated minutes, and its page says which of its plain words stands for which term here.

<aside class="il-gloss" markdown>**Generated figures, never typed twice.** Herein every cycle share, abstract count, regression slope, source line link, and lever table across this section is rendered directly from data files under `research/cost-map/results/` by `docs/scripts/render_stages.py`. The documentation build checks that every page agrees with the data files and that every linked Lean declaration and Rust function still sits at its cited line, so new hardware measurements update the site mechanically rather than drifting apart.</aside>

## Stacked decomposition of a full decode

The figure below decomposes a complete decode of the four-copy Wikidata benchmark (`wikidata-x4.bz2`) across the three execution paths measured in [the i9 stage-counter readback](https://github.com/lmmx/mibz2/pull/3718). At one thread, `mibz2::decode` runs every stage sequentially on the calling thread, including separate RLE1 expansion and CRC-32 passes over the decoded block. At ten threads on the streaming path (`StreamDecoder`), one dedicated scanner thread decodes Huffman symbols while eight workers finish blocks in parallel and fuse RLE1 checking with CRC-32 inside L1-resident tiles during spelling (`spell_settle`). At ten threads on the direct whole-output path (`decode_parallel`), workers spell straight into the contiguous destination buffer through the deferred interval tour, paying kernel first-touch page faults inside `spelling` while eliminating per-block copies.

<!-- stages:begin overview-stacked-svg -->
<figure class="bf-fig">
<p class="bf-title">Full-decode cycle decomposition on Intel Core i9-10900K (Wikidata x4, 838.8 MB, v0.5.33 default build)</p>
<svg viewBox="0 0 720 318" role="img" aria-label="Stacked horizontal bar chart comparing full-decode CPU cycle shares across the eight pipeline stages on Intel Core i9-10900K at 1 thread, 10 threads streaming, and 10 threads direct.">
<text x="12" y="22" class="bf-ts">1T (decode)</text>
<text x="708" y="22" text-anchor="end" class="bf-tm">6.01 G cyc · 1135 ms · 0.74 GB/s</text>
<rect x="12.0" y="30" width="77.9" height="34" rx="3" fill="var(--bf-vz-f2)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="50.9" y="51" text-anchor="middle" fill="var(--bf-vz-f2-ink)" font-size="11" font-weight="600">11%</text>
<rect x="89.9" y="30" width="67.4" height="34" rx="0" fill="var(--bf-vz-f3)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="123.5" y="51" text-anchor="middle" fill="var(--bf-vz-f3-ink)" font-size="11" font-weight="600">10%</text>
<rect x="157.2" y="30" width="73.8" height="34" rx="0" fill="var(--bf-steel)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="194.1" y="51" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">11%</text>
<rect x="231.0" y="30" width="104.1" height="34" rx="0" fill="var(--bf-green)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="283.0" y="51" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">15%</text>
<rect x="335.1" y="30" width="25.6" height="34" rx="0" fill="var(--bf-vz-q3)" stroke="var(--bf-surface)" stroke-width="1"/>
<rect x="360.7" y="30" width="87.9" height="34" rx="0" fill="var(--bf-ultra)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="404.6" y="51" text-anchor="middle" fill="var(--bf-vz-4-ink)" font-size="11" font-weight="600">13%</text>
<rect x="448.6" y="30" width="92.7" height="34" rx="0" fill="var(--bf-claude)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="494.9" y="51" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">13%</text>
<rect x="541.3" y="30" width="142.7" height="34" rx="0" fill="var(--bf-vz-s4)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="612.6" y="51" text-anchor="middle" fill="var(--bf-vz-s4-ink)" font-size="11" font-weight="600">20%</text>
<rect x="683.9" y="30" width="24.1" height="34" rx="3" fill="var(--bf-track)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="12" y="96" class="bf-ts">10T stream</text>
<text x="708" y="96" text-anchor="end" class="bf-tm">5.09 G cyc · 150 ms · 5.59 GB/s</text>
<rect x="12.0" y="104" width="96.7" height="34" rx="3" fill="var(--bf-vz-f2)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="60.4" y="125" text-anchor="middle" fill="var(--bf-vz-f2-ink)" font-size="11" font-weight="600">14%</text>
<rect x="108.7" y="104" width="82.8" height="34" rx="0" fill="var(--bf-vz-f3)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="150.1" y="125" text-anchor="middle" fill="var(--bf-vz-f3-ink)" font-size="11" font-weight="600">12%</text>
<rect x="191.5" y="104" width="83.1" height="34" rx="0" fill="var(--bf-steel)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="233.0" y="125" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">12%</text>
<rect x="274.5" y="104" width="126.6" height="34" rx="0" fill="var(--bf-green)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="337.9" y="125" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">18%</text>
<rect x="401.2" y="104" width="32.2" height="34" rx="0" fill="var(--bf-vz-q3)" stroke="var(--bf-surface)" stroke-width="1"/>
<rect x="433.4" y="104" width="98.9" height="34" rx="0" fill="var(--bf-ultra)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="482.8" y="125" text-anchor="middle" fill="var(--bf-vz-4-ink)" font-size="11" font-weight="600">14%</text>
<rect x="532.3" y="104" width="156.0" height="34" rx="0" fill="var(--bf-amber)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="610.3" y="125" text-anchor="middle" fill="var(--bf-vz-2-ink)" font-size="11" font-weight="600">22%</text>
<rect x="688.3" y="104" width="19.7" height="34" rx="3" fill="var(--bf-track)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="12" y="170" class="bf-ts">10T direct</text>
<text x="708" y="170" text-anchor="end" class="bf-tm">7.25 G cyc · 194 ms · 4.33 GB/s</text>
<rect x="12.0" y="178" width="67.0" height="34" rx="3" fill="var(--bf-vz-f2)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="45.5" y="199" text-anchor="middle" fill="var(--bf-vz-f2-ink)" font-size="11" font-weight="600">10%</text>
<rect x="79.0" y="178" width="61.4" height="34" rx="0" fill="var(--bf-vz-f3)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="109.7" y="199" text-anchor="middle" fill="var(--bf-vz-f3-ink)" font-size="11" font-weight="600">9%</text>
<rect x="140.4" y="178" width="65.1" height="34" rx="0" fill="var(--bf-steel)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="173.0" y="199" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">9%</text>
<rect x="205.5" y="178" width="100.1" height="34" rx="0" fill="var(--bf-green)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="255.6" y="199" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">14%</text>
<rect x="305.6" y="178" width="38.4" height="34" rx="0" fill="var(--bf-vz-q3)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="324.8" y="199" text-anchor="middle" fill="var(--bf-vz-q3-ink)" font-size="11" font-weight="600">6%</text>
<rect x="344.0" y="178" width="79.9" height="34" rx="0" fill="var(--bf-ultra)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="383.9" y="199" text-anchor="middle" fill="var(--bf-vz-4-ink)" font-size="11" font-weight="600">11%</text>
<rect x="423.8" y="178" width="208.8" height="34" rx="0" fill="var(--bf-claude)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="528.2" y="199" text-anchor="middle" fill="#ffffff" font-size="11" font-weight="600">30%</text>
<rect x="632.6" y="178" width="31.2" height="34" rx="0" fill="var(--bf-vz-s4)" stroke="var(--bf-surface)" stroke-width="1"/>
<rect x="663.8" y="178" width="44.2" height="34" rx="3" fill="var(--bf-track)" stroke="var(--bf-surface)" stroke-width="1"/>
<text x="685.9" y="199" text-anchor="middle" fill="var(--bf-ink)" font-size="11" font-weight="600">6%</text>
<rect x="12" y="248" width="11" height="11" rx="2" fill="var(--bf-vz-f2)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="28" y="258" class="bf-tm">Huffman</text>
<rect x="152" y="248" width="11" height="11" rx="2" fill="var(--bf-vz-f3)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="168" y="258" class="bf-tm">MTF & runs</text>
<rect x="292" y="248" width="11" height="11" rx="2" fill="var(--bf-steel)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="308" y="258" class="bf-tm">Pass 1</text>
<rect x="432" y="248" width="11" height="11" rx="2" fill="var(--bf-green)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="448" y="258" class="bf-tm">Induction</text>
<rect x="572" y="248" width="11" height="11" rx="2" fill="var(--bf-vz-q3)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="588" y="258" class="bf-tm">Wiring</text>
<rect x="12" y="270" width="11" height="11" rx="2" fill="var(--bf-ultra)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="28" y="280" class="bf-tm">Chase</text>
<rect x="152" y="270" width="11" height="11" rx="2" fill="var(--bf-claude)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="168" y="280" class="bf-tm">Spelling</text>
<rect x="292" y="270" width="11" height="11" rx="2" fill="var(--bf-vz-s4)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="308" y="280" class="bf-tm">Settle (RLE1+CRC)</text>
<rect x="432" y="270" width="11" height="11" rx="2" fill="var(--bf-amber)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="448" y="280" class="bf-tm">Fused spell+settle</text>
<rect x="572" y="270" width="11" height="11" rx="2" fill="var(--bf-track)" stroke="var(--bf-frame)" stroke-width="0.6"/>
<text x="588" y="280" class="bf-tm">Other / overhead</text>
</svg>
<figcaption>Cycle shares summed across all threads from <code>bench-stage-counters-i9</code> (PR #3718, SMT-corrected Top-Down L1, median of 7 runs on <code>wikidata-x4.bz2</code>). At 10T streaming, L1-tiled fused <code>spell_settle</code> drops spelling + RLE1 + CRC from 2.032 G cycles to 1.139 G cycles (−44%).</figcaption>
</figure>
<!-- stages:end overview-stacked-svg -->

Comparing the three bars immediately exposes the two largest structural contrasts in the shipped v0.5.33 decoder. First, fusing RLE1 and CRC into L1-resident tiles cuts the combined cycle cost of spelling, RLE1, and CRC by nearly half between the single-thread calling path and the ten-thread streaming path, even though the streaming workers share L3 cache across cores. Second, moving from streaming to direct contiguous placement shifts more than a billion backend-bound cycles into `spelling` and `wiring` because first-touch kernel zero-page faults land on whichever thread first writes each destination page.

## Stage-by-stage cost map and atlas roles

Every stage page follows the same eight-part template: a plain-language account, the formal mathematics in KaTeX derived from [`research/lean-bwt/`](https://github.com/lmmx/mibz2/tree/master/research/lean-bwt), the Lean definitions and theorems linked to their source lines, the Rust functions linked to `src/`, the measured cost decomposition at one and ten threads, the stage's role in the permutation atlas, the levers tried (kept, parked, candidate, and killed), and the open questions that remain.

<!-- stages:begin overview-stage-table -->
| # | Stage | Abstract count | Fitted price (VM / i9) | i9 1T share | i9 10T stream | i9 10T direct | Dominant bound (1T) | Atlas role |
|---:|---|---|---|---:|---:|---:|---|---|
| 1 | [Huffman](huffman.md) | `huff_syms` | 2.63 ns/sym ($R^2=0.978$) | 11.2% | 13.9% | 9.6% | Backend (32%) | None |
| 2 | [MTF & runs](mtf-and-runs.md) | `mtf_runs` | 4.62 ns/run ($R^2=0.978$) | 9.7% | 11.9% | 8.8% | Retiring (80%) | Minor (outside main BWT atlas) |
| 3 | [Pass 1](pass-1.md) | `mtf_runs` | 1.53 ns/run + 22.5 ns/strip ($R^2=0.714$) | 10.6% | 11.9% | 9.4% | BadSpec (18%) | Edge (defines the permutation implicitly) |
| 4 | [Induction](induction.md) | `steps` | 38.2 ns/step total; 21.5 elim ($R^2=0.959$) | 15.0% | 18.2% | 14.4% | BadSpec (28%) | Constructor |
| 5 | [Wiring](wiring.md) | `bands` | 0.39 ns/row + 17.0 ns/band ($R^2=0.984$) | 3.7% | 4.6% | 5.5% | BadSpec (42%) | Constructor |
| 6 | [Chase](chase.md) | `m` | i9 2.69 (1T) / 3.09 (10T) ns/row ($R^2=0.973$) | 12.6% | 14.2% | 11.5% | Backend (55%) | Consumer |
| 7 | [Spelling](spelling.md) | `m` | VM 0.98/row + 31.3/long; i9 +15.2/long ($R^2=0.963$) | 13.3% | *22.4% fused* | 30.0% | BadSpec (35%) | Edge (consumer output) |
| 8 | [Settle](settle.md) | `n` | VM 0.83 RLE1 + 0.10 CRC ns/B (constant $n$) | 20.5% | *0.1% sep (+fused)* | 4.5% | Backend (43%) | None |
| — | Fallback BWT, magic scan & overhead | — | — | 3.5% | 2.8% | 6.4% | BE-bound | None |
| **Total** | **Full Wikidata x4 decode (838.8 MB)** | **`n` = 838.8M B** | — | **6.010 G cyc** | **5.094 G cyc** | **7.248 G cyc** | **0.74 / 5.59 / 4.33 GB/s** | — |
<!-- stages:end overview-stage-table -->

## Where the permutations live

A recurring question in mibz2's research—and the one that originally motivated rebuilding these pages around the pipeline—is where the permutation atlas belongs inside the decoder. Looking down the table above gives an unambiguous answer.

- **No permutation** enters [Huffman decoding](huffman.md) or [settle](settle.md): Huffman unpacks a prefix code from bits to byte indices, and settle expands four-byte RLE1 quartets and folds a linear CRC-32 checksum.
- **A small dynamic permutation** sits in [MTF and runs](mtf-and-runs.md), which rotates a prefix of a 256-entry symbol list at every non-zero code. That permutation is tiny and updated millions of times per block; it lies outside the main BWT permutation atlas, though dense-rank alternatives have been tried and killed there.
- **The BWT permutation itself**—the Last-to-First map $\mathrm{LF}$ and its inverse $\Psi$—is defined implicitly in [Pass 1](pass-1.md) when the column is split into thin retained rows and thick strips, compressed into a smaller [first-return permutation](../blog/2026-12-19-costs-defined-by-the-proof.md) by [induction and elimination](induction.md) (**atlas constructor**), materialised as a flat navigable link array by [wiring](wiring.md) (**atlas constructor**), followed around its cycle by [the tour's chase](chase.md) (**atlas consumer**), and turned back into bytes by [spelling](spelling.md) (**consumer output**).

Together, induction, wiring, and the chase are the core of the [permutation atlas](../blog/2026-12-01-letting-go-3-the-shape-of-the-work.md), with Pass 1 and spelling at its two boundaries: roughly half to two thirds of a decode's cycles. Today's Open decoder is a single point inside that atlas—the [first-return map](../blog/2026-12-19-costs-defined-by-the-proof.md) onto the rows left after eliminating runs wider than sixteen, with [return words](../blog/2026-11-12-rauzy-technical-companion.md) inlined up to sixteen bytes—and every alternative atlas product is a different choice of which rows to retain, how to order them in memory, and how to represent their return words.

## Abstract counts and proved conservation laws

In [`LeanBwt/Cost.lean`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean), the abstract cost quantities are defined directly on the mathematical state machine (`WordIET.step` and `tourReadout`), so the algebraic identities linking them are machine-checked theorems rather than empirical fits. On Open's auxiliary state—which starts with the $m$ retained thin rows alongside the $n$ block rows and halts at width $m$—every block obeys four exact conservation laws:

$$
N_{\text{steps}} = N_{\text{self}} + N_{\text{bot}} + N_{\text{top}} + N_{\text{eq}},
\qquad
\sum_{t=1}^{N_{\text{steps}}} \min(w_x^{(t)}, w_y^{(t)}) = n,
$$

$$
N_{\text{self}} + N_{\text{eq}} = r_{\text{init}} - r_{\text{final}},
\qquad
L_{\text{spell}} = n \quad (\text{and } L_{\text{tour}} = m \text{ on every single-cycle block}).
$$

The table below summarises these proof-defined counts alongside the front-end and outer-layer counts across all 233 Open blocks of a single Wikidata copy (`research/cost-map/results/block-costs.tsv`).

<!-- stages:begin overview-counts-table -->
| Quantity | Origin | Sum (233 blocks) | Mean | Median | Min – Max | CV |
|---|---|---:|---:|---:|---:|---:|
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
| `strips` (thick runs > 16) | Pass 1 / aux | 755,021 | 3,240 | 3,433 | 568 – 5,264 | 0.233 |
| `bands` (`bands_long` > 16 B) | Seal / wiring | 827,858 | 3,553 | 3,540 | 1,072 – 6,788 | 0.214 |
| `long_spells` (> 16 B words) | Spelling | 1,707,792 | 7,330 | 7,107 | 3,774 – 12,763 | 0.188 |
| `huff_syms` (Huffman symbols) | Front-end | 24,970,771 | 107,171 | 96,414 | 70,294 – 199,769 | 0.251 |
| `mtf_runs` (MTF run records) | Front-end | 16,320,934 | 70,047 | 61,108 | 53,132 – 185,251 | 0.305 |
| `rle1_runs` (RLE1 quartets) | Settle | 12,026 | 52 | 29 | 1 – 1,234 | 1.787 |

Across all 233 Open Wikidata blocks, every proved conservation identity holds with maximum absolute residual **0**: `steps = self_close + bot_wins + top_wins + equal`, `removed_sum = n` (209,697,662), `self_close + equal = init_nodes - final_nodes` (986,872), `tour_len = m` (26,567,581), and `spelled_len = n`.
<!-- stages:end overview-counts-table -->

## Cost planner, headroom, and paths to 10 GB/s

Joining the Lean abstract counts with i9-10900K hardware counters and microarchitectural floor bounds produced the calibrated cost planner ([PR #3759](https://github.com/lmmx/mibz2/pull/3759), [`docs/journal/2026-12-19-cost-planner.md`](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-cost-planner.md)). Validated retrospectively across nine historical interventions (Zorich batching, `V6`/`V6b`, fused settle, spelling `T5`, fanout-1, and `LIMIT` reduction), the planner matches physical i9 measurements to 0.1–0.3 percentage points whenever every affected stage is priced.

<!-- stages:begin overview-headroom-table -->
| Stage | Unit | 1T price / floor | 1T headroom | 10T price / floor | 10T CPU headroom |
|---|---|---:|---:|---:|---:|
| [Spelling](spelling.md) + [Settle](settle.md) | `row` | 3.59 / 1.09 ns | **265.7 ms** (23.7%) | 2.19 / 1.18 ns | **106.5 ms** (10.3%) |
| [Induction](induction.md): `elimination` | `step` | 9.73 / 4.91 ns | **51.4 ms** (4.6%) | 10.86 / 5.33 ns | **59.1 ms** (5.7%) |
| [Pass 1](pass-1.md) | `mtf_run` | 1.82 / 0.98 ns | **54.5 ms** (4.9%) | 1.87 / 1.07 ns | **52.7 ms** (5.1%) |
| [Huffman](huffman.md) | `huff_sym` | 1.27 / 0.85 ns | **41.5 ms** (3.7%) | 1.45 / 0.93 ns | **52.2 ms** (5.0%) |
| [Chase](chase.md) | `row` | 1.25 / 0.51 ns | **78.6 ms** (7.0%) | 1.39 / 0.93 ns | **48.6 ms** (4.7%) |
| [MTF & runs](mtf-and-runs.md) | `mtf_run` | 1.68 / 1.27 ns | **27.0 ms** (2.4%) | 1.88 / 1.38 ns | **32.9 ms** (3.2%) |
| [Wiring](wiring.md) | `row` | 0.39 / 0.20 ns | **20.3 ms** (1.8%) | 0.45 / 0.22 ns | **25.2 ms** (2.4%) |
| [Induction](induction.md): `elim_seal` | `band` | 10.34 / 5.46 ns | **16.1 ms** (1.4%) | 11.54 / 5.92 ns | **18.6 ms** (1.8%) |
| [Induction](induction.md): `elim_construct` | `strip` | 10.34 / 7.18 ns | **9.5 ms** (0.9%) | 11.54 / 7.79 ns | **11.3 ms** (1.1%) |
| **Total (fixed counts)** | — | Floor: **554.1 ms** (1.51 GB/s) | **564.8 ms** (50.4%) | Floor: **653.3 ms** CPU (12.84 GB/s ideal) | **407.1 ms** (39.3%) |

Calibrated to `i9-floors.json` (PR #3759, Wikidata x4 = 838.80 MB; 10 GB/s target = 83.88 ms wall). In shipped `10t_stream` (149.2 ms, 5.62 GB/s), the single scanner takes 147.4 ms wall; composing parallel scanning with fused `spell_settle` (`10t_par_fused`) drops base active CPU to 1058.1 ms (105.8 ms ideal / 7.93 GB/s) before any new per-stage kernels, leaving 219–261 ms of CPU to cut.
<!-- stages:end overview-headroom-table -->

The planner's parameter sweeps and scheduling simulations narrow the path to 10 GB/s on Wikidata ×4 (`83.88 ms` wall) to three conclusions:

1. **Parallel scanning plus fused `spell_settle` (`10t_par_fused`) is the mandatory first step.** In shipped `10t_stream`, the single scanner takes `147.4 ms` wall (`5.62 GB/s`), so worker-side gains cannot reach the wall ($\kappa = 0$) and even at its hard core-projector floor (`92.5 ms`) a single scanner cannot reach `83.88 ms`. Composing `10t_direct`'s parallel scanning with `10t_stream`'s L1-hot `spell_settle` and recycled buffers reaches **7.62–7.93 GB/s** (`105.8–110.0 ms`) with zero new per-stage kernels and unlocks $\kappa \approx 0.104$ so every worker win moves the wall.
2. **Reaching 10 GB/s realistically pairs microarchitecture with a cheap algorithmic cut in $m$.** Reaching `10 GB/s` from `10t_par_fused` purely at fixed counts requires capturing 64% of all microarchitectural headroom simultaneously. Because $m$ (`tour_len`) drives `wiring + chase + spell_settle` (`427.5 ms`, 40.4% of 10T CPU, superlinearly through L2→L3 spill), a cheap 25–40% reduction in $m$ (added construction cost $\le 0.35$–$0.50\times$ the $m$-side saving) combined with stackable wins (`P6`/`T5`, `V6b`, zero-fill-free `pass1`, `wiring` BadSpec) clears 10 GB/s comfortably.
3. **Shipped `(LIMIT = 16, INLINE = 16)` is already optimal, and dynamic scheduling/per-block tuning are screened out.** Across all 233 Open blocks (`104` grid points), `LIMIT = 16` sits at the knee once Pass 1's single-YMM `w <= 16` AVX2 store is priced, and `INLINE = 16` is the exact 10T optimum once Skylake's 32 KiB L1d (`inline+lens` mean `27.5 KiB` vs `53.4 KiB` spilling L1d at `INLINE = 32`) is priced. Cost-aware 10T scheduling saves `0.00%` realistically ($\le 0.39\%$ omniscient global LPT ceiling on Wikidata ×4), and per-block strategy choice adds $< 1\%$ net headroom.

## External primitive catalogue

<!-- stages:begin overview-catalogue-table -->
External primitive catalogue (47 measured i9 arms, bundle `c7772c120512`). Data: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json) · Journal: [`2026-12-21-primitive-catalogue.md`](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-21-primitive-catalogue.md).

| Stage | Mapped arms | Link |
|---|---:|---|
| `huffman` | 0 | [huffman.md](huffman.md) |
| `mtf-and-runs` | 18 | [mtf-and-runs.md](mtf-and-runs.md) |
| `pass-1` | 29 | [pass-1.md](pass-1.md) |
| `induction` | 19 | [induction.md](induction.md) |
| `wiring` | 20 | [wiring.md](wiring.md) |
| `chase` | 2 | [chase.md](chase.md) |
| `spelling` | 6 | [spelling.md](spelling.md) |
| `settle` | 18 | [settle.md](settle.md) |
<!-- stages:end overview-catalogue-table -->

## Formal verification boundary

mibz2's two machine-checked Lean 4 proofs ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)) attach to the middle of this pipeline:

1. **Mathematical correctness (`research/lean-bwt/`, [Lean API docs](https://lmmx.github.io/mibz2/lean/LeanBwt.html)):** Six zero-`sorry` Lean 4 modules over [Mathlib](https://github.com/leanprover-community/mathlib4) prove that `WordIET.ofColumn` implements $\mathrm{LF}$, that every right-end `WordIET.step` preserves the discrete Poincaré first-return map and forward return words, that `tourReadout` recovers every non-empty block (periodic and malformed inputs included), and that the conservation laws above hold unconditionally. Each stage page links every Lean declaration directly to its generated `doc-gen4` entry under `site/lean/` (with Mathlib symbols mapped to Mathlib's online docs) alongside its GitHub source line. Upstream stages ([Huffman](huffman.md) and [MTF and runs](mtf-and-runs.md)) deliver the column $L$ that enters `ofColumn`, while [settle](settle.md) composes strictly outside `invertBWT_bwt`.
2. **Unsafe Rust memory safety (Anneal, [Section 9 of the Anneal trial journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-anneal-trial.md#9-full-eliminate_narrow-loop-proof-plans-ac-and-wordiet-bridge-statement)):** On research branch `research/anneal-elimination-chain-v6` (`ad6bd04c0`), Anneal verified all **18/18** callable bodies (`body_0`–`body_17`) of the `#![no_std]` raw-pointer extraction `elim_narrow_anneal` — including `put_cold_raw`, `join_word` (discharging `inline_join`), all four branch helpers, and the full `eliminate_narrow_raw` loop — across 16,327 lines of zero-`sorry` Lean (`CoupledInv` + `ElimListsInv` proving `step_out_of_range()` unreachable; untainted receipt with independent `con-ron` replay over 7,890 declarations). Because elimination-chain V6 is not yet in `master`'s `src/`, this proof covers shipped code only if V6 merges. A separate statement-only `proof/Bridge.lean` (301 lines, 3 `sorry`s, excluded from the verified receipt) formalises the `WordIET` refinement statement connecting one loop iteration to `WordIET.step`.

For how threads, queues, and fallback routes (`Cells`, `LazyCells`, and `Segmented`) wrap these eight stages across one to twenty threads, see [How it works](../concepts/how-it-works.md).
