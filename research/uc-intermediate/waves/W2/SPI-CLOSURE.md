# Separator-parse inversion (SPI): scoped closure, lower bounds and counterexample synthesis

Principal's synthesis, 2026-12-26. It closes the SPI family **for this campaign** on the evidence of W2 (integrated
check `spi--check.md`, consumer check `spi-consumer.md`, kernels `spi-forest-kernel.md` / `spi-cell-kernel.md`,
`retained-set-frontier.md`, `destination-ledger.md`, `RESCUE.md`, `RANKING.md`) reconciled with six independent
separator-parse checkpoints (`ag-reconcile/`: one reader file per checkpoint, `RECONCILE.md`, its adversarial check
`RECONCILE--check.md`). The check passed the reconciliation with two material and twelve minor corrections; all are
applied here (marked [M1], [M2], [m1]-[m12]). Units are x1 ms (MODEL s0). The bar is the frozen **9.80 ms x1 checked
net** (1.3x margin on added work); no free-constructor ceiling is used as a body anywhere below.

## Pins

| input | ref / file | tip or hash |
|---|---|---|
| W2 integrated SPI check | `waves/W2/spi--check.md`, FROZEN forecast | sha256 `1cfae921...5e63` |
| independent checkpoint | `research/spi-math-foundations` (`research/spi-foundations/`) | 9f1511b2 |
| independent checkpoint | `ag/spi-math-basis` (`research/permutation-product-probes/spi-math-basis/`) | c5561503 |
| independent checkpoint | `research/spi-foundations-lean-bounds` (`research/explorations/spi-foundations/`) | 84a2b8b8 |
| independent checkpoint | `research/spi-algebraic-reductions` (`research/spi-algebraic-reductions/`) | d7822bc1 |
| independent checkpoint | `research/spi-foundations` (`research/spi-foundations/`) | 62726e27 |
| independent checkpoint | `research/spi-math-basis` (`research/spi-math-basis/`) | ece9cba1 |
| Lean | 4.37.1 (commit 6be762c4), official release tarball | every checkpoint file recompiled twice (reconciler, checker): exit 0 |

Each tip was fetched by name and equals the owner's SHA. The reconciliation's exact script is
`ag-reconcile/workflow.js` (run wf_ca231cfb-0ad, 8 agents, 0 errors); its full return value is
`ag-reconcile/workflow-result.json`.

## 0. Verdict

1. **No exact net survivor; native lane empty.** The best complete, exact, malformed-safe SPI constructor in all seven
   records (W2 + six checkpoints) is W2's B1 with the arena guard: a run graph built by one sequential merge, a forward
   depth-first trie walk and a per-emit CAP guard, at **393.16 [219.65, 557.94] ms x1**. With the checked consumer
   (23.57 [18.29, 35.55]) its checked net is **-431.33 [-665.32, -106.62]** (1.0x -306.31), against an admission
   line of **53.83** (77.05 at 1.0x).
   - No checkpoint contains a cheaper *complete* constructor.
   - Substituting the one cheaper checkpoint primitive that could compute the same term, a measured branchy merge
     proper at 29.82 against merge3's 63.80, gives 359.18 and -387.15. Its interface to the walk is unverified.
   - The most favourable all-in figure any checkpoint supports at measured prices is 181.80, checked -156.56. That is
     the chain-collapse route with an assumed core term, a fragment composite.
2. **The full constructor is charged.** Front run records, the merge, every forward event, the dictionary, the pieces
   and their ordering, every guard and the consumer are all charged: wiring, chase, spelling B and the
   dictionary-level RLE1 edit.
   - Working set: 1,591 KiB a block beside the 0.88 MiB output is above Open's ~1,464, so the frozen s4 rule credits
     nothing, and nothing is credited twice.
   - Traffic: at least +2.37 B/B.
   - [m11] The frozen s4 rule has no penalty side. The cliff misses a larger working set induces in other stages are
     uncharged, and are bounded by the whole-cliff value, at most 4.62 ms x1.
3. **Count-based closure [M1].** Every forward cell-refining constructor needs E_fwd >= r events (section 2, LB1). At
   the cheapest measured **all-in** price of a complete exact event, the walk alone costs **r x 11.07 = 172.13 [94.23,
   238.52] ms x1**, 3.2x the admission line (LB5). The figure holds at both the dfs2 average (11.07 ns) and the chain
   step (11.24 ns).
   - Issue-only counting does **not** close the family at the proved count. Chain steps issue only 21.6 Ir (1.107 ns),
     and at r events that floor clears the bar (section 2, table).
   - So the closure at the proved count rests on measured all-in event prices, which include misses and mispredicts.
     It does not rest on counting alone.
