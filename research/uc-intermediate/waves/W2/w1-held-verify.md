# W2 check: W1's frozen held-out forecasts and the SPI invariants W2 builds on

Angle `w1-held-verify`, wave W2, UC intermediate campaign. This is a checker file. It tests W1's frozen
held-out forecasts on the held-out splits and re-derives the separator-parse (SPI) invariants with an independent
implementation. Evidence is E0 throughout: exact counts on the `tools/blocks.py` captures. Prices are W1's own frozen
pricing scripts, executed unchanged except for their count inputs. No timings, no builds of the main crate, no
hardware. The working directory for every command below is `waves/W2/w1-held-verify/` (the "dir"), unless a path is
given in full.

**Order kept.**
1. W1's forecasts were frozen in the W1 files at commit `43970de39ec` ("W1 complete"). I did not edit them.
2. I reproduced TRAIN first (x1 ord < 117; distinct DEV ord % 50 == 0), with both the inventors' scripts and my own
   implementation. Every comparison was identical (s2).
3. Only then did I read x1 HELD (ord >= 117, 116 blocks) and distinct HELD (ord % 50 == 25, 59 blocks).

## 0. Verdict first

**No W1 verdict changes.** I tested 43 frozen held-out predictions (enumerated P1-P43 in s11).
- **39 are confirmed and 4 are out of band.**
- **Three misses are marginal**, each just outside its band:
  - x1 forward events/r `,` +5.9% against ±5%;
  - x1 non-jumped forward/r `,` +5.6%;
  - text-order theta-8 coverage 0.336 against a 0.33 ceiling.

  All three move in a direction that leaves the STOP or sub-bar verdict unchanged. All three vanish in the exact
  233-block x1 totals that the prices use.
- **One miss is material:** the short-context forecast on distinct. Body A's distinct HELD central is +1.18 x1-eq
  ms, against +5.49 frozen. Cap refusals cause it, the HELD risk W1 itself named. It was sub-bar and stays sub-bar.

| W1 angle | prediction (frozen) | x1 HELD | distinct HELD | status |
|---|---|---|---|---|
| interval-maps I1 | pieces/m `,` 0.0585 ±5% | 0.0562 (-3.8%) | 0.0669 (DEV 0.0669, +0.1%) | confirmed |
| | links 119 KiB/blk `,` | 119.1 | 120.9 (DEV 120.4) | confirmed |
| I2 | origin-tracked cells/r `,` 3.500 ±5% | 3.609 (+3.1%) | 3.357 (DEV 3.380, -0.7%) | confirmed |
| | cells/r `:` 2.446 ±5% | 2.473 (+1.1%) | 2.272 (DEV 2.285; W1 12-block DEV 2.268) | confirmed |
| | fragments per Lambda byte 0.70-0.85 | 0.705-0.845 over 5 classes | 0.688-0.819 (`:` 0.688; DEV 0.687; TRAIN itself 0.695) | confirmed (`:` at the rounded edge on every split) |
| I3 | forward events/r `,` 1.838 ±5% | **1.947 (+5.9%)** | 2.173 (DEV 2.188, -0.7%) | **x1: out of band (+0.9 pp over)**; distinct confirmed |
| I4 | single-run share 0.9296 | 0.9293 | 0.9325 (DEV 0.9326 W1) | confirmed |
| | non-jumped forward/r `,` 0.601 ±5% | **0.635 (+5.6%)** | 0.815 (no DEV reference; regime) | **x1: out of band (+0.6 pp over)** |
| | non-jumped backward/r `:` 0.575 ±5% | 0.595 (+3.5%) | 0.600 (W1 DEV-12 0.603, -0.5%) | confirmed |
| I6 | literal-band law exact | 116/116 | 59/59 (DEV 60/60) | confirmed |
| exactness | spell T from Psi_X (backward 5 classes, forward 3) | 580/580 + 348/348 (inventor) and T' == T 116/116 (independent) | 295/295 (inventor: 2 + 3 classes); T' == T 59/59 | confirmed |
| verdicts | B1 / B2 STOP | B1-fwd -94.8, B2-fwd -58.0 (exact 233-block x1: -96.8, -60.8) | | confirmed STOP |
| alternate-factorizations | 32 KiB crossing floor x1 [0.78, 0.86] | 0.8278 | | confirmed |
| | 16 B-cap contraction x1 [0.06, 0.10] at 3.0-3.7 rows/event | 0.0929 at 3.541 | | confirmed |
| | floor distinct [0.86, 0.92] | | 0.8916 | confirmed |
| | contraction distinct [0.04, 0.07] | | 0.0490 | confirmed |
| text-order | recurrence failures 0 | 0 (207,144,824 steps) | | confirmed |
| | byte OOL/copy runs radius 32, 2.0-2.6 | 2.23 | | confirmed |
| | visit resume break-free share <= 0.001 | 0.00013 | | confirmed |
| | resume out of line, every geometry, >= 0.95 | 0.9685 | | confirmed |
| | BEST_STRICT skip/m theta 8, 0.27-0.33 | **0.336** | | **out of band (+0.006 over)** |
| | BEST_STRICT skip/m theta 1, 0.41-0.48 | 0.474 | | confirmed |
| | decisive test min > 14.1 ms x1 | 18.36 visit / 20.23 byte | | confirmed |
| short-context Body A | sub-bar, x1 +0.52 [-0.05, +0.82] | +0.61 [-0.23, +1.04], 0 refusals | **+1.18 [-4.66, +4.30], 3 refusals** (DEV +5.49) | x1 confirmed; distinct: the frozen HELD risk materialised |
| front-fused | I1 C-finality: lit_dec(q 0.9) 0.00024 | 0.00021 | | confirmed |
| | I3 d8 ThinQ 1.0825 B/row (reopen needs <= 1.1) | 1.0864 | | confirmed |
| compressed-permutations | composition identity exact | 116/116 | | confirmed |
| | QueueTape (C) sub-bar, -0.336 B/B, 88/117 blocks under the cliff | -0.324 B/B, **74/116** under | | verdict confirmed; fit count lower |

s4-s9 give every item, including the per-class rows, the per-block minima and the TRAIN statements that were not frozen forecasts.

**Decisive findings.**
1. **The SPI constructor counts are row-local boundary counts (new invariant, s3).** My implementation does not
   simulate either constructor. It counts boundary rows of row-indexed keys, and it reproduces the inventor's
   simulated counts exactly:
   - backward cells on 585 + 580 x1 block-class pairs, plus 118 on distinct HELD;
   - forward events on 351 + 348, plus 177 on distinct HELD;
   - and the 12 DEV blocks.

   The cell count is the number of maximal row intervals on which the key (fragment u(y), L[y], X-membership,
   arrival-rank continuity) is constant. Forward events are the same count for (step, owner X-rank +1, prefix
   equality, psi-piece start). So "constructor events >= max(r, N_frag)" in the SPI closure row is an identity on
   this key, not just a bound. Any proposed SPI constructor can be checked in O(n) against it.
2. **The x1 TRAIN/HELD split is a contiguous split of a drifting file.** The two I-predictions that miss on x1 HELD
   (forward events/r +5.9%, non-jumped forward/r +5.6%) are not a block-mix effect:
   - A TRAIN fit on r/n predicts only +0.3%.
   - Dropping the one HELD block outside TRAIN's r/n range moves the miss the wrong way, to +6.9%.
   - The ratio drifts with file position: corr(ord, forward events/r) = 0.41. The last three ord deciles (163-232)
     read 1.99-2.06; the other seven read 1.78-1.90.

   For pricing, which scales by m, the drift cancels:
   - forward events/m moves +0.5%;
   - the exact 233-block x1 total, 28.648 M, is +0.2% over W1's TRAIN-scaled 28.58 M.

   W2 should price on the exact x1 totals of s4.6, not on TRAIN-scaled counts.
