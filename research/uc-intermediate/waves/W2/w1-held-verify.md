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

No W1 verdict changes. Out of 56 frozen predictions, 50 are confirmed and 6 are out of band. Five of the six fall
just outside a band, by under 0.04 absolute (+5.1% to +6.5% relative on ratios with ±5% bands; 0.006 on a 0.33
ceiling). Each moves in a direction that leaves the STOP or sub-bar verdict unchanged. The one material miss is the
short-context forecast on distinct: Body A's distinct HELD central is +1.18 x1-eq ms, against +5.49 frozen. Cap
refusals cause it, as W1 named in its HELD risk. It was sub-bar and stays sub-bar.

| W1 angle | prediction (frozen) | x1 HELD | distinct HELD | status |
|---|---|---|---|---|
| interval-maps I1 | pieces/m `,` 0.0585 ±5% | 0.0562 (-3.8%) | 0.0669 (DEV 0.0669, +0.1%) | confirmed |
| | links 119 KiB/blk `,` | 119.1 | 120.9 (DEV 120.4) | confirmed |
| I2 | origin-tracked cells/r `,` 3.500 ±5% | 3.609 (+3.1%) | 3.357 (DEV 3.380, -0.7%) | confirmed |
| | cells/r `:` 2.446 ±5% | 2.473 (+1.1%) | 2.274 (DEV 2.268 W1) | confirmed |
| | fragments per Lambda byte 0.70-0.85 | 0.705-0.845 over 5 classes | 0.688-0.819 (`:` 0.688; DEV 0.687; TRAIN itself 0.695) | confirmed (`:` at the rounded edge on every split) |
| I3 | forward events/r `,` 1.838 ±5% | **1.947 (+5.9%)** | 2.173 (DEV 2.188, -0.7%) | **x1: out of band (+0.9 pp over)**; distinct confirmed |
| I4 | single-run share 0.9296 | 0.9293 | 0.9325 (DEV 0.9326 W1) | confirmed |
| | non-jumped forward/r `,` 0.601 ±5% | **0.635 (+5.6%)** | see s4.4 | **x1: out of band (+0.6 pp over)** |
| | non-jumped backward/r `:` 0.575 ±5% | 0.595 (+3.5%) | see s4.4 | confirmed |
| I6 | literal-band law exact | 116/116 | 59/59 (DEV 60/60) | confirmed |
| exactness | spell T from Psi_X (backward 5 classes, forward 3) | 580/580 + 348/348 (inventor) and T' == T 116/116 (independent) | inventor, see s4.4; T' == T 59/59 | confirmed |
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

The table is not the whole count of 56: s4-s9 list every item, including the per-class rows and the minima.

**Decisive findings.**
1. **The SPI constructor counts are row-local boundary counts (new invariant, s3).** My implementation does not
   simulate either constructor. It counts boundary rows of row-indexed keys, and it reproduces the inventor's
   simulated counts exactly:
   - backward cells on 585 + 580 x1 block-class pairs;
   - forward events on 351 + 348;
   - and the 12 DEV blocks.

   The cell count is the number of maximal row intervals on which the key (fragment u(y), L[y], X-membership,
   arrival-rank continuity) is constant. Forward events are the same count for (step, owner X-rank +1, prefix
   equality, psi-piece start). So "constructor events >= max(r, N_frag)" in the SPI closure row is an identity on
   this key, not just a bound. Any proposed SPI constructor can be checked in O(n) against it.
2. **The x1 TRAIN/HELD split is a contiguous split of a drifting file.** The two I-predictions that miss on x1 HELD
   (forward events/r +5.9%, non-jumped forward/r +5.6%) are not a block-mix effect:
   - A TRAIN fit on r/n predicts only +0.3%.
   - Dropping the one HELD block outside TRAIN's r/n range moves the miss the wrong way, to +6.9%.
   - The ratio drifts with file position: corr(ord, forward events/r) = 0.41, deciles 1.78-1.89 in ords 0-115 and
     1.80-2.06 in ords 116-232.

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
| SPI built by induction | "constructor events >= max(r, N_frag) for cell-processing constructors (forward 1.838 r = 28.58 M x1 ...)"; "dictionary Lambda 5.0x Open's (153 vs 30.6 KiB/blk)"; reopen at "<= ~0.9-1.8 ns all-in"; "+61.4 ms x1 free-constructor ceiling" | the inequality on 2,330 block-class pairs on all four splits (0 violations); exact x1 totals; the ceiling re-derived | holds: 28.648 M exact; Lambda 152.7 KiB HELD, 30.4 Open; ceiling 62.57 |
| X subset of R / Psi_X induced from Psi_R | ">= 0.942 fragments per thin run"; "Lambda for thin X 793-856 KiB" | inventor `ivm.py` on x1 HELD | holds: min 0.958; thin Lambda 761-853 KiB (still nearly the whole text) |
| Residency-scheduled chase | "crossing floor >= 0.80 of hops at 32 KiB, 0.345 at 256 KiB" | inventor `phase_cross.py` on HELD | 0.8278 / 0.3591 x1; 0.8916 distinct |
| Band splice | "0.98 band splits a step"; "caps it at 3.6/5.4/7.7 ms" | inventor `band_edges.py`, `price.py` | 0.980 splits/event; free ceilings 6.6/11.9/21.7 (HELD-scaled) and 6.2/11.3/20.7 (exact x1-all): all below the bar's 25%-of-gap destination test |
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
s3.2; it builds with its own `CARGO_TARGET_DIR` inside the dir). It reads only L and the primary row p:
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
- distinct DEV 12 blocks x 2 classes.

The same holds for V, maximal pieces, words D, Lambda, prefix-trie nodes, single runs and psi-single pieces
(`out/cmp-indep-w1-train.txt`, `out/cmp-indep-inventor-x1-held.txt`). The lower bound
cells >= max(r, N_frag) holds on all 2,330 block-class pairs of the four splits, as do
N_frag <= Lambda + 64 and fragment intervals >= distinct fragments (0 violations).

What it means:
- The backward constructor's output **is** the run-length encoding of a row-indexed key. The forward constructor's
  output is the same for another key. No exact cell-processing constructor of either kind can emit fewer records.
- A constructor can only lower the price per record.
- The count can be computed in one row pass once u(y) is known per row. u(y) is a text-order quantity, so this is
  a census tool and a checker, not a constructor.

### 3.2 Which boundaries cause the events (first-cause decomposition)

See s3.3 for the x1 TRAIN and HELD decomposition table.
