# INV1 cell: identifiers (identifier streaks: 42.59% of m on x1, GUIDs and SHA-1 hex, 68% in L runs of length 1)

Inventor worker of `explore--paid-inversion-climb`, cell **identifiers**. Build-free: Python 3 + numpy on the shared
captures only. Pins: decoder `10ffe9de12b6` (`/home/user/scratch/pic/base/src`), #3940 head `3e28f5db`, captures per
`../../captures/MANIFEST.json`. Status: **complete**. Three candidates: one cell STOP (ID-A) and two new bodies, both
below the bar (ID-B, ID-C).

Evidence classes stay separate. PROVED means a Lean statement (file:line) or an exhaustive check on the 16 captures.
PRICED means counts times measured prices, with the derivation written out. UNKNOWN is marked. All ms are x1 CPU ms
over the 233 Open blocks (bar 10.58). Shares measured on the 8 x1 captures are applied to the x1 totals as shares of
identifier visits or of literals, never of m, because the capture sample over-weights x1-b270 (0.81 of its m is
identifiers). Held-out figures are per 209.7 MB of held-out output, from the 8 dev captures (m/n 0.2247, identifier
visits 36.57% of m: 17.23M against 11.31M on x1).

## 0. Prior records read for this cell

| direction | records | binding cost | ceiling (x1 ms) |
|---|---|---|--:|
| one-level literal pairs | L249 (`bipartite1Elim` at wiring, m -19.79%), L250, L251, L276, W3 (`map/stops-c.md:423-477`, `map/theory-structure.md` C1-C2) | CONSTR + SHARE: the constructor costs 0.242 ns/row (1.22 ns a removed visit); the measured saving is only 1.93 ns a removed visit (chase 1.39, spelling 0.54) | 10.1 free, about 4 paid |
| literal-chain contraction, alphabet-DAG | theory-data C3; live.md alphabet-DAG STOP (constructors +0.559 to +1.931 ns/m against 0.872); closure decay (descents 0.80% -> 3.3% -> 25.6% from Psi_m to Psi_m^4) | CONSTR: needs a one-level constructor <= 0.34 ns/m | 19.5 measured screen, not reachable |
| copy sources (twins) | #4010 twin copies (19 ms priced; rank logging, reverse scatter and probes 71.7 ms against 17.6) | BOOK | none |
| chase residency, SIMD 16-code spelling | theory-data C4, C2 | residency; spelling does not scale with codes | <= 7.3; 5.6 |
| MTF move | c1 (`INV1/mtf.md:104-135`: move floor 9 AVX2 slots, needs <= 6.34), L58/L62/L73 (s<17 branch 15-17.5% mispredicts, two-tier LUT16 +17.3%), #3930 gated multi-literal, c6 (one-YMM head, sub-bar) | slot floor; per-symbol class branches | 8.53 |
| Huffman, joint front | c3 (any RawRuns -> Syms body <= 2.7), FJ1 check (STOP, 11.1 ceiling, +0.7 realistic) | instructions a symbol; issue width | 2.7; 11.1 |

Lean anchors used below:

- `bipartite1Elim` (research/lean-bwt/LeanBwt/TwoStepSelection.lean:661) and its exactness `bipartite1Elim_isTwoStepLitElim`
  (:666): delete literal-in/literal-out rows x with L x in A and F x in B, exact whenever A and B are disjoint.
- `debruijn2Elim` (:689, exact by :696): the same with 2-grams, (L x, F x) in A2 and (F x, F2 x) in B2.
- `oracleAltElim_ne_any_LF_pred` (:643, witness `$abxab` at :609): the alternating (perfect-pairing) elimination is not a
  predicate of (L, F) or of L runs. Perfect pairing is not local.
- research/explorations/bounded-inversion/Bound.lean `independent` (:226): a directed-cut deletion cannot be followed by
  another.
- `mtf_list_rigid` (research/lean-bwt/LeanBwt/Observability/FrontRigidity.lean:93): any cut inside MTF carries the
  whole list.