3. **Every SPI ceiling and verdict holds on HELD and on the exact x1 totals.**
   - B1-forward -96.84 [-318.29, -33.47]; B2-forward -60.78 [-262.44, +7.75].
   - The free-constructor ceiling is 62.57 ms x1 (W1: 61.4).
   - S1's per-cell budget is 52.77 ms for 28.65 M cells, 1.84 ns a cell all-in (W1: 1.81).
4. **Short-context Body A's distinct value is fragile, as frozen.** The accepted L24 blocks reproduce the DEV gain
   (+5.16 vs +5.49 x1-eq). Three HELD blocks with r/max_len 0.130-0.139 go over Open's dense cap at L24 by 0.3-2.3%
   (m24 243,674-248,727 > 243,000), and each costs a front re-run (-3.98 together). W1 named this risk: about 1.3 a
   refusal, and "two such blocks would halve the distinct central". A Body A successor must decide L before the
   front from a cap-safe bound, or charge the refusals.

## 1. Inputs, closure rows and their exact assumptions

Inputs read: `README.md` (rules 1-9), `model/MODEL.md` (frozen, with its Corrections), `model/CLOSURES.md`,
`waves/W1/RANKING.md`, and the six W1 angle files with their frozen forecast sections:

| file | section |
|---|---|
| interval-maps.md | s7 |
| alternate-factorizations.md | s6 |
| text-order-reconstruction.md | s8 |
| short-context-blocks.md | s5, s6 |
| front-fused-construction.md | s3 and "For checkers" |
| compressed-permutations-residency.md | s3 |

I also read their scripts, `map/open-route.md` s0 and the census columns. Data:
`/tmp/claude-0/s/999598212557/scratchpad/uc/data/{x1,distinct}` via `tools/blocks.py`.

Closure rows this check touches. Each is quoted at its binding assumption and was re-tested:

| closure row (CLOSURES.md / MODEL s6) | exact assumption | tested here | result |
|---|---|---|---|
| SPI built by induction | "constructor events >= max(r, N_frag) for cell-processing constructors (forward 1.838 r = 28.58 M x1 ...)"; "dictionary Lambda 5.0x Open's (153 vs 30.6 KiB/blk)"; reopen at "<= ~0.9-1.8 ns all-in"; "+61.4 ms x1 free-constructor ceiling" | the inequality on 1,760 block-class pairs on all four splits (0 violations); exact x1 totals; the ceiling re-derived | holds: 28.648 M exact; Lambda 152.7 vs Open 32.4 KiB/blk on HELD (4.7x); ceiling 62.57 |
| X subset of R / Psi_X induced from Psi_R | ">= 0.942 fragments per thin run"; "Lambda for thin X 793-856 KiB" | inventor `ivm.py` on x1 HELD | holds: min 0.958; thin Lambda 761-853 KiB (still nearly the whole text) |
| Residency-scheduled chase | "crossing floor >= 0.80 of hops at 32 KiB, 0.345 at 256 KiB" | inventor `phase_cross.py` on HELD | 0.8278 / 0.3591 x1; 0.8916 distinct |
| Band splice | "0.98 band splits a step"; "caps it at 3.6/5.4/7.7 ms" | inventor `band_edges.py`, `price.py` | 0.980 splits/event; free ceilings 6.6/11.9/21.7 (HELD-scaled) and 6.2/11.3/20.7 (exact x1-all), nets negative at central; every ceiling under the 25%-of-gap destination test (27.2-32.5) |
| LZ77 resume (RLR) | "premise ... > 14.1 at all six geometries"; "resume keeps its offset on 0.013% of copies" | inventor tor-census (identical source, sha256 b7ca077b2abd...) on HELD | 18.36 / 20.23 min; 0.00013 |
| Co-travel cables (TBC) | "value <= 0.30 m at theta 8 (0.445 m at theta 1)"; "below near-bar even at tau = 0 (5.61)" | twin_check on HELD; price.py re-executed | theta 8 0.336 (out of band, +0.006); tau = 0 θ8 net 6.18 on HELD-scaled (enters near-bar), **5.897 on exact x1-all** (stays below 5.9) |
| Front-fused | "C-blindness: 0.024% of literal links decidable before 90% of the stream"; "ThinQ <= 1.1 B/row" | inventor `cfinal.py`, `thinq.py` on HELD | 0.021%; d8 1.0864 B/row |
| Compressed permutation per hop | identity, directory size, ledger | inventor `qc_census.py`, `ws_ledger.py` on HELD | identity 116/116; directory 60.9 KiB; QueueTape 74/116 fit |
| Retained-set width (per-block LIMIT) | rule and cap headroom ("x1 TRAIN headroom >= 3.4%"; DEV 0.59%) | inventor `replay_census.py` on HELD + frozen rule | x1 min 1.79%, 0 refusals; distinct 3 refusals (-2.4% headroom) |

No prior STOP file is reopened. This file adds no body. The prior inversion-discovery K-T16 floor (P11.1,
1.99-2.08 ns a lookup) is not engaged. The SPI re-pricing uses W1's random-access prices (P9.3-level, 2.85-3.5 ns),
which are at or above that floor.

## 2. TRAIN reproduction (before any HELD read)

Every row below compares line for line (JSON or TSV) with W1's own outputs.

| what | sample | result |
|---|---|---|
| interval-maps `ivm.py` / `spi_build.py` x 5 classes / `fwd_build.py` x 3 classes | 13 TRAIN blocks (0, 10, ..., 110, 116) | 13/13 identical for each of the 9 outputs (`scripts/repro_im_train.sh`, `repro/*train13*`) |
| independent census vs W1 (all non-oracle fields) | all 117 TRAIN blocks | equal on every field (s3). The oracle `N_frag` ignores p and differs on 11/12/17/19/17 blocks, the differences W1 itself notes; my p-aware interval count is the constructor's `nfrag` |
| independent census vs W1 `spi-distinct-dev-{comma,colon}` | 12 DEV blocks | 0 mismatches, exact 12/12 |
| W1 `pricing.py` re-executed with substituted inputs | TRAIN | B1-forward -98.94 [-321.39, -34.99]; B2-forward -63.63 [-267.68, +5.88]: identical |
| alternate-factorizations `phase_cross.py`, `band_edges.py` | 13 TRAIN blocks | 13/13 identical each |
| text-order tor-census (copied crate, same source hash) | 13 TRAIN blocks | 13/13 identical |
| text-order `twin_check.py` (copy, only the train-only assert lifted) | TRAIN 0, 60, 116 | 3/3 identical |
| text-order `agg.py`, `twin_agg.py`, the seven bands | W1 TRAIN outputs | all seven TRAIN values reproduced |
| text-order `price.py` re-executed | TRAIN | TBC-8 -0.32 [-16.84, +8.71] identical; RLR -64.3 vs -64.2 (my OOL count is rebuilt from the 2-decimal per-copy figure) |
| short-context replay + frozen rule (`eval_bodyA.py`, W1 `price.net`) | W1 TRAIN / DEV replays | +0.52 [-0.05, +0.82], picks {16: 106, 24: 11}, headroom 0.034; distinct +5.49 [-0.78, +8.83], {24: 38, 16: 22}, 0.0059: identical |
| front-fused `cfinal.py`, `thinq.py` | 8 TRAIN blocks | 8/8 identical each |
| compressed-permutations `qc_census.py` (copy, assert lifted), `ws_ledger.py` | 13 TRAIN rows; full TRAIN ledger | 13/13 identical; ledger summary identical |

