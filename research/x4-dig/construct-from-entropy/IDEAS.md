# construct-from-entropy: round 1 idea list (written before any oracle)

Lens: the facts Open construction needs (runs, strips, chains, gaps, endpoints, repeated
words) should fall out of what the Huffman/MTF front already produces, so no separate
discovery pass is paid (#3627 and #3629 found the structure but paid an extra pass).

## Price list these estimates are made against (measured, not assumed)

v0.5.33 (3271d52f) staged, JCC-32B build, Wikidata x4 (838,800,784 B), `attempt_budget`
direct route with production fallback charged, thread-CPU timers around existing calls only
(arm `T`, `patches/T.py`, raw `raw/T-jcc-stagesplit.txt`). W=1, median of 3, core-ms:

| stage | core-ms | share of ~1880 |
|---|---:|---:|
| huff (`read_item_compact`) | 230 | 12.2% |
| front (`front_compact`: MTF + RLE2 records) | 183 | 9.7% |
| first pass (`construct_first_slot8`: OutQ fill, strips) | 178 | 9.5% |
| strip fix-up/image order (`finish_with` prefix) | 7 | 0.4% |
| induction (`induced_shipped`: node build, elimination, seal) | 333 | 17.7% |
| wiring (`wire_xor/fwd_edges`) | 89 | 4.7% |
| capture (edited length 21 + chase 140) | 163 | 8.7% |
| emit (spelling + tile CRC + first touch of the destination) | 681 | 36.2% |

10% of total in-API core-ms is ~190 core-ms at W=1 (~200 at W=4 on this VM).

## Mechanisms (distinct cost removed), with best case and reasoning

| # | mechanism | cost it removes | best case core-ms (share) | reasoning |
|---|---|---|---:|---|
| 1 | **Front-fused first pass** (MTF/RLE2 emits OutQ thin stores and strips directly; run records never materialised) with **Huffman-time admission** (n and record count known from the symbol stream before MTF, so a refused block never folds; rescues the recorded guard failure of `mtf-fold`) | record write+read, maximal-run merge loop, first-pass loop overhead | ~200 (10.5%) if the first pass became free; realistic 50-90 | only lens idea whose best case reaches 10%; historic fold -7.6% worker CPU JCC on Wikidata (dead-ends rows 2/58/72), stopped on text/runs guards, not on Wikidata |
| 2 | **Strip-chain marking at strip emission** (small image->strip hash written when a thick strip is emitted; `to_y == from_x && w_y == w_x` checked on insert both ways, no post-pass) | #3629's +85 ms discovery | <= #3629 M1 downstream (-71.6 of their 467+116 ms induction+wire, i.e. ~15%) -> ~63 (3.4%) | the chain *is* known at emission time up to an O(1) lookup; but even free it is a third of the bar |
| 3 | **E0 = R cap B classification from first-pass order** (thin c-runs give B-gaps per bucket in emission order; R is the run itself) | #3627's +44..159 ms coordinate merge | <= R1 downstream -26..-33 of 450 -> ~22 (1.2%) | E0 steps are already 15-19 ns empty-word steps |
| 4 | **Paired strips from MTF rank-1 alternation** (consecutive same-byte strips have adjacent images; a single-run separation is visible as an MTF rank-1 symbol) | #3449 paired-gap node build | <= P0 -28.7 of 467 -> ~20 (1.1%) | |
| 5 | **All induction facts free** (2+3+4 together, nodes and steps the front could pre-reduce) | node build + elimination share | <= ~100 (5%); hard upper bound induction+wiring 422 (22%) | no measured pre-reduction removes more than ~40% of steps |
| 6 | **Literal (E0->E0) bands wired in bulk from the first pass's queue order** (72% of links are E0->E0 one-byte literals; their band code is the byte) | per-row band lookup in wiring | ~64 (3.4%) = 0.72 x wiring | wiring is already a streaming pass |
| 7 | **Run-aware Huffman table** (RUNA/RUNB sequences decoded to a run width in one lookup; thick-strip widths fall out of the entropy decoder) | per-symbol huff + RLE2 accumulation on zero-run symbols | ~50 (2.6%) | zero-run symbols are a minority of symbols on Wikidata (thin rows dominate) |
| 8 | **Per-byte histogram and C[] from the front** (absolute images during the first pass; no `sw[1] += first[a]` fix-up, no image-order scatter) | prefix fix-up | ~7 (0.4%) | measured prefix stage is 7 ms |
| 9 | **Front delivers runs per byte bucket (F order)** so node build is a linear merge of two already-sorted streams | node-build sort/merge share | ~40 (2%) | node build ~22% of induction |
| 10 | **Per-block LIMIT from the front's width histogram** | retained rows vs tape growth | ~0 | #3629 L12/L8 regress (tape +32%) |
| 11 | **Repeated identical zero-run codes as chain hints** (a k-strip chain of width w appears as k identical RUNA/RUNB codes) | chain discovery | <= idea 2 | necessary not sufficient; needs the idea-2 check anyway |
| 12 | **Huffman-time block facts only** (n, symbol count, p validity, admission before MTF) | `within_cap`, refusal replays | <1% on Wikidata (all 233 blocks admitted outright or in band) | value is on guards, not on x4 |
| 13 | **Literal-chain bypass of the tour** (E0 runs spelled by direct LF steps) | chase/capture on 82% of codes | ~0.82 x 163 = 134 (7%) best | needs text order, which only the tour gives: no front fact supplies it |

Excluded on principle: detecting the x4 benchmark's identical compressed blocks and
copying output (benchmark gaming, not a decoder property).

## Ranking by best case and the three oracles

1. #1 front-fused first pass (best 10.5%). Oracle O1: the first pass made free in situ.
2. #5 all induction facts free (best 5%, bound 22%). Oracle O2: free strip-chain discovery
   (#3629's M1 with its discovery cost excluded) on v0.5.33 - the largest measured
   pre-reduction - plus the induction+wiring timer bound.
3. #13 / #6 per-row literal work (best 7% / 3.4%). Oracle O3: the E0 share of wiring and
   chase measured in situ.

Everything except #1 is already below the 10% bar on its best case; the oracles test
whether even #1 clears it.