Live holds: #3940 (3e28f5db) owns Pass 1, ret_start and the run records. ID-B touches Pass 1 and is priced on master
and on #3940. It builds no second producer: it adds one flag to the existing records. ID-C touches only the MTF move.
The alphabet-DAG STOP's reopen conditions are not met by anything here: no m cut before Pass 1, no gather below
0.35 ns/m, no 4 B encoding.

## 1. Census of the identifier sector on the captures (own Python)

Identifier visits are literal streaks of 33-64 visits in tour order (the theory-data definition). Scripts are under
`synth/C/scripts/`, with outputs in `out/ident_*.txt|json`.

| quantity (8 blocks each) | x1 captures | dev (held-out) | script |
|---|--:|--:|---|
| identifier visits, share of m | 532,502 = 0.4742 | 615,240 = 0.3666 | ident_census.py |
| in L runs of length 1 | 0.7173 | 0.6609 | ident_census.py |
| L runs touched, share of all runs (= MTF literals) | 0.6274 | 0.4962 | ident_census.py |
| MTF/RLE2 symbols attributable, share of all symbols (decode asserted equal to L) | 0.4828 | 0.3879 | ident_census.py |
| literals and symbols an identifier visit | 0.808, 0.931 | 0.782, 0.935 | ident_census.py |
| classes of visits: GUID / SHA-1 / other | 0.598 / 0.308 / 0.095 | 0.363 / 0.409 / 0.228 | ident_bound.py |
| streaks; streaks that repeat an earlier string in the block | 13,545; 1,851 | 15,871; 3,501 | ident_bound.py |
| visits removable if every later copy were free | 0.1075 of identifier visits | 0.1581 | ident_bound.py |
| perfect pairing, floor(s/2) a streak (cap of any one-level deletion) | 0.4964 | 0.4971 | ident_pairs.py |
| 1-gram local rule (`bipartite1Elim`), greedy fit, valid deletions | 0.2555 | 0.2531 | ident_pairs.py |
| 1-gram local rule, exact upper bound (top-22 bytes exhaustive + residual) | 0.3098 | 0.3086 | ident_bound.py |
| 2-gram rule L < F > F2 (`debruijn2Elim`), valid deletions | 0.3010 (all rows: 0.2326 m) | 0.2990 (0.2057 m) | ident_bound.py |
| words <= 16 B: removed visits, new words | 0.9236, 40,670 | 0.9225, 47,661 | ident_pairs.py |
| whole-streak words (<= 40 B): removed visits, new words | 0.9677, 17,201 | 0.9731, 16,580 | ident_pairs.py |
| literals of MTF rank <= 15 | 0.8512 | 0.8315 | ident_hexwin.py |
| literals in 16-symbol windows with every symbol < 17 (RankCert16) | 0.3388 (0.0230 gate flips a literal) | 0.2925 (0.0213) | ident_hexwin.py |

Notes on the census:

- Streaks are cut by the non-literal visits at both ends. A GUID streak reads `99$0EF8A40C-5CE8-4302-BACA-3B0B69926C6`
  and a SHA-1 streak reads `"cbff8d4b...a774` (39 hex). The classes test fragments.
- The 1-gram rule's side conditions fail on 0.197 (x1) and 0.288 (dev) of its (L, F) hits. LF(v) is thick on 14%
  of x1 hits (streak entries) and psi(v) is thick on 5.6% (exits).
- The local-rule upper bound is exact, not fitted. For nonnegative weights the best B given A is the complement of A,
  so the cut is enumerated over all 2^22 subsets of the 22 heaviest bytes, and every edge touching another byte is added
  in full. The looser bound 1/2 sum max(out, in) gives 0.4659.

**Identifier sector cost** (PRICED; x1, 11,314,757 identifier visits; prices in vocab/prices.md):

| stage | count | price | ms |
|---|--:|---|--:|
| Huffman | 10.54M symbols (0.931 a visit) | 1.426 ns (35.60 ms / 24.97M) | 15.0 |
| MTF/RLE2 | 9.15M literals (0.808 a visit) | 2.148 ns (32.54 ms / 15.15M) | 19.7 |
| Pass 1 | 9.15M thin runs | 0.86 ns `pass1_thin_run` | 7.9 |
| wiring | 11.31M rows + 0.24M literal pieces (mean width 47) | 0.214 ns + 8.65 ns | 4.5 |
| chase, record, visit work | 11.31M visits | 1.10 + 0.22 + 0.557 ns | 21.2 |
| **total, visit- and symbol-proportional** | | | **68.3** (19.4% of the call for 5.4% of the bytes) |
| byte term, not removable by visit structure | 11.31M B | 0.6196 ns/B | 7.0 |