Changes to the copied scripts are only those needed to run them on HELD. Each copy differs from W1's by a `diff`
shown in its header comment:
- `scripts/twin_check_held.py`, `scripts/qc_census_held.py`: train-only assert lifted, path root fixed.
- `scripts/replay_census_held.py`, `scripts/cfinal_split.py`, `scripts/thinq_split.py`: split index argument;
  `Pool(1)`.

## 3. Independent census and the row-local boundary invariant

`indep/` is a std-only, safe-Rust crate (`indep/src/main.rs`, sha256 `b62abc80...` before the cause counters of
s3.2, `4b8a15c4...` with them. The counters change no earlier field, and `agg_cause.py` asserts that. It builds
with its own `CARGO_TARGET_DIR` inside the dir). It reads only L and the primary row p:
- psi comes from a stable counting sort.
- The tour is walked from p, with a single cycle asserted.
- T', the tour times sa' and a cyclic Kasai lcp' are its own. The captured T is read once, only to report
  T' == T.

It shares no code with the inventor scripts. Those run in Python over the captured sa/lcp, and they simulate the
backward and forward constructors.

### 3.1 Definitions (all exact; words compared byte for byte)

- X = {y : L[y] in S} u {p} for a byte class S.
- word(t) = T'[t .. t') to the next X time.
- u(y) = word(sa'(y)) is the fragment of row y.
- N(y) is the X-rank of the arrival row.
- **cells** = 1 + #{y >= 1 : u(y) != u(y-1) or L[y] != L[y-1] or isX[y] != isX[y-1] or N(y) != N(y-1)+1}.
- **forward events** = 1 + #{y >= 1 : y's step s differs, or its owner X-rank is not the previous +1, or
  lcpX(owner) < s-1, or y starts a psi piece, or psi(y) or psi(y-1) is p}. Here owner is the X visit at the last
  X time <= sa'(y), s is the step inside it, and the p term applies with p as an extra X row.
- The independent census gives N_frag as the number of distinct fragment strings.

**Invariant (E0, exact).** On every block and class tested, these formulas equal the inventor's simulated
constructor counts:
- backward `cells`: x1 TRAIN 585/585, x1 HELD 580/580 block-class pairs;
- forward `fwd_events`: 351/351 and 348/348;
- distinct DEV 12 blocks x 2 classes; distinct HELD 118/118 (cells) and 177/177 (forward events).

The same holds for V, maximal pieces, words D, Lambda, prefix-trie nodes, single runs and psi-single pieces
(`out/cmp-indep-w1-train.txt`, `out/cmp-indep-inventor-x1-held.txt`). The lower bound
cells >= max(r, N_frag) holds on all 1,760 block-class pairs of the four splits (585 + 580 + 300 + 295), as do
N_frag <= Lambda + 64 and fragment intervals >= distinct fragments (0 violations).

What it means:
- The backward constructor's output **is** the run-length encoding of a row-indexed key. The forward constructor's
  output is the same for another key. No exact cell-processing constructor of either kind can emit fewer records.
- A constructor can only lower the price per record.
- The count can be computed in one row pass once u(y) is known per row. u(y) is a text-order quantity, so this is
  a census tool and a checker, not a constructor.

### 3.2 Which boundaries cause the events (first-cause decomposition)

Each boundary row y >= 1 is attributed to its first cause, in the order listed below. The totals are the verified
counts. The script asserts that the parts sum to them on every block and class (`scripts/agg_cause.py`,
`out/cause.txt`). Values are pooled per r:

| class | split | backward cells/r = L-run starts + fragment boundaries + arrival rank not +1 | forward events/r = psi-piece starts + step differs + owner rank not +1 + prefix differs |
|---|---|---|---|
| `,` | TRAIN | 3.500 = 1.000 + 1.240 + 1.260 | 1.838 = 1.000 + 0.571 + 0.236 + 0.031 |
| `,` | HELD | 3.609 = 1.000 + 1.240 + 1.369 | 1.947 = 1.000 + 0.627 + 0.286 + 0.034 |
| `:` | TRAIN | 2.446 = 1.000 + 0.760 + 0.686 | 2.299 = 1.000 + 0.784 + 0.461 + 0.054 |
| `:` | HELD | 2.473 = 1.000 + 0.852 + 0.621 | 2.348 = 1.000 + 0.809 + 0.486 + 0.053 |
| `,:` | TRAIN / HELD | 2.373 / 2.380 | 1.631 = 1 + 0.423 + 0.194 + 0.013 / 1.686 = 1 + 0.450 + 0.221 + 0.016 |
| `"` | TRAIN / HELD | 2.363 / 2.472 | 1.518 / 1.607 |
| `,:{}[]` | TRAIN / HELD | 2.354 / 2.365 | 1.534 / 1.580 |

Two other causes are zero. X-membership changes without an L change occur only at p, at most 2 a block, so they
pool to 0.000. The p adjacency term is also 0.000.

Readings for W2:
- **The forward constructor has almost no trie-branch work.** Prefix divergence, the trie-branching cause (two
  consecutive rows whose visits share step and origin order but whose shared prefix ends), is 0.031 r for `,`
  (0.013-0.054 over classes).
- **The forward count is r plus "depth" and "origin" discontinuities inside psi pieces.** The step differs on
  0.571 r. The owner X-rank breaks +1 on 0.236 r.
  - A level-synchronous (sorted-batch) constructor, W2 seed S1, processes the step-differs boundaries as level
    changes.
  - The owner breaks are the scatter it must perform.
  - So S1's per-cell price falls on about 0.8 r of in-piece splits plus r piece starts. It does not fall on a trie
    walk.
- **The HELD excess of forward events (+0.109 r for `,`) is all in-piece:** step +0.056, owner +0.050,
  prefix +0.003.
- **The HELD excess of backward cells (+0.109 r for `,`) is all arrival-rank discontinuity.** Fragment
  boundaries per r are identical, at 1.240.

## 4. interval-maps on HELD

Two kinds of output:
- The independent census on all of x1 HELD (116 blocks), distinct HELD (59) and distinct DEV (60):
  `out/indep-*.jsonl`, `scripts/agg_im.py`, `out/im-verify.txt`.
- The inventor scripts on all of x1 HELD (`ivm.py`, `spi_build.py` x 5, `fwd_build.py` x 3; `scripts/run_im_held.sh x1`) and on distinct HELD (`spi_build.py` `,` `:`, `fwd_build.py` x 3; `scripts/run_rest3.sh`).

The two agree on x1 HELD in every non-oracle field (`out/cmp-indep-inventor-x1-held.txt`). The oracle `N_frag`,
which ignores p, differs on 7/14/17/20/17 blocks, as it does on TRAIN.

### 4.1 Split facts

| split | blocks | n | Open m (m/n) | r (per block) | T' == T | literal-band law (I6) |
|---|---:|---:|---:|---:|---:|---:|
| x1 TRAIN | 117 | 105,298,817 | 13,042,101 (0.1239) | 7,632,909 (65,239) | 117/117 | 117/117 |
| x1 HELD | 116 | 104,398,845 | 13,525,480 (0.1296) | 7,508,693 (64,730) | 116/116 | 116/116 |
| distinct DEV | 60 | 53,996,782 | 12,148,478 (0.2250) | 7,056,633 (117,611) | 60/60 | 60/60 |
| distinct HELD | 59 | 53,097,879 | 11,868,961 (0.2235) | 6,955,287 (117,886) | 59/59 | 59/59 |

x1 TRAIN m + HELD m = 26,567,581, MODEL.md's x1 m exactly. On HELD, I6 holds in 129,080 = 129,080 literal bands
(1,112.8 a block).