4. **Semantics agree; there is no W2 exactness defect.** The six Lean models are consistent with one statement of SPI
   (section 3). Every adversarial witness of the six checkpoints maps to a W2 guard or needs none (section 4).
   - The one W2 defect found is in the test harness. An oracle-only assertion in the E1 consumer port fires before the
     production chase guard on some multi-cycle columns, and the malformed driver reports it as a mismatch.
   - Two checkpoint prototypes have their own defects: a panic on a word over 64 KiB, and an induction kernel that
     accepts malformed columns and runs a quadratic schedule.
5. **Destination.** SPI adds **0 ms x1 of incremental gain**: no positive checked element and no body. It is **not a
   route to 83.88 ms at ten workers**. Even at a free constructor the lane left is 84.5 ms, against 76.2 at the most
   generous destination corner, and its traffic moves the wrong way (section 7).
6. **Remaining mechanism.** Nothing genuinely different remains inside SPI. Every mechanism in the seven records
   re-derives the separator first-return map and its interval dictionary. The one genuinely different open frame is
   **copy-length acquisition for the anchored copy-phrase parse** (F2), which is W3 seed S1 (section 9). By owner
   instruction, no further wave is spent on SPI variants.

## 1. What is closed (scope)

The closed family is the **separator first-return map with its interval dictionary**:
- for X = {L-rows with L in a separator class} + p, the map Psi_X (an interval exchange in X-rank coordinates);
- its return-word dictionary;
- every exact constructor of it built from the column.

Members examined, all STOP:

