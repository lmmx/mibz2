# W1 inventor: interval maps (separator-coordinate first-return maps)

Angle: find an interval-map representation of the tour that escapes the closed rows (per-byte traversal, P8/P10,
balanced move structures, link decoders), with a retained set derived from the runs alone, far fewer pieces per
output byte, and a constructor cheaper than arena + eliminate + seal + wire.

**Result: both bodies are a STOP.** The consumer side does escape. For a single-byte separator class
X_c = {x : L[x] = c} + p, the queue map is the identity and Psi_X is an interval exchange whose domain and image
are both X-rank intervals. Its pieces number 0.0585 m (',') against Open's 0.5552 m, with links of 119 KiB a block.
Freeing every interval event would leave a +61.4 ms x1 ceiling. Every exact constructor I can build, run or price
pays about one random-access interval event per L run or more. Construction work also scales with the
distinct-word bytes Lambda, which grows as visits shrink. The best priced body is the forward fast-forward
constructor for ',', at **-63.6 ms x1 central [-267.7, +5.9]**. The free-forest ceiling of that body is +1.8 ms,
which is still sub-bar. Six new invariants follow, with exact TRAIN counts and run-only exact constructors that
reproduce T on 936 TRAIN block-class runs and 24 DEV distinct runs.

All counts are on TRAIN (x1 ord < 117). HELD was never read. The 12 DEV distinct blocks (ord % 50 == 0) are read
only for the regime note in s6. Evidence class E0 throughout: exact counts on captures, with T, sa and lcp used only
as oracles to count or to check. No timing was taken.

## 1. Inputs read and the exact assumptions of the rows touched

- `README.md` (rules 1-9), `model/MODEL.md` (frozen; s1 stage table, s2 prices, s3 charging rules, s4 traffic
  rule, s6 closure atlas, s7 form), `map/open-route.md`, `census/out/base-x1-all.tsv` (TRAIN rows only), `census/bands.py`,
  `model/inputs/pic-vocab_prices.md` (word-copy prices le16/le32/le64/long-exit, the PMU-readback correction).
- Prior campaign, `ph:research/inversion-discovery/`: MANIFEST, R5 `qfree-consumer.md`,
  R5 `two-coordinate-induction.md`, R3 `adaptive-retained-set.md`, R1 `visit-lower-bound.md`,
  `map/open-structure.md` (s1-2), `principal/notes.md` (P4, P8, P9, P9.3).

| row / STOP | exact assumption | binding | what this angle changes |
|---|---|---|---|
| qfree STOP (R5) | the retained set is Open's LIMIT-16 R; the iterable map is Q o G with Q = per-byte queue -> row | segments = band cap thin run = 0.5436 m pieces; Q-free row chase loses 24.8-79.6 ms | X_c is not Open's R. L restricted to X_c is constant, so Q' = id and the map is iterable in one coordinate with 0.0585 m pieces |
| two-coordinate induction (R5) | factorisations of Open's Psi_R through an ordered space; self-coordinate forms of Psi_R | pieces >= P_DD + 1; self forms >= 0.511 m; LP floor >= 105.07 ms at 2.84 ns | the bound concerns Psi_R. Psi_{X_c} is a different map with 9.5x fewer pieces |
| adaptive retained set (R3) | subsets of Open's R built by eliminating thin runs | +2.84 bands and +26 steps per removed width-1 run | X_c is not a subset of R. The X subset R form ("thin-sep", s3 I5) is measured and fails |
| P8 forward band simulation / P10 | lookups that simulate bands forward over Open's R | native 1.35-1.8x Open's arena+elim+seal; reopen only below 2 ns per lookup or below 0.411 x P8 lookups (4.62 M x1) | measured as B1-forward: 28.58 M lookups x1, so the reopen condition fails |
| balanced move structure (P9.3) | one lookup per visit into a piece table | AVX2 gather floor 2.82-2.88 ns per lookup; interval-walk constructions land near Open's elimination cost | used as the per-event price (2.85 ns floor, 3.5 central) |
| right-end elimination | Rauzy compositions in model M | >= d_2 = 1.83 M compositions | SPI makes no compositions (outside model M), but its event count is >= r = 15.55 M x1 |
| wiring variants | links = Q o D^-1, random on one side | reopen with a ThinQ under ~128 KB a block | SPI(',') links are 119 KiB a block: condition met |
| merge unsplit runs / fanout-1 welding | longer words, fewer visits | 7.65x unique words, dictionary spills L2 | SPI is the same symptom, measured: Lambda 5.0x Open's (153.1 vs 30.6 KiB a block) |
| induction grammars | rule tables built per band | per-band construction, rule-table L3 prices | the SPI dictionary is a unary trie (one byte per node), not a grammar, so it costs about Lambda events |

