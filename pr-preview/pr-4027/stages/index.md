# Decoder stages

A compressed `.bz2` block arrives as a stream of canonical Huffman codes and leaves as verified, byte-exact output matching libbzip2. Between those two boundaries, mibz2's fastest route ([Open](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-11-19-open-returns/index.md>)) executes eight distinct stages: [Huffman decoding](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/huffman/index.md>), [MTF and runs](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/mtf-and-runs/index.md>), [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/pass-1/index.md>), [induction and elimination](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>), [wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/wiring/index.md>), [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/chase/index.md>), [spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/spelling/index.md>), and [settle](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/settle/index.md>). Each stage has its own mathematical contract, its own Rust hot loop, and its own hardware bottleneck.

Understanding why mibz2 decodes Wikidata at nearly six gigabytes a second on ten cores—yet still sits short of its ten-gigabyte-a-second research destination—requires separating two questions that raw benchmarks conflate. The first is algorithmic: how many abstract units of work (symbols, runs, elimination steps, retained rows, or output bytes) does the input force any implementation of this algorithm to perform? The second is machine-level: how many nanoseconds or cycles does a given compiled loop and processor spend per unit? As [Costs defined by the proof](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-12-19-costs-defined-by-the-proof/index.md>) established by joining mibz2's [Lean 4](<https://lean-lang.org/>) formalisation with Intel Core i9-10900K hardware counters, within any fixed binary the abstract counts explain almost all block-to-block variation in stage time, so each stage's cost is its abstract count multiplied by a machine price per unit.

For a first look without the machinery, [the film](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/concepts/film/index.md>) follows one small text from its packed block to the finished letters in twenty narrated minutes, and its page says which of its plain words stands for which term here.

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
| 1 | [Huffman](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/huffman/index.md>) | `huff_syms` | 2.63 ns/sym (\\(R^2=0.978\\)) | 11.2% | 13.9% | 9.6% | Backend (32%) | None |
| 2 | [MTF &amp; runs](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/mtf-and-runs/index.md>) | `mtf_runs` | 4.62 ns/run (\\(R^2=0.978\\)) | 9.7% | 11.9% | 8.8% | Retiring (80%) | Minor (outside main BWT atlas) |
| 3 | [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/pass-1/index.md>) | `mtf_runs` | 1.53 ns/run + 22.5 ns/strip (\\(R^2=0.714\\)) | 10.6% | 11.9% | 9.4% | BadSpec (18%) | Edge (defines the permutation implicitly) |
| 4 | [Induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>) | `steps` | 38.2 ns/step total; 21.5 elim (\\(R^2=0.959\\)) | 15.0% | 18.2% | 14.4% | BadSpec (28%) | Constructor |
| 5 | [Wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/wiring/index.md>) | `bands` | 0.39 ns/row + 17.0 ns/band (\\(R^2=0.984\\)) | 3.7% | 4.6% | 5.5% | BadSpec (42%) | Constructor |
| 6 | [Chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/chase/index.md>) | `m` | i9 2.69 (1T) / 3.09 (10T) ns/row (\\(R^2=0.973\\)) | 12.6% | 14.2% | 11.5% | Backend (55%) | Consumer |
| 7 | [Spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/spelling/index.md>) | `m` | VM 0.98/row + 31.3/long; i9 +15.2/long (\\(R^2=0.963\\)) | 13.3% | *22.4% fused* | 30.0% | BadSpec (35%) | Edge (consumer output) |
| 8 | [Settle](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/settle/index.md>) | `n` | VM 0.83 RLE1 + 0.10 CRC ns/B (constant \\(n\\)) | 20.5% | *0.1% sep (+fused)* | 4.5% | Backend (43%) | None |
| — | Fallback BWT, magic scan &amp; overhead | — | — | 3.5% | 2.8% | 6.4% | BE-bound | None |
| **Total** | **Full Wikidata x4 decode (838.8 MB)** | **`n` = 838.8M B** | — | **6.010 G cyc** | **5.094 G cyc** | **7.248 G cyc** | **0.74 / 5.59 / 4.33 GB/s** | — |