### 4.2 x1 HELD against x1 TRAIN (forecast: same ratios within ±5%)

| quantity | class | TRAIN | HELD | rel | status |
|---|---|---:|---:|---:|---|
| I1 pieces/m | `,` | 0.0585 | 0.0562 | -3.8% | confirmed |
| I1 links KiB/blk | `,` | 118.6 | 119.1 | +0.4% | confirmed |
| I1 Lambda KiB/blk | `,` | 153.1 | 152.7 | -0.3% | confirmed |
| I1 V/m | `,` / `:` / `,:` / `"` / `,:{}[]` | 0.2723 / 0.3905 / 0.6628 / 1.2190 / 0.9730 | 0.2614 / 0.3741 / 0.6355 / 1.1584 / 0.9226 | -4.0 / -4.2 / -4.1 / -5.0 / **-5.2%** | confirmed except `,:{}[]` (just out) |
| I1 pieces/m | other 4 classes | 0.0634-0.0724 | 0.0605-0.0691 | -4.5 to -4.9% | confirmed |
| I2 cells/r | `,` | 3.500 | 3.609 | +3.1% | confirmed |
| I2 cells/r | `:` | 2.446 | 2.473 | +1.1% | confirmed |
| I2 cells/r | `,:` / `"` / `,:{}[]` | 2.373 / 2.363 / 2.354 | 2.380 / 2.472 / 2.365 | +0.3 / +4.6 / +0.4% | confirmed |
| I2 fragments per Lambda byte (band 0.70-0.85) | 5 classes | 0.695-0.848 | 0.705-0.845 | within ±1.4% | confirmed |
| I2 fragments/r | `,` / `:` | 2.038 / 1.561 | 2.040 / **1.658** | +0.1 / **+6.2%** | `:` out (not a named prediction) |
| I3 forward events/r | `,` | 1.838 | **1.947** | **+5.9%** | **out of band** |
| I3 forward events/r | `:` / `,:` | 2.299 / 1.631 | 2.348 / 1.686 | +2.2 / +3.4% | confirmed |
| I3 prefix-trie nodes/r | `,` / `:` / `,:` | 1.235 / 1.513 / 1.104 | 1.278 / 1.528 / 1.125 | +3.4 / +1.0 / +1.9% | confirmed |
| I4 single-run share | - | 0.9296 | 0.9293 | -0.03% | confirmed |
| I4 single psi-piece share | - | 0.9075 | 0.9067 | -0.1% | confirmed |
| I4 non-jumped forward/r (inventor) | `,` | 0.601 | **0.635** | **+5.6%** | **out of band** |
| I4 non-jumped backward/r (inventor) | `:` | 0.575 | 0.595 | +3.5% | confirmed |
| I4 non-jumped backward/r | `,` / `,:` / `"` / `,:{}[]` | 0.944 / 0.556 / 0.546 / 0.560 | 0.992 / 0.572 / **0.581** / 0.578 | +5.1 / +2.9 / +6.5 / +3.2% | `,` and `"` just out (not named) |
| I4 non-jumped forward/r | `:` / `,:` | 0.838 / 0.530 | 0.858 / 0.553 | +2.4 / +4.4% | confirmed |
| I5 NfragR/thin, minimum over separator classes | 14 classes | 0.942 | 0.958 | | confirmed (>= 0.942) |
| I5 thin-X Lambda KiB/blk | 5 thin classes | 793-856 | 761-853 | | confirmed in kind (nearly the whole text) |
| exactness, backward / forward (inventor) | 5 / 3 classes | 585/585 + 351/351 | **580/580 + 348/348** | | confirmed |

All the misses lie on the high side of r-normalised constructor counts. They make SPI more expensive, so they
cannot rescue a STOP. Open's own control ratio moves by as much (p_self/m 0.5552 -> 0.5258, -5.3%). HELD is a
genuinely different block mix: m/n 0.1296 against 0.1239.

**Per-block minima (TRAIN facts, not frozen forecasts).** The minima fall on HELD, all at one block: id 145,
r/n 0.200, the densest x1 block. TRAIN's maximum r/n is 0.151.

| minimum | TRAIN | HELD |
|---|---:|---:|
| origin-tracked cells/r, `,` | 2.640 | 1.966 |
| non-jumped backward/r, `,` | 0.654 | 0.447 |
| forward events/r, `,` | 1.446 | 1.229 |
| non-jumped forward/r, `,:` | 0.376 | 0.223 |
| oracle fragment-interval cells/r, 14 classes | 1.329 | 1.238 |

W1's "no class goes below 1.3 r" is therefore false out of sample, at 1.238 on block 145. It was not load-bearing:
the binding statement is the pooled count and the lower bound cells >= max(r, N_frag), which holds on every
block-class pair. Witness: `out/minima-x1-held.txt`, `out/ivm-x1-held.agg.txt`.

### 4.3 Why I3 misses on x1 HELD: file-position drift, cancelled by m-scaling