62% of the sector (42.6 ms) is the front: Huffman, MTF and Pass 1. The attribution of Pass 1 and wiring to the sector
is UNKNOWN to about +-30%.

## 2. Candidates

### ID-A `ident-visit-stop`: STOP for the identifier sector (bound, no body)

- **Signature.** `ThinQ + Bands -> Links -> Output` restricted to identifier rows (contractions: `Links -> Links`
  then `Links -> Output`); front levers `Syms -> Runs` and `RawRuns -> Syms`. root_sig `Links -> Output` (budget_pf
  90.61, budget_direct 159.89).
- **Replaces (bound).** For the identifier rows: chase (29.2 corrected), spelling visit work, wire rows and records,
  plus their share of the front. Master and #3940 alike: nothing here touches Pass 1's producer.
- **Claim.** No exact single body aimed at identifier streaks clears 10.58 ms x1. The largest ceiling in any direction,
  with every cost at its floor, is **9.39 ms**. That figure is an unreachable relaxation: perfect pairing with free
  selection. Every realisable body is at or below **5.9 ms**.
- **Bound, by direction** (`ident_price.py` section A; per-deletion net at the most optimistic prices: chase removal
  1.39 measured by L249, visit work 0.557, wire row 0.214, minus the patch at its L249-measured floor 0.490 ns =
  **1.671 ns**):

  | direction | removed | x1 ceiling | held-out | binding |
  |---|--:|--:|--:|---|
  | one level, 1-gram local rule at its exact upper bound | 3.51M (0.3098) | 5.86 | 8.88 | SHARE: no (L, F) rule deletes more (PROVED on the captures) |
  | one level, 2-gram rule L < F > F2 | 3.41M (0.3010) | 5.69 | 8.61 | SHARE |
  | one level, any rule, perfect pairing, selection free | 5.62M (0.4964) | 9.39 | 14.31 | not local (`oracleAltElim_ne_any_LF_pred`): a parity walk costs >= 1.33 ns on every identifier visit (-5.66 x1); a radius-1 rule needs another pass over links, >= 0.214 ns a row (3.70 x1) |
  | deep, words <= 16 B | 10.45M | 8.85 free bands, 1.38 charged | 13.46, 1.92 | CONSTR: currency law |
  | deep, whole-streak words <= 40 B | 10.95M | 9.27 free bands, 3.21 charged | 14.20, 6.50 | CONSTR + LONG premium 7.9 ns a word |
  | repeats: every later copy of a streak free, all-in 2.6 ns | 1.22M (0.1075) | 3.16 | 7.08 | SHARE |
  | MTF head certified by window (ID-C) | f 0.339 | 1.95 alone; +<=1.72 over c1 | 2.27 | slot floor and gate flips |
  | Huffman, 16-code spelling, residency (cited) | | <= 2.7, 5.6, 7.3 | | c3, C2, C4 |

- **Why deep contraction nets only visit work.** A k-step word needs its chain order, and the constructor gets it by
  walking the streak: one dependent access a byte. That access goes to the same links over the same working set (at
  least 194 KB of identifier links a block, above the 32 KiB L1d), so it costs at least the corrected chase hop
  (1.10 ns). Net per removed visit is therefore at most 1.39 - 1.10 + 0.557 = 0.847 ns before the 8.65 ns band of each
  new word. Walking by pointer jumping is worse, because levels beyond 1 lose monotone order (closure decay).
- **Exactness.** For the bound only:
  - Every one-level deletion set is a `IsTwoStepLitElim` subset (TwoStepSelection.lean:142). No two text-adjacent
    visits are deleted (Bound.lean:226), so a streak of s visits loses at most floor(s/2) (exhaustive count).
  - (L, F) rules need A and B disjoint. Deleting v and psi(v) together would need F v in B and L psi(v) = F v in A.