## Where the permutations live

A recurring question in mibz2's research—and the one that originally motivated rebuilding these pages around the pipeline—is where the permutation atlas belongs inside the decoder. Looking down the table above gives an unambiguous answer.

- **No permutation** enters [Huffman decoding](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/huffman/index.md>) or [settle](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/settle/index.md>): Huffman unpacks a prefix code from bits to byte indices, and settle expands four-byte RLE1 quartets and folds a linear CRC-32 checksum.
- **A small dynamic permutation** sits in [MTF and runs](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/mtf-and-runs/index.md>), which rotates a prefix of a 256-entry symbol list at every non-zero code. That permutation is tiny and updated millions of times per block; it lies outside the main BWT permutation atlas, though dense-rank alternatives have been tried and killed there.
- **The BWT permutation itself**—the Last-to-First map \\(\\mathrm{LF}\\) and its inverse \\(\\Psi\\)—is defined implicitly in [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/pass-1/index.md>) when the column is split into thin retained rows and thick strips, compressed into a smaller [first-return permutation](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-12-19-costs-defined-by-the-proof/index.md>) by [induction and elimination](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>) (**atlas constructor**), materialised as a flat navigable link array by [wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/wiring/index.md>) (**atlas constructor**), followed around its cycle by [the tour's chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/chase/index.md>) (**atlas consumer**), and turned back into bytes by [spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/spelling/index.md>) (**consumer output**).

Together, induction, wiring, and the chase are the core of the [permutation atlas](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-12-01-letting-go-3-the-shape-of-the-work/index.md>), with Pass 1 and spelling at its two boundaries: roughly half to two thirds of a decode's cycles. Today's Open decoder is a single point inside that atlas—the [first-return map](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-12-19-costs-defined-by-the-proof/index.md>) onto the rows left after eliminating runs wider than sixteen, with [return words](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-11-12-rauzy-technical-companion/index.md>) inlined up to sixteen bytes—and every alternative atlas product is a different choice of which rows to retain, how to order them in memory, and how to represent their return words.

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

## Cost planner, headroom, and paths to 10 GB/s

Joining the Lean abstract counts with i9-10900K hardware counters and microarchitectural floor bounds produced the calibrated cost planner ([PR \#3759](<https://github.com/lmmx/mibz2/pull/3759>), [`docs/journal/2026-12-19-cost-planner.md`](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-cost-planner.md>)). Validated retrospectively across nine historical interventions (Zorich batching, `V6`/`V6b`, fused settle, spelling `T5`, fanout-1, and `LIMIT` reduction), the planner matches physical i9 measurements to 0.1–0.3 percentage points whenever every affected stage is priced.

| Stage | Unit | 1T price / floor | 1T headroom | 10T price / floor | 10T CPU headroom |
| --- | --- | ---: | ---: | ---: | ---: |
| [Spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/spelling/index.md>) + [Settle](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/settle/index.md>) | `row` | 3.59 / 1.09 ns | **265.7 ms** (23.7%) | 2.19 / 1.18 ns | **106.5 ms** (10.3%) |
| [Induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>): `elimination` | `step` | 9.73 / 4.91 ns | **51.4 ms** (4.6%) | 10.86 / 5.33 ns | **59.1 ms** (5.7%) |
| [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/pass-1/index.md>) | `mtf_run` | 1.82 / 0.98 ns | **54.5 ms** (4.9%) | 1.87 / 1.07 ns | **52.7 ms** (5.1%) |
| [Huffman](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/huffman/index.md>) | `huff_sym` | 1.27 / 0.85 ns | **41.5 ms** (3.7%) | 1.45 / 0.93 ns | **52.2 ms** (5.0%) |
| [Chase](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/chase/index.md>) | `row` | 1.25 / 0.51 ns | **78.6 ms** (7.0%) | 1.39 / 0.93 ns | **48.6 ms** (4.7%) |
| [MTF &amp; runs](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/mtf-and-runs/index.md>) | `mtf_run` | 1.68 / 1.27 ns | **27.0 ms** (2.4%) | 1.88 / 1.38 ns | **32.9 ms** (3.2%) |
| [Wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/wiring/index.md>) | `row` | 0.39 / 0.20 ns | **20.3 ms** (1.8%) | 0.45 / 0.22 ns | **25.2 ms** (2.4%) |
| [Induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>): `elim_seal` | `band` | 10.34 / 5.46 ns | **16.1 ms** (1.4%) | 11.54 / 5.92 ns | **18.6 ms** (1.8%) |
| [Induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>): `elim_construct` | `strip` | 10.34 / 7.18 ns | **9.5 ms** (0.9%) | 11.54 / 7.79 ns | **11.3 ms** (1.1%) |
| **Total (fixed counts)** | — | Floor: **554.1 ms** (1.51 GB/s) | **564.8 ms** (50.4%) | Floor: **653.3 ms** CPU (12.84 GB/s ideal) | **407.1 ms** (39.3%) |

Calibrated to `i9-floors.json` (PR \#3759, Wikidata x4 = 838.80 MB; 10 GB/s target = 83.88 ms wall). In shipped `10t_stream` (149.2 ms, 5.62 GB/s), the single scanner takes 147.4 ms wall; composing parallel scanning with fused `spell_settle` (`10t_par_fused`) drops base active CPU to 1058.1 ms (105.8 ms ideal / 7.93 GB/s) before any new per-stage kernels, leaving 219–261 ms of CPU to cut.

The planner's parameter sweeps and scheduling simulations narrow the path to 10 GB/s on Wikidata ×4 (`83.88 ms` wall) to three conclusions:

1. **Parallel scanning plus fused `spell_settle` (`10t_par_fused`) is the mandatory first step.** In shipped `10t_stream`, the single scanner takes `147.4 ms` wall (`5.62 GB/s`), so worker-side gains cannot reach the wall (\\(\\kappa = 0\\)) and even at its hard core-projector floor (`92.5 ms`) a single scanner cannot reach `83.88 ms`. Composing `10t_direct`'s parallel scanning with `10t_stream`'s L1-hot `spell_settle` and recycled buffers reaches **7.62–7.93 GB/s** (`105.8–110.0 ms`) with zero new per-stage kernels and unlocks \\(\\kappa \\approx 0.104\\) so every worker win moves the wall.
2. **Reaching 10 GB/s realistically pairs microarchitecture with a cheap algorithmic cut in \\(m\\).** Reaching `10 GB/s` from `10t_par_fused` purely at fixed counts requires capturing 64% of all microarchitectural headroom simultaneously. Because \\(m\\) (`tour_len`) drives `wiring + chase + spell_settle` (`427.5 ms`, 40.4% of 10T CPU, superlinearly through L2→L3 spill), a cheap 25–40% reduction in \\(m\\) (added construction cost \\(\\le 0.35\\)–\\(0.50\\times\\) the \\(m\\)-side saving) combined with stackable wins (`P6`/`T5`, `V6b`, zero-fill-free `pass1`, `wiring` BadSpec) clears 10 GB/s comfortably.
3. **Shipped `(LIMIT = 16, INLINE = 16)` is already optimal, and dynamic scheduling/per-block tuning are screened out.** Across all 233 Open blocks (`104` grid points), `LIMIT = 16` sits at the knee once Pass 1's single-YMM `w <= 16` AVX2 store is priced, and `INLINE = 16` is the exact 10T optimum once Skylake's 32 KiB L1d (`inline+lens` mean `27.5 KiB` vs `53.4 KiB` spilling L1d at `INLINE = 32`) is priced. Cost-aware 10T scheduling saves `0.00%` realistically (\\(\\le 0.39\\%\\) omniscient global LPT ceiling on Wikidata ×4), and per-block strategy choice adds \\(\< 1\\%\\) net headroom.

## External primitive catalogue

External primitive catalogue (47 measured i9 arms, bundle `c7772c120512`). Data: [`primitive-catalogue.json`](<https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json>) · Journal: [`2026-12-21-primitive-catalogue.md`](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-21-primitive-catalogue.md>).

| Stage | Mapped arms | Link |
| --- | ---: | --- |
| `huffman` | 0 | [huffman.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/huffman/index.md>) |
| `mtf-and-runs` | 18 | [mtf-and-runs.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/mtf-and-runs/index.md>) |
| `pass-1` | 29 | [pass-1.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/pass-1/index.md>) |
| `induction` | 19 | [induction.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/induction/index.md>) |
| `wiring` | 20 | [wiring.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/wiring/index.md>) |
| `chase` | 2 | [chase.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/chase/index.md>) |
| `spelling` | 6 | [spelling.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/spelling/index.md>) |
| `settle` | 18 | [settle.md](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/settle/index.md>) |

## Formal verification boundary

mibz2's two machine-checked Lean 4 proofs ([Proving what unsafe Rust takes on trust](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust/index.md>)) attach to the middle of this pipeline:

1. **Mathematical correctness (`research/lean-bwt/`, [Lean API docs](<https://lmmx.github.io/mibz2/lean/LeanBwt.html>)):** Six zero-`sorry` Lean 4 modules over [Mathlib](<https://github.com/leanprover-community/mathlib4>) prove that `WordIET.ofColumn` implements \\(\\mathrm{LF}\\), that every right-end `WordIET.step` preserves the discrete Poincaré first-return map and forward return words, that `tourReadout` recovers every non-empty block (periodic and malformed inputs included), and that the conservation laws above hold unconditionally. Each stage page links every Lean declaration directly to its generated `doc-gen4` entry under `site/lean/` (with Mathlib symbols mapped to Mathlib's online docs) alongside its GitHub source line. Upstream stages ([Huffman](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/huffman/index.md>) and [MTF and runs](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/mtf-and-runs/index.md>)) deliver the column \\(L\\) that enters `ofColumn`, while [settle](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/stages/settle/index.md>) composes strictly outside `invertBWT_bwt`.
2. **Unsafe Rust memory safety (Anneal, [Section 9 of the Anneal trial journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-anneal-trial.md#9-full-eliminate_narrow-loop-proof-plans-ac-and-wordiet-bridge-statement>)):** On research branch `research/anneal-elimination-chain-v6` (`ad6bd04c0`), Anneal verified all **18/18** callable bodies (`body_0`–`body_17`) of the `#![no_std]` raw-pointer extraction `elim_narrow_anneal` — including `put_cold_raw`, `join_word` (discharging `inline_join`), all four branch helpers, and the full `eliminate_narrow_raw` loop — across 16,327 lines of zero-`sorry` Lean (`CoupledInv` + `ElimListsInv` proving `step_out_of_range()` unreachable; untainted receipt with independent `con-ron` replay over 7,890 declarations). Because elimination-chain V6 is not yet in `master`'s `src/`, this proof covers shipped code only if V6 merges. A separate statement-only `proof/Bridge.lean` (301 lines, 3 `sorry`s, excluded from the verified receipt) formalises the `WordIET` refinement statement connecting one loop iteration to `WordIET.step`.

For how threads, queues, and fallback routes (`Cells`, `LazyCells`, and `Segmented`) wrap these eight stages across one to twenty threads, see [How it works](<https://lmmx.github.io/mibz2/pr-preview/pr-4027/concepts/how-it-works/index.md>).
