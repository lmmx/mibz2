# W00 seed-words: seeding-panel picks (combinatorics on words, grammar compression, succinct rank/select, automata/context trees)

**Status:** COMPLETE (wave 0 seeding; 3 picks, all p <= 0.05). This file was written by the seed-words worker and has not been
committed by it. Its hard rule says no commits, so the parent commits it.

**Units.** Totals are x1 CPU ms over the 233 Open Wikidata blocks (10t_direct, 0.5.35).
- A body's `lb`/`est` is its TOTAL cost in pricer units. Kept stages are charged at their pricer price, changed stages at the
  pricer price minus the derived saving plus the new operation's cost. This makes them directly comparable with the root budget.
- VM figures are converted to i9 with x0.43 (vocab/prices.md:15-16, `elim_seal_band`).
- Known price-map errors are flagged where they matter:
  - The real direct-route chase is about 29.2 ms, against 42.64 priced.
  - The real direct-route wire is the scalar `wire_fwd_edges_aa` at 0.7709 ns/row, about 20.5 ms, against 13.31 priced.
    code.md finding 7 caps the kernel part of that gap at 5.5 ms.

**Evidence classes** are kept separate in every pick:
- PROVED: a Lean theorem by file:line, or an exhaustive finite check.
- PRICED: counts times measured prices, with the derivation shown.
- UNKNOWN: everything else.

## Picks

| # | root | budget | mechanism (slug) | lb | est | p |
|---|---|---:|---|---:|---:|---:|
| 1 | Strips+ThinQ->Links | 55.98 | `chainfold-nodebuild` (exact-chain fold fused into node build) | 49.5 | 58.5 | 0.05 |
| 1 | | | `chainfold-merge-pass` (separate branch-free merge pass) | 50.2 | 59.9 | 0.03 |
| 1 | | | `chainfold-pairedgap` (fold + #3449/#3629 P0 paired-gap layout) | 46.0 | 56.5 | 0.04 |
| 2 | Strips->Bands | 42.67 | `rankcut-level-composition` (branch-free, level-batched nested composition, words by suffix reference) | 15.2 | 48 | 0.03 |
| 2 | | | `chainfold-nodebuild` without the wire share | 40.9 | 47.2 | 0.02 |
| 3 | Induced+ThinQ->Links | 13.5 | `aa-interval-fused-sealwire` | 10.1 | 20.9 | 0.02 |

No pick has est <= 0.8 x budget. None is a finalist yet.
- The best route is pick 1a, at about 2.5 ms over budget at mid.
- Its kill test is cheap and build-free on the native side: a node-build-fused fold harness that reports the removed node
  emissions and the elimination step and time cut on the 16 captured blocks.

---

## Pick 1: Strips+ThinQ->Links (budget 55.98; replaces arena 9.819 + eliminate 32.666 + seal 10.766 + wire 13.312 = 66.563)

**Structural fact (words).**
- A strip y (a maximal L-run of byte c_y, w >= 17, cut at primary) whose LF-image is EXACTLY another strip x (to_y == from_x and
  w_y == w_x) is a unary (non-branching) node of the run graph. It is the BWT-run analogue of CDAWG edge compression: the context
  interval c_y·X has the unique left extension c_x, and the run boundaries coincide.
- Composing y with x is one translation: LF is a translation on a constant run (`lf_const_run_translate`,
  research/lean-bwt/LeanBwt/BWT.lean:140).
- So x can be deleted before node build, with y carrying the word c_y c_x ... along its maximal exact chain.
- Discovery is a per-F-bucket merge of two sequences that are ALREADY sorted:
  - The images of byte-c strips increase in domain order, because LF is monotone inside a byte.
  - The starts of the strips lying in F-bucket c increase too.
- Node build already walks both orders (top = image gaps ++ domain items, bot = domain gaps ++ image items). The match is therefore
  one compare per element inside that existing walk. It needs no scratch clearing and no random `strips_raw[3*y]` reads.

**Counts.**
- PRICED/measured, record (all 233 blocks): 272,487 / 755,021 strips (36.09%) are exact images. Removing them cuts:
  - strips -36.1%;
  - nodes -37.1% (1,802,974 -> about 1.134M);
  - Rauzy steps -20.4%;
  - `FlatSlice::put` -22.0%.
- Mine (16 captured blocks):

  | measure | value |
  |---|---:|
  | exact-removable strips | 27.56% |
  | covered-removable strips (the generalised fold) | 29.97%, only +2.4 pp |
  | absorbed bytes per original strip | 0.354, so word growth is negligible |
  | mean chain length | 2.65-3.50 strips |
  | maximum chain length | 41 strips |
  | images inside one strip | 78.39% |
  | images with no strip row | 6.05% |
  | straddling images | 15.56% |

  The 8 x1 blocks in the captures give 32.0% exact, strip-weighted.

**Prior records.**
- frontier/deltas/2026-12-17-open-strip-chain-precollapse.md and research/composition-probes/open-strip-chain-precollapse/:
  - M1 was neutral end-to-end, API 0.9967.
  - Downstream saving (VM 1-worker x4): elim -40.6, seal -11.7, wire -19.0, total -71.6 ms. Discovery and chain copy cost
    +85.3 ms (+0.102 ns/B), and `node_build` was flat (102.4 -> 102.1) because "dead strips still branch".
  - The record's own rescue: "only a zero-extra-pass mechanism (e.g. skipping nodes during hole_form without random
    strips_raw[3*y] lookups or scratch arrays)".
  - M1_L12 regressed: tape +32%, strips +23%. LIMIT stays 16 (L14).