## 2. Objects, scripts and witness commands

All scripts live in `waves/W1/interval-maps/` and print one JSON line per block. Outputs are in `out/`.

| script | what it computes | inputs it may use |
|---|---|---|
| `ivm.py SSET ID...` | oracle census: for Open's R, 14 separator classes, X subset R classes and the non-literal set, it reports visits V, labelled pieces in three coordinates (self, G', Q'), D, Lambda, LONG visits, trie fragments and cells (from sa/lcp), and the anatomy of R | T, sa, lcp as oracles |
| `spi_build.py [--nomerge] SSET SEPS ID...` | **exact run-only backward constructor** (breadth-first LF induction over fragments). Builds Psi_X from the L runs and p alone, then spells the tour and compares it with T | runs + p to build; T only to check |
| `fwd_build.py SSET SEPS ID...` | **exact run-only forward constructor** (psi-direction simulation over the prefix trie of words). The P8-type control | runs + p to build; T only to check |
| `agg.py`, `agg_spi.py`, `agg_fwd.py` | pooled TRAIN totals; cross-checks between the constructors and the oracle | |
| `pricing.py` | the s7 pricing for every class and variant (all terms, central [lo, hi]) | `out/*.agg.json` |
| `run_train.sh`, `run_spi.sh`, `run_fwd.sh`, `run_dev.sh` | full reproductions (5.4 min, 6.9 min, 22 s and 2.3 min on 3-5 processes) | |

Witnesses (run from `waves/W1/interval-maps/`):

```
python3 spi_build.py x1 , 0 32 37        # exact:true, V 31118, pieces 5253, fragments 102500, cells 186294 (block 0)
python3 fwd_build.py x1 , 0              # exact:true, forward events 93348, prefix-trie nodes 63118 (block 0)
./run_train.sh && python3 agg.py out/ivm-x1-train.jsonl     # out/ivm-x1-train.agg.txt
./run_spi.sh && python3 agg_spi.py                           # out/spi-x1-train.agg.txt
./run_fwd.sh && python3 agg_fwd.py                           # out/fwd-x1-train.agg.txt
python3 pricing.py                                           # out/pricing.txt
```

Scaling to x1: pooled TRAIN totals x 26,567,581 / 13,042,101 = **2.0371** (the ratio of Open visits). TRAIN
r = 7,632,909, so r x1 = 15.55 M.

Definitions. For a retained set X (always containing p), X-rank is the rank in row order. A word is the byte
sequence read from an X row until the next X row. For X_c, each word ends at its first separator byte. A
*fragment* is the string u(y) read from row y up to and including the first separator. The rows that share u form
one contiguous row interval SA(u). Fragments partition the rows. A *cell* is a maximal subinterval of a fragment
that lies inside one L run. An *origin-tracked cell* is a cell further split wherever the X-rank of the next X row
stops increasing by one; these are the intervals a backward constructor must carry. A run is *single* when its
whole LF image (backward) or psi image (forward) lies inside one run of the next step.

## 3. New invariants (TRAIN, exact)

**I1. Separator coordinates make both sides intervals.** For a single-byte class X_c, L restricted to X_c is
constant, so Q' has 2.5-2.9 pieces a block, which is the split at p alone. Psi_{X_c} is therefore an interval
exchange of [0, V) onto itself in X-rank coordinates. The words form a prefix-free code, so X-rank order is the
suffix order of the word sequence: Psi_{X_c} is the psi of the separator-parsed (word-level) BWT. Pooled over
TRAIN, with per-block figures:

