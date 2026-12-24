# theory-data: where the Open inversion's work concentrates, measured on Wikidata

Mapping worker, measured-structure lens, for `explore--paid-inversion-climb`. All counts come from an exact census
of the shipped Open inversion. The census is a read-only tool. Prices come from the campaign contract and the cost map.
No timing was run.

## 0. Summary

- **Visit-proportional work is about 123 ms of the 352.7 ms x1 call at cost-map prices, and about 65 ms at the
  measured removal prices.** That is chase plus spelling m-part plus wiring m-part plus LONG spells. 87.2 ms of it, at
  cost-map prices, sits on 1-byte literal visits. These are 81.58% of m but only 10.34% of the bytes.
- **42.59% of all visits on x1 are random identifiers** (36.57% on the held-out sample). They sit in literal streaks of
  33-64 visits:
  - Statement GUIDs (`Q<id>$` plus a 36-character uppercase UUID): 29.39% of m.
  - 40-hex SHA-1 reference hashes: 9.07% of m.
  - Other identifiers, mostly lowercase GUIDs: 4.13% of m.
  - Their streak lengths peak at 38-41.
  - 68.27% of these visits sit in L runs of length 1.
  - Exact repetition that carries the rank state covers 0.58% of the singleton-literal class.
  - Removing every identifier visit for free would be worth 21.8 ms at the measured removal price (41.2 ms at cost-map
    prices). No exact mechanism does it.
- **Every exact repetition that a copy could use is rank-local and short-lived.**
  - The source of a repeat that carries the rank state lies within ±16 ranks in 99.97% of cases, and at ±1 in 53.24%
    (58.57% held-out).
  - Such repeats cover 36.67%, 33.52% and 29.20% of visits for windows of k = 2, 4 and 8 words.
  - Repeats on the words alone cover far more (97.02%, 68.41%, 39.31%), but they cannot resume the tour.
- **Representing ψ piecewise or by class buys no table shrink.** The translation pieces of ψ in rank space number
  0.5403 m. That is almost exactly the thin-run count of 0.5415 m. The k-step classes are 0.6211 m at k = 2, 0.6793 m at
  k = 4 and 0.9424 m at k = 64, so k·classes(k)/m ≥ 1.24 for every k ≥ 2.
- **The chase's address stream is random.**
  - Only 0.03% of hops stay in the same 64-byte line, and 2.57% stay in the same 4 KiB page.
  - With the shipped 96 segments on 12 lanes, 11.87% of link reads reuse a line within 32 KiB and 67.23% within
    256 KiB. On the held-out sample the 256 KiB figure is 44.69%.
- **No new mechanism in this lens clears the 10.58 ms bar once paid.** The three structures with optimistic free
  ceilings above the bar all have frozen STOPs, with the rescue conditions given in section 4:
  - strand-bundle copies: 13.1 ms;
  - literal-chain contraction: 23.2 ms;
  - welded bundle tour: 28.2 ms.
- **The held-out blocks are a different regime from the x1 timing target.** They have m/n 0.2247 against 0.1267, 4.45
  bytes a visit against 7.89, and a median of 207 K visits a block against 102 K (about 790 KiB of links against 445 KiB).

## 1. Method and exactness

- **Tool.** The tool is `map/census-data/` (package `pic-census-data`), at
  `/home/user/mibz2/research/explorations/paid-inversion-climb/map/census-data/`.
  - It depends on `mibz2` by path and uses `#![forbid(unsafe_code)]`.
  - Its release profile is opt 3, thin LTO, 1 codegen unit.
  - It follows the pattern of `research/explorations/synth-operation-holes/census/`.
  - It builds with `CARGO_TARGET_DIR=$PWD/target cargo build --release` in that directory.
- **Commands.** Run from `/home/user/mibz2`:
  - `pic-census-data x1 corpora/wikidata.bz2 <dir>/results/x1-blocks.tsv > <dir>/results/x1.txt` took 26.8 s.
  - `pic-census-data distinct corpora/wikidata-distinct.bz2 <dir>/results/distinct-s20-blocks.tsv 20 > <dir>/results/distinct-s20.txt`
    took 23.4 s.
  - Both ran on one thread.
- **Per block, the tool:**
  - decodes each block with the public `mibz2::stream` and `mibz2::mtf` APIs;
  - builds L, LF and the maximal runs, with LIMIT = 16 (`src/open.rs:2198`) and the primary split inside thick runs;
  - walks the text and checks that it forms one cycle;
  - recomputes the return words in the production convention (T[previous retained + 1 ..= own position]);
  - builds the bands with a lockstep strip-itinerary check.
- **Checks on all 233 Open blocks of x1:**
  - (m, strips, non-literal bands + literal pieces) equals (m, strips, bands) from
    `research/cost-map/results/block-costs.tsv` on 233/233 blocks.
  - CRC-32 of `rle::unrle(text)` matches the stream CRC on every block.
  - The words tile n.
  - Every band's exits are adjacent retained rows.
  - Every block forms one cycle; 0 were skipped.