- **State bookkeeping** (for the best realisable body, a one-level rule):
  - A/B (or A2/B2) masks fixed per call, 64 B.
  - The deletion bit of every candidate row, decided on all m rows (charged on all rows: L249's classification and
    order, 0.145 ns/row = 3.85 ms).
  - The patch that gives u = LF(v) the pair code and psi(v), 0.49 ns a deletion.
  - Arithmetic pair codes in spelling.
  - Updated RLE1 metadata (`edited_length`, `rle_meta`).
  - Realistic for the identifier 2-gram body: 3.41M x (1.10 + 0.557 - 0.49) = 3.97 - 3.85 = **+0.1 ms** (range -5.8 to
    +3.4).
- **Uncertainty.** The price of a removed identifier hop is the main unknown (open question 2 of theory-data). At 1.39
  measured on average, every reachable body is at or below 5.9. Shares come from 8+8 captures. Per-block identifier
  shares run 0.33-0.81 of m, but the shares of identifier visits used here vary less: the local upper bound is
  0.287-0.349 a block on x1 and 0.290-0.323 held-out. The largest block value gives 6.6 ms.
  - Plausibility that some single identifier body clears the bar: 0.03.
- **Prior records and STOP repeats.** This STOP repeats L249's CONSTR + SHARE, C3's constructor bound and the
  alphabet-DAG STOP for the identifier sector. It adds three exhaustive caps that those records lack:
  - the local-rule cap (0.31 of identifier visits);
  - the repeat cap (0.11);
  - the walk-equals-chase argument for deep words.
- **Novelty.** None as a mechanism (recombination class). The new facts are the exact local-rule cap (a directed max
  cut of the eligible bigram graph, enumerated) and the measured 2-gram De Bruijn share. `debruijn2Elim` was proved
  exact but never counted.
- **Witness.**
  `cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts && python3 ident_census.py --json out/ident_census.json && python3 ident_pairs.py --json out/ident_pairs.json && python3 ident_bound.py --json out/ident_bound.json && python3 ident_hexwin.py --check --json out/ident_hexwin.json && python3 ident_price.py`.
  - Inputs: the 16 captures (captures/load.py).
  - Key output:
    - "identifier visits max 128304 + residual 36665 = 164969 (0.3098 of identifier visits ...)";
    - "perfect pairing 264351 (0.4964 of identifier visits ...)";
    - "2-gram rule L < F > F2: ... identifier 160283 (0.3010 ...)";
    - "A1 one level, local rule at the exact UB 0.3098: 5.86"; "perfect pairing 0.4964, selection free: 9.39";
    - "A2 deep, words of <= 40 B: ... free bands 9.27, bands and LONG premium charged 3.21";
    - "A3 repeats ... 3.16".
- **Next action (cheapest raise or kill).** Measure whether identifier hops cost more than the average hop. The
  realisable 1-gram body would need a removed identifier hop to be worth at least
  10.58 / 3.51M - 0.557 - 0.214 + 0.49 = **2.73 ns**, against 1.10-1.39 measured on average.
  - Method: a sector-split chase timing on captured x1 pages, needing one serial i9 slot that the principal schedules.
  - Kill: if identifier hops cost <= 2.7 ns, the STOP is final.
- **Verdict: stop.**

### ID-B `ident-pass1-pair`: the (L, F) pair decision moved into Pass 1 (open question 3 of theory-data): STOP

- **Signature.** `RawRuns -> ThinQ + Strips + PairMark`, then `ThinQ + Bands + PairMark -> Links` (contracted).
  - New types: `ThinBits` and `PairMark` (types.md).
  - root_sig `RawRuns -> ThinQ+Strips` (budget_direct 98.08) and `ThinQ+Bands -> Links` (0.94/2.73).
  - T.possible(["ThinQ","Bands"],["Links"]) = True.
- **Replaces.** On master: L249's wiring-side classification (0.057 + 0.088 ns/row), plus the chase and spelling of
  deleted visits. It adds work to Pass 1 (34.53). On #3940 the decision goes into front-ranks' literal step (45.5). No
  second producer is built.