| member | binding (complete, measured unless stated) | source |
|---|---|---|
| forward run-forest DFS (sequential merge + trie walk; B1, guarded fk2) | 393.16 ms x1; 11.07 ns an event + 4.10 ns a run; issue alone 153.4 ms | W2 spi--check s3.3, s6.2 |
| cell DFS (K-iii), bucket worklist (K-ii), lean cell floor, level-synchronous (K-i, B3), chain compression and fast-forward (B2) | 552.8 (K-iii checked); the others above 77.05 by their own floors | spi--check s8.1; spi-cell-kernel; spi-forest-kernel |
| 1->1 chain contraction (an independent E1 of a B2 member) | 1,138-1,345 ms at W2 conventions (686.1 at the checkpoint's); >= 113 at the cheapest measured price of every term; its out_deg == 1 core >= 106.5 | spi-math-foundations, reader + RECONCILE s5.2 |
| chain collapse with a 12-lane relay chase | 132.52 ms of measured fragments before any core, dictionary or pieces; 181.80 all-in with an assumed core (checked -156.56) | spi-math-foundations |
| two-sided WordIET elimination to X_c, any order | 0.993 r eliminations = 15.44 M x1 = 5.79x Open's 2,668,970 steps; 105-142 ms at Open's own 6.8-9.2 ns step; break-even 0.94 ns a step checked | spi-math-foundations / spi-foundations |
| byte-class Schur complement (Rauzy-type) induction of the run IET onto X_c (v1, v2) | complete >= 1,883.3-1,939.4 ms [m8]; 48.2-63.4 ns an output against a 1.548 ns budget; WS ~3.2 MiB; >= +14.5 B/B; v2 accepts malformed columns; quadratic schedule on encoder-producible input | spi-algebraic-reductions |
| X-absorbing interval doubling | 6.89-7.31 r active pieces written; dead above 0.157 ns a piece once the merge proper and fixed terms are charged | RECONCILE s5.2; check s3 |
| degree-1 state elimination | 1.09-1.13 r random splices; needs <= 0.99 ns a splice, below an L2 gather | same |
| composition: Psi_X induced from Open's Psi_R (or Psi_R' with R' = R u X_c); BCSC is the same induced map from the free run IET | 19.36 M exact induction events; needs <= 0.94 ns an event (0.35 with copy-on-branch) | W2 spi-consumer, RSF-2 |
| retained-set frontier (byte classes, multi-byte greedy, hybrids with thin rows, depth caps, run heads, per-block class choice) | peak break-even 1.867 ns a cell all-in at ',[' against 11.07 measured; per-block oracle <= +0.10 ms | W2 retained-set-frontier |
| separator-set and representation variants: dual Y_c, multi-separator towers, two-level parses, two-byte separators, psi^k jumps, permutation-only Psi_X, unique-prefix pruning | dual -3.5% events but a new RLE1 refusal; two-level walk alone ~250-281 ms; psi^k >= 2.73 r pieces; pruning leaves 0.965 r events and spells singleton tails outside the walk; each dominated through LB5 or the measured bodies, not through N1 at an issue-only price [M1] | RECONCILE s5.2 |
| Rice-coded Psi | [m7] not closed by residency alone: the table (6.58 b a run, 39-112 KiB a block, 1.20-3.42x L1d on x1 TRAIN, 1.66-3.51x on DEV) fits L2. Its binding term is random-access decode, unmeasured. It is an R1 candidate that must meet R1's per-event budget | same; check m7 |
| oracle structures (minimal DAFSA 0.934 r edges, unique-interior bytes 0.783 r, mixed P_L / P_F cover 0.797 r) | budgets only; each presupposes the dictionary | RECONCILE s5.2 |

Regimes: c = ',' was built and E1-priced. The other classes have E0 laws and model prices only: 10 single bytes, ':',
',:', ',[' and '"'. Corpora: Wikidata x1 TRAIN and HELD (233 blocks), and distinct DEV and HELD (119 blocks). Prices
are i9-10900K ten-worker MODEL prices with fresh output.

## 2. Scoped lower bounds

| # | statement | x1 ms | model and class | proved or measured | does not cover |
|---|---|---:|---|---|---|
| LB1 | E_fwd >= r for every retained set X; measured 1.838 r TRAIN (>= 1.226 r per block), 1.947 r x1 HELD, 2.17 r distinct HELD | count | events are cells of a common refinement of the destination L-runs (every forward cell-refining walk) | proved as a counting lemma in four Lean files (`cell_refinement_lower_bound`, `bwd_cells_ge_max`, `distinctPairs_ge_max`, `common_refinement_bounds`); the instantiation to the run graph is argued (W2 RSF N1); none of the four mentions an algorithm or a cost | constructors whose unit is not a cell (per word, per piece, per Patricia node) |
| **LB5** | **r events x the cheapest measured all-in exact event (11.07 [6.06, 15.34] ns; chain step 11.24)** | **172.13 [94.23, 238.52]** (walk alone; admission 53.83) | the measured event mix of complete exact kernels | proved count x E1 | an event under ~1.02 ns all-in (R1) |
| LB6 [m1] | walk memory: >= 0.315 L2 misses an event pooled in the best of the four replayed modes (0.589 ns), >= 0.229 per block (0.428 ns) | 16.84 [7.37, 28.10] at 1.838 r | deterministic LRU replay of the walk's two tables at E1 geometry, depth-first and level order, K and F layouts; tables only, a lower bound on misses | measured replay, 7 TRAIN blocks | schedules whose accesses are L1 hits by construction (none known) |
| LB8 | working set: no run-indexed random-access table fits 32 KiB L1d on any of the 352 blocks; every measured or derived SPI layout exceeds the 1,147 KiB s4 credit line (B1 1,591; minimal tables >= 1,339; chain route ~1,734; contraction 2,684; BCSC ~3,277) | credit 0 (the whole cliff <= 4.62) | MODEL s4, E0 sizes | arithmetic | a different line value (E3) |
| LB9 | elimination: >= 0.993 r eliminations (max_width order; other orders leave self-loop nodes) x 6.8-9.2 ns; BCSC >= 0.92 r outputs x 48.2 ns | 105.0-142.0; 1,130.6 | elimination schedules as implemented | E0 x MODEL / E1 | a proved minimum elimination count (not shown) |
| LB10 | dictionary without deduplication by construction: one hash intern a distinct word at 65-75 ns; per-byte LF-step spelling even with free word starts >= 6.65 ns a byte (288 ns a word) | 56.1-64.7; >= 248.6 | MODEL hash price; E1 spelling kernel | MODEL / E1 | a copy-class word source (none proposed) |
| LB11 | input read: r x 0.38-0.66 ns | 6.0-10.3 | E1 read kernel | trivial | - |

**Why LB5 and not an issue-only floor [M1].** The checker split dfs2's line-level E1 run (24 TRAIN blocks, 2,921,098
events, 43.6% of them chain steps) into its two event types:
- chain steps: 21.6 Ir, 0.376 mispredicts, 0.904 D1 misses and 0.455 L2 misses, i.e. 1.107 ns of issue and 11.24 ns
  all-in;
- other events: 116.1 Ir, i.e. 5.94 ns of issue.

At r = 15.549 M events, plus 3.25 ms of fixed terms without the front and the cheapest guard (0.83):

| floor at r events | constructor | checked net | closes the bar? |
|---|---:|---:|---|
| dfs2 average issue (73.6 Ir), merge free: a sensitivity, not a floor | 62.67 | -1.70 | yes |
| chain-step issue, merge free | 21.29 | **+52.10** | **no** |
| chain-step issue + measured branchy merge proper (29.82) | 51.11 | **+13.33** | **no** |
| chain-step issue + a 22-Ir branchless merge (17.51, unmeasured) | 38.80 | +29.34 | no |
| chain-step issue + merge proper + pooled replayed walk memory (0.589 ns) | 60.27 | +1.43 | yes, by 8.4 |
| chain-step issue + merge proper + per-block minimum memory (0.428 ns) | 57.77 | +4.68 | yes, by 5.1 |
| chain-step issue + merge proper + chain-step measured mispredicts (1.374 ns) | 72.47 | -14.43 | yes |
| chain-step issue + 22-Ir merge + pooled memory | 47.96 | +17.43 | **no** |
| **LB5: r x 11.07 all-in (walk alone)** | **172.13** | far below | **yes, robustly** |