- **Identity established.** The production `bands` column, which counts elim_seal pushes, equals non-literal bands plus
  literal pieces:
  - block 1: 1,326 + 1,878 = 3,204;
  - block 2: 1,726 + 2,109 = 3,835;
  - block 3: 1,922 + 2,322 = 4,244;
  - block 5: 2,085 + 2,471 = 4,556;
  - block 7: 1,747 + 2,069 = 3,816.
  The non-literal bands equal `bands_short + bands_long` (block 1: 841 + 485 = 1,326).
- **Unresolved discrepancy.** The census counts 1,708,133 LONG visits (word > 16 B). The cost map's `long_spells` is
  1,707,792, a difference of +341 (0.02%).
- **Held-out sample.** It is every 20th block of `wikidata-distinct.bz2` that passes an approximation of the production
  Open admission (`src/open.rs:2198-2300`, with maximal runs standing in for r). That gives 142 blocks, 127,794,137 B and
  m 28,718,829. Production counts are **not** asserted here, because no reference TSV exists for the distinct corpus.
- **Chase model** (`src/main.rs:826-871`):
  - 96 anchors at ranks root + i·m/96, as in `src/open/out_tail_tour.rs:979`.
  - 12 lanes, as in `run_out_u16_const_bits::<17|18, 12>` (`out_tail_tour.rs:997,1009`).
  - Each lane takes segments in anchor order, and the lanes interleave one hop at a time. The shipped code interleaves
    in QUANTUM = 32 batches.
  - The model computes LRU stack distances over 64-byte lines of 4-byte links: fully associative, with no prefetch and
    no TLB.
- **Files.** All under `map/census-data/results/`:

| file | sha256 (first 16) |
|---|---|
| `x1.txt` (234 lines) | 254d28828b6fbe91 |
| `x1-blocks.tsv` | 3678b3f6a2095b54 |
| `distinct-s20.txt` (231 lines) | ec6af122a9b3ca5f |
| `distinct-s20-blocks.tsv` | b0cff2372fef7c03 |
| source `src/main.rs` (1,200 lines) | 179316836053271c |

  The checkout is at HEAD `cee157cf60`. The source and `x1.txt` are uncommitted edits on top of the principal's commit
  7316de3211, and the distinct files are untracked.

## 2. Prices used (x1 CPU ns, `10t_direct`, release 0.5.35)

**Whole call and stage ms.** The whole call is 352.7 ms and the bar is 10.58 ms
(`paid-inversion-climb/README.md:14`). The stage table is at README.md:16-27. The cost map is
`research/cost-map/plan.py:252` (`_base_stage_table`), with the 10t_direct chase row at `plan.py:498`, and x1 = x4/4.

| unit | price | basis |
|---|---:|---|
| chase hop (cost map) | 1.605 ns/visit | 42.64 ms / 26,567,581 |
| spelling m-part (cost map) | 2.033 ns/visit | 111.45 ms × 0.4846 / m |
| wiring m-part (cost map) | 0.384 ns/visit | 13.31 ms × 0.7662 / m |
| LONG spell (cost map) | 9.43 ns/LONG | 111.45 ms × 0.1445 / 1,707,792 |
| **removed visit, cost map screen** | **3.638 ns** (4.022 if the row also leaves wiring) | chase + spelling m-part (+ wiring m-part) |
| removed hop, measured | 1.39 ns | L249: chase 0.275 ns/row for a 19.79% m cut (`map/stops-c.md:423-432`) |
| removed code, measured | 0.54 ns | L249: spelling only 0.107 ns/row for 19.8% fewer codes ("spelling is only 4.9% faster") |
| **removed visit, measured** | **1.93 ns** | L249; consistent with its 10.1 ms free ceiling for 19.79% of m |
| LONG visit kernel, measured | 8.5-8.8 ns | L257 (`stops-c.md:588-604`) |
| hop at L2 / L1 | 1.33 / 0.67 ns | `rand_hop_mlp_open_l2` (`research/cost-map/results/i9-prices.json:4961`) / `_l1` |
| branch miss | 3.65 ns | `i9-prices.json:5146` |
| copy ≤16 B / ≤64 B | 0.52 / 1.02 ns | `word_copy_le16` / `word_copy_le64_avx2` (`i9-prices.json:5004`) |
| seal band | 13.004 ns | plan.py `elim_seal` |
| floors | first touch 41.34, CRC 10.09, stores 3.56 ms | `synth-operation-holes/holes.py:154-161` |

The two removal prices bracket every ceiling below. The cost map's per-visit spelling coefficient (2.033 ns) is a
regression share; L249 measured only 0.54 ns of spelling per removed code. Ceilings that rest on spelling credit are
therefore quoted at both prices.

