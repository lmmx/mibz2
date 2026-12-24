# Check 2 of W2 `w-best-exact-stack`: the best exact stack at ten workers (recombination)

Independent adversarial check of W2 in [w-feed-w-composition.md](w-feed-w-composition.md) (task feed-w-composition,
committed 85ae978129), investigation `explore--paid-inversion-climb`, 2026-12-24.

- **Build-free.** Python 3 and numpy on the 16 shared captures, `research/cost-map/results/i9-prices.json` and
  `synth/tools.py`. Nothing was compiled, no capture was rebuilt, no wall time was measured.
- **Independent code.** My script imports neither `w_composition.py` nor any body inventor's script.
- **Pins.** Decoder origin/master `10ffe9de12b6` (source `/home/user/scratch/pic/base/src`). #3940 head `3e28f5db`.
  Captures per `../../captures/MANIFEST.json`. Repository HEAD at writing `8d44ce5ecb`.
- **Evidence classes** are kept apart: PROVED, CHECKED (exhaustive or capture replay), PRICED, UNKNOWN.
- **Separation.** Search effort (section 10) is not charged. No body here has a wall time.

## Verdict: STOP

| model ms x1 (bar 10.58) | inventor realistic / ceiling | mine realistic / ceiling |
|---|---:|---:|
| stack on #3940's head, as stated (with #3940's own saving) | 39.9 / 121.7 | n/a (#3940 is that head's baseline) |
| **the stack's own bodies, #3940 head** | 22.3 / 96.2 | **5.67 / 45.2** (high end 10.98) |
| the stack's own bodies, master | 24.1 / 91.3 | 6.25 / 44.3 (high end 11.58) |
| the same with aa-interval at its measured analogue D5 | n/a | 1.53 (#3940 head) / 2.11 (master) |
| held-out (per 838.8 MB), own bodies | 50.4 / 153.2 with #3940 | 6.14 (#3940 head) / 6.60 (master) |
| projected wall | 119.7-125.6 ms (6.68-7.01 GB/s) | 128.2-129.0 ms with #3940 measured (6.50-6.54 GB/s) |

"High end" means every piece at its checked maximum, with no bookkeeping margin and the lowest coupling tax.

- **Reproduced: arithmetic and counts yes, prices no.**
  - Every printed number of the inventor's witness recomputes from its stated inputs: 39.95 / 121.71, master
    24.12 / 91.29, E1's 5.98 / 17.99 and the walls 119.7 / 123.0 / 125.6.
  - The counts reproduce: n, m, bands, route excess 25.96, output lines 3,276,526, and the fold's 7,033 absorbed
    strips and 18.15% of bands.
  - Six of its bodies are taken at values that completed checks had already replaced before W2 was committed
    (FJ1, PES-W, E1, magic, MTF ceiling, PPL). Two more were replaced after it (fold+P0 and rope V4). Three
    family oracles with no body sit in the ceiling. #3940, a held PR, supplies 17.63 of the 39.9.
- **Exactness: REFUTED for the stack as stated.**
  - The stack table calls FJ1 "same operations, one stream" and PES-W "exact". Both are false as stated.
  - FJ1: a block holding symbol 256 decodes wrongly. This is my own counterexample (section 3) and agrees with
    front-joint--1--check s3.
  - PES-W: the stated TailWindow rule fails on L = (1,0,0), p = 0, LIMIT 1 (induction--1--check.md:15,70).
  - Both have exact repairs, but the repaired bodies are worth about 0.7 and below 0 realistic.
  - The rest of the stack is CHECKED or PROVED, except aa-interval, which stays UNKNOWN.
- **Why STOP.**
  1. Charged on checked inputs, the stack's own bodies save 5.67 (#3940 head) and 6.25 (master), against 10.58.
     The bar is reached only at the high end, 10.98 / 11.58: every piece at its checked maximum, no margins, the
     lowest tax, and no measured adverse record applying.
  2. Two binding costs are measured adverse and unpriced in the stack.
     - D5: the only ten-worker measurement of the fused seal+wire that aa-interval enables regressed (section 6).
     - M1P: the measured fold+P0 composition was slower than P0 alone.
  3. The stack is a recombination. It defines no new operation, and #4010's recombination search found at best
     -0.10%.
  4. E1 is negative inside the stack (-5.0 master, -6.4 on #3940's head) and drops out. Without it the stack is
     traffic-neutral and pays the 5.6-13.6% coupling tax that this same file's C.3 introduced.

**Plausibility 0.03, uncertainty 0.4.**

## 1. Witness

```
cd /home/user/mibz2
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/wcomp2_check.py   # 0.54 s
```

- Outputs: `synth/C/scripts/out/wcomp2_check.{txt,json}`.
- SHA-256 prefixes: script `405baf953eb63c3b9`, txt `0e3035a60778809e9`, json `dcd494456a8b2e8d3`.
- The inventor's own witness, rerun:
  `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/w_composition.py`. It exits 0 and
  reproduces its sections 5a/5b; its outputs are unchanged in git.
- Inputs:
  - captures through `captures/load.py` (8 x1: b1 b51 b106 b160 b216 b270 b325 b379; 8 dev);
  - `research/cost-map/results/i9-prices.json` (`stage_counters_i9.default`: 10t_direct, 10t_stream);
  - `synth/tools.py` (`T.N`, `T.BAR_MS`, `T.TOTAL_MS`).
- Prices: vocab/prices.md:155-176 (calibration; whole-call reconciliation) and the check files cited per row.

Sections of the script:

| section | content |
|---|---|
| A | the inventor's arithmetic, recomputed |
| B | E1's credit base, split into instructions and CPI-type stall |
| C | #3940, credited against measured |
| D | FJ1 exactness: symbol 256 |
| E | fold identification counts |
| F | the stack on checked inputs, with a walk from the inventor's total |
| G | margins, coupling tax, D5, realisation, projection, held-out |

## 2. Reproduction (sections A-C)

```
head 3940: #3940 17.63/25.48; FJ1 1.70/23.40; MTF-slot 1.88/6.40; Huffman 0.00/2.70; magic 0.00/3.60;
  fold+PPL 6.28/14.36; P0 1.57/3.04; misp 1.81/6.28; aa-int 2.62/6.22; rope-V4 0.49/4.84; sched 0.00/2.50;
  crc 0.00/4.90; E1 5.98/17.99
  sum realistic 39.95, ceiling 121.71 (inventor: 39.9 / 121.7); without #3940's own saving: 22.31 / 96.22
head master: ... sum realistic 24.12, ceiling 91.29 (inventor: 24.1 / 91.3)
projection c 1.051 / 0.836 / 0.669: wall 119.7 / 123.0 / 125.6 ms -> 7.01 / 6.82 / 6.68 GB/s
counts: n 209697662, m 26567581, bands 827858 (T.N); E1 output lines n/64 = 3276525 (inventor 3,276,526);
  route excess x4 sum 103.84 -> x1 25.96 (inventor 25.96)
```

**E1's credit base (section B, from the 0.5.33 stage counters, direct minus stream, ms x1).**

| stage | ms-median excess | cycles | instructions part | CPI-type part | IPC stream / direct |
|---|---:|---:|---:|---:|---:|
| mtf_rle2 | 1.84 | 1.73 | 0.26 (+0.84%) | 1.47 | 2.806 / 2.679 |
| pass1 | 3.96 | 3.76 | 0.47 (+1.51%) | 3.29 | 2.809 / 2.541 |
| induction | 5.99 | 5.93 | 3.39 (+7.18%) | 2.54 | 2.589 / 2.465 |
| wiring | 8.46 | 8.37 | 1.38 (+11.46%) | 7.00 | 1.550 / 1.018 |
| chase_or_walk | 5.71 | 5.49 | 0.72 (+1.94%) | 4.77 | 1.267 / 1.124 |
| **total** | **25.96** | 25.28 | **6.21** | **19.07** | |

- The stack credits E1 with the whole ms-median excess, 6.21 ms of extra instructions included. Flushing output
  lines cannot remove instructions. The E1 checker found the same split (6.22 + 19.13).
- The wiring row's +11.5% instructions is the scalar `wire_fwd_edges_aa` that runs only on this route
  (open.rs:2128; code.md finding 7). That kernel is aa-interval's target, so E1 and aa-interval both claim the
  wiring excess. The stack scales E1's wiring share only by the fold's band factor, 0.818, and does not charge
  this overlap at all.

**#3940 (section C).**
- Credited: 17.63 realistic, from the planner's 0.9500.
- Measured: x4 0.960, which is 5.44 ms wall and 14.11 model ms x1. The planner was 1.25x high.
- CPU-to-wall realisation: 0.57 (23.8 real ms x1 of CPU saved, 4.0% of the wall).
- Held-out: the stack credits 25.1 (x1.425 a byte) against about 4.6 measured (distinct 0.987), so 5.5x high.
- Under the live-hold rule, #3940 is the baseline on its own head. It is not this candidate's saving.

## 3. Exactness (sections D-E, plus the cited checks)

**FJ1 as stated is not exact (my own model).**
- My inverse MTF + RLE2 decoder (initial list = the sorted set of bytes of L) reproduces L from the captured
  symbols on 16/16 captures.
- I then encoded a synthetic block with nInUse 256 (alphaSize 258): 6,008 symbols, 27 of them symbol 256.
- `huff.rs:111` stages symbol 256 as 0 in the 1 KiB chunk. `block.rs:93-101` (`append_chunk`) writes 255 to
  SymBuf.bytes and records pos256.

```
synthetic block (nInUse 256, alphaSize 258): 6008 symbols, 27 of them 256; reference 5980 runs
  read as staged in the chunk (256 -> 0): 5954 runs, equal False, first divergence at run (0, (255, 1), (0, 1))
  read from SymBuf.bytes without pos256 (256 -> 255): 5980 runs, equal False, first divergence at run (0, (255, 1), (254, 1))
largest alphaSize on the captures: x1 99, dev 102; captures holding symbol 256: 0
```

- FJ1's front runs during Huffman, so pos256 is not yet known when it starts.
- The repair is exact and free on these corpora: decline alphaSize 258 from the header. It is worth the checked
  0.7 on #3940's head and about 0 on master.

**PES-W as stated is not exact** (induction--1--check.md:15, :70). The smallest counterexample is L = (1,0,0),
p = 0, LIMIT 1. 7/8 x1 and 7/8 held-out blocks are wrong at every D. The repaired rule is CHECKED exact, but it is
worth -1.5 realistic, so it leaves the realistic stack.

**Fold identification (my own code, exact link y -> x iff to_y == from_x and w_y == w_x).**

```
x1   strips  21957 absorbed  7033 (32.03%) chains>=2  3119 longest 41 strips in closed cycles 0
dev  strips  24469 absorbed  5760 (23.54%) chains>=2  2874 longest 41 strips in closed cycles 0
```

These equal the inventor's census. The fold's exactness is CHECKED by two independent checks:
- b-seed-words-chainfold-nodebuild--2--check §3: 16/16 captures; 4,476/4,476 small blocks in four modes,
  including 1,582 cyclic blocks, the primary cut, LIMIT 1 and 2, total tile collision, and RLE1. P0's invariant
  also holds on 4,395 folded arenas.
- The uncommitted check 1 §2.

**Stack-level interactions** (the part no single-body check covers):
- **Fold x aa-interval.** A merged literal band is the union of consecutive stock literal bands of one letter with
  contiguous k and dst. Its successor ranks are therefore the concatenation of adjacent increasing queue slices,
  which is again one slice. The O(1) endpoint test stays a superset filter on merged bands:
  - the J(a,1) rows inside flagged aa bands are identical (48,827 x1, 64,062 dev);
  - false positives rise 127 -> 140 x1 and 168 -> 172 dev (check 2 §3).
  - Exact, at the cost of the extra false-positive searches.
- **aa-interval alone: UNKNOWN.** It is exact if it decodes q_a[j] and q_a[j+span-1] with each endpoint's own
  chunk and epoch. Of the bands, 0.027 straddle a chunk end and 0.022 an epoch cut (INV1/wiring.md census). No
  check of the test exists.
- **FJ1 repair x #3940's `try_front` x MTF lane swap.** All three decline or keep the shipped values. The lane
  swap is PROVED value-identical (mtf--2--check.md:4) and identical on ranks.rs:376-390.
- **E1** is value-neutral (CLFLUSHOPT semantics).

## 4. Re-pricing on checked inputs (section F)

This applies the merge rule of synth/CAL/VERDICT.md: the smaller of inventor and checker.

| body | master real / ceil | #3940 head real / ceil | class and source |
|---|---:|---:|---|
| FJ1 (repaired) | 0 / 4.90 | 0.70 / 11.10 | PRICED (checked), front-joint--1--check: -8.4 as stated |
| MTF lane swap | 2.50 / 3.81 | 2.50 / 3.81 | PRICED (checked), PROVED exact; mtf--2--check: 2.5 [0.6, 3.8] / 3.81 |
| magic (SparseStarts) | 0 / 2.57 | 0 / 2.57 | PRICED (checked), huffman--2--check: -0.1 / 2.57 |
| fold 1a-bf + P0 (1c) | 4.18 / 12.10 | 2.84 / 10.15 | PRICED (checked), chainfold--2--check; see below |
| PPL increment | 0 / 1.72 | 0 / 1.72 | PRICED (checked), bands--2--check; see below |
| PES-W (repaired) | 0 / 0.16 | 0 / 0.16 | PRICED (checked), induction--1--check: -1.5 / 0.2 |
| aa-interval | 2.62 / 6.22 | 2.62 / 6.22 | PRICED by a single pricer (W00 Pick 3, p 0.02); exactness UNKNOWN; D5 unpriced |
| rope V4 | 0 / 3.11 | 0 / 3.11 | PRICED (checked), rope--2--check: -2.45 [-5.25, -0.43] / 5.19, kept 0.6 |
| E1 EvictOutput | 0 / 9.67 | 0 / 6.38 | UNKNOWN (checker STOP); see below |
| Huffman, sched, CRC | 0 / 0 | 0 / 0 | no body: c3 STOP, stops-c L259, L272 |
| **sum** | **9.30 / 44.26** | **8.66 / 45.21** | before margins, tax and composition |

Notes on the rows:
- **MTF lane swap, kept 1.0 under FJ1 (not 0.75).** The checked slot price, 0.25 x 32.537 / 10.556, is already the
  4-wide width price. Discounting it again to 0.25/0.334 counts the width twice. This correction is in the
  candidate's favour (+0.62). The ceiling is the body's 3.81, not 0.75 x c1's 8.53 family floor.
- **fold 1a-bf + P0, master.** chainfold--2--check: 1c on 1a-bf 4.18 / 10.64; 1c on 1b 5.85 / 12.10. The ceiling
  is taken from 1b.
- **fold 1a-bf + P0, #3940 head** (check 2 §4.3 says this is unpriced; it gives a rough bound below master). Three
  changes from master:
  - arena credit x0.8 (-0.47 / -0.72): the arena comes from `retained::rank_nodes_from_edges`;
  - a separate probe pass (-0.45 / -0.38): #3940 has no image pass to fuse into;
  - P0's build share is gone (-0.42 / -0.85): its build ratio was measured against the three-pass build #3940
    removes, and its elimination ratio does not transfer to BM8.
- **PPL increment.** PPL alone is -1.39 (c10). C2, the fold with PPL sharing the K1 walk, is checked at 2.6,
  which is below 1a-bf+P0. 1a-bf has a tile directory and no K1 to share, so the realistic increment is <= 0. The
  inventor's +1.72 ceiling is kept.
- **E1.** The credit is the CPI-type excess (pass1 removed on #3940; induction x 0.796; wiring counted once, in
  aa-interval) x 0.5 x 0.835, less 9.85. The ceiling is the same base less the 1.89 floor. E1 alone gives
  -1.89 / 17.18.

Walk from the inventor's total, #3940 head (realistic / ceiling):

```
#3940 is the baseline of its own head (held PR; measured 14.1, not 17.63)  -17.63 /  -25.48 ->  22.31 /  96.22
FJ1 at its checked price                                             -1.00 /  -12.30 ->  21.31 /  83.92
MTF lane swap: kept 1.0; body ceiling, not family floor              +0.62 /   -2.59 ->  21.94 /  81.34
Huffman, sched, CRC family oracles removed                           +0.00 /  -10.10 ->  21.94 /  71.24
magic at its body ceiling                                            +0.00 /   -1.03 ->  21.94 /  70.21
fold+PPL+P0 at checked prices, on #3940's constructor                -5.01 /   -5.53 ->  16.93 /  64.67
PES-W at its checked price                                           -1.81 /   -6.12 ->  15.12 /  58.55
rope V4 at its checked price                                         -0.49 /   -1.73 ->  14.64 /  56.82
E1 at checked inputs, wiring counted once                            -5.98 /  -11.61 ->   8.66 /  45.21
```

## 5. Charges the stack omits (section G)

**Bookkeeping margins.** Calibration, vocab/prices.md:157-159: checked bookkeeping is read at 1.3x, and a single
pricer underprices by about 2.4x.
- The fold's checked bookkeeping, 4.88: -1.46.
- AaIntervalTest, 0.65 by a single pricer: -0.92.
- The inventor charged neither. Its 6.9 of "interference" contains no bookkeeping margin.

**Coupling tax** (vocab/prices.md:171-172, introduced by this same file's C.3). Once E1 leaves the realistic
stack, the stack is traffic-neutral, so it pays 5.6-13.6% (mid 9.6%). The inventor computed this term as "+4.7
without [E1]" and did not credit it (w-feed-w-composition.md:284).

```
ESTIMATE master 6.25 ms x1 (sum 9.30, margins -2.38, mid tax); high end 11.58; bar 10.58
ESTIMATE 3940   5.67 ms x1 (sum 8.66, margins -2.38, mid tax); high end 10.98; bar 10.58
calibrated realisation (one point, #3940, 0.67x): master 4.19, #3940 head 3.80
projection c 1.051: estimate master 133.4 ms (6.29 GB/s), #3940 head 128.2 (6.54);
                    ceiling master 118.0 (7.11), #3940 head 112.2 (7.48)
projection c 0.669: estimate master 134.3 ms (6.25 GB/s), #3940 head 129.0 (6.50)
```

The checked estimate is not near the bar. Its high end reaches the bar only with every factor favourable at once,
so it is not a likely wall win.

**D5, the binding cost of aa-interval.**
- Its SealWireFused is the shipped `atlas-fused-seal-wire` path:
  - `induced_out_scratch_flat_fused`, `seal_fused_avx2`, shared with `wire_fwd_edges_plain_avx2` (open.rs:1965);
  - it is gated off this route by `try_fused = ... && !self.rle_meta.enabled` (open.rs:977-990; code.md:695).
- The aa predicate is what keeps it off. aa-interval's purpose is to turn it on.
- Its only ten-worker i9 measurement regressed (frontier/deltas/2026-12-21-atlas-stack-i9-readback.md:10, :16):
  - Wikidata x4 `10t_par_fused`: 1.0175 [0.9938, 1.0418] default and 1.0209 [0.9976, 1.0448] jcc32;
  - LLC-load-misses +3.9% / +4.25%;
  - "Disjoint endpoint.arena bloated L2/LLC across 10 workers, flipping the single-thread kernel win
    (-6.1%/-4.5%) into a full-decode regression". It was dropped from the factorial.

```
D5 default 1.0175 of a 101.27 ms call: +1.77 ms wall = +4.6 model ms x1 at the anchor, +6.2 as a share of the call
D5 jcc32   1.0209 of a 101.54 ms call: +2.12 ms wall = +5.5 model ms x1 at the anchor, +7.4 as a share of the call
aa-interval with D5 transferred (D5 point -4.6, plus the scalar aa collection it also removes, 1.72): -2.88;
  stack then: master 2.11, #3940 head 1.53
```

- The intervals include 1.0. Both builds point the same way, and so does the LLC counter.
- The single-pricer 3.2 for aa-interval does not price the endpoint state's footprint. This is an unpriced
  binding cost, and likely large against a 2.62 credit.

**M1P, the binding cost of fold+P0.** The fold plus P0 composition was measured on the VM at W=4: api
0.9740 [0.9109, 1.0647], slower than P0 alone (0.9483) (open-strip-chain-precollapse README.md:49, quoted by check
2). The inventor cites neither M1P nor #3449's adverse three-thread rehearsal (1098.12 against 973.19 ms).

**Other charges kept from the checks** (already inside the checked rows):
- FJ1's 3.96 fused uops a cycle needed at the bar;
- the fold's build mispredicts (+1.46), first-touch order (0.77) and invariant I (0.10);
- V4's unhidden replay post-pass (L202);
- E1's flush cost (9.85 realistic, 39.95 pessimistic).

## 6. STOP matches (repeated without removing the binding cost)

| stack piece | STOP / record | binding cost still present |
|---|---|---|
| aa-interval (SealWireFused) | D5 `atlas-fused-seal-wire`, atlas-stack-i9-readback.md:10,16 (not in map/stops) | endpoint-state L2/LLC footprint at ten workers |
| fold + P0 | M1 precollapse DECISIVE STOP (2026-12-17-open-strip-chain-precollapse.md); M1P adverse composition; #3914 "even free acquisition misses" | identification pass or select-skip mispredicts; a free fold realises 9.06 at most (check 2) |
| FJ1 | L182 family (stops-b.md:49-50; register pressure, two symbolic chains); front-joint--1--check STOP | the fused stream must sustain 3.96 uops a cycle |
| PES-W | L192, L224 (stops-c.md:291, :314): BM8 is chain-bound; a cmov puts the compare on the chain | TailWindow refill on every step |
| MTF lane swap | c1 STOP (slot floor 8.53); L196 (stops-c.md:207, move-only cap) | a family cap, not violated; the body is sub-bar alone |
| rope V4 | L202 (stops-c.md:231, :846): work moved into a post-pass that is not hidden | replay 3.69 and log 1.09 |
| E1 | b-seed-sys-output-l3-evict--1--check STOP (Hypothesis H arm unrun; released hold direct-output-residency) | flush price and attribution |
| Huffman, sched, CRC | c3 STOP; L259 (stops-c.md:730); L272 (stops-c.md:636) | no body exists |
| the stack itself | #4010 recombination enumeration (best -0.10%) | sub-additive composition (0.5.35 measured arms stacked at 0.623) |

## 7. Novelty and duplicates

- **Recombination: true.** Every piece is an existing priced body, and the inventor's `new_types` is empty. The
  "interference pricing" is bookkeeping, not an operation.
- **Duplicate: none.**
  - w1 (held-out) and w2 (format invariants) are different mechanisms.
  - w3, the route STOP W1 in the same file, is a reachability claim that uses this stack's 39.9 as its best case,
    so W2 is w3's evidence rather than its duplicate.
  - My corrections lower that best case to 5.7-6.3 of the stack's own (19.8 with #3940 measured). The route STOP
    therefore holds with a wider margin: the projected ceiling is 112-124 ms against 83.9.
- **RANK.md:** c1-c10 hold no stack.

## 8. Held-out (section G)

| piece, per 838.8 MB | master real / ceil | #3940 real / ceil |
|---|---:|---:|
| FJ1 | 0 / 6.92 | 0.99 / 15.68 |
| MTF lane swap (1.413x literals a row) | 3.53 / 5.38 | 3.53 / 5.38 |
| magic | 0 / 2.57 | 0 / 2.57 |
| fold+P0 (check 2 dev: 1c 2.61, 1b ceiling 9.11) | 2.61 / 9.11 | 1.12 / 6.93 |
| PPL increment | 0 / 1.25 | 0 / 1.25 |
| aa-interval (1.522x bands, 0.88 after the fold) | 4.28 / 10.18 | 4.28 / 10.18 |
| rope V4 (check: -3.58 / 4.83) | 0 / 2.90 | 0 / 2.90 |
| E1 (no held-out record) | 0 / 9.67 | 0 / 6.38 |

- Paper totals: master 10.43 / 47.98; #3940 head 9.92 / 51.27.
- After margins (-3.13) and the mid tax: 6.60 / 6.14.
- #3940's own held-out realisation was 0.22-0.33x of its prediction.
- The inventor's held-out 50.4 contains #3940 at 25.1.

## 9. Plausibility, uncertainty, next action

- **Plausibility 0.03.** This is the probability that a stack of this shape saves at least 10.58 on x1 and on
  held-out.
  - Central values are 5.7-6.3 on x1 and 6.1-6.6 on held-out.
  - The bar is reached only at the high end, and then only if both D5 and M1P fail to transfer.
  - The single realisation point (0.67x) would put the central value at about 4.
- **Uncertainty 0.4.**
  - aa-interval is a single-pricer body with UNKNOWN exactness and an unpriced D5 footprint.
  - fold+P0 on #3940's head is only bounded, not priced.
  - The composition factor c is UNKNOWN for a multi-body stack.
  - E1 is UNKNOWN in its own right.
- **Next action (the single most valuable refinement).** Kill or keep aa-interval, the stack's largest
  unverified term, before any further stack arithmetic:
  - Screen SealWireFused's added state against D5's endpoint arena on the 16 captures, as an LRU footprint
    model at ten workers.
  - If the state matches D5's, aa-interval is about -2.9, the high end falls to about 5.8-6.4, and no assignment
    of the remaining checked bodies reaches the bar.
  - If it adds no footprint, the stack stays a sub-bar recombination (5.7-6.3). It is then worth carrying only as
    composition input to a body that cuts output traffic, the only kind that escapes the coupling tax.

## 10. Evidence classes and search effort

- **PROVED (cited):** MTF lane-swap exactness (mtf--2--check.md:4). E1 value-neutrality (CLFLUSHOPT semantics).
- **CHECKED (mine):**
  - inverse MTF+RLE2 on 16/16 captures;
  - the symbol-256 counterexample to FJ1 as stated;
  - the fold's link counts on 16/16, with no cycles.
- **CHECKED (cited):** the fold and P0 (chainfold--2--check §3), PES-W's counterexample and repair, V4 and the
  front bodies.
- **PRICED:** sections 4, 5 and 8, from cited counts and prices, with each derivation in the script.
- **UNKNOWN:**
  - aa-interval's exactness and its D5 transfer;
  - fold+P0 on #3940's head;
  - E1's attribution;
  - the composition factor for this stack;
  - every held-out construction value without a dev record.
- **Search effort** (not charged): about 3 s of Python CPU across all runs, and reading the cited checks.