- frontier/deltas/2026-12-18-decoder-composition--paired-gap-endpoint.md: P0 is unshipped and has no physical verdict.
- synth-operation-holes/README.md:40-60: the nested-composition body stopped at 1.971x (binding MISP).

**Evidence.**
- PROVED (exhaustive finite check):
  - `T.possible(["FoldedStrips"], ["Bands"]) = True` and `T.possible(["FoldedStrips"], ["Induced"]) = True` on the exhaustive suite.
  - Lossy control (super-strip word replaced by its length) `-> Bands = False`. The folded words are necessary and sufficient
    information.
  - The record's production collapse was verified on 20,908/20,908 exhaustive binary/ternary columns, 932/932 Wikidata x4
    programs and 11/11 malformed cases.
  - Lean: `lf_const_run_translate` BWT.lean:140 is the algebraic core. No Lean theorem states the fold itself.
- PRICED: the derivation below.
- UNKNOWN:
  - The mechanism behind the wire share (-19.0 VM ms x4). Sealed bands are maximal and the induced map is fold-invariant, so
    the band count cannot change. A cache-footprint or piece-order cause is plausible but unshown.
  - Whether the BM8 AVX2 elimination (`eliminate_narrow_bm8_avx2`, code.md:294) keeps the record's per-step saving.

**Derivation, 1a `chainfold-nodebuild`** (x1 i9; VM x0.43/4):

| step | kind | reads -> writes | lb | est | basis |
|---|---|---|---:|---:|---|
| ExactChainMatch | new | Strips -> ChainSucc | 0.4 | 0.9 | 755k compares inside node build's existing two-order walk, branch-free select at 0.5-1.2 ns (36% match rate, so a branchy test would mispredict about 0.47 x 3.65 ns a strip = 1.3 ms) |
| ChainResolve | new | ChainSucc -> FoldedStrips | 0.4 | 1.2 | 272k absorbed strips, L1/L2-resident random reads at 2-4 ns (chains interleavable); about 118k chain-end mispredicts x 3.65 = 0.43; 267k appended bytes; closed cycles deleted |
| arena (node build) on FoldedStrips | existing | FoldedStrips+ThinQ -> Arena | 6.2 | 7.3 | lb: 9.819 x (1 - 0.371 node cut); est: about 25% cut (the strip scan stays) |
| eliminate | existing | Arena -> Induced | 25.5 | 28.3 | est: record -40.6 x 0.43 / 4 = -4.36; lb: -22% (puts/steps cut) |
| seal | existing | Induced -> Bands | 8.4 | 9.5 | est: -11.7 x 0.43 / 4 = -1.26; lb: -22% |
| wire | existing | Bands+ThinQ -> Links | 8.56 | 11.27 | est: -19.0 x 0.43 / 4 = -2.04 (UNKNOWN mechanism); lb: unscaled VM x1 -4.75 |
| **total** | | | **49.5** | **58.5** | |