- **Mechanism.**
  - Pass 1 processes thin runs in row order. A thin run of byte a over rows [v, v+k) that does not cross a bucket edge
    has a single (L, F) = (a, current F-bucket). Its rule bit is `isA[a] & isB[bucket]`, with the bucket edge compared
    once a run.
  - The run's LF targets are the contiguous rows [C[a]+r, C[a]+r+k), where r is the rank cursor Pass 1 already holds.
    Their thinness is one bit-field read of `ThinBits` per run, one of 256 ascending streams (L1-resident).
  - The AND of the two is stored as k `PairMark` bits.
  - The psi-side condition (psi(v) thin) is not known in Pass 1: it depends on byte F v's runs at occurrence v - C[F v].
    It is resolved at wiring by the same patch as L249, which reads v's queue entry.
- **Exactness.** PROVED by `bipartite1Elim_isTwoStepLitElim` (TwoStepSelection.lean:666): the marked set equals
  `bipartite1Elim` once the psi-side test drops the failures. Malformed-input parity is unchanged, since the decision
  only reads validated runs; it is UNKNOWN until replay.
- **Counts.**
  - Deletions at most 0.3098 of identifier visits (exact cap), 0.2555 with the greedy rule.
  - The decision runs on every thin run: 15.80M x1 (16.32M runs x 0.968).
- **Charged cost.**
  - Classification, at least 5 uops a thin run at the 4-wide floor: 4.03 ms. At pass1's IPC 2.97 with 8 uops: 8.68 ms.
    On #3940, front-ranks at IPC 2.81 gives 8.8 ms.
  - `ThinBits`: n bits zeroed and filled from 755,021 strips, 0.5 ms.
  - Patch 0.49 ns a deletion.
- **Savings.**
  - Ceiling 3.51M x (1.39 + 0.557 - 0.49) - 4.03 - 0.5 = **0.58 ms** (5.11 with free classification). The record and
    wire row of v are not removable: v's record is the source of u's link, and v's link is read by the patch.
  - Realistic 2.89M x 1.167 - 8.68 - 0.5 = **-5.8 ms** (held-out -7.9).
  - L249's whole wiring-side classification costs only 3.85 ms, so moving the decision earlier is dearer.
- **Uncertainty.** Low on the sign: per-thin-run work on 15.8M runs against at most 3.5M deletions. Plausibility 0.0.
- **Prior records.** L249 (same rule, wiring-side), L214-L223 (Pass 1 variants, held by #3940), theory-data open
  question 3 (answered: no).
- **Novelty.** Recombination: `bipartite1Elim` with its LF-side test placed in Pass 1 through the new `ThinBits`
  bit-field read. The fact that looked cheaper: the LF targets of a thin run are contiguous, so the test is one read a
  run, not one a row. That fact holds, but the run count is the obstacle.
- **Witness.** As ID-A; `ident_price.py` section B: "x1: ceiling (UB 0.3098, 1.457 ns a deletion, classification at the
  4-wide floor 4.03, thin bitmap 0.50): 0.58; free classification 5.11"; "realistic ... -5.80; L249's whole wiring
  classification for comparison 3.85".
- **Next action.** None. It reopens only if Pass 1 or front-ranks already carries (L, F-bucket, LF-thinness) a thin
  run at no added uop.
- **Verdict: stop.**

### ID-C `ident-rankcert16`: window-certified 16-entry MTF head: STOP (below the bar; kept for MTF composition)

- **Signature.** `Syms -> Runs` (root_sig `Syms->Runs`, budget 24.22/21.96; T.possible(["Syms"],["Runs"]) = True). New
  type `RankCert16` (types.md).
- **Replaces.** The mtf stage's move slots (32.537 ms) on master. On #3940, the move inside front-ranks' literal step
  (slot count UNKNOWN).
- **Mechanism.**
  - In each aligned window of W symbols (W = 16 or 32), one SIMD compare of the window's symbols (in SymBuf's element
    width) against `min(17, EOB)` plus movemask and test gives the certificate: every literal in the window has
    rank <= 15, and EOB is not inside. It can share the walk's existing 64-symbol bitmap pass.
  - Inside a certified window the move is `f0 = pshufb(f0, M[r])` on one XMM, with the byte at lane 0 after the
    shuffle. That is 3-4 slots (shl, vpshufb with its load, vmovd) against the shipped 14 and c1's 9-slot floor. There
    is no far check and no cross-lane work, and f1 (entries 16..31) is untouched.
  - Outside certified windows the shipped move runs. Run-length guards stay on both paths.