`scripts/mix.py` and `out/mix.txt` test whether a TRAIN fit explains the miss:
- **Fit.** Forward events/n = a(r/n) + b(r/n)^2 + c, fitted on TRAIN and evaluated on HELD's own r/n.
- **Prediction.** 1.8433 r for `,`. The measured 1.9466 is +5.6% over it.
- **Excluding block 145** (the one HELD block outside TRAIN's r/n range) gives 1.9643 (+6.9%).
- So it is not block mix by density.

`out/drift.txt` reads the 233 x1 blocks in file order:

| ords | 0-22 | 23-45 | 46-68 | 69-92 | 93-115 | 116-138 | 139-162 | 163-185 | 186-208 | 209-232 |
|---|---|---|---|---|---|---|---|---|---|---|
| forward events/r `,` | 1.893 | 1.840 | 1.884 | 1.781 | 1.811 | 1.895 | 1.803 | 2.058 | 1.988 | 2.033 |
| r/n | 0.063 | 0.088 | 0.066 | 0.075 | 0.072 | 0.058 | 0.092 | 0.059 | 0.074 | 0.075 |

corr(ord, forward events/r) = 0.41, corr(ord, m/n) = 0.10. The second half of the dump has content with longer
in-piece step and owner discontinuities (s3.2). TRAIN and HELD are contiguous halves, so content drift appears as
a held-out shift.

**Normalisation.** No single denominator is stable for every count (`out/norm.txt`):

| count | per r | per m | per n |
|---|---:|---:|---:|
| `,` forward events | +5.9% | +0.5% | +5.1% |
| `,` cells | +3.1% | -2.2% | +2.3% |
| `:` fragments | +6.2% | +0.7% | +5.3% |
| `,` Lambda | +0.5% | -4.6% | -0.3% |

The bodies are priced on x1 totals scaled by m. On the exact 233-block totals (s4.6) the forward-event count is
within 0.2% of W1's TRAIN-scaled figure. **The miss is real as a ratio and immaterial to every price.**

### 4.4 distinct HELD

The reference is W1's own DEV statement ("Distinct regime (DEV sample, 12 blocks)", `out/dev-distinct.txt`) and my
full 60-block DEV census:

| quantity | class | W1 DEV-12 | DEV-60 (indep) | HELD-59 (indep) | rel vs DEV-60 |
|---|---|---:|---:|---:|---:|
| V/m | `,` | 0.1528 | 0.1523 | 0.1539 | +1.1% |
| pieces/m | `,` | 0.0662 | 0.0669 | 0.0669 | +0.1% |
| links KiB/blk | `,` | - | 120.4 | 120.9 | +0.4% |
| Lambda KiB/blk | `,` | 270.9 | 277.9 | 277.5 | -0.1% |
| cells/r | `,` | 3.374 | 3.380 | 3.357 | -0.7% |
| forward events/r | `,` | - | 2.188 | 2.173 | -0.7% |
| fragments per Lambda byte | `,` / `:` | - | 0.792 / 0.687 | 0.793 / 0.688 | +0.1% |
| V/m | `:` | 0.2173 | 0.2172 | 0.2192 | +0.9% |
| cells/r | `:` | 2.268 | 2.285 | 2.272 | -0.6% |
| Lambda KiB/blk | `:` | 258.3 | 267.3 | 265.4 | -0.7% |
| single-run share | - | 0.9326 | 0.9323 | 0.9325 | +0.0% |
| I6 exact | - | - | 60/60 | 59/59 | |

Every pooled ratio is within ±1.1% of DEV, on all five classes (`out/im-verify.txt`, section "distinct-held vs
distinct-dev"). Only the per-block minima move, by +4% to +7.5%, all upward. Against x1 TRAIN the distinct ratios
are out of band by regime, as W1 recorded for DEV:
- V/m -44%;
- Lambda +59% to +86%;
- pieces/m +12% to +26%;
- forward events/r +8% to +18%.

All are adverse to SPI. `:` fragments per Lambda byte sits 0.012 under the nominal 0.70 floor on DEV and HELD
alike. On x1 TRAIN it is 0.695, so the band was TRAIN's range rounded.

The inventor scripts on all 59 distinct HELD blocks (`out/distinct-inventor.txt`, `out/minima-distinct-held.txt`):
- **Exactness.** `spi_build.py` `,` and `:` 59/59 each; `fwd_build.py` `,` `:` `,:` 59/59 each. That is
  295/295.
- **Agreement with the independent census.** Cells equal it on 118/118 block-class pairs and forward events on
  177/177. So the row-local invariant (s3) also holds on distinct HELD.
- **Non-jumped backward/r.** `,` 1.016 and `:` 0.600, against W1 DEV-12 1.027 and 0.603 (-1.1%, -0.5%):
  confirmed.
- **Non-jumped forward/r.** `,` 0.815, `:` 1.008, `,:` 0.692. W1 ran no forward constructor on DEV, so these
  have no distinct reference. Against x1 TRAIN they are +36%, +20% and +31%, the regime again and adverse to SPI.

### 4.5 Verdicts re-priced (W1 `pricing.py` executed with substituted counts)

`scripts/price_spi_split.py` executes W1's `pricing.py` text with only its three input tables replaced:
`out/price-spi-x1-held.txt` and `out/price-spi-x1-all.txt`. HELD is scaled by m (x 1.9643). The x1-all run uses all
233 blocks and no scaling.

| body | W1 TRAIN (frozen) | x1 HELD | x1 all 233 blocks (exact) | verdict |
|---|---|---|---|---|
| B1 SPI(`,`) forward | -98.94 [-321.39, -34.99] | -94.82 [-315.30, -32.00] | -96.84 [-318.29, -33.47] | STOP stands |
| B2 SPI(`,`) forward fast-forward | -63.63 [-267.68, +5.88] | -58.03 [-257.37, +9.56] | -60.78 [-262.44, +7.75] | STOP stands |
| best of 5 classes x 4 variants | B2-fwd `,` | B2-fwd `,` -58.03; next B2-bwd `:` -61.30 | B2-fwd `,` -60.78 | STOP stands |
| consumer (central) | 31.50 | 30.19 | 30.83 | |
| free-constructor ceiling 127.12 - consumer - fixed | 61.4 | 63.7 | 62.6 | composition target only |

Even the most favourable hi end stays below the bar: B2 at +9.56 on HELD-scaled counts, +7.75 exact. The fixed
term (index, sort, seal) is 8.6 + 3.5 x raw pieces + 13.0 x pieces. On exact x1 it is 33.72, and the consumer is
30.83. S1's pass condition is therefore 127.12 - 30.83 - 9.80 - 33.72 = **52.77 ms x1 for 28.648 M forward
events, 1.84 ns an event all-in** (W1: 51.6 for 28.58 M, 1.81).

### 4.6 Exact x1 totals for W2 (all 233 Open blocks; `scripts/x1_all.py`, `out/x1-all.txt`)

| class | V | pieces | backward cells | forward events | trie nodes | Lambda bytes | N_frag |
|---|---:|---:|---:|---:|---:|---:|---:|
| `,` | 7.087 M (-2.0%) | 1.523 M (-2.0%) | 53.816 M (-1.1%) | **28.648 M (+0.2%)** | 19.024 M | 36.471 M | 30.875 M |
| `:` | 10.153 M | 1.646 M | 37.238 M | 35.181 M (-1.6%) | 23.025 M | 34.793 M | 24.364 M |
| `,:` | 17.240 M | 1.807 M | 35.987 M | 25.110 M (-1.0%) | 16.875 M | 25.994 M | 21.446 M |
| `"` | 31.567 M | 1.863 M | 36.598 M | 23.652 M | 16.291 M | 24.380 M | 20.585 M |
| `,:{}[]` | 25.169 M | 1.878 M | 35.726 M | 23.567 M | 16.582 M | 25.231 M | 20.957 M |

Percentages are against W1's TRAIN-scaled x1 figures (x 2.0371 by m). For reference, r over x1 is 15.142 M,
-2.6% against TRAIN-scaled.

## 5. alternate-factorizations on HELD

The inventor's `phase_cross.py` and `band_edges.py` ran on all of x1 HELD and distinct HELD (`scripts/run_af.sh`).
Pooling and W1's `price.py` executed with substituted input names are in `scripts/agg_af.py`, output in
`out/af-verify.txt`.

| quantity | frozen band | x1 TRAIN (W1) | x1 HELD | distinct DEV (W1) | distinct HELD | status |
|---|---|---:|---:|---:|---:|---|
| 32 KiB crossing floor | x1 [0.78, 0.86]; distinct [0.86, 0.92] | 0.8231 | **0.8278** | 0.8922 | **0.8916** | confirmed both |
| 16 B-cap contraction (of m) | x1 [0.06, 0.10]; distinct [0.04, 0.07] | 0.0834 | **0.0929** | 0.0515 | **0.0490** | confirmed both |
| rows per contraction event | x1 [3.0, 3.7] | 3.366 | **3.541** | 2.293 | 2.234 | confirmed |
| 256 KiB floor (closure row: 0.345) | - | 0.3446 | 0.3591 | 0.5474 | 0.5483 | consistent |
| band splits per event (closure row: 0.98) | - | 0.978 | 0.980 | 0.989 | 0.989 | consistent |
| min per-block 32 KiB floor | - | 0.7270 | 0.7700 | 0.8446 | 0.8302 | |

Re-priced (x1 ms):

| body | W1 frozen | x1 HELD (scaled) | x1 all 233 (exact) | free ceiling HELD / all |
|---|---|---|---|---|
| B1-L1, 32 KiB slices | -35.0 [-118.6, -4.1] | -35.3 [-119.3, -4.2] | -35.2 [-119.0, -4.2] | 11.4 (18.6) / 11.4 (18.6) |
| B1-L2, 256 KiB | -17.1 [-57.6, +0.9] | -17.8 [-59.8, +0.5] | -17.4 [-58.7, +0.7] | 4.0 (11.4) |
| B2 band splice, cap 16 | -6.1 [-17.2, -0.2] | -5.9 [-17.5, +0.3] | -6.0 [-17.3, +0.0] | 6.6 (7.6) / 6.2 (7.2) |
| B2 cap 64 | -10.4 | -10.4 [-30.9, +0.3] | -10.4 [-30.3, -0.0] | 11.9 (14.1) / 11.3 (13.4) |
| B2 cap 256 | -21.8 | -21.9 [-59.5, -2.6] | -21.9 [-58.4, -3.1] | 21.7 (25.1) / 20.7 (24.0) |

All STOPs stand. The largest optimistic free ceiling is 25.1 on HELD-scaled counts and 24.0 exact. Both are below
the 25%-of-gap destination test (27.2-32.5 ms x1), as W1's 22.8 was.

## 6. text-order-reconstruction on HELD

`tor-census` is a copy of the W1 crate with an identical `main.rs` (sha256 `b7ca077b2abdea5f320b...`), built with
its own target. `twin_check.py` is a copy with only the train-only assert lifted. Both ran on all 116 x1 HELD
blocks, in chunks of 29 blocks under 15 minutes each (`scripts/run_tor.sh`, `scripts/run_twin_held.sh`). W1's
`agg.py` and `twin_agg.py` ran unchanged (`scripts/agg_tor.py`; `out/tor-agg-x1-held.txt`,
`out/twin-agg-x1-held.txt`).

| quantity | TRAIN | frozen HELD band | x1 HELD | x1 all 233 | status |
|---|---:|---|---:|---:|---|
| recurrence failures | 0 (208,913,377 steps) | 0 | 0 (207,144,824 steps; 8,967,524 by rank check only) | 0 (416,058,201) | confirmed |
| byte-level OOL per copy, runs radius 32 | 2.26 | 2.0-2.6 | 2.23 | 2.24 | confirmed |
| visit resume break-free share | 0.00013 | <= 0.001 | 0.00013 | 0.00013 | confirmed |
| resume out of line, minimum over the six geometries | 0.9708 | >= 0.95 | 0.9685 | 0.9696 | confirmed |
| BEST_STRICT skipped/m, theta 8 | 0.3020 | 0.27-0.33 | **0.3360** | 0.3193 | **HELD out of band (+0.006)**; all-233 inside |
| BEST_STRICT skipped/m, theta 1 | 0.4446 | 0.41-0.48 | 0.4740 | 0.4596 | confirmed |
| decisive test, minimum over geometries (visit / byte) | 18.44 / 20.28 | > 14.1 | 18.36 / 20.23 | 18.40 / 20.26 | confirmed |

The miss is favourable to the TBC family (more co-travel coverage). So I re-priced the bodies:
`scripts/price_tbc_split.py` executes W1's `price.py` with only its count constants replaced by the split's own;
the source-distance shares DIST stay the 12-block TRAIN census, unchanged. Outputs are
`out/price-tor-x1-held.txt` and `out/price-tor-x1-all.txt`.

| body / statement | W1 frozen | x1 HELD (scaled) | x1 all 233 | verdict |
|---|---|---|---|---|
| RLR | -64.2 [-122.2, -28.8] | -64.5 [-122.5, -29.0] | -64.3 [-122.3, -28.8] | stop stands |
| TBC-8 | -0.32 [-16.84, +8.71] | +0.48 [-16.94, +9.96] | +0.09 [-16.89, +9.35] | sub-bar stands |
| TBC-4 | -4.39 | -3.72 | -4.05 | |
| TBC-8 with tracking free (tau = 0) | 5.61 ("below near-bar even at tau = 0") | **6.18** | **5.897** | statement fails on HELD alone; holds on exact x1 by 0.003 |
| break-even tau for the bar | negative | -0.191 ns | -0.202 ns | bar unreachable even with free tracking |
| family free ceiling (theta 1, f_real 1, all forward, 2.6 ns) | 30.7 = 23.6-28.2% of the gap | 32.7 = 25.2-30.1% | 31.7 = 24.4-29.2% | straddles the 25% destination test, as before |

The CLOSURES row's "below near-bar even at tau = 0 (5.61)" should read "5.90 on exact x1 (6.18 on the HELD half):
at the near-bar edge with free tracking". The closure itself is unchanged: break-even tau is negative, so the bar
cannot be reached even with zero tracking cost at central prices. Seed S4 (multi-offset events) keeps its
starting point.

## 7. short-context Body A on HELD

The inventor's `replay_census.py` is copied with a split argument and Pool(1) (`scripts/replay_census_held.py`),
run on all of x1 HELD and distinct HELD. The frozen rule and W1's `price.net` are applied unchanged
(`scripts/eval_bodyA.py`; `out/bodyA-verify.txt`). The rule: L = 24 if 0.10 <= r/900,000 < 0.14, else 16. A block
over Open's cap at L24 re-runs the front at L16, and that re-run is charged.

| split | central [lo, hi] x1(-eq) ms | picks | refusals | min L24 cap headroom |
|---|---|---|---:|---:|
| x1 TRAIN (W1, reproduced) | +0.52 [-0.05, +0.82] | {16: 106, 24: 11} | 0 | 3.4% |
| **x1 HELD** | **+0.61 [-0.23, +1.04]** | {16: 102, 24: 14} | 0 | 1.79% |
| distinct DEV (W1, reproduced) | +5.49 [-0.78, +8.83] | {24: 38, 16: 22} | 0 | 0.59% |
| **distinct HELD** | **+1.18 [-4.66, +4.30]** | {24: 40, 16: 19} | **3** | **-2.36%** |

Decomposition on distinct HELD:
- The accepted L24 blocks are worth +5.16, against +5.49 on DEV.
- The three refusals cost -3.98, at 1.33 each, which is W1's "about 1.3 x1-eq ms" a refusal:
  - id 75: m24 243,674 against cap 242,983, r/max_len 0.1352;
  - id 375: m24 247,779 against 243,000, r/max_len 0.1392;
  - id 2075: m24 248,727 against 243,000, r/max_len 0.1300.

The verdict (sub-bar, composition element) stands on both splits. The distinct central is 79% lower than frozen.
The value is not robust to the cap. The rule needs a cap-safe pre-front predicate, or the charged refusal stays part
of the price.

## 8. front-fused-construction on HELD

`cfinal.py` and `thinq.py` were copied with a split argument and Pool(1), and run on all of x1 HELD (output files
`out/cfinal-x1-held.jsonl`, `out/thinq-x1-held.jsonl`). The script's summary line says "train blocks"; that is
hard-coded wording.

| quantity | TRAIN (W1) | x1 HELD | status |
|---|---:|---:|---|
| I1 lit_dec at q = 0.9 (C-blindness) | 0.00024 | 0.00021 | confirmed |
| I1 lit_dec at q = 0.99 / any_dec at q = 0.99 | 0.02393 / 0.03427 | 0.02736 / 0.03951 | consistent |
| I1 lit_dec_freeC at q = 0.9 (C granted) | 0.9814 | 0.9771 | consistent |
| median bucket-boundary finality row / n | 0.999998 | 0.999997 | confirmed |
| I3 ThinQ d8 B/row (wiring-row reopen needs <= 1.1) | 1.0825 | 1.0864 | confirmed (still under 1.1; the reopen also needs emission <= 1.3 ms and decode <= 1 ns a band) |
| d8 escapes of entries | 0.0206 | 0.0216 | consistent |
| u16 chunk span B/row | 3.130 | 3.085 | consistent |

The STOP stands. HELD also confirms the I1 corollary: 2.7% of literal links can be decided before 99% of the stream.

## 9. compressed-permutations-residency on HELD

`qc_census.py` was copied with only the TRAIN-only assert lifted. `ws_ledger.py` ran unchanged on its HELD
output (`out/qc_held.tsv`, `out/ws_ledger_held.tsv`).

| quantity | TRAIN (W1, frozen s2-s3) | x1 HELD | status |
|---|---:|---:|---|
| composition identity S(x) == Q16[addr + (x - dst)] or epoch << 16, asserted every row | 117/117 | **116/116** | confirmed |
| directory W + DB KiB/blk | 27.2 + 30.1 = 57.3 | 28.5 + 32.4 = 60.9 | +6% (HELD m/n is higher) |
| Open WS alloc KiB (blocks < 2 MiB) | 1,432.7 (6/117) | 1,487.6 (0/116) | |
| A: links -> W + DB | 1,235.7 (43/117) | 1,280.3 (31/116) | stop stands |
| B: A + tape over dead arena | 1,055.1 (101/117) | 1,093.0 (92/116) | stop stands (dies with A) |
| C: QueueTape | 1,166.2 (**88/117**) | 1,211.1 (**74/116**) | fewer blocks fit |
| C traffic credit, over A2 / over 0.5.38 | 81.5 MB x4, -0.194 / -0.336 B/B | 78.7 MB x4, -0.188 / -0.324 B/B | sub-bar stands (net about +0.2 ms) |

## 10. Verdict changes

No W1 verdict changes:
- B1/B2 SPI and both alternate-factorization bodies stay STOP. So do RLR, front-fused and compressed-permutations
  A/B.
- TBC-8, Body A and QueueTape stay sub-bar.

Four statements in W1 or CLOSURES.md should be amended. The principal owns those files, so the wording is given
here:
1. SPI closure row:
   - "forward 1.838 r = 28.58 M x1" -> "forward 28.65 M x1 exact over 233 blocks (1.838 r TRAIN, 1.947 r HELD;
     1.077 m)".
   - Add "constructor event counts are row-local boundary counts (exact), cells >= max(r, N_frag) an identity
     of that key".
   - Free-constructor ceiling 61.4 -> 62.6.
2. TBC closure row: "below near-bar even at tau = 0 (5.61)" -> "tau = 0 gives 5.90 exact x1 (6.18 HELD half), at
   the near-bar edge; break-even tau negative".
3. interval-maps I2 text: "no class goes below 1.3 r" (per-block) -> false out of sample (1.238, x1 block 145).
   It is not load-bearing.
4. short-context s5: "cap refusals: none on TRAIN or DEV" -> "3 of 40 L24 picks on distinct HELD (central
   +5.49 -> +1.18)".

