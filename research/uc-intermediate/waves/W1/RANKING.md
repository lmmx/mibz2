# W1 ranking, native-lane admission, closures, W2 seeds and completeness critique

Ranker and completeness critic for wave W1 of `uc-intermediate`, 2026-12-26. Inputs: the eight inventor files and two
checker files in this directory, `README.md`, `model/MODEL.md` (frozen), `model/inputs/pic-vocab_prices.md`, the
prior campaign's `principal/notes.md` (P11.2) and its R10 file list. No HELD block was read by the ranker. Units are
x1 ms (MODEL s0); the destination gap is 108.8-130.1 ms x1, the bar 9.80 ms x1 net, the traffic need <= 3.39 B/B
(0.5.35 measured 4.121).

Ranker spot-checks (E0, TRAIN only, script in the appendix):
- interval-maps I4, share of L runs whose whole LF image lies in one run: 0.926 / 0.934 / 0.930 on blocks 0 / 37 /
  90, pooled 0.9299 (claimed 0.9296 over TRAIN). Reproduced.
- interval-maps I1 on block 0: V = 31,118 for X = {L = ','} + p (claimed 31,118). A length-only piece proxy gives
  4,738 pieces, a lower bound under the content-labelled count of 5,253. Consistent.
- text-order's MODEL correction candidate on the LZ77 consumer, checked against the source: P11.2 measured
  **K = 42.0-47.3 ms x1 in total** (z = 5,824,154 records, 7.2-8.1 ns a record; the VM copy loop is 22.6-24.5 cycles
  a record), against R7's 38.6 **ms** kill line. MODEL s2 ("42-47 cycles (8.6-9.7 ns) a record") and s6 ("K 42-47
  cycles a record ... vs kill 38.6") mix the units. RLR stays a STOP under either reading.
- R10 exists on ref `ph` (`rounds/R10/resume-acquisition-bound.md` plus its check), although MODEL s6 says "R10 was
  not pushed".

## 0. Verdict

- **Native lane: empty.** No body was independently checked at a central net of 9.80 or more. The two bodies that
  were checked from above zero (b3-nat +4.37, literal-regime B2 +2.95) were both **refuted** by their checkers, at
  -4.76 and -8.40.
- **Every W1 body is below the bar.** The three positive centrals (FWA +1.60, short-context A +0.52, QueueTape +0.2)
  are all unchecked. Together, composed at 0.88, they give about 2.0 ms x1, under 2% of the gap.
- **Only one W1 object has a destination-scale ceiling.** That is the consumer side of the separator-parse map
  (interval-maps I1): 0.0585 m pieces, Q' = id, 119 KiB links, and a free-constructor ceiling of +61.4 ms x1 (47-56%
  of the gap). Its constructor is the binding cost, and the ceiling itself is unchecked. Every other family's free
  ceiling is under 25% of the gap. The nearest are co-travel cables (30.7, 23.6-28.2%) and "remove every literal
  visit" (47.3, which is a visit-removal bound, not an intermediate).
- **Traffic.** QC-B is the only body that reaches 3.39 B/B (4.121 -> 3.294). It does so at -3.1 ms of CPU, because it
  needs the composed per-hop decode. QueueTape is the only zero-CPU traffic element: -0.336 B/B over 0.5.38 (A2
  included), -0.194 over A2.
- **Coverage.** 22 bodies across 8 angles. 6 bodies (2 angles) were checked, and checks ran only when net_hi was 9.80
  or more. The other 16 STOPs and sub-bar verdicts rest on inventor analysis alone.

## 1. Ranking by checked net

"Ranked net" is min(inventor central, checker central) for checked bodies and the inventor central for unchecked
ones. Gap share is the share of 108.8-130.1 closed by the net (0 when the net is negative) and, in brackets, by the
body's free ceiling (its removed cost with the constructor and consumer delta free, or the family ceiling the file
states). Traffic is B/B against 4.121 (negative is better), credited by MODEL s4's frozen rule unless marked
"estimate".

