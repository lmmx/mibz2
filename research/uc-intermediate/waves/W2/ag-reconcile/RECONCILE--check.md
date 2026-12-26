# W2 addendum check: adversarial check of RECONCILE.md (six separator-parse checkpoints against the W2 SPI ledger)

Role: adversarial checker. Object: `RECONCILE.md` in this directory. Inputs read: the six reader files, the six
checkpoint Lean files from the read-only extractions (each hash equal to the blob on its ref, and each ref tip equal
to the owner's SHA: 9f1511b2, c5561503, 84a2b8b8, d7822bc1, 62726e27, ece9cba1), `../spi--check.md` whole and its
`out/` E1 files, `../RESCUE.md` s3, `../RANKING.md` s5-s6, `../destination-ledger.md` s4.2-s4.3, s6, s10.3, s13,
`model/MODEL.md`, `model/CLOSURES.md`. Units are x1 ms. Bar: frozen 9.80 ms x1 checked net (1.3x on added work).
No HELD capture was read; census r for the 352 blocks was read only to test RECONCILE's own "352 blocks" claim (LB8).
No commit, push, CI, hardware run or change under the extractions, any branch, `src/` or master.

## 0. Verdict

**The survivor verdict stands: no exact net survivor; no native admission.** Every complete constructor in the
seven records is at least 393.16 ms x1 (359.18 with the cheaper merge fragment substituted) against a 53.83 ms admission line, and the count-based closure that is robust
(LB5: r events at the cheapest measured *all-in* event price, 172.13 [94.23, 238.52] ms) is 3.2x the line. The
arithmetic of RECONCILE s4 reproduces to the cent (`check/out/ledger_check.txt`; `reconcile/cmd/ledger.py` also
reruns byte-identically). The counterexample attribution is right, and the Lean statements are proved and mostly say
what RECONCILE says.

Two **material** defects must be fixed before the closure is written, and neither changes the verdict:

1. **M1. The "full-constructor floor" (LB2-LB4, s0 item 2, summary field `full_constructor_floor_ms` = 62.67) is not
   a floor.** It prices r events at dfs2's *average* issue (73.6 Ir an event) and calls that "the cheapest complete
   exact event measured". The same E1 run, at line level, has two event types: chain steps at **21.6 Ir** (1.107 ns
   issue) and other events at 116 Ir. At the cheapest measured event type, the issue-only floor at r is 21.29 ms
   (checked **+52.10**, merge free) and 51.11 with the measured merge (checked **+13.33**). Both are above the bar,
   so **issue-only counting does not close SPI at the proved count.** The closure at r holds only once measured
   chain-step mispredicts (checked -14.43) or replayed walk memory (+1.43 pooled, +4.68 per-block minimum) are also
   charged, and it fails again with a 22-Ir branchless merge and pooled memory (+17.43). The robust count-based
   closure is LB5, not LB3.
2. **M2. Reopen condition R1 double-charges the merge.** It requires a merge at <= ~22 Ir with ~0 mispredicts **and**
   a walk at <= 0.589 ns an event (1.08 at r). The 0.589 / 1.08 budgets are computed with the measured *branchy*
   merge (29.82 ms). With R1's own 22-Ir merge (17.51 ms) the walk budget is **1.019 ns an event at 1.838 r (1.874 at
   r; 1.832 at 1.0x)**, W2's original. As written, R1 would reject a constructor that meets W2's condition (1).

The remaining mechanism (copy-length acquisition for the anchored copy-phrase parse, F2) is genuinely different and
its cost window matches RANKING s5-s6. Its falsifier is a coarser restatement of the existing W3-S1 decisive test
and should adopt that test's rules (minor, s7).

## 1. What this check re-ran