| class | V/m | self pieces/m | pieces/blk | pieces per visit | D/blk | Lambda KiB/blk | LONG (>16 B) share | links KiB/blk |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Open R (control) | 1.0000 | 0.5552 | 61,892.5 | 0.555 | 839.1 | 30.6 | 0.064 | 442 (ledger) |
| `,` | 0.2723 | **0.0585** | 6,515.8 | 0.215 | 3,619.0 | 153.1 | 0.840 | **119** |
| `:` | 0.3905 | 0.0634 | 7,067.1 | 0.162 | 3,767.7 | 143.0 | 0.533 | 170 |
| `,:` | 0.6628 | 0.0696 | 7,759.4 | 0.105 | 3,669.5 | 108.5 | 0.106 | 289 |
| `"` | 1.2190 | 0.0719 | 8,013.4 | 0.059 | 3,321.2 | 100.9 | 0.048 | 531 |
| `,:{}[]` | 0.9730 | 0.0724 | 8,071.8 | 0.074 | 3,593.8 | 105.3 | 0.059 | 424 |

All 14 separator classes in the census have 7.4-30x fewer pieces than Open's R (p_self/m from 0.0754 for `",:`
to 0.0184 for `]`). They are the first retained sets recorded with fewer pieces than band cap thin run. Witness: `out/ivm-x1-train.agg.txt`, columns `p_self/m`, `p_Q/blk`.

**I2. Constructor law: the work of an exact induction is at least max(r, fragments), and fragments track the
dictionary bytes.**

- *Proof of the lower bound.* Fragments and L runs are two partitions of [0, n) into intervals, and cells are
  their common refinement. So cells >= max(N_frag, r). A backward constructor processes every cell, either as a
  final piece or as an LF translation, so backward events >= cells >= r.
- *Fragments are the dictionary.* N_frag = |union of the separator-terminated suffixes of the distinct words|
  <= Lambda.

Measured (pooled TRAIN; the run-only constructor reproduces T on 117/117 blocks for each of five classes):

| class | fragments/r | fragments per Lambda byte | origin-tracked cells/r | (min per block) | events x1 |
|---|---:|---:|---:|---:|---:|
| `,` | 2.038 | 0.848 | **3.500** | 2.640 | 54.43 M |
| `:` | 1.561 | 0.695 | 2.446 | 1.888 | 38.03 M |
| `,:` | 1.406 | 0.826 | 2.373 | 1.855 | 36.90 M |
| `"` | 1.337 | 0.845 | 2.363 | 1.752 | 36.75 M |
| `,:{}[]` | 1.374 | 0.831 | 2.354 | 1.842 | 36.61 M |

The oracle census covers 14 classes. Fragment-interval cells/r run from 1.518 (`",:`) to 6.037 (`]`). The
per-block minimum is 1.329, and no class goes below 1.3 r. Fewer visits mean longer words, a larger Lambda and
more fragments: `,` has 0.27 m visits but 2.04 r fragments, while `"` has 1.22 m visits and 1.34 r fragments.
Coalescing adjacent pieces of a fragment whose rows and origins both continue removes only 0.5% of the
origin-tracked cells (block 0: 187,295 -> 186,294, `--nomerge`), so the origin splits are intrinsic.
The oracle's fragment count agrees with the constructor's to within 1-8 fragments a block. The difference is the
cyclic word through p, and V, pieces, D and Lambda match exactly.

**I3. Forward and backward constructors differ.** The forward (psi-direction) constructor visits the prefix trie
of the words, whereas the backward one visits the suffix trie. It is exact on 117/117 TRAIN blocks for each of
three classes, with 0 mismatches against the backward constructor in V, pieces and words:

| class | forward events/r (x1) | prefix-trie nodes/r | backward cells/r |
|---|---:|---:|---:|
| `,` | **1.838** (28.58 M) | 1.235 | 3.500 |
| `:` | 2.299 (35.74 M) | 1.513 | 2.446 |
| `,:` | 1.631 (25.36 M) | 1.104 | 2.373 |