| # | key | angle | inventor net [lo, hi] | checker net [lo, hi] | ranked net | status | gap share: net (free ceiling) | traffic B/B; WS KiB/blk | note |
|---:|---|---|---|---|---:|---|---|---|---|
| 1 | FWA | front-fused-construction | +1.60 [-2.76, +6.76] | - | **+1.60** | unchecked; sub-bar | 1.2-1.5% (arena 9.8: 7.5-9.0%; fusion-attributable <= 2.3) | 0; 0 | the arena moved into the front costs +10.4% Ir and +10.2% mispredicts (E1). The hi end is constructor tuning a separate pass could take equally |
| 2 | A (LIMIT 24 on dense blocks) | short-context-blocks | +0.52 [-0.05, +0.82]; distinct +5.49 x1-eq | - | **+0.52** | unchecked; sub-bar | 0.4-0.5% (family oracle +2.22: 1.7-2.0%) | +0.010 (distinct +0.119); +48 | turns -1.67 on distinct if the unattributed residual scales with retained rows |
| 3 | C QueueTape | compressed-permutations-residency | +0.2 [-0.4, +0.8] | - | **+0.2** | unchecked; sub-bar | 0.2% (<= 0.7%) | **-0.336** over 0.5.38, -0.194 over A2; 1,166 (88/117 under cliff) | zero decode uops. Counter-cost: queue lines become Buffer-lived, which forecloses later credit of the queue's +192 MB cliff |
| 4 | TBC-8 | text-order-reconstruction | -0.32 [-16.84, +8.71] | - | -0.32 | unchecked; sub-bar | 0 (family 30.7: 23.6-28.2%) | +0.02; 74 | rule-adjusted (not a check): 1.956 credit for kept wiring (-1.0) and the inventor's own 1.3x margin (-3.4) give about -4.7 |
| 5 | CIE | front-fused-construction | -0.47 [-4.02, +6.47] | - | -0.47 | unchecked; stop | 0 (idle-slot ceiling 10.65: 8.2-9.8%) | +1.17; +0.5 MiB | FJ1-class issue width |
| 6 | C (alternation template) | short-context-blocks | -2.0 [-6.5, +6.66] | - | -2.0 | unchecked; stop | 0 (6.66: 5.1-6.1%) | ~0 | premise refuted (I2) |
| 7 | b2f-fanout1 | return-word-quotients | -1.28 [-5.47, +2.04] | -2.41 [-7.05, +1.20] | -2.41 | **checked**; stop confirmed | 0 (4.83: 3.7-4.4%) | ~0; +21 | fanout-1 welding row reproduced |
| 8 | B-qc-tape-over-arena | compressed-permutations-residency | -3.1 [-19.1, +3.5] | - | -3.1 | unchecked; stop | 0 (~18.8: 14.5-17.3%) | **-0.827** (to 3.294); 1,055 (101/117) | the only W1 layout under 3.39 B/B. It needs A's per-hop decode |
| 9 | A-qc-chase | compressed-permutations-residency | -3.4 [-19.1, +3.0] | - | -3.4 | unchecked; stop | 0 (18.3: 14.1-16.8%) | -0.37; 1,236 | E2 reject: >= 8.22 i9 cycles a hop against 5.3 |
| 10 | B (T1w8; PF1) | short-context-blocks | -4.66 [-6.68, -1.22]; PF1 -20.41 | - | -4.66 | unchecked; stop | 0 (4.79: 3.7-4.4%) | ~0; -15.5 | a created strip costs 1.9-6.4 steps for 5-11 rows |
| 11 | b3-nat | return-word-quotients | +4.37 [-8.44, +10.94] | -4.76 [-17.39, +5.65]; HELD -5.29 / distinct -11.86 | -4.76 | **checked; refuted** (inexact and memory-unsafe as specified; a stop once repaired) | 0 (12.19: 9.4-11.2%) | 0; -5 | the bucket-end compare does not certify a written link; alias anchors panic cmp2 |
| 12 | B2 band splice (16 B cap) | alternate-factorizations | -6.1 [-17.2, -0.2] | - | -6.1 | unchecked; stop | 0 (cap-256 19.7, optimistic 22.8: 15.1-21.0%) | +0.03; 50 | split-piece floor caps it at 3.6-7.7. Rule-adjusted for the double-counted wire_row: about -6.6 |
| 13 | DQ8 | front-fused-construction | -6.85 [-11.38, -3.28]; DQ8-D -10.41 | - | -6.85 | unchecked; stop | 0 (DQ8-D <= 7.9: 6-7%) | -0.22 to -0.31 (partial, conditional); -185 | the ThinQ size condition is met, but emission plus decode outweigh the gain |
| 14 | B2 chain-free descending sweep | literal-regime | +2.95 [-11.32, +11.41] | -8.40 [-22.17, +9.94]; HELD -8.41 / distinct -8.28 | -8.40 | **checked; refuted** (exact, but the price is below the kernel floor) | 0 (14.00 checked: 10.8-12.9%) | ~0; -50 | duplicates the alphabet-DAG STOP; same mechanism as b3-nat |
| 15 | EL | front-fused-construction | -15.19 [-23.74, -9.39] | - | -15.19 | unchecked; stop | 0 (8.29, hi 12.62: 6.4-11.6%) | storing L +0.5 | C needs a pre-pass of >= 20 slots a literal |
| 16 | b1-tower | return-word-quotients | -16.33 [-21.13, -8.43] | -18.76 [-23.97, -9.65] | -18.76 | **checked**; stop confirmed | 0 (0.94: < 1%) | +228 KiB band_of | coherent visits 3.23%, runs of 1.145 |
| 17 | B1 walk-parity sweep | literal-regime | -5.34 [-28.6, +9.0] | -30.69 [-55.10, +7.10] | -30.69 | **checked**; stop confirmed | 0 (17.25 at the 1.956 credit: 13.3-15.9%) | ~0 | J/dead 1.458; gathers on 81.9% of m |
| 18 | B1 phase-partitioned chase (32 KiB) | alternate-factorizations | -35.0 [-118.6, -4.1]; 256 KiB -17.1 [-57.6, +0.9] | - | -35.0 | unchecked; stop | 0 (11.4, floor 18.6: 8.8-17.1%) | 0; 8 | crossing floor >= 0.80 at 32 KiB, 0.345 at 256 KiB |
| 19 | b2-band-edge | return-word-quotients | -31.8 [-58.37, -11.21] | -47.49 [-79.83, -22.39] | -47.49 | **checked**; stop confirmed | 0 (20.55, hi 26.07: 15.8-24.0%) | +190 KiB dictionary | per-band-edge minting plus windows; code-space overflow on 59/60 DEV |
| 20 | B2 SPI(',') with fast-forward | interval-maps | -63.63 [-267.68, +5.88] | - | -63.63 | unchecked; stop | 0 (forest free +1.84; constructor free +61.4: 47.2-56.4%) | +2.0 (estimate, no credit); 2,537 | forest + events + dictionary would need <= 3.3 ns a run all-in |
| 21 | RLR | text-order-reconstruction | -64.2 [-122.2, -28.8] | - | -64.2 | unchecked; stop | 0 (consumer 107.5 > removed 57.5: negative even with a free constructor) | +8.0; 3,516 | resume ranks are bought by walking (decisive test run) |
| 22 | B1 SPI(',') plain | interval-maps | -98.94 [-321.39, -34.99] | - | -98.94 | unchecked; stop | 0 (+61.4: 47.2-56.4%) | +1.3 (estimate, no credit); 2,167 | 28.58 M forward events x1 against P8's 4.62 M reopen threshold |