| item | how | output |
|---|---|---|
| ledger arithmetic, every net and composite in RECONCILE s4 | independent code (`check/cmd/ledger_check.py`), plus the reconciler's `ledger.py` rerun and diffed | `check/out/ledger_check.txt` |
| dfs2 per-event-type issue, mispredicts and misses | spi--check's own line-level Cachegrind JSON (24 TRAIN blocks, LL 256 KiB and 2 MiB), chain loop = fk `main.rs` 1136-1153 plus the `atc!` load (line 41); statistics lines 1148-1150 removed | same |
| Lean | seven files copied from the extractions (`check/out/lean-sha256.txt`), `#print axioms` appended for 26 theorems, each compiled with Lean 4.37.1 | `check/out/lean-axioms.txt`: 7 x exit 0, only `propext`, `Classical.choice`, `Quot.sound`; no `sorry`, `axiom`, `native_decide` or `implemented_by` in any file |
| witnesses | three columns from the checker's own generator (omega-order eBWT of two words, `check/cmd/witness.py`), plus reader witnesses 44, 45 (ag-spi-math-basis) and 105 (spi-math-basis), copied fresh into a new data dir; independent cycle analysis; then W2's fk2 checked and unchecked constructor (bytes compared) and the ck checked consumer, with the oracle `final_n` patched where the harness assertion fires (`check/cmd/run_body.py`) | `check/out/cycles.txt`, `rerun-own.jsonl`, `rerun-reader.jsonl` |

## 2. (a) Full-constructor ledger, re-derived

| figure | RECONCILE | re-derived | note |
|---|---:|---:|---|
| admission line checked / 1.0x | 53.83 / 77.05 | 53.83 / 77.05 | (110.42 - 9.80) / 1.3 - 23.57; 110.42 - 23.57 - 9.80 |
| free-constructor ceiling | 79.78 (ceiling) | 79.78 | enters no closure figure: confirmed |
| B1 guarded: 3.10 + 63.80 + 0.42 + 316.39 + 0.92 + 0.86 + 1.05 + 6.62 | 393.16 [219.65, 557.94] | 393.16 [219.65, 557.94] | every term complete or a labelled estimate (front 3.10, wiring 1.05) with its sensitivity shown |
| B1 net checked / 1.0x | -431.33 [-665.32, -106.62] / -306.31 | same | hi uses 1.0x on the range, as spi--check s3.3 |
| merge proper substituted | 359.18; -387.15 [-600.14, -82.97] | same | a fragment price used only as a sensitivity: correct direction |
| front 13.2 / radix ordering | -444.46 / -435.80 | same | |
| K-iii, chain collapse, head-issue floor, contraction, core, BCSC, WordIET | -638.8, -156.56, -30.90, -67.3, -58.7, -2,441.4, -56.7 | -638.86, -156.56, -30.90, -67.25, -58.67, -2,441.44, -56.72 | |
| LB3 / LB4 / LB7 at r | 62.67 (-1.69) / 92.49 (-40.46) / 54.10 (+9.45) | 62.67 (-1.70) / 92.49 (-40.46) / 54.10 (+9.44) | arithmetic right; the model is not (M1) |
| walk budgets | 0.589 / 1.08 / 1.40 | 0.589 / 1.082 / 1.401 | with the measured merge only (M2) |
| s4 whole-cliff value | 4.62 | 2.31 writes + 2.31 refetch = 4.62 | |

**Fragments priced as wholes.** None in the headline: merge3 and dfs2 are complete terms; the dictionary (0.92) is
valid only inside the trie walk and is labelled so; the merge proper (29.82, first target and single flag only) is
used only as a sensitivity and in LB4. The chain-collapse composite (181.80) and the contraction composites are
labelled as fragments with assumed terms.