## 11. FROZEN checker record (no bodies; written after every HELD run above; not edited after this line)

This angle prices no body, so there is no s7 forecast row. The record below is frozen: each W1 held-out prediction
with its measured value. Status is "confirmed" inside the frozen band, or "out" with the value. The comparison for
distinct HELD is W1's DEV statement or the DEV-60 census, because W1 recorded the distinct regime as different
from x1.

| # | angle | prediction | measured | status |
|---|---|---|---|---|
| P1 | interval-maps, x1 | I1 pieces/m `,` 0.0585 ±5% | 0.0562 | confirmed |
| P2 | | I1 links 119 KiB/blk `,` | 119.1 | confirmed |
| P3 | | I2 cells/r `,` 3.500 ±5% | 3.609 | confirmed |
| P4 | | I2 cells/r `:` 2.446 ±5% | 2.473 | confirmed |
| P5 | | I2 fragments per Lambda byte 0.70-0.85 | 0.705-0.845 | confirmed |
| P6 | | I3 forward events/r `,` 1.838 ±5% | 1.947 (+5.9%) | **out** |
| P7 | | I4 single-run share 0.9296 ±5% | 0.9293 | confirmed |
| P8 | | I4 non-jumped forward/r `,` 0.601 ±5% | 0.635 (+5.6%) | **out** |
| P9 | | I4 non-jumped backward/r `:` 0.575 ±5% | 0.595 | confirmed |
| P10 | | I6 literal-band law exact | 116/116 | confirmed |
| P11 | | exactness (spell T) | 580/580 + 348/348 | confirmed |
| P12 | | same verdicts (B1, B2 STOP) | -94.8 / -58.0 HELD; -96.8 / -60.8 exact x1 | confirmed |
| P13 | interval-maps, distinct | pieces/m `,` (DEV 0.0662-0.0669) | 0.0669 | confirmed |
| P14 | | links KiB/blk `,` (DEV 120.4) | 120.9 | confirmed |
| P15 | | cells/r `,` (DEV 3.374-3.380) | 3.357 | confirmed |
| P16 | | cells/r `:` (DEV 2.268-2.285) | 2.272 | confirmed |
| P17 | | fragments per Lambda byte (DEV 0.687-0.816) | 0.688-0.819 | confirmed |
| P18 | | forward events/r `,` (DEV-60 2.188) | 2.173 | confirmed |
| P19 | | single-run share (DEV 0.9326) | 0.9325 | confirmed |
| P20 | | non-jumped backward/r `,` / `:` (DEV-12 1.027 / 0.603) | 1.016 / 0.600 | confirmed |
| P21 | | I6 exact | 59/59 | confirmed |
| P22 | | exactness | 295/295 | confirmed |
| P23 | alternate-factorizations | x1 32 KiB floor [0.78, 0.86] | 0.8278 | confirmed |
| P24 | | x1 16 B-cap contraction [0.06, 0.10] | 0.0929 | confirmed |
| P25 | | x1 rows/event [3.0, 3.7] | 3.541 | confirmed |
| P26 | | distinct floor [0.86, 0.92] | 0.8916 | confirmed |
| P27 | | distinct contraction [0.04, 0.07] | 0.0490 | confirmed |
| P28 | | STOPs (free ceilings < bar, < 25% of gap) | max free 21.7 (25.1) HELD, 20.7 (24.0) exact | confirmed |
| P29 | text-order | recurrence failures 0 | 0 | confirmed |
| P30 | | byte OOL/copy runs-radius-32 2.0-2.6 | 2.23 | confirmed |
| P31 | | visit resume break-free share <= 0.001 | 0.00013 | confirmed |
| P32 | | resume out of line, every geometry, >= 0.95 | 0.9685 | confirmed |
| P33 | | BEST_STRICT skip/m theta 8 0.27-0.33 | 0.336 | **out** |
| P34 | | BEST_STRICT skip/m theta 1 0.41-0.48 | 0.474 | confirmed |
| P35 | | decisive test min > 14.1 | 18.36 / 20.23 | confirmed |
| P36 | | RLR stop; TBC-8 sub-bar | -64.5; +0.48 HELD (+0.09 exact) | confirmed |
| P37 | short-context | Body A x1 sub-bar, +0.52 [-0.05, +0.82], no refusals | +0.61 [-0.23, +1.04], 0 refusals | confirmed |
| P38 | | Body A distinct +5.49 [-0.78, +8.83], no refusals | +1.18 [-4.66, +4.30], 3 refusals | **out** (central; verdict sub-bar unchanged) |
| P39 | front-fused | I1 lit_dec(q 0.9) 0.00024 (C-blind) | 0.00021 | confirmed |
| P40 | | I3 d8 1.0825 B/row (<= 1.1) | 1.0864 | confirmed |
| P41 | | family STOP | holds | confirmed |
| P42 | compressed-permutations | composition identity exact | 116/116 | confirmed |
| P43 | | A, B stop; C sub-bar, -0.34 B/B | -0.324 B/B; 74/116 fit (TRAIN 88/117) | confirmed |