Forward is about half of backward for `,`, because words starting after a comma share long prefixes. It is still
2.3-3.2x P8's 11.24 M lookups x1.

**I4. Run forest (fast-forward bound).** 92.96% of L runs have their whole LF image inside one L run (TRAIN
pooled; 93.26% in the DEV distinct sample). 90.75% of psi pieces have their whole image inside one psi piece of
the next step. So 73-77% of backward cells and 64-67% of forward cells are deterministic continuations.

| class | backward non-jumped events/r | forward non-jumped events/r |
|---|---:|---:|
| `,` | 0.944 | 0.601 |
| `:` | 0.575 | 0.838 |
| `,:` | 0.556 | 0.530 |
| `"` | 0.546 | - |

The per-block minimum is 0.376 r. Fast-forward therefore cuts events to 0.53-0.60 r for the better direction, but
building the forest costs one target lookup per run (r) plus path compression over the 0.91-0.93 r single runs.
The fast-forward constructor stays at or above about 1.5 r random-access operations. This is the bound that
closes B2.

**I5. Thin-separator sets (X_c intersected with R) and composition from Open.** X subset R gives V/m 0.008-0.021,
but words do not repeat: Lambda is 793-856 KiB a block, almost the whole text, so the dictionary is the text.
Inducing Psi_X from Open's own map, jumping thick regions with Open's bands, still visits >= 0.942 fragments per
thin run for every class: 15.53 M x1 for `,` (`NfragR/thin`, `out/ivm-x1-train.agg.txt`).