**Working set and traffic.** Credit is 0 and taken nowhere; the s4 rule is applied as frozen (B1 1,591 + 901 >
2,048 KiB, and the new set exceeds Open's ~1,464 KiB, so the removed share of the excess is 0). One omission
(minor m11): the frozen s4 rule only credits, so the constructor's *larger* working set induces cliff misses in other
stages that no line charges. They are bounded by the same whole-cliff value (<= 4.62 ms x1), so this is immaterial,
but the ledger should say the penalty side is uncharged and bounded, since the owner asked for working-set costs to
be accounted.

**The 1.3x margin and the bar** are applied as frozen: 1.3x on consumer plus constructor, never on removed; 9.80
unchanged.

### 2.1 M1 in numbers: the event mix behind LB2-LB4

From `spi--check/out/e1/split24.262144.dfs2-lines.json` (2,921,098 events, 1,273,476 chain steps = 43.6%):

| event type | Ir | Bcm | D1mr | L2mr | issue ns | all-in ns (spi--check s2 conventions) |
|---|---:|---:|---:|---:|---:|---:|
| chain step (single-child fast path) | **21.6** | 0.376 | 0.904 | 0.455 | **1.107** | 11.24 |
| other events (frame cell loop, edges, emit, close; ~2.4 Ir of statistics included) | 116.1 | - | - | - | 5.94 | - |
| dfs2 average (RECONCILE's "cheapest event") | 73.6 | 0.588 | 0.779 | 0.393 | 3.768 | 11.07 |

| floor at r = 15.549 M events (+ fixed terms without the front 3.25 + cheapest guard 0.83) | ctor | checked net | closes the bar? |
|---|---:|---:|---|
| LB3 as stated: average issue, merge free | 62.67 | -1.70 | yes |
| chain-step issue, merge free | 21.29 | **+52.10** | **no** |
| chain-step issue + measured branchy merge proper (29.82) | 51.11 | **+13.33** | **no** |
| same with a 22-Ir branchless merge (17.51, unmeasured) | 38.80 | +29.34 | no |
| chain-step issue + merge proper + RESCUE pooled walk memory (0.589 ns) | 60.27 | +1.43 | yes, by 8.4 |
| same with the per-block minimum memory (0.229 x 1.87 = 0.428 ns) | 57.77 | +4.68 | yes, by 5.1 |
| chain-step issue + merge proper + chain-step measured mispredicts (1.374 ns) | 72.47 | -14.43 | yes |
| chain-step issue + 22-Ir merge + pooled memory | 47.96 | +17.43 | **no** |
| **LB5: r x the cheapest measured all-in event** (dfs2 average 11.07; chain step 11.24) | 172.13 walk alone | far below | **yes, robustly** |

Issue-only break-even at r events: an average below **62.5 Ir** an event breaks the bar with the merge free, below
**40.5** with a 22-Ir merge, below **25.0** with the measured merge. RECONCILE s6.1 row 2 says the bound "does not
cover an event under ~20 Ir"; the right thresholds are these three, and dfs2's own chain steps (21.6 Ir) already sit
at the measured-merge threshold. RSF N2 says ~94% of events are dependent non-branching steps, so a constructor at r
events would be dominated by chain-type steps, not by dfs2's average. LB7's "+9.45, at the line" likewise holds only
with the branchy merge: with a 22-Ir merge the chase-hop floor at r is 41.79 ms, checked +25.45, open.

What the closure can claim: at the proved count the family is closed by **measured all-in event prices** (LB5) and by
the measured bodies; issue-only counting closes it only with dfs2's average mix, which is not a lower bound.

## 3. (b) Wrongful kills

- **R1 (M2)** is the one reopen gate that would wrongly reject: with its own 22-Ir merge the walk may cost 1.019 ns
  an event, not 0.589. The same error is in the proposed CLOSURES change (s8.1 item 1) and spi--check s8.3 item 5.
- **"Dominated by N1" kills** (two-byte separators; the separator-set variants in s5.2 item 7) are valid only through
  LB5 or the measured bodies. N1 with an issue-only price does not kill (M1). State the binding price.
- **Rice-coded Psi** (s5.2 item 7) is labelled STOP because 6.58 b/r is still 1.27-3.47x L1d. Residency alone does
  not price a walk: the Rice table (39-112 KiB a block) fits L2 whole, and depth-first locality could make most of its
  accesses L1 hits. The binding cost is random-access decode into a Rice stream (unmeasured; sampled decode is tens of
  Ir), which must fit R1's per-event budget. Record it as an R1 candidate whose decode binds, not as closed by
  residency (minor m7). The quoted range is the reader's 6-block sample. Census r at 6.577 b/r gives 1.20-3.42x on x1
  TRAIN and 1.66-3.51x on distinct DEV; every value is still above 1.
- **X-absorbing doubling** is killed at an assumed 1.0 ns a piece. The kill holds above 0.157 ns a piece once the
  merge proper and fixed terms are charged (6.89 r x 15.549 M = 107.1 M pieces), so it is robust.
- **Degree-1 splices** (1.09-1.13 r, unpriced) need <= 0.99 ns a splice after the merge proper and fixed terms, below
  an L2 gather. Robust.
- **Cheaper complete primitives:** none. The checkpoints' cheaper figures (merge proper 29.82, chase 2.61 ns a hop,
  standalone run lists 13.2, read kernels) are fragments; RECONCILE recomposes with the only one that could replace a
  complete term (merge proper). Correct.
- **BCSC 1,939.4** may count hashing twice: the v1 increment (395.2) already includes a "hash word count", and a
  hash-intern dictionary (56.1) is added on top. The kill is unaffected (the v2 fragment alone is 1,130.6). State it
  as 1,883.3-1,939.4 (minor m8).

## 4. (c) Over-claims

| # | RECONCILE statement | what the evidence supports | severity |
|---|---|---|---|
| C1 | s0 item 2, s4.4, summary: "the bar closure holds at the frozen margin even at the proved count"; 62.67 is "the full-constructor floor"; dfs2's 73.6 Ir is "the cheapest complete exact event measured" | the average of a 21.6 Ir and a 116 Ir event type. The proved-count closure needs measured mispredicts or memory, or the all-in price (s2.1) | material (M1) |
| C2 | LB6: "walk memory >= 0.229 L2 misses an event on every block under any order or layout: 0.589 [0.258, 0.983] ns" | 0.589 ns is the price of the pooled 0.315 misses (depth-first, layout K, the best of four replayed modes). 0.229 is the per-block minimum (0.428 ns). "Any order or layout" means the four replayed modes, tables only (s6.1 says this correctly) | minor (m1) |
| C3 | s6.3: `elimChain_isFirstReturn` "is the formal statement that every elimination order computes the same Psi_X" | one level: a chain of first returns to S that stops on entering X is the first return to X, for any map. Order independence over multi-level schedules follows by iterating it and is not formalised (RECONCILE's own open item) | minor (m4) |
| C4 | X1: psi-cover is "the only guard that catches it" | the only SPI guard; the caller's block CRC is the backstop (spi--check s6.4) | minor (m5) |
| C5 | non-claim 3: no constructor with fewer than r events whose unit is not a cell "is known" | unique-prefix pruning (s5.2 item 7, 0.965 r events) is one; it pays for singleton tails outside the walk | minor (m3) |
| C6 | R3 "retired into R1" | below r the only units are pieces (0.10 r) and words (0.056 r), which R2 prices; condition (3) is subsumed by R2. "0.13 r" is not reproduced from the stated terms (0.166 r; 0.171 if the guard inside 11.3 ns is not subtracted again). Double-subtracting the fixed terms (0.130) is one reconstruction; subtracting the full CAP guard again (0.133) is another. The proposed spi--check correction should not assert one cause | minor (m2) |
| C7 | R2 narrative: "copy-class (MODEL: 0.61-0.62 ns a byte)" for dictionary bytes | 0.62 ns/B is the ten-worker DRAM *output* write price. B1's ledger prices the same 37.35 MB at the frozen ~3 cycles a line (0.025 ns/B, 0.92 ms). R2 must name one price; at 0.62 ns/B the dictionary alone is 23.2 ms | minor (m9) |
| C8 | universal inverse-BWT impossibility | **not claimed** (non-claim 1); the non-claims list is otherwise sound | - |

## 5. (d) Lean: the theorems the reconciliation leans on

All compiled from copies (7 files, exit 0), axioms printed for each. "Says what RECONCILE says" is judged against
s1.2, s1.4, s4.4 and s6.3.

| theorem (file) | statement, as proved | RECONCILE's use | verdict |
|---|---|---|---|
| `cell_refinement_lower_bound` (spi-foundations) | a cell map refining a surjective map onto r pieces takes >= r values (injective representative map); axiom `Classical.choice` | LB1, "counting lemma" | as stated |
| `bwd_cells_ge_max` (lean-bounds) | a common refinement of two boundary lists has >= max of their cell counts | LB1 | as stated |
| `distinctPairs_ge_max` (ag) | distinct (P1, P2) pairs >= max(distinct P1, distinct P2) on any list | LB1 | as stated |
| `common_refinement_bounds` (algebraic-reductions) | sorted-union cells + intersection = a + b + 1, and cells >= max | LB1 | as stated. None of the four mentions a run graph, an algorithm or a cost; RECONCILE says so |
| `psi_cover_eq_n_iff_surjective` (spi-math-basis) | for an injective closed f and p's first-return orbit of length S: S = n iff every row lies on p's orbit | s1.4, D9 "orbit form" | as stated (the chase-sum certificate, complete on its own) |
| `spi_covers_all_of_single_cycle` (lean-bounds) | if p reaches every row under pi^-1, the Psi_X tour from p visits every X row | s1.4 (single cycle implies chase passes) | as stated |
| `singleCycle_exact_period` (algebraic-reductions) | a completed Psi_X cycle with cumulative time T_sum has no earlier return to p | s1.4 | as stated |
| `hidden_cycle_counterexample` (ag) | on the FinPerm (0 1)(2 3) with S = {0}: Psi_S single-cycle, sum tau 2, cover guard false, not single-cycle (`decide`) | X1 | as stated; realisability as L = "badc" is the reader's audit, and stable argsort of "badc" is [1, 0, 3, 2] (checked here) |
| `primal_rle1_count_eq_sep_exact`, `dual_rle1_count_eq_sep_counterexample`, `primal_rle1_four_sep_counterexample`, `primal_rle1_count_then_three_commas` (ag) | the four explicit RLE1 instances (`decide`) | X3-X6, D6 | as stated: instances only, no general law (RECONCILE says so) |
| `elimChain_isFirstReturn`, `elimChainWord_eq_rawWord` (algebraic-reductions) | one-level chain composition of first returns and words, any map | s6.3 | narrower than stated (C3) |
| `psi_sandwich`, `psiX_same_word_mono` (spi-math-foundations) | same-word sandwich; monotone same-word buckets **under a p-avoidance hypothesis** | D7, s6.3 | as stated, hypothesis included |
| `spellPsiX_eq_spellPsi` (spi-math-foundations), `spiReadout_eq_psiWalk` (ag), `decodeByReturns_eq_walkLabels` (spi-foundations) | tower law; readout = psi walk; decode by returns = walk *given success* | s1.1, s6.3 | as stated |
| `run_byte_mutation_distinct` (lean-bounds), `distinct_L_distinct_T_of_perm` (spi-foundations) | changing a byte changes the list; different histograms give different permutations | LB11, non-claim 4 "only that different lists differ" | as stated |
| `r1_allsep_sum_passes_chase_fails`, `r4_class_qprime_six_pieces` (reader extension `SpiRefPlus.lean`, not a checkpoint file) | [44,44,44] passes the sum, chase 1 of 3; class {0,44} has 6 pieces (`decide`) | X2, D11 | as stated; correctly attributed to the reader |

Theorem counts per file (59 / 37 / 49 / 30 / 16 / 50, +5 in the extension) and the sha256 prefixes in s1.2
reproduce.

## 6. (e) Counterexamples re-run

| case | source | structure (independent cycle analysis) | W2 body (fk2 checked = unchecked bytes, then ck) | attribution |
|---|---|---|---|---|
| 901 | checker's eBWT {comma text 8,314 B, comma-free 4,000 B} | 2 cycles; X rows 1,500 / 0; sum tau 8,314 < n; chase 1,500 = V | `pieces refused` (main.rs:1280) | X1: only the sum fires. Confirmed |
| 44 (= RECONCILE 144) | ag-spi-math-basis reader | 2 cycles; X 3,000 / 0; sum 18,080 < 21,080; chase = V | `pieces refused` | X1. Confirmed |
| 902 | checker's eBWT {two comma texts} | 2 cycles; X 1,500 / 1,400; sum = n; chase 1,500 < 2,900 | **`chase refused` directly** (main.rs:1289), no harness assertion | X2: only the chase fires. Confirmed |
| 903 | checker's eBWT, p on the comma-free word | X on p's cycle = {p} only; sum = n; chase 1 < 1,501 | `chase refused` directly | X2 (RECONCILE's 305 shape). Confirmed |
| 45 (= 145) | ag-spi-math-basis reader | 2 cycles; X 3,000 / 800; sum = n; chase 3,000 < 3,800 | harness assert main.rs:1284 (wired 24,148 vs oracle 24,276); with final_n := 24,148, `chase refused` | X2. Confirmed |
| 105 (= 305) | spi-math-basis reader | X 19,999 / 1 (p alone on its cycle); sum = n; chase 1 < 20,000 | assert (134,857 vs 299,373); patched, `chase refused` | X2. Confirmed |

The harness defect is real and correctly classified. One refinement (minor m6): the oracle assertion fires only when
RLE1 content makes the consumer's wired length differ from unrle of the reference decode, which wraps p's cycle. The
checker's RLE1-free X2 columns (902, 903) reach the production chase guard in the unchanged harness. The proposed
spi--check s6.1 fix should name this trigger. W2 exactness defects with a concrete input: none, as RECONCILE says.

## 7. (f) Remaining mechanism

- **Genuinely different: yes.** The unit is the anchored phrase (1.154 z), not the separator return. It builds no
  Psi_X, no word dictionary and no run-graph walk, so N1, the walk price and the dictionary floors do not apply.
- **Cost window: right.** 14.1 ns a phrase on rule-4 (82.3 ms over 5.82 M phrases), about 11.2 anchored, 6.4-7.7 ns
  for the length after R10's 2.19 and one or two 1.33 ns probes. At the destination it is 0.10 ns (anchored Ag,
  rule-4) to 1.26 ns (s1). All match RANKING s5-s6 and destination-ledger s4.3. The anchored count x1 is 6.86 M on
  the TRAIN m-scale and 6.72 M as 1.154 x MODEL's z, a 2% difference that is immaterial.
- **Not new to the campaign.** The premise is W3-S1 (RANKING s6) and destination-ledger s13 item 1; it is new only
  relative to SPI. RECONCILE s7 should cite W3-S1 by name.
- **Falsifier: coarser than the existing decisive test.**
  - RECONCILE uses an average-probe rule: fail above ~5, earn an E1 kernel at <= ~2.
  - W3-S1 advances only if >= 90% of phrases have a length fixed by <= 2 held facts and the F2 working set fits
    under 1,147 KiB. It closes F2 if the minimum facts at >= 1.33 ns, plus R10 and the source probes, exceed 14.1 /
    11.2 ns.
  - W3-S1 also prices the consumer in E1 first (step 0). The 14.1 ns window rests on P11.2's VM-only K
    (7.2-8.1 ns a record), which may only reject, and each 1 ns a record moves the window by about 1 ns a phrase.
  - Adopt W3-S1's rules and step 0. RECONCILE's per-byte clause (>= 6.65 ns a byte, ~208 ns a phrase) and its
    cell-probe falsifier agree with W3-S1 (minor).
- **"Nothing genuinely different inside SPI": supported.** Every checkpoint mechanism re-derives the same first-return
  map and interval dictionary.

## 8. Findings and fixes

| id | severity | item | problem | fix |
|---|---|---|---|---|
| M1 | **material** | s0 item 2; s4.4 LB2-LB4, "Comparison to the lines"; s6.1 row 2; summary `full_constructor_floor_ms`; non-claim 5 | r x dfs2's average issue (73.6 Ir) is presented as a floor and as "the cheapest complete exact event". The same E1 gives chain steps at 21.6 Ir. Issue-only floors at r do not close (+52.10 merge free, +13.33 with the measured merge); "does not cover an event under ~20 Ir" understates the thresholds (62.5 / 40.5 / 25.0 Ir) | Relabel LB2-LB4 "dfs2-mix sensitivities (not floors)". Make LB5 (172.13 [94.23, 238.52], all-in, robust at both the average and the chain-step price) the count-based closure. Report the s2.1 table. Restate s0 item 2: "at the proved count the bar closure rests on measured all-in event prices; issue-only counting does not close it". Rename the summary field to "count-based closure: r x 11.07 = 172.13" |
| M2 | **material** | s5.2 reopen (1); s6.5 R1; s8.1 item 1; s8.3 item 5; summary `w2_corrections` and `stopped_or_narrowed` | R1 conjoins a 22-Ir, ~0-mispredict merge with the 0.589 / 1.08 ns walk budget computed for the 29.82 ms branchy merge: over-tight by 12.31 ms (0.43 ns an event) | R1: "merge at measured cost M and walk <= (53.83 - 6.35 - 0.83 - M) / 28.583 M ns an event all-in: 1.02 at a 22-Ir branchless merge (1.87 at r), 0.589 at the measured branchy merge (1.08 at r)" |
| m1 | minor | LB6 | pairs the per-block minimum 0.229 with the pooled 0.315 price | ">= 0.315 L2 misses an event pooled in the best of four replayed modes (0.589 ns), >= 0.229 per block (0.428 ns), tables only" |
| m2 | minor | s5.2, s6.5 R3, s8.3 item 4 | "retired into R1"; asserts one cause for 0.13 | "subsumed by R2"; give 0.166 r from the stated terms and both reconstructions |
| m3 | minor | non-claim 3 | "none is known" vs unique-prefix pruning (0.965 r) | "none is known that avoids spelling the singleton tails outside the walk" |
| m4 | minor | s6.3 (algebraic-reductions) | "every elimination order computes the same Psi_X" | "one-level chain law; multi-level order independence by iteration, not formalised" |
| m5 | minor | X1 row | "the only guard" | "the only SPI guard; block CRC is the backstop" |
| m6 | minor | X2 row; s8.3 item 2 | defect trigger unstated | "fires only when RLE1 edits make the wired length differ from unrle(reference T); RLE1-free X2 columns reach the chase (checker's 902, 903)"; add 901-903 to the malformed set |
| m7 | minor | s5.2 item 7 (Rice-coded Psi), LB8 | killed on L1d residency; range from 6 blocks | "an R1 candidate bound by random-access decode (unmeasured); 1.20-3.42x L1d on x1 TRAIN, 1.66-3.51x on DEV" |
| m8 | minor | s4.3 BCSC | hashing possibly charged twice | ">= 1,883.3-1,939.4 complete" |
| m9 | minor | s5.2 reopen (2), R2 | two prices for dictionary bytes (0.025 vs 0.62 ns/B) | state the frozen s4 line value as the bar price; 0.62 ns/B only as an output-write analogue |
| m10 | minor | LB10 | 37.39 MB vs 37.35 elsewhere | use 37.35 (immaterial) |
| m11 | minor | s4.1 working-set row | penalty side of s4 not mentioned | "a larger working set's induced cliff misses are uncharged by the frozen rule and bounded by <= 4.62 ms x1" |
| m12 | minor | s7 | falsifier coarser than W3-S1; premise not new | cite W3-S1; adopt its >= 90% / <= 2-fact rule, WS census and step 0 (E1 consumer K) |

No blocking finding. The survivor decision, the closure of the separator-parse family at the bar and as a
destination route, the counterexample synthesis, and the non-claims (in particular no universal inverse-BWT
impossibility) stand once M1 and M2 are applied.

## 9. Files and commands

- `check/cmd/ledger_check.py`: independent re-derivation of RECONCILE s4, the event-type split from spi--check's
  line-level E1, the corrected floors, R1 budgets, condition-(3) reconstructions and the s4 cliff value ->
  `check/out/ledger_check.txt`.
- `check/cmd/witness.py`: the checker's eBWT generator and cycle analyzer -> `check/out/cycles.txt`.
- `check/cmd/run_body.py`: fk2 checked and unchecked, ck checked, oracle `final_n` patch -> `check/out/rerun-own.jsonl`,
  `check/out/rerun-reader.jsonl`.
- `check/out/lean-axioms.txt`, `check/out/lean-sha256.txt`: Lean compile and axiom output for the copies.
- `check/cmd/COMMANDS.sh`: the exact sequence.