Rule-adjusted readings of unchecked bodies (rules the checkers established, applied by the ranker; not checks):
- **The removed-visit credit of 2.17 ns includes wire_row 0.214** (pic-vocab_prices.md: chase 1.10 + visit work
  0.557 + wire_row 0.214 + record ~0.22). A body that keeps every link wired can claim at most 1.956.
  - TBC: -1.0 ms.
  - Alternate-factorizations B2 adds its own 0.49 wiring store on top of the 2.17, which counts wire_row twice:
    about -0.5 ms.
  - Short-context A adds visits that are also wired, so the full 2.17 applies there.
- **The 1.3x bookkeeping margin** (MODEL s3.2) applies to all of a skip or copy body's added work.
  - TBC with the margin: -3.73 central by the inventor's own sensitivity line.
- **MODEL's L3 primitive 4.45 ns already includes about 3.15 MLP lanes.** Dividing it by an MLP factor again
  under-prices misses by about 2x. This was the b3-nat L2 term.

## 2. Cross-angle findings

1. **The same mechanism was found twice and refuted twice, for different reasons.** return-word-quotients b3-nat
   (fused into wiring, S64, cut 26.83%) and literal-regime B2 (post-`edited_length` descending sweep, cut 26.93%) are
   both a descending-byte-order greedy literal pair composition, which is dagOrderElim with rho = identity and
   depth 1.
   - The fused form needs a finality certificate (0.08-0.19 ns per m-row). Link finality follows the terminating
     byte L[next(x)], not F (`src/open.rs:2266-2281`).
   - The post-pass form is issue-bound at >= 1.6 ns a candidate (E1, 31-41 Ir), against 1.41 ns of value a
     candidate.
   - The literal-regime inventor had already noticed the stale-link hazard that sank b3-nat ("links not yet wired
     hold stale arena words that read as literal codes").
   - Neither inventor cited the closed alphabet-DAG STOP (atlas product 2026-12-23, audit in
     `research/permutation-product-probes/alphabet-dag-literal-contraction/`), and MODEL s6 does not list it. The
     family is now closed from both sides.
2. **Front C-blindness closes part of an interval-maps question.**
   - interval-maps next-question 1 proposed that "the front emits separator-anchored records" for a pieces-
     proportional constructor of the word-level psi.
   - front-fused I1 shows the fused front can decide only L-order and bucket-relative facts (0.024% of literal links
     decidable before 90% of the stream). The pieces of Psi_X are F-side facts (word sequences in suffix order).
   - So any online emission of them is excluded. Only run records, which SPI B1 already assumes, can come from the
     front.
3. **The per-hop residency laws agree.**
   - The SPI consumer prices its chase at 0.85 ns a hop on L2-resident 119 KiB links. That is 0.25 ns, about 1.2 i9
     cycles, under Open's 1.10.
   - The compressed-permutations measurement puts the value of perfect link residency at <= 1.1-2.7 i9 cycles a hop.
     The two are consistent.
   - The same law says any per-hop decode must add <= ~1.3 cycles a hop to clear the bar while deleting wiring.
4. **The regime inverts for every family, against the campaign's hope.** On distinct (many short contexts):
   - alternate-factorizations N4: the crossing floor rises to 0.892 and contraction falls to 5.15% of m;
   - text-order N8: breaks a step double (0.186) and copies are 26-128 B;
   - b3-nat: L2 misses are 2.4x and the checked net is -11.8;
   - SPI: Lambda is 258-271 KiB a block against 153;
   - short-context I5: a marginal strip drags 1.4x the steps and 1.8x the bands;
   - short-context I2: wide context intervals are high-alphabet, not alternations.

   The one positive regime lever is retained-set width (w* 36-38 on distinct), worth at most +9.5 x1-eq. The distinct
   penalty also has an **unattributed residual** of 0.48-0.54 ns/B (2.1-2.4 ns a retained row). No body could price
   it.
5. **Sub-bar elements do not stack to the bar.** FWA + A + QueueTape + TBC at their centrals compose to under 2 ms x1
   (c = 0.88). The literal-band law (interval-maps I6), exact on 117/117, is a cost-free fact with an unmeasured
   ceiling of about 5 ms plus any literal-attributable elimination. It is a composition element, not a body.

## 3. Native-lane admission

**Empty.** The admission test (README rule 8; MODEL s0) needs an independent check with a central of 9.80 or more,
exactness, malformed-input safety and worthwhile whole-call potential.
- b3-nat fails every clause: checked -4.76, inexact on every block as specified, memory-unsafe (out-of-range chase
  targets on 31-32 blocks), and its free ceiling is 12.19.
- Literal-regime B2 is exact and malformed-safe but checked at -8.40, with a free ceiling of about 14.
- No unchecked body has an inventor central of 5.9 or more, so none is check-worthy either.

## 4. Closures established by W1 (for the closure atlas)

Status: "checked" means an independent checker reproduced the counts and the verdict; "inventor-only" means the STOP
rests on the inventor's file (exact counts, priced with MODEL, unchecked).

| family | binding cost | scope | status | reopen only if |
|---|---|---|---|---|
| Separator-class first-return maps (SPI) built by induction: backward, forward, or with run-forest fast-forward | constructor events >= max(r, N_frag) for cell-processing constructors (forward 1.838 r = 28.58 M x1; fast-forward >= ~1.5 r random operations at 2.85-3.5 ns). Dictionary Lambda 5.0x Open's and growing as visits shrink. WS 2.2-2.5 MiB (+1.3-2.0 B/B estimate) | single-byte separator classes (14 in the census, 5 built exactly, 585 + 351 TRAIN runs, 24 DEV); x1 TRAIN plus a 12-block DEV sample | inventor-only | a constructor whose work is proportional to pieces or words (~6.5 K a block), or per-run events at sequential vector-pass prices (<= ~0.9-1.0 ns all-in) with a WS layout that does not raise traffic. The consumer side (+61.4 ceiling) stays a composition target |
| X subset of R, or Psi_X induced from Open's Psi_R | >= 0.942 fragments per thin run (15.53 M x1 for ','); Lambda for thin X is 793-856 KiB (the text) | x1 TRAIN | inventor-only | - |
| Quotient walks (band, word, tower, derived sequences, squaring) | the successor row is fixed by band arithmetic for 3.23% of visits, in runs of 1.145; order-4 word contexts predict codes, not rows (F2 resume); derived sequences 70-99.8% distinct; P2/P1 = 1.149 | x1 TRAIN, DEV | checked (counts reproduced exactly) | a quotient that fixes successor rows for a large share of visits |
| Construction-time band-edge doubling | per-band-edge minting 0.104-0.126 m at >= 5.55 ns plus 0.119 m incidence windows at >= 4 ns > the hi saving 26.07; code space overflows on 13/117 TRAIN and 59/60 DEV | x1, DEV | checked | - |
| Total-order greedy literal pairs, fused into wiring or as a post-pass (joins the "literal contraction / pairs / streaks" row and the alphabet-DAG STOP) | fused: finality certificate 0.08-0.19 ns per m-row (1.09-2.4% of candidates read unwritten links on every block); post-pass: issue-bound >= 1.6 ns a candidate against 1.41 ns of value; credit 1.956 with wiring kept | x1 TRAIN and HELD, distinct DEV and HELD | checked (both refuted) | an AVX2 gather and compose <= ~0.2 ns per m-row all-in for a 27% cut (pro rata of the alphabet-DAG reopen), or a producer that holds a free finality certificate. Design constraints recorded: a 1-byte word must not carry a code >= 256 (cmp2 panics on 39/117 blocks); AaBands mix `aa` and higher-byte rows, so record the J(a,1) sub-range |
| LZ77 resume by the offset recurrence (corner visit leg; pic-DECISION s6 decisive test) | premise formula 20.3-65.0 ms x1 (byte) and 18.4-51.6 (visit), > 14.1 at all six geometries; 196.6 M x1 in-line source steps need byte-level source rows (per-byte traversal); the resume keeps its offset on 0.013% of copies | x1 TRAIN; DEV regime worse | inventor-only (the test was run exactly: 208.9 M steps, 0 failures) | a resume that reads only target-side run-table facts at <= ~10 ns (the R10 window stays formally open) |
| Co-travel cables in Open's frame, single-offset (TBC) | value <= 0.30 m at theta 8 (0.445 m at theta 1); ~26 ns a copy event; per-visit tracking 0.30 [0.12, 0.60] ns; below near-bar even at tau = 0 (5.61) | x1 TRAIN | inventor-only | a native A/B with tracking <= 0.02 ns a visit and copy events <= 15 ns, or multi-offset events (W2 seed S4) |
| Compressed permutation consumed per hop (shared directory, composed hop) | >= 2 extra dependent loads, >= 8.22 i9 cycles a hop against 5.3 (E2 reject, VM -> i9 floor 0.906); wiring is worth 3.7 cycles a row; the bar needs <= ~1.3 extra cycles a hop. R8 FENCE0's free fence decode is false | x1 TRAIN, 12 exported blocks | inventor-only (E2 reject evidence) | an exact one-dependent-load form below 4 B a row (e.g. 3 B targets with codes off the critical path) |
| Residency-scheduled chase over contiguous rank slices | crossing floor >= 0.80 of hops at 32 KiB slices and 0.345 at 256 KiB (exact grid DP); break-even needs <= 0.38 | x1 TRAIN, DEV (0.892) | inventor-only | a non-contiguous or front-assigned coordinate with local hops at zero renumbering cost (renumbering costs 35-118 ms) |
| Band-granular exact contraction (band splice) | 83% of removed rows are run-level towers; 0.98 band splits a step; split-piece floor caps it at 3.6 / 5.4 / 7.7 ms (caps 16/64/256) | x1 TRAIN, DEV | inventor-only | Q-pieces longer than a thin run (a queue layout with adjacent thin runs at adjacent ranks) |
| Mixed psi/LF directions per region | 0.180 m literal/word class switches = 4.78 M segment boundaries x1 = 24-72 ms; queue pushes cannot be skipped; the only direction gain is about 2.4 ms | x1 TRAIN | inventor-only (argued, no body) | - |
| Front-fused construction (online F-side work, arena fusion, compact ThinQ, co-issue, early links) | C-blindness: 0.024% of literal links decidable before 90% of the stream (98.1% if C were free). Arena fusion moves its instructions (+10.4% Ir, 34.2 cycles a strip against <= 5.3 needed). DQ8 meets ThinQ <= 1.1 B/row but emission (5.1 ms) plus decode exceed the gain. CIE: issue width. EL: count pre-pass >= 20 slots a literal | x1 TRAIN | inventor-only | an eliminator that consumes implicit array-order initial links. Amend the wiring row's reopen to "ThinQ <= 1.1 B/row **and** front emission <= ~1.3 ms x1 **and** decode <= ~1 ns a band" |
| Retained-set width (per-block LIMIT) | oracle per-block LIMIT <= +2.22 ms x1 (+2.31 cap-relaxed); distinct <= +9.51 x1-eq (+10.95); exact replay validated on 13 counters, 117/117 | x1 TRAIN, DEV | inventor-only | a body that moves w* = construction per strip / visit price |
| Thin structure turned into strips (LF-exact towers, perforated alternations) | a created strip costs 1.9-6.4 steps and 0.9-1.6 bands for 5.4-10.6 rows, far below w* 24-38 | x1, DEV | inventor-only | a strip construction under ~2 ns plus 0.5 steps a strip |
| Context-interval alternation templates | only 9.3-9.9% of thin rows lie in >= 17-row intervals with <= 2 distinct L bytes; free ceiling +6.66 x1 | x1, DEV | inventor-only | - |

Atlas corrections proposed for the principal (not applied by the ranker):
- **F2 row and s2:** read K as 42.0-47.3 ms x1 in total (7.2-8.1 ns a record), against R7's 38.6 ms kill line.
- **s2 "removed visit":** note that 2.17 includes wire_row 0.214, and that 1.956 is the credit when wiring is kept.
- **s2 L3 primitive:** 4.45 ns already includes about 3.15 MLP lanes.
- **s6:** add the alphabet-DAG literal-chain STOP and its reopen condition.
- **s6:** R10 is on ref `ph`.

## 5. W2 seeds

**S1. A sorted-batch constructor for the word-level psi (depth on the only destination-scale consumer).**
- *Question.* Can Psi_{X_c} for c = ',' be built exactly by level-synchronous forward induction? At each depth, cells
  would be processed in F order: psi is increasing inside an F-bucket, so images are monotone within a bucket. Each
  level would then be redistributed by a 256-way bucket scatter. The aim is <= ~1.0 ns a cell all-in, trie and
  dictionary shares included.
- *Pass condition.* 127.12 removed - 31.50 consumer - 9.80 bar - 34.2 fixed (index, sort, seal) leaves 51.6 ms for
  28.58 M cells plus trie and dictionary. In the same test, the working set must avoid adding traffic: SPI is at
  2,167 KiB against Open's 1,433, and the destination also needs -0.73 B/B.
- *Why new.*
  - The SPI STOP priced every event at the P9.3 random-access price (2.85-3.5 ns). The inventor named sorted-batch
    processing as the uncounted favourable case and froze "per-run events at vector-pass prices" as the reopen
    condition. This seed tests that condition; it does not reopen the family.
  - It is not P8/P10, which simulate bands over Open's R one lookup at a time.
  - It is not a balanced move structure, which takes one lookup a visit.
  - It is not per-byte traversal: the work is r-proportional, not n-proportional.
- *Decisive test.* First check the unchecked +61.4 consumer ceiling. Re-derive the consumer independently: chase at
  L2-resident 119 KiB links; 17-64 B spelling with a 153 KiB dictionary, against le32/le64 prices measured on 30 KiB
  dictionaries; iota wiring per piece. Then build an isolated Rust kernel with its own target dir for the batch
  construction on 3 TRAIN blocks and run Cachegrind at i9 geometry: Ir, D1 and LL misses per cell, converted at the
  4-wide peak and MODEL miss prices. Add a ws_ledger-style working-set count.
  - Kill if the consumer ceiling falls below ~30.
  - Kill if all-in is >= 1.0 ns a cell.
  - Kill if no layout keeps WS + 0.88 MiB at or below Open's.

**S2. The literal-attributable share of construction (the I6 law priced with the validated replay).**
- *Question.* Interval-maps I6 is exact on 117/117: maximal literal bands = maximal runs of R cap LF(R) within
  R cup LF(R), split at F buckets, and they are computable by an O(strips) merge. What share of arena + eliminate +
  seal + wire is attributable to producing literal bands, and so removable if the eliminator receives them
  pre-merged?
- *Why new.* The closed literal rows remove literal **visits** (contraction, pairs, streaks) or **coalesce** sealed
  literal bands (3.5-4.0 ns a band). This seed removes **construction** work, with a cost-free exact law that W1
  introduced. The short-context exact replay (`elim_replay.py`, exact on 13 counters against the cost map) is the
  instrument that was missing.
- *Decisive test.* Run the replay over TRAIN with step, band and seal attribution to nodes whose final bands are
  literal. Charge the merge (O(strips) at a strip-boundary price) and the eliminator change.
  - If the ceiling is < 9.80, close the family and keep I6 as a composition fact.
  - If it is >= 9.80, price a body constructor-first and hand it to a checker.

**S3. Attribute the distinct residual: is short-context cost link and queue residency?**
- *Question.* The count model explains only 58-61% of the distinct per-byte penalty, leaving 2.1-2.4 ns a retained
  row. Is that chase-hop and wiring residency? Distinct links are about 800 KiB against about 450, and the modelled
  WS is 1.84 MiB.
- *Why new.* The atlas "link entropy / residency" row and the compressed-permutations hop law were both established
  on x1. The latter measured with links L2-resident on the VM. Nothing in the atlas covers the distinct regime's
  residency. The answer decides:
  - the sign of short-context A on distinct;
  - whether a compact-link or overlay body is worth more where the campaign wants its gain;
  - whether N4's regime inversion has a residency mechanism.
- *Decisive test.* This is build-free. Run a deterministic LRU replay with named i9 geometry (L1 32 KiB/8, L2
  256 KiB/4, a 2 MiB L3 share with the fresh-output stream interleaved per MODEL s4). Replay the shipped front-queue,
  wiring and 12-lane chase access streams on 12 DEV and 12 TRAIN blocks of similar n, and price the miss deltas at
  MODEL primitives.
  - Explaining >= 70% of the residual means residency: re-price the residency families per regime.
  - Explaining <= 30% closes the residency reading and points the residual at the front or Huffman.

**S4. A closure test for multi-offset co-travel events.**
- *Question.* N1 puts the offset change at 3.46 times a copy, so single-offset cables end early. Can one copy event
  span successive co-travel segments of the same source region? It would re-read the twin bitmap at each offset
  change, with any walked partner within +-15 ranks. The aim is to lift coverage toward the theta-1 level (0.445 m)
  at theta-8-like event counts.
- *Why new.* R9 and the W1 TBC priced single-offset copies only. The family free ceiling (30.7, 23.6-28.2% of the
  gap) sits at the destination-relevance threshold, so a clean closure is worth the cost of the test.
- *Decisive test.* Extend `twin_check.py` BEST_STRICT to multi-offset events on TRAIN. Count events, skipped visits
  and the reversed share. Price with the 1.956 credit, the full 1.3x margin and tau in {0, 0.30}.
  - If the central at tau = 0 is < 9.80, close cables in Open's frame entirely.
  - Otherwise the only remaining test is the native tracking A/B (tau <= 0.02 ns), which needs owner hardware: a
    `needs_louis` handoff.

**S5. A stack of zero-uop, worker-lived overlays against the traffic cap.**
- *Question.* Can disjoint-lifetime overlays bring WS + 0.88 MiB under 2 MiB on >= 90% of blocks and traffic under
  3.39 B/B, without per-hop decode? Candidates:
  - QueueTape, the W1 invariant: the queue's sole reader finishes before the tape's first write;
  - FlatSlice into the dead SymBuf (about -100 KiB);
  - syms into the dead head of `edges`;
  - A2.

  QC-B shows the traffic destination is reachable by layout (1,055 KiB, -0.827 B/B). Its cost was the decode, not
  the layout.
- *Why new.* The ledger variants A2 and B1-B3 were a separate tape and chunk shrinks. Overlay by disjoint lifetime is
  a W1 operation, and the output-residency row (eviction, NT stores) is untouched. This also prices QueueTape's
  counter-cost: Buffer-lived lines forfeit later credit of the queue's +192 MB cliff. W1 named that cost but did not
  quantify it.
- *Decisive test.* Extend `ws_ledger.py` with per-structure lifetimes from `map/open-route.md` and the ledger's
  per-function cliff lines (memcpy +129 MB, FlatSlice +101/+213). Count per-block fits on TRAIN and the frozen-rule
  credit.
  - If the best worker-lived-only stack stays above 3.39 B/B, record that layout alone cannot lift the cap without a
    decode or output change.
  - Otherwise specify the stack's malformed-input and B5 obligations for a later native A/B. It is not
    bar-admissible on CPU alone.

## 6. Completeness critique

**Named operations not really examined.**
- **Interval maps.**
  - Only single-byte separator classes, X subset of R and the non-literal set were censused.
  - Not examined: run-head (toehold) coordinates as a retained set; multi-byte or word-boundary classes; hybrid sets
    (Open's R in thin regions, separator rows in thick regions; interval-maps Q4); move structures over a different
    domain beyond a one-line sketch (20.6 ms).
  - The I2 lower bound is proved for cell-processing constructors. "Every exact constructor >= r events" is true only
    as input size. The real binding is the price per event, which no W1 kernel measured (S1).
- **Return-word quotients.**
  - The angle did not connect to interval-maps I1. The word-level psi of a separator class **is** the return-word
    quotient to the separator, and it was the only quotient with a destination-scale consumer.
  - No quotient-based constructor for it was tried.
- **Text-order reconstruction.**
  - Only greedy LZ77 resumes and single-offset cables were examined.
  - Not examined: text-order reconstruction of the word-level text (V = 0.27 m); multi-offset copy events (S4);
    resumes from target-side run-table facts (the R10 window, formally open, untested).
  - The reversed-copy share and f_real are carried from R9's D = 1 measurement.
- **Compressed permutations.**
  - The per-hop family is closed by one E2 measurement plus a derived transfer.
  - Not examined: one-load forms (3 B targets with codes off the critical path, the remaining gap the inventor names);
    any distinct-regime residency (links ~800 KiB, S3).
  - Front-fused and compressed-permutations priced neither distinct nor WS for their regime, although MODEL s3 rule 6
    requires distinct to be priced separately.
- **Alternate factorizations.**
  - Contiguous rank slicing and band splice were priced. Mixed directions and half-size problems were argued without
    a body.
  - Not examined: front-assigned coordinates (MTF-time or queue-time order; the inventor's Q1); factorizing through
    the word-level BWT; Lyndon splitting (not reopened; no new evidence on the C-thin predictor).

**Claims that are unverified (unchecked, or resting on derived prices).**
- The SPI consumer price and its +61.4 ceiling. This is the most consequential unchecked number in W1. Its 17-64 B
  spelling uses le32/le64 prices measured on Open-size dictionaries against a 5x dictionary.
- The QC hop law's VM -> i9 transfer (floor 0.906). Open's i9 chase at 1.10 ns a hop is derived, not measured (MODEL
  s1), and every chase-pricing body depends on it.
- Front-fused I2's equal-quality E1 comparison (safe Rust on both sides; the shipped arena IPC is inferred from the
  stale 9.8 ms stage). The fused #3940 front has no measured TMA, and FWA, CIE, DQ8 and EL all use its slot price.
- The per-removed-visit value. The frozen 2.17 sits against L249's measured 0.54 ns of spelling per removed code
  (about 1.64-1.9 a visit). At 1.64 literal-regime B2 was already negative at the inventor's prices. It is the shared
  unknown of every visit-removing body.
- Alternate-factorizations B1's park cost (1.0-5.7 ns) and slice-resident hop (0.67-1.10) are assumed. N1's DP was
  checked only against brute force on 200 small cases, by the inventor.
- Short-context A's distinct value hangs on the unattributed residual. Its LIMIT-24 rule was fitted in-sample (DEV
  minimum headroom 0.59%).
- TBC's registrations per copy (1.3) and its f_real/rev transfer to D <= 15.

**Inputs unread or predictions untested.**
- Frozen held-out predictions exist for interval-maps (ratios within +-5%), alternate-factorizations (x1 HELD floor
  [0.78, 0.86], contraction [0.06, 0.10]; distinct HELD [0.86, 0.92], [0.04, 0.07]) and text-order (seven bands).
  None was tested, because those angles were never checked. Their verdicts do not depend on them, but the invariants
  enter the atlas unconfirmed out of sample.
- No angle used the 0.5.38 traffic ledger except compressed-permutations. Other traffic figures are proportional
  estimates (SPI +1.3/+2.0 B/B), or there are none.
- MODEL s6's atlas omits the alphabet-DAG STOP, and its R10 note is stale. Both caused misses: b3-nat and
  literal-regime B2 re-entered the alphabet-DAG family uncited.
- The distinct DEV split was used as a 12-block sample by interval-maps and text-order. Compressed-permutations and
  front-fused did not use it.

## Appendix: ranker spot-check (E0, TRAIN blocks only)

Run as `python3 spot_i4.py 0 37 90` from any directory, with UC_DATA as in `tools/blocks.py`. Output: per block
`single` 0.926 / 0.9338 / 0.9296 and `V` 31,118 / 28,886 / 30,534; pooled single share 0.9299.

```python
import sys; sys.path.insert(0, '/home/user/mibz2/research/uc-intermediate/tools')
import numpy as np, blocks as B
tot_runs = tot_single = 0
for bid in [int(a) for a in sys.argv[1:]]:
    assert bid < 117                      # TRAIN only
    b = B.load(bid, 'x1'); L = b.L; n = b.n
    st, ln, by = b.runs(); st = np.asarray(st, np.int64); ln = np.asarray(ln, np.int64)
    lf = np.asarray(b.lf(), np.int64); rid = np.repeat(np.arange(len(st)), ln)
    a = lf[st]; e = lf[st + ln - 1]
    single = (rid[a] == rid[e]) & (e - a == ln - 1)          # whole LF image inside one run
    tot_runs += len(st); tot_single += int(single.sum())
    X = (L == ord(',')); X[b.p] = True
    rows, times, wl = b.tour(X); rows = np.asarray(rows, np.int64)
    nxt = np.full(n, -1, np.int64); nxt[rows] = np.roll(rows, -1)
    wlen = np.zeros(n, np.int64); wlen[rows] = np.asarray(wl, np.int64)
    xr = np.flatnonzero(X); rank = np.full(n, -1, np.int64); rank[xr] = np.arange(len(xr))
    img = rank[nxt[xr]]
    brk = np.ones(len(xr), bool)
    brk[1:] = (img[1:] != img[:-1] + 1) | (wlen[xr][1:] != wlen[xr][:-1])   # length-only piece proxy (lower bound)
    print(bid, 'runs', len(st), 'single', round(single.mean(), 4), 'V', len(rows), 'pieces_lb', int(brk.sum()))
print('pooled single share', round(tot_single / tot_runs, 4))
```