**Unframed TRAIN statements tested out of sample.** These were not forecasts. They miss on HELD, and none changes a
verdict:
- I1 V/m `,:{}[]` -5.2%.
- I2 fragments/r `:` +6.2%.
- Non-jumped backward/r `,` and `"`: +5.1% and +6.5%.
- Forward events/r `"`: +5.9%.
- Per-block minima, all at block 145 (s4.2); "no class goes below 1.3 r" is false at 1.238.
- TBC "below near-bar even at tau = 0": 6.18 on the HELD half, 5.897 exact.
- QueueTape fit: 74/116 against 88/117.

**For W2 (frozen):**
- Price SPI work on the exact x1 totals of s4.6: forward events `,` 28.648 M, backward cells 53.816 M,
  V 7.087 M, pieces 1.523 M, r 15.142 M.
- The S1 budget is 1.84 ns a forward event all-in.
- Use the s3.2 decomposition when designing a level-synchronous constructor.

## 12. Counterevidence, caveats, unknowns

- **Contiguous split.** x1 TRAIN and HELD are contiguous halves of one file, and the file drifts (s4.3).
  - A ±5% band on r-normalised ratios was too tight for forward events.
  - A future frozen forecast on x1 should be stated per exact x1 total, or per m. Better still, use the
    233-block census, now available for these quantities. The x4 destination decodes exactly these 233 blocks
    four times, so the all-233 census is the destination's own population, not a sample.