## 3. Measured structure

### 3.1 Where the visit-proportional work sits (x1, 233 blocks)

Sources: `x1.txt:61-85` (word lengths) and `x1.txt:210` (visit classes). "Screen" is 4.022 ns a visit, plus 9.43 ns a
LONG spell. "Measured" is 1.93 ns a visit, or 1.39 + 8.65 ns for a LONG visit.

| visit class | visits | % m | bytes (% n) | screen ms | measured ms |
|---|---:|---:|---:|---:|---:|
| literal, row in an L run of 1 | 10,101,094 | 38.02% | 4.82% | 40.63 | 19.50 |
| literal, row in a thin run of 2-16 | 11,571,819 | 43.56% | 5.52% | 46.54 | 22.33 |
| short word 2-16 B | 3,186,535 | 11.99% | 8.38% (17,563,701 B) | 12.82 | 6.15 |
| LONG word > 16 B | 1,708,133 | 6.43% | 81.29% (170,461,048 B) | 22.98 | 17.15 |
| **total** | 26,567,581 | 100% | 100% | **122.97** | **65.13** |

The screen total matches the stage table: chase 42.64 + spelling m-part 54.01 + LONG 16.11 + wiring m-part 10.20 =
122.96 ms. The held-out shares (`distinct-s20.txt:207`) are 37.29% / 39.31% / 18.21% / 5.19%.

### 3.2 L runs and m (`x1.txt:4-39`, `distinct-s20.txt:4-39`)

- **x1 runs.** 15,141,602 runs: 14,386,587 thin and 755,015 thick.
  - Length 1: 10,851,740 runs (71.67% of runs, 5.17% of n).
  - Length 2: 1,601,666 (10.58% of runs, 1.53% of n).
  - Lengths 3-16 together hold 5.47% of n.
- **x1 thick rows** are 183,130,088 (87.33% of n). By run length: 17-32 3.47%, 33-64 3.68%, 65-128 4.04%,
  129-256 4.86%, 257-512 6.61%, 513-1024 13.72%, 1025-4096 31.84%, >4096 19.10%.
- **Held out.** 16,716,958 runs: 16,230,371 thin and 486,587 thick. Length 1 holds 9.27% of n and length 2 holds 3.44%.
- **Visits by thin-run length** (`x1.txt:41-58`):
  - run 1: 40.85% of m, 93.08% of them literal;
  - run 2: 12.06%, 86.41% literal;
  - run 16: 2.35%, 53.62% literal.
  - Held out: run 1 41.23% (90.46% literal), run 2 15.32% (81.99%).

m and strips against LIMIT, from the run histogram (the primary split is ignored, which is why LIMIT 16 reads +7
against the true m):

| LIMIT | 1 | 2 | 4 | 8 | 12 | 16 | 32 | 64 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| x1 m (M) | 10.85 | 14.06 | 17.06 | 20.39 | 24.02 | 26.57 | 33.85 | 41.57 |
| x1 strips (K) | 4,290 | 2,688 | 1,814 | 1,286 | 932 | 755 | 438 | 266 |
| held-out m (M) | 11.84 | 16.24 | 20.11 | 24.21 | 26.75 | 28.72 | 34.07 | 39.44 |
| held-out strips (K) | 4,877 | 2,676 | 1,536 | 870 | 623 | 487 | 254 | 134 |

LIMIT is not a lever (L14 and L78, `stops-a.md:297-305, 398-410`). Below 16 the construction explodes, and above 16
emission grows. The table is given for completeness.

### 3.3 Return words and bytes per visit (`x1.txt:60-85`, `distinct-s20.txt:60-85`)

- **x1.** 7.893 B a visit.
  - Literals: 81.58% of visits, 10.34% of bytes.
  - Non-literal visits: 18.42%, carrying 89.66% of bytes at 38.41 B each.
  - LONG (>16 B): 6.43% of visits, 81.29% of bytes.
  - The bytes peak in the 129-256 bin (21.61% of bytes, 0.92% of visits) and the 257-512 bin (22.25% of bytes, 0.50%
    of visits).
- **Held out.** 4.450 B a visit.
  - Literals: 76.60% of visits, 17.21% of bytes.
  - Non-literal visits: 15.75 B each.
  - LONG: 5.19% of visits, 61.49% of bytes.
  - The bytes peak in the 33-64 bin (24.99%).

### 3.4 Literal streaks: random identifiers (`x1.txt:87-109`, `distinct-s20.txt:87-108`)

- **x1 streaks.** 2,459,412 streaks of consecutive literal visits in text order, mean 8.812.
  - 27.50% of streaks have length 1, but they hold only 3.12% of literal visits.
  - **Streaks of 33-64 visits: 287,360 (11.68% of streaks) holding 11,314,757 visits = 52.21% of literal visits =
    42.59% of m.**
  - Streaks of 17-32 hold 10.24% of literal visits, and streaks of 65 or more hold 0.20%.