- **Novelty fact.** The 16-symbol hex alphabet keeps 85% of literals at rank <= 15, and a rank <= 15 move never touches
  entries 16..31. PROVED: the move is a fixed position permutation, checked exhaustively over r on the identity list
  (`--check`: True).
  - L58/L73 lost with a per-symbol branch (15-17.5% mispredicts). Hoisting the branch to an aligned window cuts flips
    to 0.023 a literal at W16, but the certified share falls to 0.339.
  - Novelty: new representation (a window certificate over Syms).
- **Counts** (x1 / dev):

  | W | certified literals | flips a literal |
  |---|--:|--:|
  | 8 | 0.493 / 0.444 | 0.062 / 0.061 |
  | 16 | 0.339 / 0.293 | 0.023 / 0.021 |
  | 32 | 0.227 / 0.191 | 0.0070 / 0.0059 |
  | 64 | 0.161 / 0.137 | 0.0023 / 0.0019 |

  A digit-free variant, which would also drop the walk, certifies only 0.064 (W16) and is dead.
- **Charged cost.**
  - Gate: (4 + 2 per extra 16 symbols) uops a window, 0.37 slots a literal at W16 (0.29 ms).
  - Flips: 3.65 ns each, at 0.5 a flip at the floor and 1.0 realistic (W16: 0.64 / 1.27 ms).
  - Window-boundary handling: 0.2 slots a certified literal.
- **Savings.**
  - Standalone ceiling **1.95 ms** (W16, 3-slot move). Held-out 2.27.
  - Realistic **1.11 ms** (W32, 4-slot move). Held-out 1.27.
  - Increment over c1's floor body: +0.64 at the floor and +1.72 with a free move and a free gate. c1 + ID-C =
    9.17 (10.25 with both free) < 10.58.
  - Reaching the bar would need c1's floor, a free move, a free gate and a perfectly predicted data-dependent gate
    together (10.88).
- **Uncertainty.** The slot price is 0.739-0.771; flip mispredict rate 0.5-1.0. Plausibility of clearing the bar 0.0.
- **Prior records.** c1 STOP (binding move floor), L58/L62/L73, #3930 (gated multi-literal), c6 (one-YMM head, same
  slots: not additive with it).
- **Witness.** `python3 ident_hexwin.py --check --json out/ident_hexwin.json && python3 ident_price.py` (section C).
  - Key output: "PROVED 16-entry move exact for r < 16: True"; "x1 W16 f 0.3388 t 0.0230: standalone ceiling 1.95,
    realistic 1.00; increment over c1 0.64 (free move and gate 1.72); composed with c1 8.53 -> 9.17 (free move and gate
    10.25)"; "W32 ... realistic 1.11".
- **Next action.** None in this cell, because the ceiling is below the bar. For MTF-cell composition only: a static
  uiCA/llvm-mca count of the certified move (kill if it exceeds 4 slots).
- **Verdict: stop** (sub-bar, composition only).

## 3. Verdict

**The cell is STOPped.** Identifier visits cannot be made cheaper than one hop a byte by an exact single body at
corrected prices:

- One-level deletion is capped at half of the streak. A local rule reaches about 0.31 of identifier visits (exact cap),
  and perfect pairing is not local (Lean :643). That gives at most 5.9 ms realisable and 9.39 ms as a free relaxation.
- Deep words pay a walk hop for every hop they remove, which leaves only visit work: at most 3.2 ms charged.
- Repeated SHA-1 references are only 0.11 of identifier visits: 3.2 ms even if free.
- The identifier front levers stay under the front-cell STOPs. The one identifier-specific front lever, rank <= 15
  windows, adds at most 1.7 ms to c1's 8.53.

The sector itself is large (68.3 ms x1 priced; 62% of it in the front), which confirms the map's conclusion that the
remaining gap lies in the front and construction rather than in visit structure. The only measurement that could move
this STOP is a sector-split hop price of at least 2.73 ns for identifier hops (ID-A next action).