Issue-only break-even at r events is an average of 62.5 Ir an event with the merge free, 40.5 with a 22-Ir merge and
25.0 with the measured merge. dfs2's own chain steps already sit at the last threshold. The closure is therefore
stated on measured all-in prices (LB5, the measured bodies), with the residual window named in R1 (section 6).

## 3. Unified reference semantics (consistent with all six Lean models)

- **Input.** A column L in [0, 256)^n with 1 <= n <= 900,000 and a primary 0 <= p < n (admission). For a bzip2 block,
  L is the BWT of the RLE1-encoded text T' and F is L sorted.
- **LF and psi.**
  - Counts: C[b] = #{j : L[j] < b}, and LF(i) = C[L[i]] + #{j < i : L[j] = L[i]}. Equal bytes keep row order.
  - LF is a bijection for every L, valid BWT or not, and psi = LF^-1.
  - psi is increasing on each F bucket, and LF on each byte class of L.
- **Decode.**
  - T'[t] = F[psi^t(p)] for t < n. The walk wraps around p's cycle; a valid periodic u^k has k cycles and still
    emits u^k.
  - Output = unrle1(T'), then the CRC.
- **Separator set.** X = {x : L[x] = c} + {p}, with V = |X|. The X-rank is the rank in row order.
- **First return.**
  - tau(x) = min{k >= 1 : psi^k(x) in X}, and Psi_X(x) = psi^tau(x)(x).
  - The return word is w(x) = F[x] ... F[psi^(tau-1) x].
  - Psi_X is a bijection of X for every L.
  - Tower law: return words concatenated along Psi_X spell the psi walk.
- **Primal word parse.**
  - Words end at their first c and are prefix-free.
  - Two exceptions are single rows: the p-word, and the **wrap word** (the return landing on p, which has no
    terminal c).
  - The wrap word can be a strict prefix of another word and can sit inside another word's X-rank interval.
- **Interval exchange.**
  - Pieces are (dom, img, w, word id), maximal with consecutive domain ranks, consecutive image ranks and one word.
  - Same-word buckets are contiguous and monotone wherever the walk avoids p.
  - The piece count equals the word-level BWT run count (762,352 on TRAIN), stated in prose and not formalised.
  - For a single byte c, the X_L to X_F coordinate change has at most 3 shift pieces. For a multi-byte class it can
    have V.
- **RLE1, word-local law (primal parse only).**
  - If T' has no run of 4 or more c bytes, every quartet and its count byte lie inside one word. Decoding each
    distinct word from the reset state is then exact, so RLE1 becomes a per-word dictionary edit.
  - G1* enforces the premise. It is necessary (`,,,,\x00`) and sufficient on bounded streams (0 violations in 343,383).
  - G1* is conservative: it refuses some safe inputs (three commas at T'[0] or across the wrap; `xxxx,,,,a`).
  - The law fails for the dual (cut-before-c) parse.
- **Single-cycle certificate (paper proof, RECONCILE s1.4).** psi is one n-cycle **iff** Psi_X is one V-cycle (the
  chase from p takes V steps) **and** sum over X of tau = n (W2: sum over pieces of w x rawlen == n). Each half has an
  admissible counterexample that only the other catches. The Lean files prove only halves.
- **Conventions** that differ across models and are resolved: orientation (walk from p, or from lf(p)), word side
  (primal, LF order, separator-initial), and p in X (one model excludes it). Refusing periodic blocks in the
  references is a fallback contract, not bzip2 semantics: the composed decoder recovers bzip2 semantics by falling
  back to Open.

No Lean file contains a cost semantics, an event bound for an algorithm, an inverse-BWT round trip, the general RLE1
word-local law, or the guard pair in W2's exact form. Every economic statement in the checkpoints lies outside their
proofs.

## 4. Counterexample synthesis

The fifteen phenomena collected from the seven records (deduplicated table: `ag-reconcile/RECONCILE.md` s2, with the
checker's re-runs in `RECONCILE--check.md` s6) fall into four groups:

1. **Cycle structure.** Psi_X alone cannot certify the decode.
   - X1, a psi-cycle with no X row: caught only by the sum guard (the block CRC is the backstop [m5]). Admissible
     columns: 144 (n 21,080), 240, 303 (n 79,776), and the checker's 901.
   - X2, several cycles each holding X rows: caught only by the chase single-cycle guard. Columns: 145, 241, 256, 304,
     305 and the checker's 902, 903. Lean has `[44,44,44]`, which passes the sum and fails the chase.
   - Valid periodic blocks are multi-cycle and fall back to Open.
2. **RLE1 orientation.**
   - Word-local RLE1 needs the primal parse and no comma quartet.
   - The cases are: G1* necessary (`,,,,\x00`); G1* conservative (`xxxx,,,,a`); the dual parse broken (`xxxx` | `,a`);
     a count byte ',' harmless (column 141, exact, the first end-to-end count-44 test).
3. **The wrap word.** The one return landing on p breaks the prose claims "every word is one X-rank interval" and
   "words are prefix-free", but not exactness. Columns 401 and 402 are exact.
4. **Resource bounds.**
   - Comma-dense valid text overflows an unguarded arena (W2 cases 30-36; case 36 lies inside Open's r/n admission
     band).
   - Words over 64 KiB overflow path buffers.
   - Induction schedules go quadratic on encoder-producible blocks.
   - Each needs a work or size cap with a refusal on the priced path.

**W2 exactness defects with a concrete input: none.**

**W2 tooling defect (errata, section 8).** The E1 consumer port's oracle-only assertion fires before the production
chase guard on columns 145, 241, 256 and 305, and the malformed driver reports `MISMATCH`.
- [m6] The assertion is `fin == final_n`, ck main.rs:1284.
- It fires only when RLE1 edits make the wired length differ from unrle of the reference decode, which wraps p's
  cycle.
- RLE1-free X2 columns (902, 903) reach the production guard unchanged.
- With the oracle set to the consumer's own wired length, all four columns end in `chase refused`.

**Checkpoint defects.**
- The `research/spi-foundations` prototype panics on a 70,000 B word: `range end index 65541 out of range for slice of
  length 65536`.
- The BCSC v2 kernel returns a wrong map without refusal on malformed columns, and has a quadratic schedule.

**Not a lower-bound witness.** The adversary pairs `ax,by,` / `az,by,` were presented as an Omega(r)-time witness.
They prove only that different inputs differ: r is 6 and 8 for every k.

## 5. Mathematics preserved (what each file really establishes)

These are kept as research. None is a cost theorem.

- **`research/spi-math-foundations`, `SpiSpec.lean`** (59 theorems):
  - the exact first-return semantics for an arbitrary column (`firstReturn_spec`);
  - Psi_X is a permutation for every L (`lfX_psiX`, `psiX_injective`);
  - the spelling tower law (`spellPsiX_eq_spellPsi`);
  - single-byte word structure and prefix-freeness;
  - the same-word sandwich (`psi_sandwich`, `psiX_same_word_mono`, with its p-avoidance hypothesis).
  - Its 11 `#guard` witnesses run compiled code. The reader re-proved all 11 with `decide +kernel`.
- **`ag/spi-math-basis`, `SpiMathBasis.lean`** (37):
  - the first-return decomposition for any permutation and labels (`spiReadout_eq_psiWalk`);
  - a realisable hidden-cycle counterexample (`hidden_cycle_counterexample`, L = `badc`);
  - the primal/dual RLE1 asymmetry on explicit instances, with the append law after a completed quartet.
- **`research/spi-foundations-lean-bounds`, `SpiFoundations.lean`** (49):
  - tour equivalence for any finite permutation (`spi_tour_eq_psi_walk`);
  - single-cycle coverage (`spi_covers_all_of_single_cycle`);
  - separator-word prefix-freeness and LF counting laws;
  - refinement cardinality (`bwd_cells_ge_max`), the formal core of LB1 for refining constructors.
- **`research/spi-algebraic-reductions`, `SPI.lean`** (30):
  - the stable-LF characterisation (`lf_lt_lf_iff`);
  - the psi same-prefix order law that makes Psi_X an interval exchange;
  - the one-level elimination-chain law (`elimChain_isFirstReturn`, `elimChainWord_eq_rawWord`): first returns to S,
    chained until X is entered, equal the first return to X, with concatenated words, for any map.
  - [m4] Order independence over multi-level schedules follows by iteration and is not formalised.
- **`research/spi-foundations`, `SpiFoundations.lean`** (16):
  - soundness of decoding by repeated first returns, given success (`decodeByReturns_eq_walkLabels`);
  - the pigeonhole refinement bound (`cell_refinement_lower_bound`).
- **`research/spi-math-basis`, `SpiRef.lean`** (50):
  - stable-LF bucket laws;
  - word-lex = byte-lex for c-terminated words;
  - the orbit-length certificate (`psi_cover_eq_n_iff_surjective`).
  - The reader's extension `SpiRefPlus.lean` (not a checkpoint file) adds that the sum guard alone is necessary, not
    sufficient, and that Q' <= 3 holds for single bytes only.
- **This campaign:**
  - the paper proof of the single-cycle guard pair (RECONCILE s1.4);
  - the bounded exhaustive checks of G1* (0 / 343,383) and of the guard pair (0 / 63,972);
  - W2's E0 laws: N1 events >= r, N2 forest of chains with branchings <= 0.219 r, N3 exchange rate >= 2.07 ns a saved
    event, the RLE1 word-local law under G1*;
  - the measured E1 event mix of the forward walk.

**Open formal items** (research value, no wave):
- a Lean proof of the guard pair in W2's form;
- a refinement from an executable eliminator to the chain law;
- the general RLE1 word-local law under G1*;
- a word-level BWT object with "pieces = L_word runs";
- a cost semantics in which LB1 becomes a time bound.

## 6. Reopen conditions that remain (no wave scheduled)

- **R1 [M2].** E1 on TRAIN, malformed-safe, of a forward exact constructor whose merge has a measured cost M and whose
  walk costs at most **(53.83 - 6.35 - 0.83 - M) / 28.583 M ns an event all-in**:
  - **1.02** at a 22-Ir, zero-mispredict branchless merge (17.51 ms): 1.87 at r events, 1.83 at the 1.0x line;
  - **0.589** at the measured branchy merge proper (29.82 ms): 1.08 at r, 1.40 at 1.0x.
  
  Its per-event accesses must be L1 hits by access order rather than run-indexed gathers, for example Rice-coded Psi
  with a decode that fits the budget. Both budgets sit at or below Open's own 12-lane chase hop (1.10 ns), and against
  a measured 11.07 ns event.
- **R2 [m9].** A constructor whose work is per distinct word (<= ~62.4 ns, 0.863 M x1) or per piece (<= ~34.1-34.7
  ns, 1.577 M raw / 1.553 M maximal), all-in. All-in includes:
  - one r-scan;
  - a flat deduplicated dictionary from a copy-class source, priced at the frozen s4 line value (~3 cycles a line,
    0.025 ns a byte, 0.92 ms for 37.35 MB). The 0.62 ns a byte DRAM output-write price, which would give 23.2 ms, is
    only an analogue;
  - no per-byte LF or psi steps (>= 6.65 ns a byte measured) and no hash dictionary (>= 56.1 ms);
  - X-rank images for the pieces;
  - a working set under 1,147 KiB for any traffic credit.
- **W2 condition (3) [m2]** ("events <= ~0.13 r") is **subsumed by R2**. Below r the only units are pieces (0.10 r)
  and words (0.056 r). The stated terms give 0.166 r, not 0.13. Two reconstructions give 0.130 or 0.133, and no single
  cause is asserted.
- **Composition.** At most ~0.35 m induction events at <= 1.10 ns, or <= 0.94 ns an event all-in. Distinct blocks also
  need <= 1.79 ns per Open visit (measured 22.65).
- **Checks every future SPI body must pass, on the priced path:**
  - comma-dense valid text (W2 cases 30-36);
  - X-free hidden cycles at V >= 256 (144, 240, 303, 901);
  - non-periodic multi-cycle columns with X on every cycle (145, 241, 256, 304, 305, 902, 903);
  - a count byte ',' inside words (141);
  - the wrap word inside another word's interval (401, 402);
  - words over 64 KiB;
  - encoder-producible separator-free RLE1 count chains;
  - harness oracle assertions classified apart from production mismatches.

None of R1, R2 or the composition clause names a mechanism. Each is a price that no measured kernel approaches, by
7-11x. The owner's instruction stands: none gets another wave.

## 7. Destination-feasibility ledger: incremental gain against a route to 83.88 ms

A useful incremental gain is a positive checked net: a composition element, or a body at >= 9.80. A route to the
destination needs 108.8-130.1 ms x1 of CPU saved **and** traffic <= 3.39 B/B (2.55-2.73 if the fault-traffic
coupling transfers).

| item | incremental gain at the bar (checked net, x1 ms) | route to 83.88 ms at ten workers | traffic | kind |
|---|---:|---|---|---|
| B1 guarded, the best complete exact SPI body | -431.33 | no | >= +2.37 B/B | STOP body |
| B1 with the measured merge proper | -387.15 | no | same | a hypothetical cost cut inside a STOP body |
| chain-collapse route, the best checkpoint composite | -156.56 | no | WS ~1,734 KiB, no credit | fragment with an assumed term |
| BCSC; 1->1 contraction; WordIET elimination | -2,441; <= -1,400; <= -56.7 | no | >= +14.5; >= +7.53; - | STOP |
| SPI consumer at a free constructor | ceiling 79.78 checked (86.85 at 1.0x), **not a body** | no: 84.5 ms of lane left against 76.2 at the most generous corner | consumer WS 532 KiB | ceiling only |
| W2 in-scope positive elements (cables 4.63, FWA 1.60, overlay S4 0.72, Body A ~0.4; none SPI) | <= ~6.5 composed at c = 0.88 (2-6% of the gap) | no | S3 3.354 / S4 3.147 B/B (unchecked) | sub-bar elements |
| copy phrases F2 (not SPI) | open at the bar only: 14.1 ns a phrase window (rule-4) | essentially closed | unknown | the one open frame (section 9) |

**SPI contributes 0 ms x1 of incremental gain and no destination route.**

## 8. Records changed, and errata to frozen W2 files

`spi--check.md` and the other W2 files are frozen evidence and are not edited. Their errata are recorded here and in
`model/CLOSURES.md`.

- **spi--check s4.** The constructor's g1 flag is "no one-byte ',' word" (fk2 main.rs:1441), the stricter G1. G1* is
  the consumer's test, not "comma run >= 4 in the dictionary".
- **spi--check s6.1 / `tools/malformed_run.py`.** Classify the oracle-only `assert_eq!(fin, s.final_n)` (ck
  main.rs:1284) apart from production mismatches. The trigger is stated in section 4. Add columns 141, 144, 145, 240,
  241, 256, 303, 304, 305, 401, 402 and 901-903 with their outcomes.
- **spi--check s6.4.** The psi-cover sum guard is necessary, not sufficient. With the chase single-cycle guard it is
  the exact single-cycle certificate, and each half catches one class (X1 / X2).
- **spi--check s8.3.** Reopen (1) becomes R1 above [M2]. Condition (3) is subsumed by R2 [m2]. "Records <= ~4 B a run
  so the walk fits L1" is inconsistent: 4 B a run is ~255 KiB, which is L2. The residency clause is restated in R1.
- **spi--check s3.3.** The front term's hi is 13.2 ms if fusion into the front fails (a measured standalone count +
  scatter, unchecked). The forward event count is 14,031,293 (dfs2) against 14,031,173 (W1 fwd_build): +120 from the
  p-cell convention.
- **spi-consumer s3.1.** Add "a count byte ',' followed by three commas" to G1*'s safe false refusals.
- **retained-set-frontier N1 wording.** "Each psi piece holds a cell" should name destination L-run classes: psi slope
  pieces can number below r by at most the 255 bucket boundaries.
- **W1 interval-maps and spi-forest-kernel s2.** "Each word's origins form one X-rank interval" holds except for the
  wrap word. Exactness and the root-chunking bound are unaffected.
- **MODEL Corrections.** The E1 level mapping (with LL = 256 KiB, the LL count is an L2 miss), the s4 whole-cliff
  value (<= 4.62 ms x1) and the newly measured primitives. Appended to `model/MODEL.md`.

## 9. The remaining genuinely different mechanism: copy-length acquisition (F2, anchored parse)

This is W3 seed S1 (`RANKING.md` s6; destination-ledger s13 item 1) [m12]. It is new relative to SPI, not to the
campaign.

- **New premise.** In the anchored parse, every copy source is one of the decoder's own earlier phrase starts:
  3,367,101 records on TRAIN = 1.154 z, a mean of 31.3 B a phrase. The premise is that the copy length l =
  LCP(target suffix, source-anchor suffix) can be obtained from facts a row-sparse decoder already holds, in a bounded
  number of probes, without stepping rows or comparing bytes. Those facts are the held anchors' ranks and times, their
  own phrase extents, and run-table facts at the two rows.
- **Why it is not the interval dictionary.**
  - Its unit is the phrase (~0.44 r), not the separator return.
  - It builds no Psi_X, no word dictionary and no run-graph walk, so LB1, LB5 and the dictionary floors do not apply.
  - Its binding unknown is one LCP value a phrase.
  - None of the six checkpoints examines anchors, predecessor queries or LCP acquisition. The only bearing number is
    the measured per-byte LF-step price (>= 6.65 ns a byte, ~208 ns a phrase), which re-closes length by stepping.
- **Cost window.**
  - At the bar: 14.1 ns a phrase on rule-4 for length + source + resume (~11.2 anchored after the +15% records). After
    R10's proved 2.19 ns resume floor and one or two 1.33 ns source probes, that leaves **<= ~6.4-7.7 ns for the
    length**, about 5-6 L2 probes.
  - At the destination, only in the generous corner, where every non-lane family is at its overlapping paper ceiling:
    ~0.10 ns (rule-4) to 1.26 ns (s1 basis).
  - The window rests on P11.2's VM-only consumer price K (7.2-8.1 ns a record). Each 1 ns a record moves it about
    1 ns a phrase.
- **Falsifying experiment (W3-S1's decisive test, adopted whole).**
  0. **E1 consumer first.** Measure a wild-copy LZ77 consumer on the anchored records under Cachegrind at i9 geometry,
     replacing the VM-only K.
  1. **E0 census on TRAIN.** Extend `destination-ledger/anchored.py`, using sa and lcp as oracles only. For each
     anchored copy, record:
     - the L-run and F-bucket boundaries the co-travelling pair (isa[target], isa[anchor]) crosses before divergence;
     - the share of copies whose l is fixed by <= 1 or <= 2 held facts (distance to the pair's next run boundary,
       run-head PLCP-type facts);
     - the F2 working set (run table + anchored records + anchor bit vector) against the 1,147 KiB line.
  2. **A cell-probe bound in R10's RS-mem model with l not given.**
  
  Verdicts:
  - **F2 closes at the bar** if the minimum facts a phrase at >= 1.33 ns each, plus R10 and the source probes, exceed
    14.1 ns (greedy) or 11.2 (anchored), or if any per-byte step is needed.
  - **The destination's last corner closes formally** if they exceed 0.10-1.26 ns.
  - **Only if >= 90% of phrases have a length fixed by <= 2 held facts and the working set fits** does F2 earn a
    constructor-first E1 body.
  - A known partial: precomputing co-travel depth over the run-boundary forest costs >= 0.90 r x 1.10 = 15.3 ms x1
    (RESCUE s4.6). That fits the bar window (~44-53 ms for the length over ~6.9 M anchored phrases) but not the
    destination window.

## 10. Non-claims

1. **No universal inverse-BWT impossibility.** Open is itself an exact inverse BWT. These results bound one family of
   intermediate representations: the separator first-return map with its interval dictionary.
2. No claim that every exact SPI constructor costs more than 53.83 ms x1:
   - the count bound covers forward cell-refining constructors;
   - the price floors are measured on specific kernels;
   - the elimination counts are not proved minimal.
3. [m3] No constructor is known with fewer than r events and a non-cell unit that avoids spelling the singleton tails
   outside the walk. Unique-prefix pruning reaches 0.965 r by spelling them there.
4. The Lean "Omega(r)" statements prove that different inputs differ, not a time bound. No Lean file contains a cost
   semantics.
5. [M1] At the proved count, issue-only counting does not close the family. The closure rests on measured all-in event
   prices (LB5) and the measured complete bodies.
6. Scope: c = ',' built and E1-priced. The other censused classes have E0 laws only. Corpora are Wikidata x1 and
   distinct. Prices are i9-10900K ten-worker MODEL prices with fresh output.
7. The 79.78 free-constructor figure is a ceiling, never a body. No part of this closure uses it.
8. Working-set statements are about measured or derived layouts. The Rice length is achievable, not an entropy floor.
9. No claim that a branchless merge, or a Rice decode within R1's budget, is impossible: both are unmeasured.
10. Nothing here bears on the copy-phrase frame beyond the per-byte stepping price.

## 11. Files and witness commands

- `ag-reconcile/witnesses/counterexample-columns.tar.xz` (+ sha256, README): every admissible-size counterexample
  column cited in s4 and s6 (141-402, 901-903, 44, 45, 105), preserved from the scratchpad.
- `ag-reconcile/<slug>.md` + `ag-reconcile/<slug>/`: one reader per checkpoint, with its Lean recompile, axiom audit,
  witnesses re-run on the campaign captures, primitive costs by evidence class and ledger map.
- `ag-reconcile/RECONCILE.md`, `reconcile/cmd/{ledger.py, gather_witnesses.py, w2_patch_final_n.py, COMMANDS.sh}`,
  `reconcile/out/`.
- `ag-reconcile/RECONCILE--check.md`, `check/cmd/{ledger_check.py, witness.py, run_body.py, COMMANDS.sh}`,
  `check/out/{ledger_check.txt, lean-axioms.txt, lean-sha256.txt, cycles.txt, rerun-*.jsonl}`.

```sh
# from the repo root; SCRATCH = the session scratchpad (literal paths in the COMMANDS.sh files)
python3 -I research/uc-intermediate/waves/W2/ag-reconcile/reconcile/cmd/ledger.py          # every composite, floor, budget
python3 -I research/uc-intermediate/waves/W2/ag-reconcile/check/cmd/ledger_check.py        # independent re-derivation, M1 table, R1 budgets
lean <copy of each checkpoint .lean>                                                       # Lean 4.37.1: exit 0, standard axioms only
FK=fk2 python3 -I research/uc-intermediate/waves/W2/spi--check/tools/malformed_run.py $SCRATCH/rec 141 144 145 240 241 256 303 304 305 401 402
python3 -I research/uc-intermediate/waves/W2/ag-reconcile/reconcile/cmd/w2_patch_final_n.py $SCRATCH/rec 145 241 256 305   # -> 4 x chase refused
```