- **Content of the 33-64 streaks** (`x1.txt:102`):
  - GUID-like (`[0-9A-F$-]` containing `-`): 198,643 streaks, 7,808,131 visits (**29.39% of m**).
  - Lowercase hex `[0-9a-f]`, not all digits: 61,561 streaks, 2,410,258 visits (**9.07% of m**).
  - Other with punctuation, mostly lowercase GUIDs: 27,148 streaks, 1,096,069 visits (4.13%).
  - Digits only: 0.
- **Exact lengths** (`x1.txt:104`): 40: 75,709 streaks; 38: 75,560; 41: 60,270; 39: 31,257; 42: 16,285; 37: 12,421.
- **The 10 bytes before each streak** (`x1.txt:109`):
  - `[{"hash":"` 12.85% and `","hash":"` 6.36% of these visits;
  - the rest of the top 10 are `"id":"Q<digits>` statement-id contexts.
  - Each streak resumes inside the Q-number, then runs through `$` and the UUID.
- **Literal bytes** (`x1.txt:99`): digits 54.95%, a-f 13.87%, uppercase 12.94% (mainly GUID A-F), other lowercase
  8.84%, punctuation 9.36%.
- **68.27%** of the visits in streaks of 33 or more (7,754,087 of 11,358,447) sit in L runs of length 1
  (`x1.txt:105`). These are unique identifiers. The rest are identifiers repeated 2-16 times, such as shared
  reference hashes.
- **All-literal windows aligned at streak starts** (`x1.txt:106-108`):
  - 8 codes: 1,905,336 windows = 15,242,688 visits (57.37% of m), entered by 728,367 streaks;
  - 16 codes: 695,133 windows = 11,122,128 visits (41.86% of m), entered by 401,240 streaks;
  - 32 codes: 291,990 windows = 9,343,680 visits (35.17% of m), entered by 291,251 streaks.
- **Pairable** literal visits (the sum of floor(s/2) over streaks): 10,127,972 = 38.12% of m (`x1.txt:98`).
- **Held out.**
  - Streaks of 33-64 hold 10,501,187 visits = **36.57% of m**: lowercase hex 4,088,648 (14.24%), GUID-like 4,455,727
    (15.52%), other 1,955,110 (6.81%).
  - Lengths 38 (105,827 streaks) and 40 (100,986).
  - Contexts `[{"hash":"` 17.96%, `","hash":"` 16.99%, `,{"hash":"` 3.62%.
  - Run-1 share 68.01%.
  - 16-code windows cover 9,676,864 visits (33.70% of m).
  - Mean streak 6.093; pairable 34.56% of m.
- **Agreement with earlier records.** This matches L144 (GUID hex i.i.d. at every lag, `stops-b.md:672-677`) and the
  context-clock record. That record found that 36-byte GUIDs take 28.3% of held-out non-repeat OpenCells visits at
  1.00 B a visit, with 99.99% singleton bands (`frontier/atlas/products/2026-12-06-context-clock-numeric-induction.md:41,54`).
  The census adds:
  - the 40-hex hash sector, which is 9.07% of m on x1 and 14.24% on held-out;
  - the exact streak geometry;
  - the split between run-1 visits and repeated identifiers.

### 3.5 Words, skew, dictionary (`x1.txt:111-153`, `distinct-s20.txt:110-152`)

- **x1 distinct words** per block, summed: 206,078 in all, 186,981 non-literal, 64,278 LONG.
  - That is 26.18 visits a distinct non-literal word and 26.57 a distinct LONG word.
  - The non-literal bands (368,867) are **1.973×** the distinct non-literal words.
- **Visit skew.**
  - Words visited once are 14.32% of non-literal words but 0.55% of non-literal visits.
  - Each block's top K non-literal words cover this share of its non-literal visits (and bytes):

    | K | visits | bytes |
    |---:|---:|---:|
    | 64 | 51.68% | 73.29% |
    | 256 | 79.82% | 95.40% |
    | 512 | 95.27% | 99.17% |
    | 1024 | 99.94% | 99.99% |

  - The median block needs 72, 396 and 670 words for 50%, 90% and 99% of its non-literal visits.
- **Across blocks.** 28,336 distinct non-literal words, of which 9,301 (32.82%) occur in two or more blocks and carry
  93.46% of non-literal visits.
- **Top words** are JSON boilerplate: `":"`, `"},"type":"statement`, `\u`, `,"id":"Q`,
  `"},"type":"wikibase-entityid"},"datatype":"wikibase-item`.
- **Held out.**
  - 164,479 distinct non-literal words, 40.85 visits each.
  - Bands are 2.665× the distinct words.
  - The median block needs 37, 429 and 830 words for 50%, 90% and 99%.
  - Across blocks: 8,571 of 41,362 words (20.72%) occur in two or more blocks and carry 93.33% of non-literal visits.