- **Distinct reference.** For distinct HELD I compared against DEV. W1's frozen text says only "same ratios". Read
  literally against x1 TRAIN, every distinct ratio is out by regime: V/m -44%, Lambda +59% to +86%. That reading
  contradicts W1's own DEV note, so I used DEV. Either reading leaves the STOPs unchanged, because the distinct
  shifts are all adverse to SPI.
- **What the independent census does not cover.** It does not re-derive jumped or non-jumped counts, pricing
  formulas or the text-order, short-context, front-fused and compressed-permutations quantities. For those I
  re-ran the inventor code: scripts with only the split guard lifted, and tor-census from identical source.
  A shared bug in those scripts would not be caught. The TRAIN reproductions show only that they are
  deterministic and unchanged.
- **Prices re-executed, not re-derived.** I substituted counts into W1's pricing scripts. Any error in a W1 price
  constant carries through unchanged. Checking prices was not this angle's task.
- **Text-order DIST shares** (source distance classes, 12 TRAIN blocks) were not re-censused on HELD. TBC's
  emit-source term uses them.
- **Short-context replay** prices through W1's `price.net`. The refusal charge is W1's (`FRONT_BLOCK_NS` x r/R
  mean).

## 13. Next questions

1. **S1 constructor shape (decides SPI's only destination-scale consumer).** Can a level-synchronous forward
   constructor process the 1.0 r piece starts as a sequential pass and the 0.57 r step and 0.24 r owner
   discontinuities as one bucketed scatter per level? Then the 1.84 ns an event all-in budget would hold at
   radix-scatter prices of 2.85-4.1 ns only for the scatter share. The s3.2 decomposition makes this checkable:
   price 1.0 r sequential + 0.81 r scattered + 0.03 r trie, against 52.77 ms.
2. **The block-145 regime.** What fraction of x1 blocks have r/n >= 0.15? On HELD one block has r/n 0.200 and SPI
   counts per r 30-45% below the pooled values. Does a per-block SPI/Open choice change any ceiling? With the
   pooled STOP margins (-58 to -97 ms) it cannot reach the bar. The question is only whether dense blocks are a
   different family.
3. **Cap-safe Body A.** Is there a pre-front predicate that bounds m24 from quantities known before the front
   (literals, max_len, the L16 strip bound), so that the 3 distinct HELD refusals become L16 picks at zero charge?
   Refusals at 0.3-2.3% over the cap suggest a 2.5% margin. W1's headroom tables give the cost of that margin.
4. **Contiguous-split robustness.** Every W1 forecast was frozen on the first half of x1. A rerun of the W1
   rankings on the exact 233-block census would replace scaled TRAIN counts in every W2 ledger. For the SPI
   family the change is at most 2.6% (r) and 0.2% (forward events).

## 14. Witness commands and file index

All commands run from `waves/W2/w1-held-verify/`, with at most 2 processes and every single run under about
15 minutes. Data comes from `UC_DATA`, default `/tmp/claude-0/s/999598212557/scratchpad/uc/data`.

TRAIN reproduction (before HELD):
- `sh scripts/repro_im_train.sh`
- `python3 scripts/cmp_indep_w1.py out/indep-x1-train.jsonl` (with W1's `out/` files)
- `sh scripts/run_af.sh` (TRAIN-13 part first)
- `sh scripts/run_tor.sh` (TRAIN-13 and twin 0/60/116 first)
- `python3 scripts/eval_bodyA.py x1-train-repro <W1 replay>`
- `python3 scripts/cfinal_split.py 8 0`, `python3 scripts/thinq_split.py 8 0`
- `QC_PROCS=1 python3 -B scripts/qc_census_held.py repro/qc-train13.tsv 0 10 ... 116`

Independent census:
- Build: `cd indep && CARGO_TARGET_DIR=$PWD/target cargo build --release`.
- `./indep/target/release/w1-held-indep $UC_DATA x1 <ids>`, about 1.2 s a block.
- `sh scripts/run_indep_held.sh` produces `out/indep-{x1-train,x1-held,distinct-dev,distinct-held}.jsonl`.
- The cause-counter build produces `out/cause-x1-{train,held}.jsonl`, summarised by `python3 scripts/agg_cause.py`.

HELD runs:
- `sh scripts/run_im_held.sh x1`.
- `sh scripts/run_rest3.sh`: distinct inventor scripts, resumable in chunks of 15 blocks; `run_im_held.sh distinct`
  computes the same in single runs.
- `sh scripts/run_rest4.sh`: Body A replays, cfinal, thinq.
- `sh scripts/run_twin_held.sh`.
- `QC_PROCS=1 python3 -B scripts/qc_census_held.py out/qc_held.tsv <HELD ids>`, then W1's `ws_ledger.py` on it.

Aggregation and pricing:
- `python3 scripts/agg_im.py` produces `out/im-verify.txt` and `.json`.
- `python3 scripts/price_spi_split.py x1-held out/spi-x1-held out/fwd-x1-held`.
- `python3 scripts/price_spi_split.py x1-all <W1>/spi-x1-train,out/spi-x1-held <W1>/fwd-x1-train,out/fwd-x1-held`.
- `python3 scripts/agg_af.py`.
- `python3 scripts/agg_tor.py out/tor-x1-held.jsonl out/twin-x1-held.jsonl x1-held`.
- `python3 scripts/price_tbc_split.py x1-held out/tor-agg-x1-held.txt out/twin-agg-x1-held.txt`, and the same for
  x1-all, using the concatenated TRAIN + HELD jsonl, which is deleted after use.
- `python3 scripts/eval_bodyA.py {x1,distinct}-held out/replay-*-held.jsonl ...`.
- `python3 scripts/{x1_all,mix,regime,minima,agg_cause}.py`.

Key outputs:

| file | contents |
|---|---|
| `out/im-verify.txt` | all I-ratio comparisons |
| `out/cmp-indep-*.txt` | independent census vs inventor |
| `out/cause.txt` | s3.2 |
| `out/x1-all.txt` | s4.6 |
| `out/price-spi-*.txt` | s4.5 |
| `out/af-verify.txt` | s5 |
| `out/tor-agg-*.txt`, `out/twin-agg-*.txt`, `out/price-tor-*.txt` | s6 |
| `out/bodyA-verify.txt` | s7 |
| `out/cfinal-x1-held.jsonl`, `out/thinq-x1-held.jsonl` | s8 |
| `out/qc_held.tsv`, `out/ws_ledger_held.tsv` | s9 |
| `out/drift.txt`, `out/mix.txt`, `out/norm.txt`, `out/regime.txt`, `out/minima-*.txt` | s4.2-s4.3 |
