# R6 check: completeness-audit (independent adversarial check)

Status: **FINAL (2026-12-24)**, checker for R6 candidate "completeness-audit". Build-free: Python 3 + numpy on the
captures, plus arithmetic. Scripts and raw outputs are in `rounds/R6/checks/completeness-audit/`. sa, lcp, T and isa
are ANALYSIS ORACLES, used for counting only.

**Verdict: CONDITIONAL (scoped), upheld in direction but corrected.**
- The candidate's headline result is right. No exact route escapes every closure with a priced saving.
- **H1 is a sound premise correction but a mispriced window.** R4 F3 sized BWT-derived RLSLPs at r log2(n/r), an O()
  bound, so its "IMPOSSIBILITY even with free acquisition" rests on an unsupported premise. The counted size is
  0.861 r here (inventor 0.863 r). The reopened window **A <= 43.84 ms is not the price of any counted decoder**:
  - The consumer K_class(z) + 3.155 g charges an LZ77 copy loop of **z** copies.
  - The decoder that OPL row 12 names (memoised first expansion), simulated exactly on 8 fresh blocks, performs
    **1.731 z copies plus 0.504 z literal stores**. Its sources are first occurrences, and 51% of its short copies
    reach beyond L2.
  - Counted, that consumer is **103.44 ms x1 with free acquisition, so A = 15.72 ms** (1.04 ns/run, 0.30 realised
    events/run).
  - The window is 21.2-32.9 ms with most-recent sources. It is negative (excluded even free) when the rule table is
    priced at L3, as the sheet's working-set rule requires (364-1089 KiB per block).
  - It is 49.0 ms only for a preorder-serialised grammar whose sources the acquisition precomputes. That form is
    an F2 copy parse of 2.24 z phrases.
- **Containment.** In every form the RLSLP route is contained in R4 F2 (flatten the grammar) and is dominated there
  by LZ77's own window (85.07 ms). It is therefore not a route outside every closure.
- **Constructor STOPs strengthen.** Recompression on runs (>= 57.63 ms even at the inadmissible one-hop allowance)
  and CDAWG grammars (one rule per edge) are STOP against every corrected window.

## Question
Is the candidate's CONDITIONAL verdict sound? The claims under test:
- (i) H1: the R4 F3 BWT-derived RLSLP IMPOSSIBILITY is false as stated, and the class reopens at A <= 43.84;
- (ii) recompression on runs is STOP (107.91 / 138.87);
- (iii) CDAWG grammars are STOP;
- (iv) H2-H8, the scope holes and coverage claims;
- (v) every charged number.
The check also tries to refute exactness, looks for uncharged operations, and asks whether each "uncovered" route is
already covered.

## Plan (done)
1. Read the candidate's scripts (grammar_sizes.py, rc_pieces.py, price.py, check_small.py).
2. Recount g_rc, CDAWG e and z on 8 blocks the inventor did not use, with independent code:
   - fit 24, 40, 43, 116;
   - held-out 221, 244, 246, 337;
   - none is in any earlier replay command, and none is in the R4 envelope's set.
3. Run a rules-only expansion check of every grammar against T on the real blocks.
4. Simulate the consumer exactly: the memoised first-expansion decoder that OPL row 12 prices.
5. Re-price with OPL's own copy_ms table (imported, not re-typed). Apply the P9/P10 realisation and the sheet's
   working-set rule.
6. Name the closures that cover each uncovered route, and re-add every charged number.

## Findings

### F1 (important, missing charge): the H1 consumer charges z copies, but the RLSLP decoder makes 2.24 z operations
OPL row 12 defines the SLP consumer as "memoised first-expansion decoder = the LZ copy loop + g rule visits". R4 F3 and
the candidate price "the LZ copy loop" as K_class(z) = 34.09, the copy loop of LZ77's z phrases.

The decoder named there expands each nonterminal once, at its leftmost occurrence. Every later reference, and every
tail of a run rule A^k, is a separate copy from the first occurrence, and every terminal reference is a literal store.

Counted exactly on the 8 fresh blocks (`recount.py`, best-of-8 partitions, seed 0; 0.8638 r rules):

| quantity | RLSLP memo decoder | LZ77 (K_class) |
|---|---:|---:|
| copy ops | **1.731 z** | 1.000 z (minus literals) |
| literal stores | **0.504 z** | 0.0035 z |
| ops per z | **2.235** (per block 2.12-2.35) | 1.000 |
| adjacent equal-distance copies merged | 1.533 z copies, 2.04 z ops | - |
| short copies (<= 16 B) whose source is beyond 256 KiB | 144,471 of 280,890 (51%) | 18,856 of 167,226 (11%) |
| copies part, x1 ms (OPL copy_ms, scale by n 29.12) | **45.96** (first occurrence); 28.83 (most-recent pruned occurrence) | 19.56 (OPL 233-block 19.43) |