### 3.6 Bands and literal pieces (`x1.txt:155-186`, `distinct-s20.txt:154-183`)

- **x1 non-literal bands.** 368,867 (1,583.12 a block), mean width 13.269 visits.
  - LONG-word bands: 106,866, covering 1,708,133 visits (16.0 a band).
  - Width 1: 19.40% of bands, 1.46% of non-literal visits.
  - Width 9-16: 19.87% of bands, 18.62% of visits.
  - Width 17-32: 21.76% of bands, 36.25% of visits.
  - Visits in bands of width ≥ 2: 4,823,125 (**98.54%** of non-literal visits, 18.15% of m).
- **x1 literal pieces.** 458,991, mean width 47.219.
  - 99.83% of literal visits are in pieces of width ≥ 2.
  - Pieces of width 65-128 hold 19.01% of literal visits, and pieces of 129-256 hold 15.08%.
  - Pieces of 1,025-2,048 still hold 8.97%.
- **Held out.**
  - 438,258 non-literal bands (3,086.32 a block), mean width 15.332.
  - Bands of width ≥ 2 hold 98.90% of non-literal visits.
  - 342,660 literal pieces, mean width 64.203; 99.88% of literal visits are in pieces of width ≥ 2.

### 3.7 Rank space: how fast bundles of strands break (`x1.txt:188-196`, `distinct-s20.txt:185-193`)

Ranks r and r+1 are in the same k-class when, for k steps, their next ranks stay consecutive and the next visit's word
is equal (`src/main.rs:707-734`).

| k | 1 | 2 | 4 | 8 | 16 | 32 | 64 |
|---|---:|---:|---:|---:|---:|---:|---:|
| x1 classes / m | 0.5403 | 0.6211 | 0.6793 | 0.7325 | 0.7861 | 0.8618 | 0.9424 |
| x1 mean width | 1.851 | 1.610 | 1.472 | 1.365 | 1.272 | 1.160 | 1.061 |
| x1 k·classes/m | 0.54 | 1.24 | 2.72 | 5.86 | 12.58 | 27.58 | 60.31 |
| held-out classes / m | 0.5644 | 0.6652 | 0.7428 | 0.8104 | 0.8652 | 0.9098 | 0.9567 |

- The backward (ψ) pieces number 14,353,363 = 0.5403 m (held out 0.5644 m). This equals the thin-run count of
  14,386,587 = 0.5415 m to within 0.2%, and reproduces PR #4029's 14.35 M retained classes.
- **A piecewise or class-indexed representation of ψ^k has at least 0.54 m entries at every depth, and 0.62 m from
  k = 2.** It is never smaller than the per-rank link table by more than 1.85×, before its wider entries are counted.
  The k-step classes also outnumber m/k at every k ≥ 2.

### 3.8 Phrase repetition at word granularity (`x1.txt:198-210`, `distinct-s20.txt:195-207`)

For windows j..j+k in text order (tour order), each cell gives the share of window starts that repeat an earlier window,
then the greedy non-overlapping cover of visits and of bytes. The modes are:

- **words**: equal k word ids;
- **+ resume**: also equal rank displacement from the window start to the resume visit j+k, so the walk can resume
  exactly;
- **+ every delta**: also equal at every step.

| k | words (x1) | + resume (x1) | + every delta (x1) | words (held out) | + resume (held out) |
|---|---|---|---|---|---|
| 2 | 95.65%; 97.02% / 93.95% | 35.14%; **36.67%** / 40.52% | 35.02%; 36.46% / 40.13% | 95.66%; 97.18% / 94.92% | 29.67%; 31.64% / 40.21% |
| 4 | 54.81%; 68.41% / 81.47% | 30.62%; **33.52%** / 30.52% | 30.55%; 33.29% / 30.32% | 53.50%; 69.34% / 79.47% | 23.86%; 27.13% / 31.24% |
| 8 | 31.89%; 39.31% / 42.11% | 26.10%; **29.20%** / 21.65% | 26.06%; 28.97% / 21.43% | 25.75%; 34.18% / 41.72% | 18.04%; 22.15% / 24.34% |

- **Rank offset of the repeat's source** (`x1.txt:209`). For k = 4 repeats that carry the rank state, |rank offset| to
  the latest earlier source is:
  - x1: 1: 53.24%; 2: 15.70%; 3-4: 16.68%; 5-8: 11.85%; 9-16: 2.51%; 17-64: 0.03%; beyond 64: 0.00%.
  - Held out (`distinct-s20.txt:206`): 58.57 / 18.13 / 14.44 / 7.38 / 1.43 / 0.05%.
  - **Every usable source is a neighbour strand in the same thin-run bundle.**
