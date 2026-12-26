# W2 ag-reconcile: checkpoint `research/spi-math-basis` @ ece9cba1

Independent reading and verification of one preserved separator-parse inversion (SPI) checkpoint against the W2
ledger. Scope is TRAIN only (x1 ord < 117); no HELD block was read. Evidence classes are those of the campaign: E0
exact capture counts, E1 Cachegrind at i9 geometry priced with the frozen MODEL. No timing in this file is
performance evidence. The checkpoint's prose is treated as claims to verify. Every command is in
`ag-reconcile/spi-math-basis/commands.sh`, and every output is under `ag-reconcile/spi-math-basis/out/`.

## 0. Result

- **The checkpoint's verdict, SPI STOP, stands**, but on W2's measured walk cost, not on the binding numbers the
  checkpoint states for itself. Its own E1 counts reproduce to the instruction: Ir is identical on all three
  primitives, and misses agree within 0.1%. Its census reproduces field for field on three blocks (141 fields, 0
  differences). Its Lean file compiles cleanly with standard axioms only.
- **Its two headline bounds are fragments with the wrong scope.**
  - "Reopen condition #1 refuted" is not supported. The 62.6 Ir a run it measured includes the counting and scatter
    passes, which W2 charges to the front at 3.10 ms, plus safe-Rust bounds checks. I isolated the merge proper and
    measured it in E1. It runs at **18.0 Ir a run unchecked, which meets W2's 22-Ir clause**, but it pays **0.24
    mispredicts a run**. That is 1.92 ns a run, or 29.8 ms x1 at W2's conventions, against the 17.51 ms floor W2
    assumed.
  - The "dictionary materialization lower bound" (267-345 ms) prices spelling by per-byte LF steps from a free
    word-start oracle. It does not bound dictionary materialization in general: W2's B1 materialises the same flat
    dictionary from its path buffer for 0.92 ms on top of the walk.
- **Narrowing of W2's reopen conditions, by measured facts (s7a).**
  - (1) With the measured merge, the walk budget falls from 1.02 to **0.59 ns an event** at the frozen 1.3x margin.
    RESCUE's lower-bound walk memory is 0.589 [0.258, 0.983] ns an event, which leaves **~0 Ir an event** at the
    central. Condition (1) now needs a branchless merge (≤ 22 Ir and ~0 mispredicts a run), which nobody has shown.
  - (2) Any per-word constructor that spells words by run-table steps costs ≥ 288-310 ns a word against ≤ 62.4.
  - (3) The walk room for a sparse class shrinks by 42%.
- **Lean.** The file proves standard LF laws for general n, a closed-form ≤ 3-piece formula, prefix-freeness and
  word-lex = byte-lex, a generic conjugacy, a generic orbit-length certificate and an inclusion-exclusion identity. It
  does **not** prove that its executable SPI constructor or consumer is correct for general n: that rests on 8
  `decide` examples with n ≤ 6. Nor does it prove that the ≤ 3-piece formula is the Q' of an actual column, which is
  checked only by the census (351 cases) and here by a bounded `decide` (426 cases). It has no RLE1, no guards beyond
  the cycle certificate, and no cost theorems.
- **Witnesses.** No W2 exactness defect was found. I scaled every adversarial witness and ran it through W2's
  composed body (spi--check fk2 + checked consumer). Each is exact or refused by a W2 guard. Two refinements to the
  W2 records follow (s7d):
  - W2's psi-cover sum guard alone does not certify a single cycle. Lean witness r1: `[44,44,44]` passes it. The
    chase guard is what completes the certificate.
  - On one malformed class, the E1 consumer port aborts on an oracle-only assertion before reaching the chase guard.
- **Destination.** This checkpoint contains no net survivor and no route to 83.88 ms. The free-constructor figure of
  79.78 stays a ceiling.

## 1. Pins and inputs

| item | value |
|---|---|
| checkpoint ref | `origin/research/spi-math-basis` = `ece9cba1bcaf87577052fc8a19cde889d60cf435` (2026-12-26 21:58Z), cut from master `d870a2a5`. The branch's blog, frontier and workstation files are master commits and were ignored |
| research dir (read-only extraction) | `scratchpad/ag/spi-math-basis/research/spi-math-basis/`. Its files are byte-identical to the git ref: SpiRef.lean `2ae11396…`, run_cg.py `84ee5712…`, spi_math_census.py `42150e5f…`, main.rs `7204df63…`, cg_primitives.json `cab09a1d…`, census_train117.json `4b57d6c2…` |
| W2 basis | branch `claude/focused-mayer-sr9l03` @ `709141a6`. `waves/W2/spi--check.md` sha256 `825b685f…`. spi--check fk2 / ck binaries as built there; ck source `c97de469…` (= its source-pins.txt) |
| captures | `UC_DATA=scratchpad/uc/data` (x1). The checkpoint used `/tmp/uc-work/data/x1`. Identical results on every block compared (s4) |
| tools | Lean 4.37.1 (`6be762c4`), rustc 1.99.1, valgrind 3.22.0, Python 3.13.18, numpy 2.5.3 |
| process discipline | ≤ 2 processes; single runs under 2 minutes; nothing written under the extraction or to any branch |

Files written here (all under `ag-reconcile/spi-math-basis/`):
- `lean/SpiRef.lean`: checkpoint copy, unchanged.
- `lean/SpiRefPlus.lean`: the copy plus reconcile theorems r1-r5.
- `rust_probe/`: checkpoint copy, unchanged.
- `rust_probe_var/`: the checkpoint's functions verbatim, plus unchecked twins, the merge's pass 3 alone, a galloping
  LF step and step statistics.