The scale check holds: OPL's K_class on these blocks gives 34.23 against 34.09 on all 233 blocks.

Re-priced at x1 pf, with the cap 119.16 and free acquisition (`price_check.txt`):

| consumer form (labelled) | consumer ms | A = 119.16 - consumer |
|---|---:|---:|
| candidate: K_class(z) + 3.155 g | 75.35 (inventor 75.32) | 43.81 |
| **memo decoder as OPL row 12 defines it** (first-occurrence sources, rule visit 3.155 = L2 gather + 0.5 miss) | **103.44** | **15.72** (1.04 ns/run, 5.1 cyc, 0.30 P9 events/run) |
| memo decoder, most-recent sources, memo-update stores UNCHARGED | 86.30 | 32.86 |
| same + one scattered update store per emission at >= 0.5 ns (P7's CONDITIONAL price) | 97.95 | 21.21 |
| flattened + merged copies (merging free, in acquisition) + rule visits | 98.98 | 20.18 |
| preorder-serialised grammar (rule = 16 B sequential + 0.5 miss = 1.92 ns), first-occurrence sources | 87.30 | 31.86 |
| preorder-serialised, most-recent sources precomputed by the acquisition | 70.16 | 49.00 |
| memo decoder, rule table L3-priced (4.45 + 0.5 miss = 6.275), first-occurrence / most-recent | 144.25 / 127.11 | **-25.09 / -7.95 (excluded even free)** |

**Working-set rule.** The rule table is at least 8-12 B x g, which is 364-1,089 KiB per block on all 8 blocks. That
exceeds the i9's 256 KiB L2. R4 C3 applies this rule to F4's tables, and OPL itself uses the same rule for copy
sources. On it, the randomly ordered memo decoder is excluded even with free acquisition. Only a decoder that reads
rules sequentially, through a preorder layout that the acquisition builds, keeps a window.

**Consequence.** The number 43.84 is the optimistic edge of a model, not the window of a counted decoder. The window of
the decoder OPL names is 15.72 ms. The realistic range is about -25 to 33 ms. The only form that exceeds 43.84 (49.00)
is a serialised parse of 2.24 z phrases whose sources the acquisition computes. That is an F2 parse constructor with
extra work.

The same model flaw (z copies instead of the grammar's own parse) sits under R4 F3's general cap of g <= 26.96M and
under OPL row 12. It is flagged here for the principal and not re-derived. It makes those caps optimistic too.

### F2 (scope): the reopened RLSLP class is not outside the closures; it is contained in F2
Flattening the grammar's pruned derivation tree gives a left-to-right copy parse:
- copies with earlier sources, plus literals;
- P = 2.235 z ops, or 2.04 z when adjacent copies are merged.

Any RLSLP acquisition at <= A therefore yields, after flattening, a copy parse at <= A plus the flattening. R4 F2
covers that window: <= 85.07 ms for z phrases. R4 already wrote "F3 general, CONDITIONAL, contained in F2".

So H1 corrects the label of one F3 sub-row. It does not add a route outside every closure, and its window is strictly
narrower than F2's because its parse is about 2.2x longer than LZ77's. The candidate's s4 item 1 ("plausible saving
0") is consistent with this.

### F3 (exactness): no counterexample found; the counts reproduce
**Recompression RLSLP g (independent implementation).** Own RNG; one random partition per round (rand1) or best of 8,
both directions.

| block (fit / held-out) | r | z/r | g best8 (r) | g rand1 (r) | CDAWG e (r) | memo ops / z |
|---|---:|---:|---:|---:|---:|---:|
| 24 f | 54,074 | 0.397 | 0.899 | 0.941 | 1.615 | 2.31 |
| 40 f | 118,021 | 0.369 | 0.788 | 0.848 | 1.624 | 2.14 |
| 43 f | 86,255 | 0.378 | 0.802 | 0.858 | 1.590 | 2.12 |
| 116 f | 53,835 | 0.397 | 0.908 | 0.960 | 1.601 | 2.29 |
| 221 h | 55,313 | 0.391 | 0.913 | 0.958 | 1.606 | 2.34 |
| 244 h | 52,333 | 0.395 | 0.891 | 0.949 | 1.603 | 2.25 |
| 246 h | 52,502 | 0.394 | 0.920 | 0.932 | 1.595 | 2.35 |
| 337 h | 53,132 | 0.397 | 0.892 | 0.920 | 1.605 | 2.25 |
| **8 blocks** | 525,465 | **0.3865** | **0.8610** (2.228 z) | 0.9079 | **1.6064** (maximal repeats 0.4383) | **2.235** |

These agree with the inventor (0.8630 r = 2.232 z; e 1.5914 r; z 0.387 r). Fit and held-out blocks agree.

**Checks.**
- **Expansion.** All 24 grammars (3 variants x 8 blocks) were expanded top-down from the rules alone and are equal to T
  (`expand_ok` true).
- **Memo-decoder simulation.** Coverage sum(copy lengths) + literals = n on every block. A sample of 4,000 copies per
  block was byte-exact, with overlap semantics, 0 bad.
- **CDAWG.** An independent stack traversal of the LCP intervals equals the inventor's psv/nsv grouping exactly on
  blocks 24 and 244 (e 87,335 / 83,903; nodes 24,077 / 22,793; intervals 504,939 / 488,678). The inventor's
  recompress on block 24 gives 49,449, against 48,593 for best-of-8 here.
- **rc_pieces.py replay** on 40, 221 and 246 (`rc_pieces_replay.jsonl`): composed pieces over all rounds are 1.409,
  1.540 and 1.580 r (inventor 1.542 r), and round-1 pieces are 1.000 r (psi itself).

**Adversarial cases.**
- **Primary row.** The grammar is for the linear T read from x_0 = p, which is the bzip2 output, so p cannot be
  mis-anchored.
- **Periodic blocks.** max lcp < n on all 8 blocks; none of the 233 is periodic. u^k costs one run rule, and the R1 Q1
  contract applies.
- **RLE1 seams and CRC.** These sit in settle (14.66), which runs after the copies on the output stream.
- **Bucket and run boundaries.** A copy never crosses a run in row space, because it lives in text space, so no seam
  case arises.

None of these breaks exactness. The candidate's correctness claims (grammar validity, CDAWG counts) stand.

### F4: recompression on runs (H1') stays STOP, more strongly
The constructor's compositions are 1.542 r: 81.32 ms at P9, and 31.05 ms at the inadmissible one-L2-hop allowance.
Per-round scans add 26.57 ms.

| window | constructor | result |
|---|---|---|
| OPL-defined decoder, A = 15.72 | the scan-free one-hop sliver alone (31.05) exceeds it | STOP even at the allowance P9 forbids |
| most generous counted form, A = 49.00 | one-hop + scans = 57.63; realised 107.91 | STOP |

The truncated variant (138.87 > 119.16) is unaffected.

The model, composed_k as a lower bound for constructors that materialise psi_{k+1} as pieces, is class-scoped, and the
inventor labels it so. Uncharged items such as symbol-id labelling of rows only add cost.

### F5: CDAWG STOP holds; its margin under the candidate's own consumer is thin
- **Break-even.** Under K_class(z) + 3.155 g with A = front 11.70, break-even is g = 23.26M = 1.536 r. The counted e
  is 1.591 r (inventor) or 1.606 r (here), a 3.6-4.6% margin.
- **Exact consumer.** With F1's counted copies (more copy ops than rules), the CDAWG consumer only rises, so the STOP
  is safe.
- **Condition.** It is conditional on "one rule per CDAWG edge". The inventor labels this, but the summary sentence
  "CDAWG grammars are also STOP" drops the label. A CDAWG-derived grammar with fewer rules would fall back into F3
  general, which F2 contains.

### F6: smaller corrections
- **H5 route F.** The margin at the chase-hop allowance is 85.07 - 79.58 = **5.49 ms, not 7.5**. 7.6 ms is instead the
  excess of 1.755 over 1.61 realised events/run at P9.
  - Route F is also closed as a decoder by R1 compressed-permutation-ops (class E2/F, IMPOSSIBILITY in scope).
  - As a "pure copy-parse constructor", a lockstep walk over H u E does not even output phrase-start ranks. Pricing
    only its walk favours it, so the exclusion is conservative.
  - The stitch term (1.284 r) stays at the chase price inside the "realised" figure, which also favours route F.
- **H3 (F4).** This is not a scope overclaim by R4. F4's model is explicitly ">= 1 table-dependent random load per
  output byte", and its "covers every published RLBWT->LZ77 conversion" refers to walks. Sort-based inversion (FGM,
  bounded-inversion) is BWT inversion, not RLBWT->LZ77. F4' is a useful patch.
  - Its "pays at least n x radix_pass_4b" is a cheapest-cited-primitive statement, not a theorem.
  - It is robust nonetheless. Sort- or scan-based inversion needs >= 2 placement passes, and even two counting-only
    hist_tiled passes (148.4) plus D1 (13.85) exceed 119.16.
- **H4 (Kempa).** The mis-attribution is real, and the case is covered by R1 kempa-lz (<= 1.90 ns/probe). Agreed.
- **H2.** The arithmetic is confirmed: 105.20 at S = r - 1 with g = z; 125.34 with an L2 hop per step; 116.82 at
  1.2203 r; 148.02 at 1.812 r.
  - The sharing table (>= z_block x 12 B ~ 300 KB) exceeds L2, so the L2 price is optimistic and the IMPOSSIBILITY
    holds.
  - "One rule per loser is a convention" is correct but immaterial.
- **G3b (UNTESTED 4).** It has 2.023 m retained visits, more than Open's m, at the same per-visit floors. It is
  dominated by Open's own tour regardless of construction. STOP sound; the "each eventual rank is a visit" assumption
  is labelled.
- **c1 (model M).** M is "any order, any sharing" word concatenation, which includes meet-in-the-middle and two-sided
  composition. "Seal-free simulation decoders are outside M" should read "band-skipping holes" (M escape 3). P8 is
  listed inside M.
- **Arithmetic re-added and confirmed.** a1 440.4 / 608.1; a2 77.05 vs 38.07; a4 261.3; b2 150.45 vs 98.51; b3
  1,279.2; H1 ratios (0.228 of r log2(n/r), 0.485 of the F3 cap, 2.896 ns/run, 14.1 cyc); d <= 3.33.

### Coverage of the candidate's "uncovered" list (s4), by closure
1. **RLSLP constructor <= 43.84.** Contained in R4 F2, by flattening (F2 above), and in R4 "F3 general, contained in
   F2". The corrected window is 15.72 ms for the decoder as defined, <= 32.9 ms optimistic for random-access forms,
   and 49.0 ms only as a serialised F2 parse.
2. **F2 window.** R4 F2 itself, unchanged.
3. **Hybrid routing.** R4 envelope table B (IC 26.00 against 29.33 at floors); R6 hybrid-regions.
4. **Rule-sharing induction.** R4 F3 induction-derived, which holds at every cited sharing price.
5. **Offset-rule oracles a0/a1.** The R4 envelope and the R1 visit-lower-bound check, UNDECIDED as self-declared.

Nothing on the list lies outside an existing closure or window.

## Charged budget (x1 pf, cap 119.16; prices from OPL copy_ms / NS = map/prices.md s4 i9p rows, P9 17 cyc @ 4.881 GHz)
| item | candidate | checked | note |
|---|---:|---:|---|
| H1 consumer, free acquisition | 75.32 | **103.44** (OPL-defined); 86.30-97.95 (most-recent); 70.16 (serialised, F2 form); 127-144 (L3 rules) | missing: (P - z) copy ops, far first-occurrence sources, literal stores, rule-table residency |
| H1 window A | 43.84 | **15.72** (as defined); <= 32.86 random-access; 49.00 serialised | contained in F2 (85.07) |
| recompression on runs | 107.91 / 57.63 one-hop | same | STOP against every window |
| CDAWG consumer (g = e) | 110.11 | >= 110.11 | STOP if one rule per edge; margin 3.6-4.6% |
| route F at allowance | 79.58 (margin "7.5") | 79.58 (margin 5.49) | excluded by P9 (134.04) |

## Verdict
**CONDITIONAL (scoped), corrected.**
- **Upheld.** The examined classes (a)-(f) contain no exact route with a priced saving outside every closure.
  Recompression on runs, CDAWG grammars (one rule per edge), the G3b reach object, order-free output and late
  permutation are all STOP. The exactness of the counted grammars is confirmed by full expansion on 8 fresh blocks.
- **Corrected (H1).**
  - R4 F3's BWT-derived RLSLP premise, size = r log2(n/r), is unsupported; the counted size is 0.86 r.
  - The reopened window is mispriced. The OPL row-12 decoder counted exactly costs 103.44 ms with free acquisition,
    so A = 15.72 ms (not 43.84).
  - Every form is contained in F2, and the L3-priced random rule table excludes the memo decoder even with free
    acquisition.
- **Downgrade of the H1 label.** "IMPOSSIBILITY false" should read: "premise unsupported. The conclusion holds for the
  memoised decoder with its rule table at L3 prices, and fails only for decoders whose rule access is L2-resident or
  sequential, which are F2-contained."
- **Minor.**
  - The route F margin is 5.49, not 7.5.
  - The CDAWG STOP needs its labelled one-rule-per-edge condition in the summary.
  - H3 is a patch, not an R4 overclaim.
  - The model-M escape wording should be fixed.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/checks/completeness-audit
python3 -B recount.py 24 40 43 116 221 244 246 337 > recount.jsonl            # ~12 s: z, K_class hist, CDAWG (stack), 3 RLSLPs + expansion + memo decoder
python3 -B price_check.py > price_check.txt                                     # < 1 s: re-pricing with OPL copy_ms
python3 -B ../../completeness-audit/rc_pieces.py 40 221 246 > rc_pieces_replay.jsonl   # ~1 s: inventor's composed-piece count, replayed
```
Inputs:
- `tools/blocks.py` captures;
- `map/census-text/ct.py`;
- `rounds/R1/oracle-price-list/{census.py, price.py}`, imported for `most_recent_source`, `hist_lc_dc`, `copy_ms` and
  `NS`.