**I6. Literal-band law (Open's R).** Open's maximal literal bands equal the maximal runs of R cap LF(R) inside the
row sequence restricted to R cup LF(R), split at F-bucket boundaries. This holds **exactly on 117/117 TRAIN
blocks** (115,917 = 115,917; 990.7 a block; 236 K x1). LF(R) is the complement of LF(strips), so the literal
bands follow from the strip list by an O(strips) interval merge without elimination. Anatomy:
kR/strips 0.706, kLF/strips 0.673, literal visits 0.8199 m. Ceiling as a body: literal-band seal 13.0 plus wire
8.65 ns x 236 K = 5.1 ms x1, plus any elimination steps attributable to literal nodes (not measured). The
literal-band coalesce control is sub-bar and the literal-contraction row is closed at 1.5-1.9 ms, so this is
recorded as a composition element and not priced as a body.

## 4. Body B1: separator-parse inversion (SPI), plain exact constructor (STOP)

1. **Signature.** Front run records (start, length, byte, LF start) -> separator-parse map {pieces (domain X-rank,
   image X-rank, width, word id), dictionary of D words} -> per-X-row links (iota per piece) -> 12-lane chase
   over V links -> spelling of one word per visit -> RLE1/CRC unchanged. New types: run record (8 B), piece
   (16 B), prefix-trie node (5 B), dictionary (Lambda B plus 64 B padding). It replaces arena, eliminate, seal,
   wiring, edited_length/tape, chase and the per-event spelling. The front is kept: the queue pushes become run
   records at the same price, plus or minus 4 ms.
2. **Constructor (first).** The best variant is forward for `,`. Terms are x1 ms, central [lo, hi]:
   - row->run index (n/16 samples plus a run scan): 8.6 [5, 12]
   - forward cells, 28.58 M x 3.5 [2.85, 6.0] ns (P9.3 interval-walk event price): **100.04 [81.46, 171.49]**
   - prefix-trie append, 19.21 M x 1.0 [0.5, 1.5]: 19.21
   - dictionary materialisation by trie walk, 37.4 M B x 1.1 [0.8, 1.5]: 41.09
   - final piece sort, 1.553 M x 3.5: 5.44
   - piece seal, 1.553 M x 13.0 [8.65, 13.0]: 20.19

   **Total 194.56 [139.81, 298.89]**, with the 1.3x margin applied at the high end. The backward variant costs
   297.49 for `,` (cells 54.43 M x 3.5 = 190.49).
3. **Consumer.**
   - wiring: 7.234 M rows x 0.214 + 1.553 M pieces x 8.65 = 14.98
   - chase: 7.234 M hops x 0.85 [0.65, 1.10] (L2-resident 119 KiB links) = 6.15
   - tape and edited_length: 4 x V/m = 1.09
   - spelling per event: 1.160 M visits of <=16 B x 0.61, 4.140 M of 17-32 B x 0.79, 1.548 M of 33-64 B x 1.03,
     0.386 M of >64 B x 9.6 = 9.28 [8.00, 13.86]. The high end adds +0.5 ns of dictionary residency per
     17-64 B visit and uses 14.11 ns per >64 B visit.

   **Total 31.50 [26.51, 39.05].** Byte-proportional spelling and first touch are unchanged: the same 209.7 MB is
   written.
4. **Removed:** arena 9.8 + eliminate 21.4 [18.2, 24.6] + seal 10.8 + wiring 20.42 + tape 4 [3, 5] + chase 29.2 +
   spelling per event 31.5 [14.8 PMU bound, 31.5] = **127.12 [106.22, 131.32]**. That leaves room for a
   constructor of 95.62 ms.
   **Net = 127.12 - 31.50 - 194.56 = -98.94 ms x1 [-321.39, -34.99].** The other classes are worse
   (`out/pricing.txt`): `:` -132.45, `,:` -101.25, `"` -178.12, `,:{}[]` -163.17. Destination share: none.
5. **Traffic.**

   | structure | size per block |
   |---|---:|
   | run records | 510 KiB |
   | row->run index | 220 KiB |
   | lfst-order run table | 510 KiB |
   | prefix trie | 394 KiB |
   | dictionary | 153 KiB |
   | links | 119 KiB |
   | tape | 59 KiB |
   | pieces | 102 KiB |
   | work arrays | about 100 KiB |
   | **total** | **about 2,167 KiB** |

   Open's structures total 1,464 KiB, and adding the 0.88 MiB output exceeds 2 MiB, so no traffic credit applies
   under the frozen rule. Scaling the induced 2.709 B/B by working set gives about **+1.3 B/B**, as an upper-end
   estimate. It is not counted toward the bar.
6. **Exactness.** Words are prefix-free, so X-rank order is word-sequence suffix order and Psi_X is a
   well-defined interval exchange on [0, V). The constructor translates each cell by its run (psi and LF are
   translations on runs), ends a cell when its byte is a separator or when it lands on p, and asserts that the
   final domains tile [0, V). The tour from X-rank(p) closes after exactly V steps (asserted) and spells T byte for
   byte: **585/585** backward (5 classes) and **351/351** forward (3 classes) TRAIN runs, plus 24/24 DEV distinct.
   RLE1/CRC are downstream and unchanged.
7. **Malformed input.** The checks on invalid primary, over-cap blocks and Huffman/MTF stay in Open's front,
   unchanged. A non-single-cycle L leaves rows unvisited, or the tour closes before V steps. The plan is to count
   the rows covered (sum of cell widths must equal n) and the tour steps (must equal V), and otherwise refuse and
   fall back to Open's route, which refuses the same blocks.
   - *Degenerate class guards.* Fall back if V < n/64, depth > 4,096, Lambda > 512 KiB, or events > 6 r. On TRAIN
     the minimum V/n is 0.0313 (`,`), the maximum depth 849 (`,`) / 1,519 (`:`), the maximum Lambda 299.7 KiB and
     the maximum cells/r 4.18, so no TRAIN block falls back. A fallback block is charged its partial
     construction plus Open's full cost.
   - *Memory.* All tables are sized from n, r and the byte counts before construction. The 64 B wild-copy
     overcopy needs dictionary padding and 64 B of output slack, against the 16 B Open reserves.
8. **Closure rows.** The consumer side escapes qfree and the ThinQ condition. The constructor fails the P8/P10
   reopen condition: 28.58 M lookups against the threshold of 4.62 M. **Verdict: STOP.** The free-constructor
   ceiling (index + sort + seal only) is +61.4 ms, so the consumer is not the problem. The binding is
   interval events, which number at least r and track Lambda.
9. **Witness.** `./run_fwd.sh && python3 agg_fwd.py && python3 pricing.py` (B1-forward, comma).

## 5. Body B2: SPI with run-forest fast-forward (STOP)

1. **Signature.** As B1, plus a run forest. For each run j, the target run of its whole psi image (forward) or LF
   image (backward) is stored with a translation offset and its byte. Chains of single runs are path-compressed,
   so a cell that enters a single chain jumps to the chain's end in one step, carrying a segment reference for the
   dictionary. It replaces the same stages as B1.
2. **Constructor (first).** The best variant is forward for `,`. Terms are x1 ms, central [lo, hi]:
   - index: 8.6 [5, 12]
   - forest targets, one lookup per run, 15.55 M x 2.85 [1.5 for a sequential per-byte merge, 4.45 for L3]: **44.31**
   - path compression over 0.9075 r single psi pieces, x 1.5 [1.0, 3.0]: 21.16
   - non-jumped events, 9.35 M x 4.8 [3.5, 8.0] (a cut, a jump-record read and an emit): **44.89**
   - dictionary by segments, 9.35 M x 1.5 plus Lambda bytes x 0.017: 14.66
   - final piece sort: 5.44
   - piece seal: 20.19

   **Total 159.25 [98.94, 257.58].** The best class for the backward variant is `:` at 159.28, with net -68.30.
3. **Consumer.** As B1: **31.50 [26.51, 39.05].**
4. **Removed:** 127.12 [106.22, 131.32]. **Net = -63.63 ms x1 [-267.68, +5.88].** Even if the forest (targets and
   compression, 65.47) were free, the net would be **+1.84**, which is sub-bar. Clearing the bar needs the forest,
   the events and the dictionary together to stay at or below 51.6 ms, which is 3.3 ns per run all-in. The forest
   lookup alone is priced at 2.85 ns per run. Other classes: `:` -68.30 [-270.40, +2.48], `,:` -84.06,
   `"` -121.51, `,:{}[]` -106.66.
5. **Traffic.** As B1, plus forest records of 764 KiB (r x 12 B), about 2,537 KiB in total. There is no credit,
   and the upper-end estimate is about +2.0 B/B.
6. **Exactness and malformed input.** As B1. Path compression must stop at separator runs and at the run that
   holds p. A cycle in the single-run graph would need runs mapping exactly onto one another, which only a
   periodic block produces. Path compression therefore carries a step bound of r, and the block falls back to
   Open when the bound trips; Open has its own periodic-block contract.
7. **Closure rows.** These are I4's fast-forward bound plus the P8/P10 reopen condition: 9.35 M events plus
   15.55 M forest lookups against the 4.62 M threshold. **Verdict: STOP.** The high end of +5.88 is below the
   9.80 bar.
8. **Witness.** `./run_spi.sh && ./run_fwd.sh && python3 agg_spi.py && python3 agg_fwd.py && python3 pricing.py`.

## 6. Counterevidence, dominated variants, regime

- **Dense classes.** `"` and `,:{}[]` cut construction (2.35 r cells) but raise visits to V/m 0.97-1.22. That
  leaves 38.5-55.3 ms of room, which a 2.35 r constructor cannot meet.
- **Composition from Open's map.** Keeping Open's constructor and inducing Psi_X from Psi_R takes >= 15.53 M x1
  events (I5). Net = 85.12 removed (wiring, tape, chase, spelling) - 31.50 - 15.53 M x 3.5 - 25.63 =
  **-26.4 ms** central, and -3.5 at the high end (2.85 ns, low consumer). Dominated.
- **Move-structure consumer over Psi_X.** One piece lookup per visit costs 7.234 M x 2.85 = 20.6 ms, against
  21.1 ms for wiring plus chase. This is no gain, and the constructor is unchanged.
- **Distinct regime (DEV sample, 12 blocks).** Open m/n is 0.2269 and r is 116 K a block. For `,`: V/m 0.153,
  pieces/m 0.066, cells/r 3.37, non-jumped/r 1.03, Lambda 270.9 KiB a block. For `:`: V/m 0.217, cells/r 2.27,
  non-jumped/r 0.60, Lambda 258.3 KiB a block. The dictionary is larger than on x1 (153 KiB) and construction per
  block heavier, so both STOPs hold (`out/dev-distinct.txt`).
- **Where the model could be wrong in SPI's favour.** The per-event price could undercut the P9.3 floor if a
  breadth-first level is processed as a sorted batch, with sequential gathers within an F-bucket. At 1.5 ns per
  event and 1.0 ns per forest step, B2 reaches its own high end of +5.9, still below the bar. The spelling of
  17-64 B words could be cheaper than the le32/le64 surcharges, but the whole SPI spelling is only 9.3 ms.

## 7. Forecast (FROZEN, 2026-12-26, before any HELD read; inventors do not read HELD)

| key | body | constructor x1 | consumer x1 | removed x1 | net central | net [lo, hi] | WS KiB/blk | traffic | verdict |
|---|---|---:|---:|---:|---:|---|---:|---|---|
| B1 | SPI(','), plain exact constructor (forward) | 194.56 | 31.50 | 127.12 | **-98.94** | [-321.39, -34.99] | ~2,167 | no credit, ~+1.3 B/B | **STOP** |
| B2 | SPI(','), run-forest fast-forward (forward) | 159.25 | 31.50 | 127.12 | **-63.63** | [-267.68, +5.88] | ~2,537 | no credit, ~+2.0 B/B | **STOP** |

A checker should reproduce, on TRAIN:
- I1 pieces/m for `,` 0.0585 and links 119 KiB a block
- I2 origin-tracked cells/r 3.500 (`,`) / 2.446 (`:`), and fragments per Lambda byte 0.70-0.85
- I3 forward events/r 1.838 (`,`)
- I4 single-run share 0.9296, and non-jumped events/r 0.601 forward (`,`) / 0.575 backward (`:`)
- I6 literal-band law 117/117 exact
- exactness 585/585 + 351/351

The forecast on HELD is the same ratios within +-5% and the same verdicts.

## 8. Decisions

- The **family is closed**: separator-class first-return maps built by exact backward or forward induction, with
  or without run-level fast-forward. The binding is at least r random-access interval events plus a constructor
  that grows with Lambda, and the remaining room is 3.3-3.95 ns a run. Reopen only with a constructor whose work is
  proportional to pieces (about 6.5 K a block) rather than to runs (65 K) or Lambda (157 K B), or with per-run
  events at vector-pass prices (<= 0.9 ns, i.e. sequential, not gather).
- The consumer side is a **valid composition target**: 0.0585 m pieces, Q' = id, links 119 KiB. Any future
  constructor that emits word-level pieces cheaply inherits a +61 ms ceiling.
- I6 (literal-band law) is offered as a constructor element to angles working on Open's literal regime. It is
  not a body on its own.

## 9. Next questions

1. Is there an exact constructor of the word-level psi whose work is proportional to pieces or words rather than
   to runs or Lambda? For example, the front could emit separator-anchored records while decoding MTF, or the
   per-byte queues could carry word-boundary marks.
2. Can the run forest's per-run target lookup be done in the front's sequential vector pass? Within each byte b,
   the LF starts of b-runs are monotone, so a per-byte merge is possible. If that costs <= 0.9 ns a run, B2's
   forest drops from 65.5 to about 14 + 14 ms and the body moves to about -26 central. A second cut is still
   needed in the residual events (0.53-0.60 r).
3. What share of Open's arena + eliminate + seal is attributable to literal nodes? This needs Open's elimination
   mirror (`ph:research/inversion-discovery/map/open-structure/verify.py`) adapted to the captures. It would set
   I6's ceiling exactly.
4. Hybrid sets: separators inside thick regions combined with Open's R in thin regions. This could combine Open's
   short dictionary for thin runs with long words only where Open pays elimination. The test is whether fragments
   per Lambda byte stay at about 0.8 when the trie is restricted to thick regions.