- **Text distance to the source.** For k = 4 repeats on the words alone, the source is mostly 513 B-1 MiB back:
  513-1024: 12.63%; 1025-2048: 16.22%; 64-128 KiB: 10.07%; 128-256 KiB: 9.44% (`x1.txt:208`).
- **Cover by class** (k = 4, state-carrying, then words only, `x1.txt:210`):
  - literal in a run of 1: **0.58%**, words only 45.50%;
  - literal in a run of 2-16: 56.97%, 82.10%;
  - short words: 51.63%, 82.53%;
  - LONG words: 35.66%, 84.76%.
  - Held out: 0.60 / 47.03 / 37.74 / 29.80%.
- **Reading.** Repetition on the words alone is mostly digits and hex recurring by chance in a different BWT state, and
  a copy cannot resume from it. All the repetition that carries the rank state is parallel strands of thin runs of
  width 2-16.

### 3.9 Chase address locality (`x1.txt:212-234`, `distinct-s20.txt:209-231`)

- **|Δrank| between consecutive visits on x1:**
  - Literal steps: 8,193-16,384 15.83%; 16,385-32,768 23.75%; 32,769-65,536 24.64%; 65,537-131,072 10.21%.
  - Non-literal steps: 4,097-8,192 12.31%; 65,537-131,072 23.19%.
  - Same 64-byte line: 0.03% of steps; same 4 KiB page: 2.57%.
  - Held out: same line 0.01%, same page 1.47%, and 26.93% of non-literal steps are 131 K-262 K apart.
- **LRU stack distance over 64-byte lines of links:**

  | model | reuse within 32 KiB (512 lines) | within 256 KiB (4,096 lines) | first touch |
  |---|---:|---:|---:|
  | x1, single strand in text order | 33.83% | 73.92% | 6.25% |
  | x1, 96 segments on 12 lanes | **11.87%** | **67.23%** | 6.25% |
  | held out, single strand | 25.03% | 52.39% | 6.25% |
  | held out, 12 lanes | 11.38% | **44.69%** | 6.25% |

  First touch is exactly 1/16, because each line holds 16 links and is read once a tour.
- **Link footprint.** The mean block holds 114,024 links × 4 B = 445 KiB on x1, against a 256 KiB i9 L2. That is the
  same figure fanout1's M0 reported. The held-out mean is 202,245 links = 790 KiB.
- **What locality there is comes from the thin-run bundles.** In text order, the second strand of a bundle touches the
  line of the first. Interleaving 12 lanes cuts the 32 KiB reuse from 33.83% to 11.87%.

### 3.10 Per-block spread (`x1-blocks.tsv`, `distinct-s20-blocks.tsv`; min / p10 / median / p90 / max)

| metric | x1 (233 blocks) | held out (142 blocks) |
|---|---|---|
| m | 65.1 K / 87.7 K / 102 K / 169 K / 232 K | 77.6 K / 180 K / 207 K / 224 K / 242 K |
| literal share | 0.724 / 0.788 / 0.816 / 0.845 / 0.931 | 0.697 / 0.742 / 0.770 / 0.784 / 0.836 |
| bytes a visit | 3.89 / 5.33 / 8.83 / 10.27 / 13.82 | 3.72 / 4.02 / 4.35 / 4.99 / 11.6 |
| distinct non-literal words | 168 / 593 / 827 / 941 / 1,455 | 340 / 1,018 / 1,131 / 1,349 / 1,844 |
| classes(1)/m | 0.434 / 0.469 / 0.522 / 0.630 / 0.900 | 0.452 / 0.524 / 0.570 / 0.596 / 0.728 |
| classes(4)/m | 0.556 / 0.592 / 0.657 / 0.780 / 0.995 | 0.620 / 0.690 / 0.750 / 0.781 / 0.882 |
| k = 4 starts repeating, words only | 0.388 / 0.494 / 0.549 / 0.592 / 0.641 | 0.376 / 0.517 / 0.534 / 0.553 / 0.620 |
| k = 4 starts repeating, carrying state | 0.004 / 0.209 / 0.327 / 0.393 / 0.429 | 0.108 / 0.201 / 0.230 / 0.292 / 0.364 |
| 12-lane line reuse within 256 KiB | 0.330 / 0.522 / 0.723 / 0.794 / 0.938 | 0.399 / 0.421 / 0.442 / 0.477 / 0.845 |

## 4. Operations the structure could support, priced

The floors are first touch 41.34 ms, CRC 10.09 ms and stores 3.56 ms. None of the operations below removes them, and
none changes RLE1. "Free" means construction and bookkeeping are not charged.