- `w2ck_noracle/`: W2's ck with one oracle assertion turned into a note.
- `scripts/`: the checkpoint scripts, path-parameterised `run_cg_repro.py`, `price_both.py`, `compare_census.py`,
  `synth_ckpt_witnesses.py`, and `malformed_run_copy.py` (copy of spi--check's).
- `out/`: outputs.
- `out-checkpoint/`: the checkpoint's own cg_primitives.json and census_smoke3.json.

## 2. Verdicts stated by the checkpoint (item 1)

| # | verdict (checkpoint words) | binding term it states | scope | my assessment |
|---|---|---|---|---|
| V1 | **SPI remains CLOSED (STOP) on all tested and newly analysed constructor factorizations** (README s0) | No factorisation beats the 53.83 ms x1 checked constructor budget (77.05 at 1.0x) once constructor + consumer + fallback are priced; items 1-4 below | c = ','; x1 TRAIN 117 (census), 6 TRAIN blocks (E1); frozen MODEL prices and bar 9.80 | **Supported as a family STOP**, but by W2's checked walk price (dfs2 11.07 ns an event x 28.58 M events; issue alone 153.4 ms), which the checkpoint quotes. Its own items 1-2 are fragments whose stated floors are mis-scoped (V3, V5). Bar 9.80 kept; no ceiling promoted |
| V2 | SPI consumer only (free constructor): "composition target only" | ceiling 79.78 checked (W1 61.4 unchecked) | quoted from W2 | **Agree**: a ceiling, never a body |
| V3 | Compact 4 B/run edge4 merge alone: **STOP (refutes reopen #1)** | 62.60 Ir, 0.236 Bcm, 0.339 L2mr a run = 70.7-78.9 ms x1 "before any walk"; "46.6-54.7 even with 100% of bounds checks elided" | 6 TRAIN blocks (0, 20, ..., 100) x 5 reps, E1 | **Counts reproduced exactly. "Refutes" not supported.** (a) The function includes the count + 256-bucket scatter that W2 charges as front emission (3.10 [0, 7.10]). (b) The "elided" figure is a file-attribution estimate: the measured unchecked twin is 38.53 Ir, not 33.02. (c) The merge proper, unchecked, is **18.0 Ir a run**, which meets W2's ≤ 22 Ir clause; it costs 0.24 mispredicts a run (29.8 ms at W2 conventions). (d) The walk clauses of condition (1) are not tested. **Result: condition (1) narrowed, not refuted** (s7a) |
| V4 | F-order count + scatter alone: "floor component only" | 29.01 Ir a run = 26.4-30.0 ms (13.7 "excluding bounds checks") | same | **Agree** as a fragment. Unchecked twin measured: 14.51 Ir, 13.2 ms (W2 conv) / 14.9-18.5 (checkpoint conv). This is the standalone price of W2's front-emitted per-byte run lists if fusion fails (W2 charges 0.20 [0, 0.457] ns a run) |
| V5 | Oracle dictionary spell: **STOP (dict floor alone ≫ budget)** | 63.59 Ir, 0.580 Bcm, 3.98 D1mr, 1.34 L2mr per Λ byte = 267.4-344.4 ms x1 | 6 TRAIN blocks, E1, free word-start oracle, binary search on non-single runs | **Counts reproduced. STOP valid only for constructors that spell words by per-byte LF steps through run tables.** It is not a bound on materialising the dictionary: W2 B1 gets the same flat Λ from its DFS path buffer for 0.92 ms. It is not tight even for its method: a galloping step is 23% fewer Ir (248.6-306.5 at its convention). Its convention prices every miss one cache level too cheap; at W2's conventions it is 449-1,186 ms. **Narrows W2 condition (2)** (s7a) |
| V6, V7 | W1 B2 run-forest fast-forward STOP; W1 B1 plain forward cell STOP | W1 inventor figures 159.25 / 194.56 | quoted | Agree (quoted correctly; superseded by W2's checked row) |
| V8, V9 | W2 B1 (merge3 + dfs2, guarded) STOP -431.33; K-iii STOP | W2 spi--check | quoted | Agree (quoted correctly) |
| V10 | Two-byte separators (`",` `":` `"}` `":{"`): **STOP**, "dominated by single-byte ','" | Λ 134-420 kB a block (Λ/r 2.52-7.91) | 12-block TRAIN sample (ord 0-11); census only, no event count | **Direction supported, by a different argument.** No constructor events were counted. The binding fact is W2 RSF N1 (forward events ≥ r for every retained set X), not Λ. Fewer V (0.086-0.417 m) helps the consumer, so a Λ argument alone does not dominate. Not comparable to W2's `str:,"` row (different string, different blocks) |
| V11 | "Tight remaining reopen condition": SPI cannot clear 9.80 through any constructor that (1) builds a per-L-run transition table (≥ 46.6 ms) or (2) materialises flat Λ by traversing a run graph (≥ 267 ms); reopen only for word- or piece-proportional work without r-sized tables or random Λ traversal, with WS + 0.88 MiB < 2 MiB | V3, V5 | as above | **Over-broad as stated.** (1) A per-run table costs ≥ 29.8 ms measured (merge proper plus front-supplied lists), not 46.6. (2) The 267 ms belongs to per-byte stepping, not to traversal in general (B1 traverses and materialises). The reopen clause is W2 condition (2) plus the s4 rule: **not a new condition** |
| V12 | Dispatch invariant: fall back on V < 256, D > stop, G1*, CAP/MAXD, psi_cover ≠ n | - | generic | **Agree.** Note that its psi_cover is the chase-sum form, which is sufficient alone. W2's sum-over-pieces form needs the chase guard as well (s4.3) |

## 3. Lean reference semantics (item 2)

### 3.1 Compile and audit

`lean SpiRef.lean`:
- exit 0, 1.9 s;
- no error, no warning;
- 23 `#print axioms` lines (`lean/compile.log`), every one of them standard:
  - `propext, Classical.choice, Quot.sound`: 10 of the 12 printed general theorems;
  - `propext` only: `prefix_free_sep_words`;
  - no axioms: `firstReturn_conj_iff`;
  - `propext, Classical.choice`: the 11 printed `decide` witnesses (12 `decide` theorems over 8 cases). Kernel
    `decide`, not `native_decide`, so no `Lean.ofReduceBool`.

One witness, `ex_json_eq_qprime_id`, has no `#print` line. Printed in the extension, it is
`[propext, Classical.choice]`. A grep for `sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by`
finds only comment text (lines 4, 30, 973, 1057). There are no `extern`, `opaque` or attribute escapes.

### 3.2 What the model is

- **Column and alphabet.** `L : List Nat` is any finite list over `Nat` (the docstring's "UInt8" is not used), so n is
  general. `p : Nat`, with `p ≥ n` giving `none`. The separator is any predicate `isSep : Nat → Bool`. No forward BWT
  appears: L is an arbitrary column, so non-BWT and multi-cycle columns are in scope.
- **LF.** `lfAt L i = countLt L L[i] + rankEq L L[i] i`, the stable counting-sort LF. Equal bytes are ordered by
  index, which is the block sort's tie rule. Out-of-range i maps to itself.
- **psi, F and the walk.** `computePsi` is LF inverted by `listSet`, `computeF` is an insertion sort of L, and
  `directPsiWalk` emits `F[cur]` and steps `cur := psi[cur]` n times, starting at `lfAt L p`. It therefore outputs
  `T[n-1] T[0..n-2]`, T rotated right by one, as the file notes.
- **Retained sets.** `X_L = retainedRows L p isSep = {i | isSep L[i] ∨ i = p}` in row order.
  `X_F = insertSortNat (map lfAt X_L)`.
- **Word parse.** From each X_F row, `traceWordFromXF` emits F bytes along psi until psi lands in X_F again. Each
  word is that row's first return under psi, so the first return of psi to X_F is the separator first-return map
  Psi_X. Its words begin with the separator byte (F side). The prefix-freeness lemma uses c-terminated words: the
  same cut of the cyclic text, in the other orientation.
- **Dictionary.** `internWord` assigns distinct words ids in order of first occurrence in X_F order, by linear
  search with full-word equality. It has no trie, no D or Λ cap, and no MAXD or arena.
- **Pieces.** `compressPieces` merges consecutive X_F ranks whose images are contiguous and whose word id is equal.
  These are W2's merged pieces (`p_self`). The consumer's `lookupPiece` is a linear search, and tiling is not
  checked.
- **Cycles and certificate.**
  - `checkSingleCycle` chases rank images from `startRank` (the X_F rank of `lfAt L p`) for at most V + 1 steps. It
    returns `cycleLen`, the steps to return, and `psiCover`, the sum of word lengths along that chase.
  - `reconstructFromSPI` refuses unless `cycleLen = V` and `psiCover = n`. It then concatenates V dictionary words
    and checks that the output length is n.
  - Multiple psi cycles are therefore represented and rejected.
- **What is not modelled.** RLE1 (count bytes, edited length, G1*), block size limits, V ≥ 256 / D ≤ stop, MAXD /
  CAP, CRC, and any cost.

### 3.3 Theorems

| theorem | exact statement (faithful paraphrase) | kind | model scope | strength note |
|---|---|---|---|---|
| `countLt_eq_rec`, `countEq_eq_rec`, `countEqRec_append`, `…_take_mono`, `…_take_strict_of_eq`, `…_take_lt_total`, `countLtRec_add_countEqRec_le`, `lfAt_eq_of_lt` | fold/recursion equivalences and monotonicity of the rank counts; `lfAt L i = countLtRec L L[i] + countEqRec (take i L) L[i]` for i < n | helper lemmas | any `List Nat` | infrastructure |
| `lf_order_preserving_on_sep` | if i < j < n and L[i] = L[j] = c, then lfAt L i < lfAt L j | semantics law | general n, any Nat alphabet, stable LF | genuine; standard BWT fact (LF order-preserving within a symbol) |
| `lf_sep_in_bucket` | L[y] = c → countLt L c ≤ lfAt L y < countLt L c + countEq L c | semantics law | general | genuine; standard bucket law |
| `lf_lt_bucket_of_sym_lt`, `lf_ge_bucket_end_of_sym_gt` | L[p] < c → lfAt L p < countLt L c; c < L[p] → lfAt L p ≥ countLt L c + countEq L c | semantics law | general | genuine; with the two above, they are the informal ingredients of the Q' formula |
| `countShiftPieces_range_map`, `countShiftPieces_append_le`, `range_split_at` | a consecutive range has 1 shift piece; concatenation adds at most one piece; range split at a | helper lemmas | lists | infrastructure |
| `q_prime_eq_one_piece` | V > 0 → `map (qPrimeFormula V a .eq) (range V)` has exactly 1 shift piece | property of a closed form | the formula only | trivially the identity. **No theorem says the formula equals the Q' computed from a column** |
| `q_prime_formula_pieces_le_three` | for every V, every a < V and every cmp, the formula's image of `range V` has ≤ 3 shift pieces | property of a closed form | the formula only | true but about the formula. The bridge to `computeQPrime L p c` is checked by the census assert on 351 (block x byte) cases and, here, by a bounded `decide` (r5: 426 cases). Single-byte c only: for a class the coupling can have V pieces (r4). Docstring "2 if p is first or last" is imprecise: lt with a = 0, or gt with a = V-1, gives 1 piece (5 TRAIN blocks with L[p] ≠ ',' have 1 piece) |
| `prefix_free_sep_words` | if u and v are c-terminated words with c absent from their bodies, and u ++ rest = v, then u = v and rest = [] | combinatorics law | any lists | genuine |
| `word_lex_iff_byte_lex` | for sequences U, V of c-terminated words: `ListLexLt (flatten U) (flatten V) ↔ WordLexLt U V`, for any position of c in the byte order | combinatorics law | finite lists (proper prefix smaller) | genuine. It justifies that sorting rotations at word starts by bytes is sorting by words. The link to cyclic rotations with the index tie rule is not formalised |
| `iterN_*`, `orbit_nodup_of_first_return_to_p`, `nodup_length_le_of_subset` | iterate algebra; an orbit prefix with no early return is duplicate-free | helper lemmas | abstract maps | infrastructure |
| `firstReturn_conj_iff` | if π ∘ f = g ∘ π and inY ∘ π = inX, then k is a first-return time of x to X under f iff it is one of π x to Y under g | generic conjugacy | arbitrary type and maps | weak. For π = LF and f = g = psi the hypothesis holds trivially (LF commutes with psi), and the theorem is never instantiated with LF or psi in the file |
| `psi_cover_length_le_n` | if f is injective and closed on [0, n), p < n, and f^t p ≠ p for 0 < t < S, then S ≤ n | certificate law | any injective self-map of [0, n) | genuine; general n |
| `psi_cover_eq_n_iff_surjective` | under the same hypotheses, S = n ↔ every y < n equals f^t p for some t < S | certificate law (necessary and sufficient) | same | genuine; stated for the raw orbit length S of p. The equality between `buildSPI`'s `psiCover` (a sum of traced word lengths along the Psi_X chase) and S is not proved; it holds on the 8 `decide` cases |
| `union_plus_inter_eq`, `cell_refinement_lower_bound` | for lists bp, bq with bq duplicate-free: cells := \|bp ∪ bq\| + 1 satisfies cells + \|bp ∩ bq\| = (\|bp\|+1) + (\|bq\|+1) - 1, cells ≥ \|bp\|+1, and (bp duplicate-free → cells ≥ \|bq\|+1) | cost identity (inclusion-exclusion) | finite lists | true and generic. Intervals, runs and the claim "a cell constructor processes every cell" are not formalised. It bounds backward cell constructors (N_frag side) only; the forward constructor (1.838 r) is not bounded by it |
| `ex_json_eq_roundtrip`, `ex_json_eq_qprime_id`, `ex_json_ne_qprime_not_id`, `ex_json_ne_roundtrip` | on L = [98,97,97,44,44,44]: with p = 4 (L[p] = ','), Q' = id and the reconstruction equals `[44,97,44,98,44,97]` = directPsiWalk; with p = 0, Q' ≠ id and the reconstruction still equals directPsiWalk | concrete witness (`decide`) | n = 6 | toy; they show that Q' ≠ id is handled |
| `ex_bin_qprime_three_pieces`, `ex_bin_roundtrip` | L = [44,1,44,255,0,0], p = 1: Q' = [1,0,2] (3 pieces), and the roundtrip equals the walk | concrete witness | n = 6 | toy |
| `ex_absent_sep_roundtrip` | same L with separator 123 (absent): (V, Q', pieces, D) = (1, [0], 1, 1), and the roundtrip is exact | concrete witness | n = 6 | toy |
| `ex_multibyte_sep_roundtrip` | same L, separator class {0, 44}: exact | concrete witness | n = 6 | toy |
| `ex_malformed_hidden_nonsep_rejected` | L = [44,97,98,97], p = 0: (cycleLen, V, psiCover, n) = (1, 1, 1, 4), so the reconstruction is none | counterexample (`decide`) | n = 4 | shows cycleLen = V alone is insufficient |
| `ex_malformed_hidden_sep_rejected` | L = [44,44,97]: (1, 2, 1, 3), none | counterexample | n = 3 | toy |
| `ex_all_sep_periodic_rejected` | L = [44,44,44]: (1, 3, 1, 3), none | counterexample | n = 3 | toy |
| `ex_valid_nonjson_roundtrip` | L = [255,0,1,2], separator 255: equals directPsiWalk | concrete witness | n = 4 | toy |

### 3.4 Reconcile additions (`lean/SpiRefPlus.lean`: exit 0, 5.5 s, 29 axiom lines, all standard)

| id | statement | why |
|---|---|---|
| r1 `r1_allsep_sum_passes_chase_fails` | `w2CoverSum [44,44,44] 0 (·==44) = 3` (= n), while the chase gives (cycleLen, V) = (1, 3) | **W2's guard form** sums w x rawlen over all pieces. It passes this three-cycle column; the chase guard (taken == V) rejects it. W2 is exact only because it applies both guards (s4.3) |
| r2 `r2_hidden_nonsep_sum_rejects` | `w2CoverSum [44,97,98,97] 0 = 1` (< 4) | the W2 sum form does reject X-free cycles |
| r3 `r3_hidden_sep_sum_rejects` | `w2CoverSum [44,44,97] 0 = 2` (< 3) | the toy "hidden separator" case also has an X-free cycle; the scaled form in s4.2 (case 104) does not |
| r4 `r4_class_qprime_six_pieces` | class {0, 44} on L = [44,0,44,0,44,0], p = 0: Q' = [3,0,4,1,5,2], 6 = V pieces | the ≤ 3-piece law is single-byte only |
| r5 `r5_bridge_bounded` | for every L over {0,1,2} of length 0-4, every p < n and c = 1: `computeQPrime L p c = map (qPrimeFormula V a (compare L[p] c)) (range V)`, with a = X_L-rank of p | a bounded bridge, formula = column Q' (426 cases). At length 5 `decide` exceeds the recursion depth (error; that variant was not kept) |

### 3.5 Semantic gaps between the Lean model and the decoder

1. **No general correctness theorem** for `buildSPI` / `reconstructFromSPI`. Roundtrip and rejection rest on 8
   `decide` cases with n ≤ 6. The general-n theorems are about LF, an abstract orbit, a formula and list orders.
2. **Q' formula to column**: not proved; bounded (r5) and census-checked only. Single-byte only (r4).
3. **psiCover**: the implemented chase sum is not proved equal to the orbit length that theorem 7b talks about.
4. **No RLE1**: no count bytes, no edited length, no G1*, no dictionary-level edit (W2's spelling B). W2's
   RLE1-specific guards have no Lean counterpart.
5. **No caps or admission beyond p < n**: no 900,000 block limit, V ≥ 256, D ≤ stop, MAXD, CAP or FCAP (W2's arena
   defect class is outside the model).
6. **Psi_X as an interval exchange** is never stated. Pieces are computed, not bounded; there is no piece-count or
   event-count theorem.
7. **No cost semantics.** The cell bound is set arithmetic; the step "a constructor processes every cell" is outside
   the formal model.
8. **The stable tie rule is modelled** (it is in `lfAt`), and multi-cycle columns are modelled. Neither is a gap.
9. **No link to real blocks.** L is never derived from a text by a block sort in Lean (only in the Rust and Python
   synthetics).

## 4. Witnesses (item 3)

### 4.1 Re-runs of the checkpoint's own witnesses (TRAIN only)

| witness | command | checkpoint recorded | reproduced |
|---|---|---|---|
| 12 Lean `decide` theorems (8 cases) | `lean SpiRef.lean` | all kernel-checked | **yes**, exit 0 |
| Rust `synthetic` (binary, absent separator, 3 malformed) | `spi-math-basis-probe synthetic` | binary_ok, absent_sep_ok (V = 1), three rejected | **yes**, identical lines (`out/rust_synthetic_verify.txt`) |
| Rust `verify` byte-exactness | `verify $D 0 20 40 60 80 100 37 90` | 117/117, single share 0.9296 | **8/8 byte-exact**, single share 0.9291 on these 8 |
| census script, 3 TRAIN blocks + synthetic suite | `spi_math_census.py --ids 0 37 90` | census_train117.json | **141/141 per-block fields identical**; synthetic suite identical (`out/census_smoke3_vs_train117.txt`) |
| checkpoint `census_smoke3.json` | - | pure_unary_cycles 18,172 / 22,345 / 49,549 on blocks 0/37/90; no k = 32, 64 survival | **stale artefact**: the committed script gives 0, 0, 0 and has k = 32, 64. The 117-block file matches the script; the smoke file is from an earlier version. No verdict depends on it |
| E1 primitives, 6 blocks x 5 reps | `run_cg_repro.py` (path-parameterised copy) | `cg_primitives.json` | **Ir and Bc identical to the instruction**; D1mr, L2mr and L3mw within 0.1% (`out/cg_repro_compare.txt`) |

### 4.2 The checkpoint's adversarial witnesses run through W2's composed body

Each toy witness was scaled into a block that W2's body admits (`scripts/synth_ckpt_witnesses.py`):
- multi-cycle columns are built as an extended BWT of several cyclic words;
- T is the reference decode (n psi steps from p, wrapping on its cycle), as in spi--check.

The run was spi--check's driver, with fk2 = the guarded B1 constructor, checked and unchecked, and ck = the checked
consumer. Then, because the port has an oracle assertion, it was repeated with `w2ck_noracle`, identical except that
`assert_eq!(fin, s.final_n)` (ck main.rs:1284, an oracle check value) becomes a note.

| case | input | n / V / psi cycles | constructor (fk2 checked = unchecked bytes) | W2 consumer | W2 guard that covers it |
|---|---|---|---|---|---|
| 101 | checkpoint `comma_dense_adv` exactly | 800 / 400 / 1 | ok: 12 events, 6 pieces, D 5 | **exact** | none needed |
| 102 | same, scaled | 200,000 / 100,000 / 1 | ok: 12 events, 6 pieces, D 5, arena high-water 8 | **exact** | none needed. It does not stress the arena: W2's comma-dense cases 33-36 are the ones that found the CAP defect |
| 103 | Lean `ex_malformed_hidden_nonsep`, scaled: p's cycle holds every ','; a second cycle has none | 79,776 / 20,000 / 2 | ok; covered_ok false | **refuse: pieces/psi-cover** | **psi-cover sum** (sum w x rawlen = 59,776 < n) |
| 104 | Lean `ex_malformed_hidden_sep`, scaled: two cycles, both with ',' | 79,777 / 26,681 / 2 | ok; covered_ok true (the sum passes) | **refuse: chase** | **chase single-cycle** (taken < V). The sum guard does not catch it: this is r1 at scale |
| 105 | p's cycle has no ','; every ',' is on the second cycle | 79,777 / 20,000 / 2 | ok; covered_ok true | harness: "MISMATCH" (the oracle `assert_eq!(fin, final_n)` fails: 134,857 vs 299,373). Without the oracle: **refuse: chase** | **chase single-cycle**. The port's oracle assertion fires first (s7d item 2); production has no oracle |
| 106 | checkpoint `english_prose_space` (no ',') | 1,560 / 1 / 1 | ok | **refuse: V < 256** | V ≥ 256 |
| 107 | RLE1: quartets whose count byte is the ',' itself, plus quartets with count bytes inside words | 60,001 / 16,417 / 1 | ok | **exact** (2 RLE1 hits, final length 183,129) | none needed (the dictionary-level edit handles it; G1* concerns comma runs only) |

### 4.3 Map from every checkpoint witness to a W2 guard

| witness (checkpoint) | class | W2 guard / coverage |
|---|---|---|
| `ex_json_eq_*`, `ex_json_ne_*` (Q' = id vs ≠ id) | correctness law | none needed. W2's E0 exactness covers both regimes on the corpus: 4 TRAIN blocks with L[p] = ',', 113 without (Q' with 1 piece on 9, 2 on 1, 3 on 107), plus spi--check cases 10-11 (p = 0, n-1) |
| `ex_bin_*` (non-JSON binary, interior Q') | correctness law | exactness; spi--check case 20 (uniform random 100 KB) exact |
| `ex_absent_sep_roundtrip`, census `absent_sep_fallback` (V = 1) | degenerate parse | **V ≥ 256** (spi--check 2, 6, 18; case 106 here) |
| `ex_multibyte_sep_roundtrip`, census `binary_proto_0x0a`, `english_prose_space` (c = ' ') | other separator classes | outside W2's composed body (',' only). RSF's class constructor `gen_fwd` is E0-exact on `sep:,[` 117/117 and does not assume Q' ≤ 3 (r4) |
| `ex_malformed_hidden_nonsep_rejected`, Rust `malformed_hidden_nonsep` | X-free psi cycle | **psi-cover sum w x rawlen == n** (case 103) |
| `ex_malformed_hidden_sep_rejected`, Rust `malformed_hidden_sep` | multi-cycle | toy: both guards (r3). Scaled (every cycle holds X): **chase single-cycle** only (case 104) |
| `ex_all_sep_periodic_rejected`, Rust `all_sep_periodic` | periodic, X on every cycle | **chase single-cycle** (the sum passes, r1). In W2 practice V ≥ 256 or **G1*** fires first (spi--check case 4) |
| census `uniform_random_1k` | r ≈ n | exactness (spi--check case 20) |
| census `comma_dense_adv` | comma-dense, periodic | exact (cases 101-102); the arena stress is spi--check 30-36, guarded by **CAP** |
| Lean orientation note (rotate by 1) | output orientation | W2 compares against the reference decode and the CRC (233/233 x1 exact) |
| dual/primal agreement (Rust backward LF decode vs Lean forward psi walk) | two directions | both exact on their inputs; no discrepancy found |
| RLE1 quartet / count interactions, comma runs, same-length different-byte words | - | **not witnessed by the checkpoint** (no RLE1 in Lean or Rust). Case 107 here: exact. Comma runs are spi--check 4 and 15 (G1*) |

**Witnesses with no covering W2 guard: none.** There is no W2 exactness defect from this checkpoint.

## 5. Primitive costs (item 4)

### 5.1 Method and conventions

- **E1 method** (checkpoint, reproduced):
  - valgrind cachegrind with `--I1=32768,8,64 --D1=32768,8,64`, run twice, at `--LL=262144,4,64` (L2) and
    `--LL=2097152,16,64` (a ten-worker L3 share);
  - ROI = per-function totals summed over every file:function line of the `#[inline(never)]` function;
  - 6 TRAIN blocks (ord 0, 20, ..., 100) x 5 repetitions; unit = r or Λ bytes. Setup (`build_runs`, oracle word
    list) is outside the ROI;
  - single process, no output stream: the miss counts are lower bounds.
  - **Block-choice bias:** the six blocks average r = 56,753 against the TRAIN mean of 65,238 (-13%). Smaller tables
    mean fewer misses, in the mechanism's favour, as spi--check found for the inventor's blocks.
- **Checkpoint conversion** (`run_cg.py`):
  issue Ir/4 x 0.2048 + Bcm x 3.65 + (L2mr - L3mr) x {1.33 MLP | 2.87 dep} + L3mr x {4.45 | 14.0} + L3mw x 0.61.
  Here L2mr counts L2 misses, i.e. accesses served by L3, so **every miss is priced one level too cheap**: L3 hits are
  charged the L2-hit price, DRAM the L3 price, and L1-miss/L2-hit accesses nothing. For gathers this is optimistic.
- **W2 conversion** (spi--check s2), applied here to the same counts (`scripts/price_both.py`):
  - streams: L3 hit 0.61, DRAM 18.9, LL write line 0.61;
  - gathers: L2 hit 1.33 | 2.87, L3 hit 4.45 | 14.0, DRAM 27.9 | 87.8 (MLP | dependent).
- **x1 scale:** r_x1 = 15.549 M; Λ_x1 = 37.39 M B (checkpoint) or 37.35 M (W2 scale; 0.1% apart).

### 5.2 Table

| primitive (unit) | Ir | Bcm | D1mr | L2mr | L3mr / L3mw | ns/u checkpoint conv MLP / dep | ns/u W2 conv | x1 ms ckpt / W2 | class | complete or fragment |
|---|---:|---:|---:|---:|---:|---|---|---|---|---|
| `f_order_count_pass` (r): pass 1 histogram + pass 2 scatter to 256 F-bucket lists | 29.01 | 0.0001 | 0.157 | 0.149 | 0 / 0.025 | 1.70 / 1.93 | 1.59 | 26.4-30.0 / 24.8 | E1 (reproduced) | **fragment**: W2's front-emitted per-byte run lists, standalone |
| same, unchecked twin (reconcile) | 14.51 | 0.0002 | 0.157 | 0.149 | 0 / 0.025 | 0.96 / 1.19 | 0.85 | 14.9-18.5 / 13.2 | E1 (new) | fragment |
| `compact_4b_merge` (r): passes 1-3, writes edge4 = (single << 31) \| first target run | 62.60 | 0.236 | 0.346 | 0.339 | 0 / 0.050 | 4.55 / 5.07 | 4.31 | 70.7-78.9 / 66.9 | E1 (reproduced) | **fragment**: run graph only; no walk, dictionary, pieces or guards |
| same, unchecked twin (reconcile) | 38.53 | 0.242 | 0.346 | 0.339 | 0 / 0.050 | 3.34 / 3.86 | 3.09 | 51.9-60.0 / 48.1 | E1 (new) | fragment. The checkpoint's "33.02 Ir elided" (main.rs lines only) is not this: 5.5 Ir a run of real loads and address arithmetic sit in core/slice/index.rs lines (s5.3) |
| **merge pass 3 alone, checked** (reconcile; input = the per-byte lists) | 29.57 | 0.236 | 0.188 | 0.188 | 0 / 0 | 2.63 / 2.91 | 2.49 | 40.8-45.3 / 38.7 | E1 (new) | fragment = **the merge proper**, comparable to W2's merge3 |
| **merge pass 3 alone, unchecked** (reconcile) | **18.00** | **0.242** | 0.188 | 0.188 | 0 / 0 | 2.05 / 2.34 | **1.92** | 31.9-36.4 / **29.8** | E1 (new) | fragment; equality with the checked output asserted on 6/6 blocks (`out/var_check.txt`) |
| `oracle_dict_spell_4b` (Λ byte): spell every distinct word by per-byte LF steps from free (row, run, length) starts; binary search over `starts[t..r]` on non-single runs | 63.59 | 0.580 | 3.98 | 1.341 | 0 / 0.0013 | 7.16 / 9.22 | 14.86 / 31.73 | 267.6-344.8 / 555-1,186 | E1 (reproduced) | **fragment**: word discovery, deduplication, pieces and the walk are all free |
| same, galloping step from the first target (reconcile) | 48.88 | 0.769 | 2.68 | 1.006 | 0 / 0.0018 | 6.65 / 8.20 | 12.01 / 24.20 | 248.6-306.5 / 449-905 | E1 (new) | fragment; output byte-identical on 6/6 |
| "100% bounds checks elided" estimates (checkpoint) | 13.01 / 33.02 | - | - | - | - | - | - | 13.7 / 46.6-54.7 | **estimate** by file attribution | not a measurement. Measured twins: 14.51 / 38.53 |
| "hypothetical zero-branch 1-L2-hit/byte" spell floor (checkpoint) | - | 0 | - | 1 / B | - | 53.6 ms | - | 53.6 | **arithmetic on MODEL prices** (37.39 M x ~1.43 ns, which includes ~2 Ir/B of issue despite "before issue") | fragment; no evidence class |
| W1/W2 figures used (consumer 23.57, removed 110.42, budgets 53.83 / 77.05, B1 393.16, K-iii 552.8, W1 B1 194.56 / B2 159.25) | - | - | - | - | - | - | - | - | quoted (E1 checked / inventor) | complete bodies, quoted correctly |

**Step statistics** for the spell (`out/var_check.txt`, 6 blocks):
- 23.7-26.1% of spelled bytes step out of a non-single run. The checkpoint says "the 7% non-single runs", but that
  is a share of runs, not of steps;
- the binary search averages an estimated 14.2-14.3 probes on such a step, the gallop 6.9-8.8 (both computed from
  each step's search span, not counted);
- the maximum skip inside an image is 885-1,809 runs.

No wall time appears as evidence in the checkpoint. The census `elapsed_s` and the Lean compile time are run
metadata.

### 5.3 E1 conversion re-derived from raw output

Block 0, `compact_4b_merge`, LL = 256 KiB, 5 reps, r = 51,184, so 255,920 units
(`out/raw_merge_b0_l2.annotate.head.txt`).

**Function totals over all files:**

| counter | total | per run |
|---|---:|---:|
| Ir | 16,026,315 | 62.62 |
| Dr | 4,097,415 | |
| D1mr | 88,481 | 0.3457 |
| DLmr | 85,596 | 0.3345 |
| Dw | 1,539,420 | |
| D1mw | 202,446 | |
| DLmw | 80,187 | |
| Bc | 4,095,365 | 16.00 |
| Bcm | 59,945 | 0.2342 |

The per-run values equal the harness's block-0 line.

**Split by source file:**
- main.rs lines: 8,451,955 Ir = 33.03 a run, which is the checkpoint's "main.rs-only" figure;
- core/slice/index.rs lines: 6,036,800 Ir, with 511,840 loads (2.0 a run) and 2,815,120 branches (11.0 a run).

So the index.rs share is not all bounds checks, and the measured unchecked twin keeps 38.53 Ir.

**Pooled conversion (checkpoint convention):**
- issue: 62.5983 / 4 x 0.2048 = 3.2050 ns;
- mispredicts: 0.236228 x 3.65 = 0.8622;
- memory: 0.339341 x 1.33 + 0.050004 x 0.61 = 0.4818;
- total 4.5491 ns x 15.549 M = **70.73 ms**, which matches.

The dependent form is 0.339341 x 2.87 + 0.0305 = 1.0044, a total of 5.0717 ns = **78.86 ms**, which also matches. The
spell row re-derives the same way: 3.2558 + 2.1181 + 1.7838 = 7.1578 ns x 37.39 M = 267.6 ms. The README gives
267.4 in its table (Λ_x1 37.35) and 267.7 in its text: a rounding inconsistency only.

## 6. Ledger map (item 5)

| quantity | checkpoint | W2 | agree | note / resolution |
|---|---|---|---|---|
| TRAIN n, m, r | 105,298,817; 13,042,101; 7,632,909 (65,238.5 a block, min 47,958, max 136,178) | same (spi--check s3.3; W1) | agree | - |
| r_x1, x1 scale | 15.549 M | 15.549 M; 2.0371 | agree | - |
| V/m | 0.2723 | 0.2723 | agree | - |
| pieces | p_self/m 0.0585 = 6,515.8 a block (merged); the reopen text pairs it with "1.577 M x1" | merged 6,515.8 a block (1.553 M x1), raw 6,618.5 (1.577 M x1) | agree after definitions | the checkpoint mixes merged per block with raw x1. Per-piece budget 34.7 vs 34.1 ns: immaterial |
| D | 3,619.0 a block (0.863 M x1) | 3,619 a block, 0.863 M | agree | - |
| Λ | 156,724 B a block, labelled "156.7 KiB" | 153.1 KiB a block | agree after units | 156,724 B = 153.05 KiB (the label is kB). The two-byte table's "KiB" are kB too (420,012 B = 410.2 KiB). x1: 37.39 vs 37.35 M B |
| Λ / Open's Λ | not stated | 5.0x (153 vs 30.6 KiB) | - | - |
| prefix-trie nodes | N_pre/r 1.2354 | nodes/r 1.235 | agree | - |
| suffix fragments | N_suf/r = N_frag/r 2.0380 | N_frag/r 2.038 | agree | - |
| refinement cells | frag_cells/r 2.2402 | E_bwd/r 3.500 (W1 backward constructor) | consistent | 2.038 ≤ 2.240 ≤ 3.500. A bound for backward cell constructors only, which are dominated by the forward 1.838 r |
| forward events | not measured (W2 quoted) | 1.8383 r TRAIN; 1.9467 HELD; 2.17 distinct HELD | quoted | `edges_gfwd/r` 1.219 is a different quantity (sum of out-degree of the LF-image cover graph), **not comparable** to events |
| single images | single_out 0.9296, single_in 0.9075 | single share 0.9296; single psi pieces 0.9075 r (RSF) | agree | - |
| chains | unary share 0.8896; contracted V 0.1104 r, E 0.3292 r; mean chain 3.28 runs | chain steps 0.8002 r of the 1.838 r events | not comparable | different units (run vertices vs walk events). Contraction is W2 B2's premise (chain compression) |
| LF^k single-run survival | 0.930, 0.912, 0.890, 0.871, 0.853, 0.836, 0.795 (k = 1..64) | - | new E0 | the run-level tower phenomenon that Open's eliminate already exploits (CLOSURES W1 band splice: 83% of removed rows are run-level towers) |
| Patricia trie | prefix 0.0811 r = 1.462 D (5,292 a block, 1.26 M x1); suffix 0.0782 r | - | new E0 | labels still total N_pre = 1.235 r (19.2 M x1) bytes |
| zlib(Λ) | 30.2% of Λ | - | new | not a cost; the checked consumer needs a flat Λ |
| LONG (> 16 B) visit share | 0.8396 | 0.840 | agree | - |
| 16-bit run ids | 28/117 TRAIN blocks have r > 65,536 | - | new E0 | binds only ≤ 2 B-a-run packings, which no W2 body uses |
| byte-local run ids | max 8,478, "fit in 13 bits" | - | **correction** | 8,478 > 2^13 = 8,192, so **14 bits** are needed |
| consumer; removed; budgets; ceiling | 23.57; 110.42; 53.83 / 77.05; 79.78 | same | agree (quoted) | - |
| constructors | B1 393.16 guarded, K-iii 552.8, net -431.33 | same | agree (quoted) | - |
| merge | 62.60 Ir a run incl. count + scatter = 4.55-5.07 ns (ckpt conv), 4.31 (W2 conv) | merge3 57.44 [61.29] Ir, 4.10 ns, + front 0.20 ns | **agree in total** at W2 conventions: 66.9 vs 63.80 + 3.10 = 66.9 ms | the "4 B/run" form is not cheaper as built. Its **pass 3 alone is 2.1x cheaper than merge3** (29.8 vs 63.80 ms, W2 conv) |
| ns an event | not measured | dfs2 11.07 [6.06, 15.34] | - | - |
| working set | "4 B/run packed graph". The probe holds bytes 1 + lens 4 + starts 4 + f_orig 4 + f_len 4 + edge4 4 + lf_st 4 = **25 B a run = 1,593 KiB** at mean r in the merge; its LF step reads starts, lf_st, edge4 and bytes = **13 B a run = 828 KiB** | B1 1,591 KiB peak (1,129 during the walk); Open ~1,464 | **conflict in label only** | the step state is not 4 B a run. With 0.88 MiB output both exceed 2 MiB, so s4 credit = 0 in both |
| traffic | quoted ≥ +2.37 B/B | ≥ +2.37 B/B | agree (quoted) | - |
| HELD | never read | read after freeze | - | - |

## 7. Implications (item 6)

### 7a. What it invalidates or narrows, and by what fact

1. **W2 reopen condition (1): narrowed to "needs a branchless merge"; not refuted.**
   - *Measured fact.* The merge proper (pass 3, unchecked) costs 18.0 Ir, 0.242 mispredicts and 0.188 sequential L2
     misses a run, i.e. 1.92 ns a run or 29.8 ms x1 at W2 conventions. W2's condition assumed 22 Ir and 0
     mispredicts (17.51 ms).
   - *Walk budget.* (53.83 - 6.35 - 29.82 - 0.83) / 28.583 M = **0.589 ns an event** at 1.3x (W2: 1.02). At 1.0x it
     is 1.401 (W2: 1.83). At zero misses and zero mispredicts that is ≤ 11.5 Ir an event (W2: ~20).
   - *With RESCUE's replayed lower bound* on walk memory (depth-first, K layout: 0.315 L2 misses an event = 0.589
     [0.258, 0.983] ns), what is left for instructions is **0.000 [+0.331, -0.394] ns an event**, i.e. 0 [6.5,
     negative] Ir. Condition (1) is therefore closed at the central unless a merge at ≤ 22 Ir with ~0 mispredicts
     exists. That merge would be branchless (merge-path / cmov), and nobody has shown one.
   - *If the per-byte run lists cannot be front-emitted* at W2's 3.10: the standalone unchecked count pass is
     13.2 ms, and the walk budget falls to 0.235 ns an event.
   - *"Records ≤ ~4 B a run".* A 4 B edge record still needs starts, lf_st and the byte to take one step: 13 B a run,
     828 KiB a block. No r-indexed record is L1-resident at r ≈ 65K even at 1 B a run (64 KiB > 32 KiB). The clause
     must be read as an L2-sized table (≤ 4 B a run ≈ 255 KiB), and the checkpoint's representation does not meet
     it.
2. **W2 reopen condition (2): narrowed to word sources that do not step through run tables.**
   - Spelling distinct words by per-byte LF steps costs ≥ 6.65 ns a byte even with free word starts and a galloping
     search (checkpoint convention; ≥ 12.0 at W2's). That is ≥ 288 ns a word at 43.3 B a word, against the ≤ 62.4
     ns-a-word all-in budget (53.83 / 0.8625 M).
   - Flat-dictionary bytes get at most 1.44 ns each even with everything else free. That is copy-class work (MODEL:
     0.61-0.62 ns a byte), so a condition-(2) constructor must get its words as copies, not as per-byte inversion
     steps.
   - Per prefix-trie node byte the allowance is ≤ 2.80 ns (19.2 M x1), still below any measured step.
   - Condition (2) remains formally open only for an operation that obtains words without per-byte inversion work.
     Nobody has proposed one.
3. **W2 reopen condition (3).**
   - With the measured merge, the walk room for a sparse class falls from 29.14 to 16.83 ms (-42%). Read at 11.3 ns
     an event, that is ≤ 0.096 r.
   - I cannot reproduce W2's "~0.13 r" from its stated terms: (53.83 - 6.35 - 17.51 - 0.83) / 11.3 ns / 15.549 M
     gives 0.166 r. The ranker should resolve which is meant; either way the allowance shrinks by 42%.
4. **The checkpoint invalidates nothing W2 established.**
   - Its Lean certificate theorem confirms W2's guard pair: the sum over pieces plus the chase, together equivalent
     to the chase-sum certificate.
   - Its Q' law confirms that the X_L-to-X_F coordinate change costs ≤ 3 pieces for single-byte c (negligible).
   - Its census reproduces W1/W2 counts exactly.
5. **Composition variant (Psi_X induced from Psi_R): untouched.**

### 7b. Mechanisms it leaves open

No new mechanism is named. Its reopen clause is W2 condition (2) plus the s4 working-set rule, with "no r-sized
tables, no random Λ traversal" added. Its structural census items are variants of the same family:
- *Unary contraction (89% of runs; 0.110 r vertices)* is W2 B2's chain-compression premise, closed on the inventor's
  floor. Computing the contraction needs the r-sized run graph (≥ 29.8 ms measured). A contracted DFS would still
  run about 1.3 r events (1.838 r - 0.80 r chain steps + ~0.24-0.33 r chain entries), against ≤ 0.10-0.17 r.
- *LF^k run survival* is the run-level tower structure that Open's eliminate already contracts.
- *Patricia counts* would give a per-node constructor (42.7 ns a node at the full budget), but no exact operation
  discovers branch nodes without walking the chains. RSF records the same "per-trie-node" gap.

None of these is genuinely different from the separator first-return map / interval dictionary. **No genuinely
different mechanism remains from this checkpoint.**

### 7c. Over-claims

1. "Reopen condition #1 refuted". Only the merge clause was examined. It was measured with count and scatter
   included and bounds checks on, and the merge proper meets the Ir clause. Correct reading: narrowed (s7a.1).
2. "Dictionary materialization lower bound 267.7-344.8 ms". This bounds per-byte LF-step spelling with a full-suffix
   binary search. It is neither a bound on materialisation (B1: 0.92 ms beyond the walk) nor tight for its own
   method (gallop -7% at its convention), and its convention under-prices gathers by one cache level.
3. "SPI cannot clear 9.80 through any constructor that builds a per-L-run transition table (≥ 46.6 ms)". This is
   universal over constructors on the strength of one implementation and an estimate. The measured merge proper is
   29.8 ms, and the elided-check figure (33.02 Ir) is below the measured unchecked twin (38.53).
4. "Ultra-lean 4 B/run packed graph". The step needs 13 B a run, and the merge holds 25 B a run (1,593 KiB, the same
   as B1's peak).
5. "Exact generic semantics" and "exact necessary-and-sufficient psi_cover == n certificate". The iff is proved for
   an abstract orbit. The implemented SPI constructor and consumer are correct only on 8 toy `decide` cases. The
   ≤ 3-piece theorem is about a formula; its bridge to columns is census-checked or bounded only. "Arbitrary
   separator predicates" applies to the roundtrip examples, not to the Q' law (r4).
6. Smaller corrections:
   - "Byte-local run IDs fit in 13 bits" needs 14 bits;
   - "156.7 KiB" is 156.7 kB (153.05 KiB);
   - "binary search on the 7% non-single runs" is 24-26% of spelling steps;
   - the docstring's "2 pieces if p is first or last" can be 1 piece;
   - `census_smoke3.json` is stale relative to the committed script.
7. **No universal inverse-BWT impossibility is claimed.** The executive verdict is scoped to "tested and newly
   analysed constructor factorizations" for SPI. Item 3 is the only claim broader than its evidence, and it is
   scoped to SPI constructors.

### 7d. Corrections the W2 records need

1. **spi--check s6.4 and the CLOSURES W2 amendment "Psi-cover guard: sum of w x rawlen == n"**: state it as
   necessary, not sufficient.
   - It rejects columns that have a psi cycle with no X row (case 103; r2).
   - A multi-cycle column whose every cycle holds an X row passes it: Lean r1 `[44,44,44]`, cases 104-105, and
     spi--check case 1. Those are rejected by the **chase single-cycle** guard.
   - The two together are equivalent to the checkpoint's chase-sum certificate, and both must stay in any production
     form.
2. **spi--check s6.3 and the malformed set.**
   - The consumer port's oracle assertion `assert_eq!(fin, s.final_n)` (ck main.rs:1284) fires before the chase on
     case 105 (p's cycle comma-free, every ',' on a second cycle). `malformed_run.py` would class that as MISMATCH.
   - With only that oracle check disabled (`w2ck_noracle`), the chase refuses. This is not an exactness defect.
   - Add cases 103-105 (two-cycle columns: X-free, X on both cycles, p's cycle X-free) to the malformed set.
3. **W2 condition (1) of the SPI row** (CLOSURES W2 row 1; spi--check s8.3).
   - Replace the assumed 22-Ir zero-mispredict merge (17.51 ms) by the measured best merge: 18.0 Ir + 0.242
     mispredicts a run = 29.8 ms x1 (W2 conventions; this file s5.2). Walk budget 1.02 → 0.59 ns an event (1.83 →
     1.40 at 1.0x).
   - Add "a branchless merge at ≤ 22 Ir and ~0 mispredicts" as an explicit requirement.
   - Read "records ≤ ~4 B a run" as the whole per-step state, which the 4 B edge record alone does not achieve.
4. **B1 merge term (information only; the STOP is unchanged).** If the edge4 form carries what dfs2 needs (unverified:
   dfs2 reads 8 B records and 16 B out-edges), merge3's 63.80 drops to ~29.8. B1 would then be ~359 ms and its
   checked net -387 (-272 at 1.0x).
5. **W2 condition (2).** Add "without per-byte LF or psi steps through run tables to spell words": measured ≥ 288 ns a
   word (≥ 520 at W2 conventions) with free word starts.
6. **W2 condition (3)'s "~0.13 r".** It is not reproduced from W2's stated terms (0.166 r), and it falls to 0.096 r
   with the measured merge.
7. **The front-emission term** (spi--check s3.3; 3.10 [0, 7.10]). If fusion into the front fails, the standalone
   measured price is 0.85 ns a run = 13.2 ms (W2 conv, unchecked) / 26.4-30.0 (checked, checkpoint conv). The hi of
   that term should cite this measurement.

## 8. Destination-feasibility rows for the ranker

| item | net at the 9.80 bar (x1 ms, checked 1.3x) | gap share (108.8-130.1) | kind |
|---|---|---|---|
| SPI consumer at a free constructor | **ceiling 79.78**, not a body | none credited | ceiling only; not promoted |
| B1 with the pass-3 merge (hypothetical, unverified interface) | -387.2 (1.0x: -272.3) | 0 | a cost cut inside a STOP body; not an incremental gain |
| pass-3 merge as a component | -34.0 ms on B1's merge term | 0 | only useful if some SPI body ever approaches its line; none does |
| checkpoint's other primitives | fragments, all ≥ 13.2 ms each | 0 | lower-bound evidence only |

**A route to 83.88 ms at ten workers: none from this checkpoint.** The SPI destination closure (RANKING s5: the free
ceiling misses every corner) is unchanged.

## 9. Counterevidence and caveats

- **Conventions point both ways.** For gathers, the checkpoint's convention is optimistic (W2's prices the spell at
  2.1-3.4x more). For prefetched streams it is pessimistic: the merge is 4.55 ns at the checkpoint's 1.33 a line
  against 4.31 at W2's 0.61. No verdict depends on the choice.
- **My pass-3 isolation assumes two things.** That the per-byte run lists are front-emitted (W2's accounting), and
  that the 0.24 mispredicts a run are intrinsic to this loop shape. A branchless merge could remove them. That is the
  one experiment that could reopen condition (1)'s merge clause (s10 Q1).
- **All E1 runs here use the checkpoint's six blocks**, which are 13% below mean r. Misses are lower bounds: one
  process, no output stream, an exclusive LL.
- **Cases 101-107 are synthetic.** Cases 103-105 are extended-BWT columns and are not block-sort outputs of one
  text. They test the guards, not corpus behaviour.
- **The W2 composed body here is spi--check's built binaries**, used read-only. `w2ck_noracle` differs from ck by one
  line.

## 10. Open questions

1. **Does a branchless exact merge exist at ≤ 22 Ir and ~0 mispredicts a run?** Falsifier: an E1 run of a merge-path
   / cmov pass 3 on the same six TRAIN blocks, priced at W2 conventions.
   - If it reaches ≤ 17.5 ms, W2 condition (1) returns to its 1.02 ns-an-event budget. RESCUE's memory floor then
     still leaves only 8.4 Ir an event.
   - If it does not, condition (1) is closed at the central.
2. **Can dfs2 run on edge4 + starts + lf_st instead of merge3's records?** If so, B1's merge term is 29.8, not 63.8.
   Its STOP is unchanged.
3. **Which "0.13 r" did W2 condition (3) intend** (s7a.3)?
4. **A general-n Lean theorem** `reconstructFromSPI (buildSPI L p sep) = some (rotation of directPsiWalk)` for
   single-cycle L, and `none` otherwise; and the Q' bridge for general L. These are research value only: the corpus
   exactness is E0-established.

## 11. Files

`ag-reconcile/spi-math-basis/`:

| file | contents |
|---|---|
| `commands.sh` | every command, in order |
| `lean/compile.log` | checkpoint file: exit 0, 23 axiom lines |
| `lean/compile_plus.log` | extension: exit 0, 29 lines |
| `out/rust_synthetic_verify.txt` | Rust synthetic suite and 8-block verify |
| `out/census_smoke3_rerun.json`, `out/census_smoke3_vs_train117.txt` | census rerun and its comparison |
| `out/cg_primitives_repro.json`, `out/cg_repro_compare.txt` | E1 reproduction and comparison |
| `out/cg_variants.json`, `out/var_check.txt` | variants and their equality checks |
| `out/price_both.txt` | both conventions |
| `out/raw_merge_b0_l2.annotate.head.txt` | raw re-derivation |
| `out/synth_cases.txt`, `out/w2_body_on_ckpt_witnesses_fk2.jsonl`, `out/w2ck_noracle_on_witnesses.txt` | witnesses through W2's body |

Source hashes (sha256):

| file | hash |
|---|---|
| `rust_probe_var/src/main.rs` | `e4df4d19…` |
| `w2ck_noracle/src/main.rs` | `c0548405…` |
| `lean/SpiRefPlus.lean` | `59e99a1f…` |
| `scripts/synth_ckpt_witnesses.py` | `a2365cc6…` |
| `scripts/price_both.py` | `521181a9…` |