- The budget is 55.98, so the mid estimate misses by about 2.5 ms.
- Gross saving: mid 10.2, optimistic 15.7. Fold cost: 1.0-4.5.
- Real-terms note: the incumbent's real wire is about 20.5. Running the fold together with the branch-free wire plus the band
  interval aa predicate (pick 3's operation) would add up to 5.5 ms real (finding 7 cap). That gives a real saving of about 9.6
  at mid and about 17 optimistic.

**1b `chainfold-merge-pass`.** The same chain, with discovery as its own branch-free pass over the sorted strips and
`image_order`:
- the pass costs lb 0.8, est 1.5;
- a StripCompact stream compaction with gap merge costs lb 0.3, est 0.8;
- totals are lb 50.2, est 59.9.

This is the conservative implementation and keeps node build untouched.

**1c `chainfold-pairedgap`.** 1a plus P0 (#3449 paired-gap, the B-predecessor `v` load hoisted into `wx >= wy`; zero discovery):
- P0 alone cuts induction by -28.7 VM ms x4, i.e. -3.09 x1 i9.
- Assuming 0.63x overlap with the node cut gives about -1.9.
- Totals are lb 46.0, est 56.5. P0's split (VM x4: build -25.1, elim -13.2, seal +9.5) is scaled
  by x0.43/4 x 0.63, giving arena -1.70, eliminate -0.89, seal +0.64.

This is the only decomposition whose est is near the budget, but it rests on an unshipped arm with a VM-only, caveated gain.

**Kill test (cheapest first).**
1. Build-free: on the 16 captures, count node emissions removed when the fold runs inside the two-order walk. The expected figure
   is about 37%.
2. A narrow native lane, only if (1) holds: a standalone node-build + `eliminate_narrow_bm8_avx2` harness on the captured strips,
   timing elimination with and without the fold. STOP if the eliminate cut is below 3.5 ms x1 i9 equivalent, or the fold costs more
   than 2.5 ms.

---

## Pick 2: Strips->Bands (budget 42.67; replaces arena 9.819 + eliminate 32.666 + seal 10.766 = 53.251)

**Structural fact.**
- 83.2% of strip images lie inside one strip (x1, #4010; 78.39% on my 16 blocks).
- Composing an image with its container replaces 2,668,970 elimination steps with 1,052,020 compositions plus 446,349 straddle
  hops, and the nodes fall from 1,802,974 to 863,799 (#4010 README:44-50).
- #4010's v1/v2 died on control flow, not bytes:
  - 1.52x the instructions and 2.57x the simulated mispredicts;
  - "where an image is cut depends on the data, so each lookup, cut and return is a guess";
  - v2 cut word bytes from 59.2 to 12.9 MB and was slower.

**Lens mechanism: 2a `rankcut-level-composition`.**
- Process the container forest level-synchronously, from roots whose images reach thin rows or straddle.
- Compute each strip's pieces by restricting its container's pieces to the image range.
  - The restriction uses two rank queries on a global piece-start bitvector (n bits/block, about 112 KB, L2) and a bulk
    translated piece copy, with stream compaction instead of per-piece branches.
- Words are held as suffix references: word = byte · parent piece word, a return-word suffix trie / grammar.
- Only distinct LONG words are flattened at the seal. That dictionary is 24-157 KiB per block on the captures.
- The exact-chain fold from pick 1 is reused as a pre-pass, so 36% of strips need no cut at all.

| step | kind | reads -> writes | lb | est | basis |
|---|---|---|---:|---:|---|
| ContainerMap | new | Strips -> Container | 0.75 | 1.5 | the same per-bucket merge, plus the inside test |
| DepthLevels | new | Container -> level order | 0.75 | 3.0 | pointer jumping, ceil(log2 41) = 6 rounds x 755k gathers; or one memoised pass |
| LevelCompose | new | Container+Strips -> Induced pieces | 6.0 | about 33 | lb: 755k x 4 ns + 446k x 4 ns + 1.2 ms bytes (12.9 MB x 0.095 ns/B); est includes variable trip-count mispredicts and flattening, with margin for #4010's 1.5x instructions |
| seal-equivalent | existing/fused | pieces -> Bands | 7.7 | 10.8 | `elim_seal_band` 9.3 ns x 827,858; long-band surcharge 18.5 ns x about 107k |
| **total** | | | **15.2** | **about 48** | uncertainty 1.0 |

- PROVED: nothing new. Correctness follows from the same sufficiency check (FoldedStrips) and #4010's exhaustive body.
- UNKNOWN: whether level batching removes most of v1's mispredicts without adding 1.5x instructions. That is exactly the binding
  constraint of the STOP.
- p 0.03.
- The narrower root is Strips->Induced (budget 31.9). Its body is the same minus the seal, est about 37.
- Kill test, build-free: simulate the level schedule on the captures. Count levels, pieces per level and the variance of trip
  counts. If a level-synchronous form needs more than about 3x the composition count in total work, STOP.

**2b `chainfold-nodebuild` without the wire share.** Pick 1a, steps 1-5:
- lb 40.9, est 47.2, p 0.02.
- This shows that the fold clears the bar only with the UNKNOWN wire share or with P0.

---

## Pick 3: Induced+ThinQ->Links (budget 13.5; replaces seal 10.766 + wire 13.312 = 24.078 priced, about 31.3 real)

**Fact.**
- Each band's successor ranks are a consecutive, increasing slice q_a[j .. j+span) of byte a's queue (code.md 5.9).
- So the RLE1 aa-band predicate ("successor ranks meet J(a,1) = ret_start[a]..ret_start[a+1]") is an interval intersection on the
  two endpoints, O(1) per band. It is not a per-row test.
- That frees the direct route to use a branch-free AVX2 band store, fused with the seal's per-band push. Bands avg 32 rows; 827,858
  bands x1.

| step | kind | reads -> writes | lb | est | basis |
|---|---|---|---:|---:|---|
| AaIntervalTest | new | band endpoints -> AaBands | 0.4 | 0.8 | 828k x 0.5-1 ns |
| SealWireFused | new | Induced+ThinQ -> Links | 9.7 | 20.1 | lb: rows 26.57M x `wire_row` 0.214 = 5.69, long-band copies 107k x 18.5 ns = 1.98, about 2.5 ns/band floor; est: rows + long + per band 9.3 (seal) + 9.2 (wire per-band OLS residual) - 3.5 fused, = 15 ns x 828k |
| **total** | | | **10.1** | **20.9** | |

- PRICED: as above.
- Real terms: est about 23.7 against a real 31.3 is a saving of about 7.6, below the bar.
- UNKNOWN: whether the seal's 9.3 ns/band can fall toward 3 ns. Without that the body cannot fit.
- p 0.02.
- The operation is still worth carrying as a component of pick 1 (real-terms wire gap).

---

## Pruned or assessed roots (not picked)

| root (budget) | lens mechanism | verdict | class | evidence |
|---|---|---|---|---|
| Syms->Runs (21.96) | context-tree MTF | dead | PRICED | L196: removing every list move saves <= 10.3 ms, so the front stays >= 22.2 > 21.96 even if free; L109 |
| RawRuns->Syms (31.01) | Huffman DFA, synchronising-word speculation | dead | PRICED/STOP | the front follows issued uops (stops-c:220, +1-4%/uop, no hidden chain); interleave and multi-lane STOPs L84 L99 L112 L113; LUT already packs RUN digits (stops-b:133-137) |
| Runs/Syms->Strips+ThinQ, Syms/Runs->Arena+ThinQ | rank/select Pass 1 | excluded | — | live hold `program-retained-ranks` owns Pass 1 / ret_start / MTF->Pass1 (map/live.md) |
| Arena->Induced (22.09) | fold on the arena only | dead | PRICED | 32.666 - 4.4 + 2.5 = 30.8 >> 22.09 |
| Arena+ThinQ->Links (46.16) | fold on the arena | dead | PRICED | 56.74 - 7.7 + 3 = about 52 > 46.16 |
| Links->Tour (32.06) | pointer-jumping / 2-hop links | mirage/dead | PRICED | real chase about 29.2 < budget already; a real 3% needs <= 0.70 ns/hop against the 0.67 L1-MLP floor; a 2-hop table costs about m x 1 ns = 26.6 to build; L242 L275 L271 L187 L156 |
| Bands+ThinQ->Links (2.73) | any | dead | PRICED | m x `wire_row` 0.214 = 5.69 > 2.73 |
| Induced->Bands (0.19) | any | dead | PRICED | 827,858 x `elim_seal_band` 9.3 ns = 7.7 > 0.19 |
| Bands+ThinQ->Tour (45.38), Bands/Induced+ThinQ->Output | band walk with rank over band starts | dead | PRICED/STOP | dead-ends.tsv:94 (labelled first-return bands instead of the edge table, 2.17x); per hop +1 rank +1 load, about +1-2 ns x 26.57M = +27-53 >> wire saved |
| Links->Output (159.89) | `tour-digram-merge` (RePair on visits: LONG->LONG and literal pairs) | dead | PRICED | captures: LONG->LONG successions = 23.9% of LONG visits (33,297/139,331), about 0.41M x1, x <= 6.1 ns (visit control + hop) = <= 2.5 ms; literal pairs L249 free 10.1 / net 3.6-4.6, L250, L251; merged-word dictionary first touch about 4,000 cycles/page; combined net <= about 7 < 10.58 |
| Links->Output, RawRuns/Syms/Runs->Output | LZ77 / move-structure copies from the BWT | dead | STOP | phrase-end ranks needed; single cycle means resume rows are always fresh (L283, PR #4029 37.7x, twins 3.21x, siblings 3.38x, prefix groups 12.36x); move-structure width <= #cycles (L117) |
| Tour->Output (117.25) | literal-burst packing, LONG grammar | dead | STOP | the 16-code SIMD loop already packs literals (L211, P6/T5 kept); L210-L213 L226 L244 L245; L257: all LONG visit work 14.5-14.8, control 6.3-7.1; visit removal must happen upstream of the Tour; the L257 rescue (per-page work) is systems, not this lens |
| spell CRC / RLE1 via dictionary homomorphism | `dictCRC_homomorphic` BigLeaps:272 | dead | STOP | dead-ends rows 124 and 127 (combines 14.7 ns serial clmul+Barrett; summary chain 50.3 against bulk fold 13.3); L272 |
| any root via the covered (non-exact) fold | generalised unary-path fold | dominated | PRICED | +2.4 pp removable over the exact fold on the captures |
| any root via second-level induction | hierarchical first return | dead | STOP | translation pieces about 1.8 rows (L25/L145) |

---

## Cross-lens notes, for the systems and dynamics panels

- The direct-route wire is the scalar aa kernel. The pricer credits branch-free wiring (13.31 against a measured 20.5), so a real
  fix is worth <= 5.5 ms x1 (finding 7). The O(1)/band interval aa predicate removes the reason `collect_aa` forces the scalar
  kernel.
- L224, two-block interleaved elimination, is an untested rescue. It belongs to the systems lens, and its estimate is below the
  bar alone.
- Elimination schedules belong to the live card `elim-order-expensive-steps`. The fold is an input reduction before node build,
  not a schedule change, but its step cut overlaps any schedule saving. Price the two jointly.

## Capture statistics (16 dev blocks, INV/captures; tour order = `wlen`/`off` order)

| measure | value |
|---|---|
| literal visit share | 0.743-0.931 |
| short (2-16) visit share | 0.024-0.216 |
| LONG (>16) visit share | 0.040-0.075 (aggregate 0.0497) |
| LONG byte share | 0.517-0.863 |
| mean LONG word length | 46-115 B |
| literal chains | mean 5.4-17.5, p90 9-40, 82-97% of literals in chains >= 4 |
| distinct LONG words per block | 321-2009, reuse 5.2-27.9x (typically about 7x) |
| LONG dictionary per block | 24-157 KiB |
| LONG->LONG successions | 23.9% of LONG visits; pair-merge 20.8% |
| strips: exact images | 27.56%; per block 14.4-39.1% |
| strips: covered-removable | 29.97% |
| strips: images inside one strip | 78.39% |
| strips: images in thin rows only | 6.05% |
| strips: straddling images | 15.56% |
| exact chains | mean 2.65-3.50 strips, max 41; absorbed bytes 0.354 per strip |

## Reproduction (build-free; run from /home/user/mibz2)

```python
import sys; sys.path.insert(0, "research/explorations/paid-inversion-climb/synth")
import tools as T, numpy as np
from load import blocks, load
# exact chains (per block): st = np.asarray(load(b).strips)  # columns from, to, w, byte
# order = argsort(from); pos = searchsorted(from[order], to); exact = from[order][pos] == to and w[order][pos] == w
# FoldedStrips (DSL env): for (pos, tb, c, w) in env["Strips"][0]: img = C[c] + tb + thick_before[c]; succ[i] = strip starting
#   at img with equal w; survivors = strips with no exact predecessor; word = bytes along succ; cycles kept raw; plus thin, mark, n.
# T.possible(["FoldedStrips"], ["Bands"], extra={"FoldedStrips": folded}) -> True; ["Induced"] -> True; lossy(word->len) -> False
```

The full scripts are kept in the worker scratchpad (ephemeral): stats1.py, chains.py, cover.py, fold_possible.py and longrun.py. They
are reconstructible from the comments above: about 40 lines each, numpy over `load(b)` arrays `strips`, `thin`, `wlen`, `off`, `text`.
The DSL strip tuple is `(pos, thin_before, byte, w)`, from bulk-operation-synthesis/dsl.py:133.

## Resume

This wave-0 role is complete. A later wave should start from pick 1a's kill test (1), which is build-free.
- If the node-emission cut is about 37% and the elimination share holds, open a narrow native lane:
  - a standalone node-build + BM8 elimination harness on the captured strips;
  - no full decoder build.
- Ratchet: the best verified cost is none yet. The incumbent stands.