| # | operation (hole) | measured structure | optimistic free ceiling, x1 ms | paid evidence | verdict |
|---|---|---|---|---|---|
| C1 | Strand-bundle copy: copy the codes of a neighbour strand within ±16 ranks and resume at its resume rank + δ (`Links -> Output`) | state-carrying cover 36.67% / 33.52% / 29.20% of visits at k = 2/4/8; 99.97% of sources within ±16 | k = 2: 9.742 M × 3.638 × 0.833 (12-lane segmentation, from L283's 0.240/0.288) − 4.87 M copies × 0.52 = **27.0 screen / 13.1 measured**; k = 4: 24.7 / 12.0 | L283: the bookkeeping alone (rank log, scatter, neighbour probes) runs 3.213× the plain chase, 71.7 ms projected against 17.6 allowed (`stops-c.md:523-536`). Twins at ±1 already remove 0.240-0.288 of the link reads (they leave 0.760 with 12 lanes, 0.712 in text order). Extending to ±16 adds at most about 5-8 points of cover (36.67% or 33.52% against 28.8%). | STOP. It reopens only if construction yields the phrase-end ranks for free (the L283 rescue). |
| C2 | SIMD all-literal 16-code spelling windows (a page-speller fast path) | 695,133 windows, 11.12 M visits (41.86% of m), 401,240 streak entries | 15 codes × 0.54 ns × 695,133 = **5.6 measured** (2.7 after 2 × 401,240 misses × 3.65 ns); screen 18.3 (2.033 ns a code); 32-code windows 2.8 measured / 16.3 screen | L249: spelling does not scale with code count. L35: literal fast paths +20%..+39% (`stops-a.md:550-557`). L211: 1-8 trip-count misses and a tzcnt chain. L226: cross-domain moves on the dst chain. | STOP before build. Below the bar at the measured per-code price; the screen figure rests on the share L249 refuted. |
| C3 | Literal-chain contraction of the identifier streaks: Ψ_m^k with k-byte words (`Links -> Links`) | pairable 38.12% of m; 8-windows would delete 13.34 M visits (50.2%) | one level: 10.13 M × 1.93 = 19.5 measured (36.8 screen); 8-step: 25.7 / 48.5; alphabet-DAG's own free ceiling **23.2** (0.872 ns/m, 45% of m) | alphabet-DAG: constructors +0.559 to +1.931 i9 ns/m, 1.30-2.32× the ceiling (`live.md:247,457`). Closure decay: descents 0.80% → 3.3% → 25.6% from Ψ_m to Ψ_m⁴ (`stops-c.md:859-861`). L249 paid ≈ 4 ms. | STOP. Clearing the bar needs a one-level constructor ≤ (19.5 − 10.58)/26.57 M = **0.34 ns/m**, the same as alphabet-DAG's SIMD-gather reopen condition (< 0.35 ns/m). |
| C4 | Identifier-sector chase residency (segregating or renumbering identifier ranks, huge pages) (`Links` layout) | 12-lane reuse within 256 KiB 67.23% (44.69% held out); same page 2.57% | all hops at the L2 price: (1.605 − 1.33) × m = **7.3**; all at L1 24.8 (physically blocked: 445 KiB against a 32 KiB L1d) | L242: an L1-priced chase ≤ 17.5 (`stops-c.md:489-498`). L20: F2a renumbering 1.001-1.017×. R2-B3: huge pages ≈ 1.5% of decode, null, RSS breach (`docs/journal/2026-12-18-neon-projected-ideas-round2.md:113`). L277: denser encodings ≈ 1.8. | STOP, below the bar. |
| C5 | Dictionary deduplication at the seal | 368,867 non-literal bands against 186,981 distinct words (1.973×) | 181,886 bands × 13.004 ns = **2.4** | L164 birth interning (hash ≈ 75 ns a word); L132 cross-block reuse (80.1% of bytes single-use) | STOP. |
| C6 | Welded bundle tour: merge 1:1 thin-run tunnels into ribbons so one hop serves a strand's whole ribbon (`Links -> Links`) | translation pieces 0.5403 m ≈ thin runs 0.5415 m; classes(k) decay as in 3.7 | fanout1 M2c −55.0% of m: 14.61 M × 1.93 = **28.2 measured** / 53.2 screen | fanout1 (`frontier/deltas/2026-12-17-fanout1-unsplit-run-merge.md`): unique words 7.65× (1,059 → 8,103 a block, L1d spill); discovery over 0.15 ms a block, which exceeds the chase ceiling; killed in both builds | STOP. It reopens only with a welded dictionary that does not grow, and discovery fused into Pass 1 or wiring. |
| C7 | LONG-visit copies (the LONG part of C1) | 609,120 LONG visits in state-carrying k = 4 repeats (35.66%) | 609,120 × (1.39 + 8.65) = **6.1 measured**; all LONG removal ≤ 14.5-14.8 including bytes (L257) | L257: the control-flow part is ≤ 6.3-7.1 | STOP standalone. Counted inside C1. |

Three structures have optimistic free ceilings above the bar: C1, C3 and C6. All three have frozen STOPs on paid
construction or bookkeeping. The census changes no verdict. It sharpens them:

- **C1.** All usable sources are bundle neighbours (±16). The cover that carries state is bounded by about 37% even with
  a perfect oracle.
- **C3.** The streaks are long (38-41) and uniform, so the deep-contraction potential is real (up to 50% of m). But
  every level of composition costs about one gather a row.
- **C6.** Pieces equal thin runs, so the welding has to act across steps (persistence), not within one step.

The relevant hole for all three is the one L283 names: construction that produces ranks at phrase or bundle ends
sublinearly in m.

## 5. What the data rules out structurally

1. **The dominant visit sector cannot be compressed under LF.** 42.6% of m on x1 (36.6% held out) is i.i.d.
   identifier hex.
   - 68% of these rows are L-run singletons, and they carry no repetition that preserves state (0.58%).
   - The context-clock record already rejected fixed-format clocks for exactly this sector (0/6 grammars).
   - Any exact saving there must come from cheaper construction of contracted links, or from cheaper hops. The hop
     prize is ≤ 7.3 ms at L2 and is blocked from L1. It cannot come from structure in the tour.
2. **Copies are bounded by bundle persistence, not by byte repetition.**
   - Repetition on the words alone (k = 8: 39.31% cover) overstates usable copying by 10 points at k = 8 and by
     35-60 points at k = 2-4.
   - The usable part decays as the k-classes do (mean width 1.85 at k = 1, 1.47 at k = 4, 1.06 at k = 64).
3. **No piecewise representation of ψ, at any depth, is meaningfully smaller than the link table.** It needs at least
   0.54 m pieces, wider than 4 B each. That closes run-space and move-structure chase tables on this corpus, consistent
   with L241 and fanout1.
4. **The chase's locality is set by the permutation.**
   - Strides are mostly 8 K-131 K ranks.
   - Lanes are needed for memory-level parallelism, and they halve or worse the little L1 reuse that bundles create.
5. **The non-literal side is already compact.** 98.5% of non-literal visits are in bands of width ≥ 2, and the median
   block needs 396 words for 90% of its non-literal visits. Deduplication and cross-block reuse are worth ≤ 2.4 ms.

## 6. Open questions

1. **The price of a visit is unsettled, and it decides every per-visit ceiling.** The cost-map regression says 3.638 ns
   for chase plus spelling; L249's measured removal says 1.93 ns. Which part of spelling's 54 ms m-part scales with
   codes? A PMU split of `spell_codes_fast` (`out_tail_tour.rs:773`) on captured x1 pages would settle C1, C2 and C3's
   spelling credit at once. It needs a serial timing slot.
2. **Do hops differ in cost by sector?** Identifier hops are random singletons. Bundle hops land on a neighbour rank,
   often in the same line as a recent hop. If the measured 1.605 ns average splits unevenly, the removal price differs
   between C1-type and C3-type mechanisms.
3. **Is there an exact contraction constructor for the identifier sector below 0.34 ns/m for one level (0.489 ns per
   original row in L276's terms)?** The census shows the sector's rows are mostly singleton L runs with literal
   predecessors inside long uniform streaks. That might allow a run-length-gated contraction decided in Pass 1 without
   a gather. This is unpriced, and this lens cannot price it.
4. **The census counts 341 more LONG visits than the cost map's `long_spells`.** The cause is not examined. A likely
   candidate is a definitional edge, such as the primary visit, the wrap word, or a word of exactly 16 B in a LONG
   band.
5. **The held-out regime (m/n 0.2247, 4.45 B a visit, 790 KiB of links) differs from x1, the timing target.** Mechanisms
   tuned to x1's LONG-heavy profile (81% of bytes) carry over worse. The 256 KiB reuse drops from 67% to 45%.

## 7. Not covered

- **No timing, and no PMU or cache simulation.** The locality model is fully associative LRU over 64-byte lines of
  links. It has no set conflicts, prefetchers or TLB. Lanes interleave one hop at a time rather than in the shipped
  QUANTUM = 32 batches, and the segment-to-lane assignment is approximate.
- **The held-out sample is partial.** It covers 142 of 3,532 blocks (stride 20), under approximate admission, with
  production counts not asserted. x4 is x1 repeated four times and was not run separately.
- **Not measured:**
  - elimination steps and bands at LIMIT ≠ 16;
  - Pass 1 and induction internals; MTF and Huffman; RLE1 run structure;
  - the k-classes broken down by width × persistence, and maximal-persistence ribbon counts (fanout1 has M2c's
    −55.0%);
  - streak and window cuts at segment boundaries (96 a block, negligible);
  - cross-block structure beyond word identity.
- **No Lean obligation was checked.** Exactness here means replay against production counts, CRC, word tiling and band
  adjacency.
- **No candidate body was built.** The ceilings above are screens. The paid figures are quoted from frozen records,
  not reproduced.
