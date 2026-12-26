# W2 ag-reconcile: `research/spi-math-foundations` at 9f1511b2

Role: independent reader and verifier of one preserved separator-parse inversion (SPI) checkpoint, reconciled with
the W2 ledger (`spi--check.md`, `spi-consumer.md`, `spi-forest-kernel.md`, `retained-set-frontier.md`,
`model/CLOSURES.md` W2 rows). Its prose is treated as claims to verify. Work files are in
`waves/W2/ag-reconcile/spi-math-foundations/`; commands are in its `COMMANDS.txt`. Units are x1 ms (MODEL s0)
unless stated. The bar is the frozen 9.80 ms x1 net with the 1.3x margin on added work. TRAIN only was read
(x1 ord < 117); no HELD block was read.

## 0. Result

- **The checkpoint holds up as research, and its STOPs stand. It contains no exact net survivor, nothing for the
  native lane and no destination route.** I reproduced every number I re-ran exactly. That covers the Lean
  compile, the 11 executable witnesses (now also kernel-checked), the census, the multi-separator census and the
  E1 instruction and branch counts. Its miss counts agree within allocation-placement noise.
- **Its mathematics is correct but narrower than its prose.** The Lean file proves the psi/LF bijection,
  first-return existence, the spelling (tower) law, the single-byte word structure and same-word domain
  monotonicity, for any byte list L and any p. Three things are missing:
  - **No cost theorem.** No lower bound and no cost law of any kind is formalized.
  - **Guard laws only by instance.** The RLE1 word-local law and the psi-cover guard law appear only as instances.
    I added bounded exhaustive checks of both: 0 violations in 343,383 streams and 0 mismatches in 63,972 maps.
  - **The executable witnesses were never kernel-checked.** The checkpoint says they pass "in the kernel", but
    `#guard` runs compiled code. I re-checked all 11 with `decide +kernel`.
- **The "correction to W1 I1" corrects nothing W1 claimed.** W1 never asserted that word buckets have contiguous
  images. Its piece count is the checkpoint's p_self exactly, on every TRAIN block (762,352 = 762,352).
- **Its new constructor costs are fragments.** The rank-1 "constructor" (168.85) is three measured kernels that
  emit no pieces and no words (132.52 E1), plus 7.18 of terms borrowed from W2, plus an assumed core term (29.15)
  that has no algorithm behind it. The "zero-mispredict floor" (69.68) leaves out the measured head pass and any
  dictionary. Charging the full constructor only strengthens the STOP:
  - head pass at its measured issue cost: 85.14, net 1.0x +1.71, checked -30.90;
  - plus a segment dictionary: 99.80, net 1.0x -12.95, checked -49.96;
  - all-in at measured prices: 181.8, checked -156.6.
- **It narrows three W2 premises and adds one closure.**
  - Reopen (1) is narrowed: 4 B a run is not L1-resident, no branchy merge reaches 22 Ir, and chain exits
    mispredict.
  - Reopen (3) is closed for both known constructor directions.
  - Two-sided WordIET elimination to X_c is closed. It needs 0.993 r = 15.44 M eliminations x1, 5.79x Open's
    steps, which cost 105-142 ms x1 at Open's own measured step price.
  - Reopen (2) stays open.
- **No W2 exactness defect was found.** Every adversarial witness maps to an existing W2 guard, or needs none.

## 1. Pins and scope

| item | value |
|---|---|
| ref | `origin/research/spi-math-foundations` = `9f1511b25ff1f2941ebb979af610d134622d5853` (`rev-parse --short=8` = 9f1511b2) |
| research dir | `research/spi-foundations/` (SYNTHESIS.md, lean/SpiSpec.lean, scripts/, out/, bench/); blog/frontier/workstation files on the branch ignored |
| SpiSpec.lean sha256 | `e89b17966b50c39e79aca88267702a9f999ef386f09e0e3498304f6389e64e15` (git ref = extraction = my copy) |
| bench main.rs sha256 | `2b6dc02cef3365306d717c50a6e34887faa94a2e275855a650f0ce7f6047321c` |
| toolchains | Lean 4.37.1 (commit 6be762c4); rustc 1.99.1; valgrind 3.22.0 |
| captures | UC_DATA = scratchpad `uc/data`; TRAIN x1 ord < 117 only |
| Cachegrind outputs | regenerable in the scratchpad; sha256 in `out/cg_outputs.sha256`; per-function tables in `out/cg_l{2,3}_functions.txt` |

The checkpoint's scope is c = ',' (plus 9 other single-byte separators, census only). It covers x1 TRAIN: 117
blocks for the census, 5 for elimination, and 24 for E1 (ord 0, 5, ..., 115, the W2 spi--check sample). It uses
the frozen MODEL prices and the W2 checked consumer (23.57) and removed figure (110.42).

## 2. Verdicts stated by the checkpoint (task 1)

| # | verdict | binding term (as stated) | scope | my assessment |
|---|---|---|---|---|
| V1 | **STOP on all SPI constructor families**; no native prototype warranted | zero-mispredict floor 69.68 gives -10.81 checked; E1 subtotal 139.70 = 2.60x the 53.83 checked budget | ',' x1 TRAIN; frozen 1.3x | **Supported, with a narrower scope.** It covers run-graph refinement and walk constructors (forward trie, backward cells, two-sided elimination, chain collapse), which is W2's own closure plus two new variants. "All families" overreaches, because per-word constructors (W2 reopen (2)) are untested. Under the frozen checked rule the STOP holds for every variant measured. |
| V2 | Rank 1, compact both1-chain collapse + 12-lane chase + optimistic core: **STOP** | 168.85 (139.70 without core); net -82.00 at 1.0x, -139.73 checked | ',' 24 TRAIN blocks E1 | **The STOP is supported, but the body is a fragment, not a constructor.** Only 132.52 is E1. The 7.18 of front and fixed terms are W2's DFS terms. The 29.15 core is an assumption (0.625 r at 3 ns, no algorithm). There are no pieces, no words and no exactness. Re-priced all-in (s5.3): 181.8, checked -156.6. |
| V3 | Rank 2, W2 run-forest DFS: STOP | 386.54 (393.16 guarded), -422.72 | cited from W2 | Agrees with W2 (cited exactly). |
| V4 | Rank 3, K-iii/K-ii: STOP | 615.8 / 777.3 at the W1 consumer 31.50 | cited | **Stale but the same verdict.** These are the W2 inventor's figures. The W2 check re-priced K-iii at 552.8 [285.2, 871.1] with the checked consumer. |
| V5 | Rank 4, backward suffix-trie cells: STOP | 3.500 r cells (W1 I2) | cited | Agrees. |
| V6 | Rank 5, Open-to-SPI composition: STOP | 0.826 m steps, -5.9 | cited from W2 spi-consumer | Agrees. |
| V7 | The zero-mispredict floor "fails 9.80 checked even in zero-mispredict fantasy" | 69.68: net 1.0x +17.17, checked -10.81 | ',' | **True as arithmetic but not a lower bound.** The core term is assumed, and the head pass and the dictionary are free. At 1.0x it would clear the bar. Charging the measured head-pass issue (15.46) makes it fail 1.0x too (+1.71 < 9.80), and a segment dictionary (14.66) makes it -12.95. |
| V8 | Reduction A, two-sided WordIET elimination to X_c (`elimToSet`): "still cannot clear the bar" | 0.993 r eliminations; 1.548 r compositions (max_width) + merge + dictionary | ',' 5 TRAIN blocks, E0 | **Supported, and stronger than stated** (s7a): 15.44 M eliminations x1 at Open's measured 6.8-9.2 ns a step cost 105.0-142.1 alone. The budget needs <= 0.94 ns a step checked (2.44 at 1.0x). The counts reproduce exactly. The non-max_width orders skip 16-101 self-loop nodes, so their totals are incomplete eliminations, not constructor counts. |
| V9 | §4.3 "tight lower bounds" 1-4 | Ω(r) input read; n_ref merge >= 36.73; relay locality and exits; elimination 1.548 r | "across every known exact constructor" | **Only item 1 is a bound, and it is a truism.** Any exact decoder reads its input, and the 6-byte Lean pair does not prove it. Items 2-4 are costs of particular implementations or orders, so they are upper bounds on those, not lower bounds on the family. The W2 22-Ir merge floor (17.51) is lower than item 2's "bound" (36.73). |
| V10 | Reopen only if a non-run-refinement representation delivers psi_X in <= 53.83 checked all-in (<= 3.46 ns a run, incl. alignment, dictionary, G1*, psi-cover, fallback) with WS + 0.88 MiB < 2 MiB | - | ',' | **Consistent with W2 but names no mechanism** (s7b). |
| V11 | "Correction to W1 I1": Q' <= 3 does not imply contiguous images; the pieces are the L_word runs | Lean witness #8 | toy n = 15 | **The witness is correct, the "correction" is not.** W1 I1 counts self pieces, which equal p_self on every TRAIN block, and never claims bucket image contiguity. It corrects the checkpoint's own draft lemma. |
| V12 | G1* is mandatory (#9); count byte = ',' is safe (#10) | RLE1 counterexample | toy | **Correct.** Both agree with W2 spi-consumer s3.1. Sufficiency of G1* is not proved in the Lean file. My bounded exhaustive check found 0 violations (s4.2). |
| V13 | Three "multi-separator invariance laws" | Q' in {1,2,3}; both1_nonsep/r 0.835-0.886; G1* non-vacuous; V/r vs Lambda/r trade-off | 10 separators x 10 TRAIN blocks | **Reproduced exactly for ',', 'a' and '0'.** But law 1 is a theorem, and law 2 holds by construction: both1 does not depend on the separator, only the removal of separator runs does. Law 3 is an observation on 10 of 256 bytes. |
| V14 | "Generic semantics and safe-fallback contract" | psiX exact for any isSep; guards + fallback | any L, p | **Sound in substance** (Lean bijection for any L, plus my bounded check of the cover guard). The contract itself is not formalized. |

## 3. Lean reference semantics (task 2)

### 3.1 Compile and audit

- `lean SpiSpec.lean` gives **exit 0 with empty output** (no errors and no warnings; 3.5 s wall).
- grep for `sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by` finds only line 4, the
  header comment "zero `axiom`". The only `decide` is line 288, a kernel `decide` of `(255 : UInt8).toNat = 255`.
  There are no `#eval`, `#print` or `extern` lines.
- **The checkpoint file contains no `#print axioms` lines,** although SYNTHESIS s2 cites an axiom audit. I ran my
  own: `SpiSpec_audit.lean` is the file plus `#print axioms` for all 59 theorems (`lean/audit.log`).
  - 55 depend on exactly `[propext, Classical.choice, Quot.sound]`;
  - `uint8_ofNat_toNat` and `iter_add` depend on `[propext]`;
  - `iter_succ_right` and `iter_lt_gen` depend on no axioms;
  - none depends on `sorryAx` or `Lean.ofReduceBool`.
- **The `#guard` witnesses are not kernel facts.** In Lean 4.37.1, `#guard` evaluates the term with `evalExpr`
  (`Lean/Elab/Tactic/Guard.lean`, `evalGuardCmd`), that is, with compiled or interpreted code. `#print axioms`
  does not see it.
  - I re-proved guards 3, 4 and 6-10 as theorems with `decide +kernel` (`SpiSpec_kernel.lean`).
  - Guards 1, 2, 5 and 11 go through `bwtOf`, whose `Array.qsort` the kernel cannot reduce (`kernel2.log`). I
    checked them with literal (L, p) from an independent Python BWT (`SpiSpec_kernel3.lean`); each literal is
    also proved to spell its original text.
  - All 11 hold, each with axioms `[propext, Classical.choice, Quot.sound]`. The Python reference
    (`scripts/ref_guards.py`) agrees on all 11.

### 3.2 What the model is

- **Data.** L is `List UInt8` of arbitrary length n. There is no 900,000 cap and no block format. p is a `Nat`,
  and theorems assume membership where needed. Separators are any predicate `isSep : UInt8 -> Bool` in s2, and a
  single byte `sepByte c` in s3.
- **F, LF and psi.** F is implicit through `countLt` / `countEq`. `fAt L j` is the byte b with
  countLt(b) <= j < countLt(b) + countEq(b), found by scanning 0..255.
  - `lf L i = countLt L L[i] + rankBefore L i L[i]`. This is the stable counting rule: equal bytes keep row
    order, the same tie rule as blocks.py and Open.
  - `psi L j = selectEq L (fAt L j) (j - countLt (fAt L j))`.
  - The decode is x_0 = p, x_{t+1} = psi x_t, T[t] = F[x_t], matching blocks.py.
- **Separator set and Psi_X.** X = {x < n : x = p or isSep L[x]}. `firstReturn` iterates psi up to n steps,
  returning (next X row, k, word), where the word is the F bytes along the excursion. psiX, returnTime and
  returnWord project it, and `lfX` is the backward first return.
- **Word parse.** Words are first-return words. For a single byte c, a word ends at its first c, except a word
  that lands on p.
- **Dictionary.** Not modelled: there are no distinct-word table, no ids, no pieces and no tiling.
- **RLE1.** `unrle1Aux prev run acc` is a standalone bzip2 RLE1 decoder: after 4 equal bytes the next byte is a
  count, then the state resets to (0, 0). It is never composed with the inversion.
- **Cycles.** `psiOrbit` / `isSingleCycle` and the W2-style guard `psiCoverOk = p < n && taken == |X| &&
  rawSum == n` are executable checks only. Multi-cycle decoding (W2's reference wraps on p's cycle) is not
  modelled.
- **Interval refinement.** `refineCount p q` counts the common refinement of two width lists of type Nat. It is
  not tied to runs, to the run graph or to elimination.
- **Tests.** `bwtOf` sorts rotations by lexicographic `List` order with `Array.qsort`, which is unstable, so ties
  on periodic texts are unspecified. It is used only in the executable tests.

### 3.3 Theorems (59 proved; grouped where they are helpers)

| theorem(s) | exact statement (faithful paraphrase) | kind | model scope | strength note |
|---|---|---|---|---|
| counting/select helpers (13: `countLt_*`, `rankBefore_*`, `selectEq*`, `countLt_succ`, `countLt_255_add_countEq`, `uint8_ofNat_toNat`) | countLt + countEq <= n; strict rank monotonicity within a byte; selectEq inverts rankBefore; cumulative counts telescope over 0..255 | technical lemmas | any L | needed infrastructure; standard |
| `lf_eq`, `lf_lt`, `lf_strict_mono_same_byte`, `lf_lt_of_byte_lt`, `lf_injective` | lf maps [0,n) into [0,n), is strictly monotone on equal bytes, orders rows by byte, and is injective | semantics law | any L, general n | correct; stable-sort LF |
| `fAtAux_spec`, `fAt_spec`, `fAt_unique`, `fAt_lf`, `fAt_mono` | fAt j is the unique byte whose cumulative bucket contains j; F[lf i] = L[i]; fAt is monotone | semantics law | any L | correct |
| `psi_lt`, `lf_psi`, `psi_lf`, `psi_injective` | psi maps [0,n) into [0,n) and is the two-sided inverse of lf there | semantics law | any L | **holds for every byte list, valid BWT or not** |
| `psi_strict_mono_same_F` | j1 < j2 with fAt j1 = fAt j2 implies psi j1 < psi j2 | semantics law | any L | standard monotonicity on F-buckets |
| iteration helpers (`iter_*`, `mem_xRows_iff`, `p_mem_xRows`, `iter_lf_iter_psi`, `iter_psi_iter_lf`) | iter composes; lf^k inverts psi^k; p in X when p < n | technical | any L | - |
| `firstReturnStep_sound`, `firstReturnStep_none_iff` | the fuelled search returns the first X hit with its exact step count and F-word, and returns none iff there is no hit within the fuel | correctness of definition | any L, p, isSep | correct |
| `exists_dup_lt` (with private `nodup_length_le_bound`, `iter_lt_gen`, `exists_dup_go`), `exists_return_psi` | pigeonhole: any self-map of [0,n) repeats within n steps; psi returns to X within n steps from any x in X | semantics law | any L | correct, general n |
| `firstReturn_exists`, `firstReturn_spec` | for x in X: 0 < returnTime <= n, psiX x = psi^k x is in X, no earlier X hit, and returnWord = [F(psi^t x)] for t < k | semantics law | any L, p, isSep | **strong; the exact definition of Psi_X** |
| `firstReturnBackStep_eq_of_spec`, `lfX_psiX`, `psiX_injective` | lfX (psiX x) = x on X, so psiX is injective, hence a bijection of finite X | semantics law | any L, p, isSep | **Psi_X is a permutation for every L, corrupt or not**, so a guard never needs to test injectivity of an exact Psi_X |
| `spellPsi_add`, `spellPsi_eq_range`, `spellPsiX_eq_spellPsi` | concatenating returnWords over `visits` psiX steps equals the raw psi spelling of the summed return times | spelling (tower) law | any L, p, isSep | correct. It does **not** state equality with T, or that the summed steps are n; that needs single-cycle plus the cover guard (s3.4) |
| `returnWord_single_byte_last` | single byte c, psiX x != p: the word has length k, no c before its last byte, and last byte c | semantics law | single-byte X_c | correct |
| `single_byte_prefix_free` | two such words, one a prefix of the other, are equal | semantics law | single-byte, p-avoiding | correct; the prefix-free code behind "X-rank order = word-suffix order" (that equivalence is not formalized) |
| `Q_prime_constant_except_p` | x in X_c, x != p implies L[x] = c | semantics law (definitional) | single-byte | trivial; "Q' has at most 3 pieces" is an informal corollary |
| `psi_sandwich`, `psiX_same_word_mono` | x1 < x2 in X_c with the same returnWord, and at each step t in (0, k] p lies outside [psi^t x1, psi^t x2]: every z in X_c between them has the same time and word, and psiX x1 < psiX z < psiX x2 | semantics law | single-byte, p-avoidance hypothesis | **genuine**: word buckets are X-rank contiguous and monotone, which explains the exact census identity p_word_only = D. It does not prove that the IET piece count is the number of L_word runs; that is prose |
| `unrle1Aux_acc` | accumulator distributes: unrle1Aux s acc bs = reverse acc ++ unrle1Aux s [] bs | technical | RLE1 alone | - |
| `unrle1_word_boundary_reset` | state (prev, run < 4) followed by a byte b with run = 0 or b != prev decodes like the reset state | one-step decoder lemma | RLE1 alone | **much weaker than the prose** ("any non-separator quartet finishes inside its word ... only separator runs >= 4 cross"). Words, separators and G1* are absent; G1* sufficiency is not proved |
| `refineCount_le_sum_sub_one`, `refineCount_ge_left` | for non-empty width lists, the refinement count is <= len p + len q - 1; for positive p with equal sums it is >= len p | combinatorial bound | Nat lists | elementary. The symmetric >= len q is not proved; nothing ties it to the run graph |
| `elim_unary_no_growth` | if one list has length 1, refineCount <= max(len p, len q) | combinatorial corollary | Nat lists | trivial; it says nothing about elimination work, order or self-loops |

**Executable witnesses** (`#guard`, re-checked in the kernel as above):

| # | instance | kind | note |
|---|---|---|---|
| 1 | "banana$", separator 'a': round trip | example | non-JSON exactness |
| 2 | "hello world!", ',' absent: X = {p}, V = 1, one word = text | example | degenerate class |
| 3 | L = ",,,,", p = 0: four fixed points, `psiCoverOk` false | counterexample | multi-cycle caught |
| 4 | n = 1 | example | - |
| 5 | binary bytes with 0x00 and 0xFF, separator 0x00 | example | - |
| 6 | L = [1, 0, 2], p = 0, sep 1: taken == V but rawSum 2 < 3 | counterexample | only the rawSum half catches it |
| 7 | L = [1, 0, 2], p = 0, sep 2: rawSum == n but taken 1 < V 2 | counterexample | only the taken half catches it |
| 8 | L = "bcabbb,,,,a,aa,", p = 7 (T = "ab,a,ab,b,ab,c,"): rows 7, 8 and 9 share "ab," but map to 6, 11 and 14, with X rows 7-9 between the images | counterexample | refutes contiguous bucket images. Independent recompute: X = {6,7,8,9,11,14}, psiX 6->8, 7->6, 8->11, 9->14, 11->9, 14->7 |
| 9 | words ["a,", ",", ",", ",", [2, 'b']]: whole-stream unrle1 != word-local | counterexample | G1* necessary |
| 10 | "aaaa," + "b,": count byte 44 stays inside its word | example | - |
| 11 | "ax,by," vs "az,by,": distinct first words | example | **not an Ω(r) proof**. The texts differ in one byte, but their BWTs ("yx,,ab", "yz,,ba") differ in three positions |

### 3.4 Semantic gaps against the real decoder

1. **RLE1 is never composed with the inversion.** No theorem says that the dictionary-level RLE1 edit under G1*
   equals whole-block unrle1. Only the one-step lemma and instances #9 and #10 exist. My bounded check:
   `bounded_guards.py` (B) found 0 violations in 343,383 streams over {a, b, ',', 0x02} with n <= 9, and 5,108
   streams with a comma run >= 4 where word-local decoding differs.
2. **The psi-cover guard law is not proved.** The law is taken == V and rawSum == n iff psi is a single cycle.
   - Pencil proof: rawSum is the total length of the cycles that meet X, and taken == V means all of X lies on
     p's cycle. Both together hold iff there is one cycle.
   - Bounded check: (A) found 0 mismatches in 63,972 (L, p, c) cases over a 3-letter alphabet with n <= 7.
3. **There is no round-trip theorem** (inverse BWT of the BWT of T equals T). The round trip is shown on
   instances only. `bwtOf` uses an unstable qsort, which is unspecified on periodic texts.
4. **There is no word-level BWT object.** "Psi_X = psi of the word-level BWT" and "pieces = L_word runs (p_self)"
   are prose. Lean gives only prefix-freeness and same-word domain monotonicity.
5. **Nothing of the consumer or the dictionary is modelled.** There are no pieces (dom, img, w, code), no
   tiling, no links, no chase, no tape, no speller, and no G1* as implemented on pieces (the interval test).
   MAXD, CAP, V >= 256 and admission are also absent.
6. **There are no cost semantics.** No theorem concerns events, runs, instructions or time. `refineCount` does
   not model the run graph, elimination order or self-loops.
7. **Multiple cycles and periodic blocks are only checked, not decoded.** Under the stable rule a valid periodic
   block is multi-cycle, so the guard refuses it and the block falls back to Open's route.
8. **There is no bzip2 front.** MTF, Huffman, run records, origPtr range, n <= 900,000 and CRC are absent.
9. **The executable witnesses relied on the compiler's trusted base** until this reconcile re-checked them in
   the kernel.

What is modelled correctly: the stable tie rule, arbitrary n, arbitrary bytes (0x00 and 0xFF included), p in X
whatever L[p] is, and absent separators.

## 4. Witnesses (task 3)

### 4.1 Re-runs

| witness | checkpoint claim | reproduced | result | W2 guard that covers it |
|---|---|---|---|---|
| Lean compile | exit 0, 0 sorry, standard axioms | yes | exit 0, empty output; audit as in s3.1 | - |
| #guard 1-11 | pass | yes; kernel re-check | all true, in the kernel and in Python | see s4.3 |
| census probe5 (blocks 0, 5, 10, 37, 90, all 5 orders) | table s3.2 | **exact** | `compare_census.py`: 0 field diffs, elimination included (78 s) | - |
| multi-separator ',', 'a', '0' (10 blocks) | table s3.4 | **exact** | identical rows; G1* refusals 0, 1 and 9 | G1* (for any class) |
| TRAIN117 census vs W1 per block | matches W1 I1/I4 | **exact** on V, D, Lambda, p_self (= W1 max_pieces) and n_trie (= W1 fwd trie_nodes) on every block | in1 +118 and out1 +111 runs of ~7.0 M (definitional edge runs) | - |
| s3.3 chain anatomy (no script preserved) | chains 0.266 r, mean 3.19-3.33, p50 1-2, p90 8, max 40-42, >64-run jumps 99.6-99.9%, width <= 16 94.7-98.9% | **reproduced with an independent implementation** (`ind_chains.py`, boundary-union refinement) | heads 424,730, hops 1,412,488 (mean 3.326), n_ref 1,943,104 (24 blocks); per block mean 3.19-3.26, p50 1-2, p90 8, max 41-42, >64 jumps 99.57-99.85%, >4096 77-91%, median jump 0.21-0.23 r, width <= 16 94.9-98.9% | - |
| Patricia / trie (block 0) | n_patricia 4,258, n_trie 63,118 | independent dict-trie | n_trie 63,118; Patricia 4,257 (one-node convention difference); D 2,895, Lambda 120,673, V 31,118 | - |
| E1 bench (24 blocks) | s4.1 per-run table | **Ir and Bcm identical**; misses within placement noise | merge_compact L2 0.2590 vs 0.2603, L3 0.0104 vs 0.0096; chase L2 0.1012 vs 0.0992; collect L2 0.1295 vs 0.1287; D1 and the rest equal | - |
| elimination self-loops | "0 self-loops (max_width) vs 95-101 for degree-first orders" | yes | the census skips self-loop nodes, so those orders' totals are incomplete eliminations | n/a (not a W2 mechanism). An elimination constructor would need a power step or a refusal |

### 4.2 Bounded exhaustive checks added here (`out/bounded_guards.txt`)

- **(A) psi-cover guard.** For every L in {0,1,2}^n with n <= 7, every p < n and every c in {0,1,2}, the two
  checks taken == V and rawSum == n are both true iff psi is one cycle. 63,972 cases, 9,675 accepted,
  **0 mismatches**.
- **(B) G1* law.** For every stream T in {a, b, ',', 0x02}^n with n <= 9 and no run of >= 4 commas, word-local
  unrle1 concatenated equals whole-stream unrle1. 343,383 streams, **0 violations**. G1* is also necessary: 5,108
  streams with a comma run >= 4 decode differently word by word.

### 4.3 Adversarial witnesses mapped to W2 guards

| witness | what goes wrong without a guard | W2 guard | status |
|---|---|---|---|
| #3 all-separator L / one-byte ',' block | fixed points, multi-cycle | psi-cover sum, chase single-cycle, G1* (W2 case 4) | covered |
| #6 multi-cycle with every X row on p's cycle | V-step tour closes, but rows are uncovered | **psi-cover sum w x rawlen == n** (W2 cases 8, 9, 19) | covered |
| #7 multi-cycle with every cycle meeting X | the sum is n, but the tour closes early | **chase single-cycle taken == V** (W2 case 1) | covered; both halves are load-bearing, as in W2 |
| #9 RLE1 count byte after a comma run spread over 1-byte words | wrong bytes from word-local decode | **G1*** (W2 case 15) | covered |
| #10 count byte equal to ',' | none: exact | none needed (W2 case 16 exact) | - |
| #2 / #4 / #5 / #1 absent separator, n = 1, binary bytes, other separator | degenerate parse | **V >= 256** refusal (W2 cases 2, 3, 6, 13, 14, 18); admission p < n | covered (refusal to Open) |
| #8 same word, non-contiguous images | none: W2 pieces carry arbitrary img, and W2's piece count is p_self | none needed | - |
| #11 two texts differ in one non-separator byte | none: not an input defect | - | - |
| 'a' / '0' separator G1* refusals (1/10, 9/10) | comma-class only in W2 | G1* would refuse | irrelevant to the ',' consumer |

**No witness escapes the W2 guards. This checkpoint yields no W2 exactness defect.**

## 5. Primitive costs (task 4)

### 5.1 Costs used by the checkpoint

| primitive | value | unit | evidence | method | complete or fragment |
|---|---|---|---|---|---|
| merge_deg_only (intersection count only, no writes) | 28.519 Ir, 0.2471 Bcm, D1 0.1874, L2 0.1809, L3 0; **36.73** issue+Bcm (43.57 with stream) | per run; ms x1 | E1 | Cachegrind at i9 geometry (I1/D1 32K/8; LL 256K/4 and 2M/16), ROI = function, 24 TRAIN blocks; Ir x 0.0512 + Bcm x 3.65 + L2 x 2.431 | fragment: one pass, no output |
| merge_compact (4 B a run next-run table + flags) | 45.554 Ir, 0.2573 Bcm, D1 0.2992, L2 0.2603, L3 0.0096; **60.71** | per run; ms x1 | E1 | as above; stream memory 0.451/0.1855 = 2.431 ns per L2 miss (W2 merge3's mix) | fragment: no edge list, offsets or pieces |
| collect_chain_heads | 19.424 Ir, 0.3613 Bcm, D1 0.5755, L2 0.1287; **35.97** (issue+Bcm only) | per run; ms x1 | E1 | as above; memory not charged | fragment |
| chase_chains_12 | 22.491 Ir, 0.3575 Bcm, 0.112 L2 a hop (19.896 Ir a run); **35.84** | per hop; ms x1 | E1 | as above; L2 at the MLP price 1.33 | fragment: no byte emission, pieces or words (XOR checksum) |
| core elimination after chain collapse | 0.625 r x 3.0 ns = **29.15** | ms x1 | **none (assumption)** | count picked near 1.548 - 0.903 r; price in the P9.3 range | fragment; no algorithm |
| front | 3.10 | ms x1 | borrowed W2 estimate | - | fragment |
| fixed: roots 0.42 + dictionary copies 0.92 + meta 0.86 + wiring 1.05 + cheapest guard 0.83 | 4.08 | ms x1 | borrowed W2 (E1/estimate) | W2 DFS-route terms | **fragment; its "dictionary" is the DFS route's copy cost, not this route's dictionary** |
| merge 22-Ir floor | 17.51 | ms x1 | borrowed W2 floor | - | floor |
| zero-mispredict floor | 69.68 | ms x1 | composite of E1 issue, borrowed terms and an assumption | merge floor + chase issue + core + fixed | **not a lower bound**: heads, dictionary and pieces free; core assumed |
| rank-1 constructor | 168.85 | ms x1 | 132.52 E1 + 7.18 borrowed + 29.15 assumed | sum | fragment, not exact |
| elimination counts | 1.548 r compositions, 0.993 r eliminations, 0.9028 r unary (max_width) | per r | E0 | census simulation, 5 blocks | counts only, no labels or words |
| census runtimes (elapsed_s 187.73, 111.84) | - | s | **not evidence** (wall time) | - | - |
| consumer, removed, budgets | 23.57; 110.42; 77.05 and 53.83 (4.96 and 3.46 ns a run) | ms x1 | cited W2 E1 / arithmetic | - | complete (consumer) |

### 5.2 E1 conversion re-derived from my own raw outputs (`out/price_reconcile.json`)

- **merge_compact:** 72,737,424 Ir / 1,596,718 = 45.554 Ir a run.
  - issue: 45.554 x 0.2048 / 4 = 2.332 ns a run; at 15.5487 M runs x1 that is **36.27 ms**.
  - mispredicts: 410,807 / 1,596,718 = 0.2573 Bcm a run; x 3.65 = 0.939 ns, or **14.60 ms**.
  - stream memory at the checkpoint's 2.431 ns per L2 miss: 0.2590 x 2.431 = 0.630 ns, or 9.79 ms.
  - total **60.66** (checkpoint 60.71).
- **The same function at W2 spi--check's per-level stream formula** (L3-hit lines 0.61, DRAM 18.9) is **56.28**:
  (0.2590 - 0.0104) x 0.61 + 0.0104 x 18.9 = 0.348 ns a run. The checkpoint's ratio applies merge3's L3 share
  (10%) to a kernel whose L3 share is 4%, so it is about 4.4 ms pessimistic. That is immaterial.
- **Subtotal re-derived:** 139.69 (checkpoint 139.70); 137.99 on the W2 formula.

### 5.3 Full constructor (dictionary, head pass, guards and working set charged once)

| ledger (x1 ms) | constructor | net 1.0x | net checked |
|---|---:|---:|---:|
| checkpoint zero-mispredict floor | 69.68 | +17.17 | -10.81 |
| + measured head-pass issue (15.46; mispredicts zeroed) | 85.14 | +1.71 | -30.90 |
| + segment dictionary (W1 B2 price 14.66) | 99.80 | -12.95 | -49.96 |
| measured fragments on the W2 formula (137.99) + core 29.15 + segment dictionary 14.66 | **181.80** | -94.95 | **-156.56** |
| two-sided elimination to X_c at Open's BM8 step price (6.8-9.2 ns x 15.44 M) | >= 105.0-142.1 (elimination alone) | - | - |

**Working set.** The checkpoint has none, so I computed it from E0 counts and record sizes at the mean of 65,238
runs a block.

| structure | size |
|---|---:|
| front lists, 12 B a run | 764.5 KiB |
| next table, 4 B a run | 254.8 KiB |
| heads, 0.266 r x 4 B | 67.8 KiB |
| core pieces, ~0.33 r x 16 B | ~335 KiB |
| dictionary | 153.1 KiB |
| segment strings, 0.885 r B | 56.4 KiB |
| final pieces | ~102 KiB |
| **total** | **~1,734 KiB** |

- The merge-phase peak alone (front + next + core) is ~1,355 KiB. With the 0.88 MiB output that gives
  2,256-2,635 KiB, above 2,048 KiB. **No s4 cliff credit applies**, as for W2's B1 (1,591 KiB).
- Traffic: the fragment's LL(2 MiB) misses are 0.018 lines a run, at least +0.08 B/B. That is a lower bound for
  the fragment only, in one process, with no pieces or dictionary. No credit is taken.

## 6. Ledger map (task 5)

| quantity | checkpoint | W2 / W1 | agree | note |
|---|---|---|---|---|
| r TRAIN; x1 scale; r x1 | 7,632,909; 2.0371; 15.5487 M | same | yes | - |
| V | 0.4653 r (3,551,230; 30,352 a block) | V/m 0.2723, V x1 7.234 M | yes, exact per block | - |
| pieces | p_self 0.0999 r = 762,352 (6,515.8 a block, 1.553 M x1) | W1 6,515.8 a block, 1.553 M x1; W2 raw 1.577 M | yes | W2's 1.577 M are the forward constructor's raw (unmerged) pieces |
| D | 0.0555 r = 423,427 (3,619 a block, 0.8625 M x1) | 3,619 a block; 0.863 M x1 | yes, exact per block | p_word_only = D exactly (word buckets contiguous) |
| Lambda | 2.4023 r = 18,336,766 B = **153.05 KiB** a block | 153.1 KiB | yes | prose "~157 KiB" is KB, not KiB |
| prefix-trie nodes | 1.2354 r (9,429,522) | W1 1.235 r; CLOSURES "per-trie-node 1.235 r" | yes, exact | - |
| Patricia nodes | 0.0811 r (5,292 a block, 1.46 D) | - | new | independent count on block 0 within 1 |
| in1 / out1 | 0.9296 / 0.9075 | W1 I4 0.9296 / 0.9075 | yes | +118 / +111 runs, definitional |
| Q' pieces | {3: 107, 2: 6, 1: 4}, mean 2.88 | W1 "2.5-2.9" | yes | - |
| G1* refusals, single cycle | 0/117, 117/117 | 0/117, 117/117 exact | yes | - |
| forward events | 1.838 r (cited) | 1.8383 r | yes | - |
| n_ref (F-run x L-run refinement) | 1.2188 r = 18.95 M x1 | not stated | new | - |
| both1 relays | 0.8847 r non-separator | W2 dfs2 chain steps 0.8002 r | **not comparable** | run-level relays vs trie-event chain steps |
| elimination compositions | 1.548 r (24.06 M x1) | forward events 1.838 r | **not comparable** | compositions emit no dictionary bytes; "15.8% below dfs2" is not a like-for-like comparison |
| consumer; removed; budgets | 23.57; 110.42; 53.83 / 77.05 | same | yes | - |
| W2 constructor | 63.80 + 316.39 + 6.35 = 386.54 (393.16) | same | yes | - |
| K-iii | 615.8 | W2 check 552.8 | conflict, resolved | the checkpoint cites the inventor's figure; same STOP |
| merge cost | merge_compact 45.55 Ir, 60.71 ms | W2 merge3 57.44 Ir, 63.80 ms (4.10 ns a run) | not comparable outputs | 4 B a run table vs 827 KiB records + edges; 56.28 on W2's formula |
| per-event cost | chase 2.61 ns a hop (22.49 Ir, 0.3575 Bcm, 0.11 L2; 35.84 ms over 13.75 M hops x1) | dfs2 11.07 ns an event | **not comparable** | a hop emits nothing |
| L2 misses | 0.112 a hop | 0.393 an event | conflict in attribution, resolved | the difference is table size (4 B a run, 256 KiB a block, vs 827 KiB), not lane interleaving: Cachegrind counts misses independently of interleaving. MLP is a pricing assumption |
| ns a run budget | 3.46 (checked) / 4.96 (1.0x) | 53.83 / 77.05 over 15.55 M | yes | - |
| WS | not computed | B1 1,591 KiB, no credit | verdict agrees | my estimate ~1,734 KiB peak, no credit |
| traffic | not computed | B1 >= +2.37 B/B | not comparable | fragment >= +0.08 B/B |
| destination | not addressed | W2 destination ledger: a free-constructor SPI(',') leaves 84.5 ms of lane and fits no corner | consistent | **no incremental gain (every net negative) and no route to 83.88 ms** |

## 7. Implications (task 6)

### 7a. W2 premises this checkpoint invalidates or narrows

1. **Two-sided WordIET elimination to X_c: closed (new row).**
   - It needs 0.993 r = 15.44 M eliminations x1, 5.79x Open's 2,668,970 steps. At Open's own all-in step price
     (MODEL BM8, 6.8-9.2 ns) the elimination alone costs **105.0-142.1 ms x1**, 1.95-2.64x the checked budget.
   - Clearing the bar needs <= **0.94 ns a step** checked (2.44 at 1.0x), or <= 0.60 ns a composition (1.57),
     with the merge at its floor and a segment dictionary.
   - The counts reproduce exactly (E0). The binding term is "elimination steps >= 0.99 r", a property of keeping
     X_c: every non-separator run must be eliminated.
2. **Reopen (1) is narrowed (E1, reproduced).** Three findings:
   - **Merge.** Every branchy two-pointer merge measured misses the 22-Ir floor. merge_deg_only, with no writes
     at all, costs 28.5 Ir and 0.247 Bcm a run; merge_compact 45.6; merge3 57.4. The floor needs a branchless or
     vector formulation that has not been shown.
   - **Residency.** A per-run table of 4 B a run (~256 KiB a block) is **not L1-resident**: D1 misses are 0.64 a
     run and 0.73 a hop. So (1)'s "L1-resident per-event state (records <= ~4 B a run)" is internally
     inconsistent.
   - **Mispredicts.** Chain-at-a-time relay walks pay exit mispredicts at about 1 / mean chain length: 0.3575 a
     hop at a mean of 3.33. "~0 mispredicts" therefore requires branchless lane refill.
3. **Reopen (3) is closed for both known constructor directions.** Three facts combine:
   - forward: W2's own N1 gives E_fwd >= r for every X;
   - two-sided: this checkpoint's elimination needs >= 0.99 r steps;
   - dictionary: any trie-spelling constructor has >= n_trie events, and n_trie >= 1.089 r for all 10
     single-byte separators the checkpoint measured on TRAIN blocks 0, 10, ..., 90 (',' 1.27, '"' 1.09, up to 12.8
     for rare bytes). I reproduced the rows for ',', 'a' and '0' exactly.

   Events <= 0.13 r is therefore reachable only by a constructor that is neither forward nor eliminative. Such a
   constructor falls under (2).
4. **Reopen (2) is not invalidated; one clarification.** An all-in per-word constructor still reads r runs, so
   it needs an O(r) sequential term at streaming prices. The cheapest measured run-graph pass is merge_deg_only at
   22.7 ms issue-only x1. The per-word envelope also has to cover 43.3 dictionary bytes and 22.3 trie nodes per
   distinct word. Patricia nodes (1.46 D) do not reduce the bytes.
5. **Chain collapse with a 12-lane schedule is a variant of the closed run-forest row** (W1 B2 path compression,
   W2 dfs2 chain path). Its measured fragments (132.52 E1) exceed 53.83 before any core, dictionary or pieces.
   No reopen.

### 7b. Mechanisms the checkpoint leaves open

**None.** Both "new reductions" re-derive the same interval dictionary, the separator first-return map, by
run-level refinement:

- elimToSet X_c is Open's WordIET elimination retargeted to X_c;
- chain collapse is W1 B2 / W2 B1 path compression run on lanes.

The reopen line, "a genuinely non-run-refinement representation", names a premise but no mechanism, no cost and
no experiment. The locality census (99.6% of hops jump more than 64 runs) is measured in row-order run numbering
on a chain-at-a-time schedule. It does not exclude a level-synchronous schedule that exploits psi's monotonicity
within F-buckets, but that is a schedule variant of the same 1.84 r events, which CLOSURES already excludes
("order or layout alone cannot"). It is not a new mechanism.

### 7c. Over-claims

1. "STOP on **all** SPI constructor families". The evidence covers run-graph refinement and walk constructors;
   per-word constructors are untested.
2. §4.3 "tight lower bounds". Item 1 is a truism, and the Lean pair does not prove it. Items 2-4 are costs of
   specific implementations or orders, not lower bounds. The W2 merge floor (17.51) sits below the claimed
   alignment "bound" (36.73).
3. "All 11 executable #guard assertions pass **in the Lean 4 kernel**". They were evaluated by compiled code.
   This reconcile kernel-checked them.
4. "Axiom audit via #print axioms". No such lines are preserved; this reconcile's audit confirms the claim.
5. "Correction to W1 I1". W1 never made the claim. W1's piece count equals p_self exactly.
6. `unrle1_word_boundary_reset` is described as a word-boundary theorem. It is a one-step decoder lemma; G1*
   sufficiency is not proved.
7. "12-lane interleaving **does hide memory latency** (L3mr = 0.000 ...)". Cachegrind has no MLP. The lower miss
   counts come from the 4 B a run table, and latency hiding is a price assumption.
8. "Rank 1 constructor 168.85 (E1)", "2.3x faster than dfs2". It is a fragment with an assumed core, compared
   against a complete exact constructor.
9. "Zero-mispredict theoretical floor". It is not a floor: core assumed, heads and dictionary free.
10. "both1_nonsep pinned regardless of separator" as a law. It holds by construction.
11. "Lambda ~157 KiB a block". It is 153.05 KiB (157 KB).
12. Universal impossibility is **not** claimed. The bounds are scoped to "every known exact constructor of
    psi_{X_c}". Item 1's Ω(r) is universal but trivial.

### 7d. Corrections for the W2 records

1. **CLOSURES W2 SPI row, reopen (1).** Replace "L1-resident per-event state (records <= ~4 B a run)" with
   "L2-resident per-event state at <= ~4 B a run, with D1 misses priced". The E1 measurement: 0.64 D1 misses a
   run and 0.73 a hop at 4 B a run. Add that no branchy two-pointer merge reaches 22 Ir (28.5 Ir with zero
   writes).
2. **Reopen (3).** Retire it or merge it into (2): N1 (E_fwd >= r) together with elimination steps >= 0.99 r
   leaves no known direction with events <= 0.13 r. Record n_trie/r >= 1.089 for the 10 single-byte separators
   (10 TRAIN blocks) as the dictionary floor.
3. **Reopen (2).** Make "all-in" explicit: it includes one O(r) sequential pass over the runs (cheapest
   measured: 22.7 ms issue-only x1).
4. **Add a closure row**, "two-sided WordIET elimination to X_c (any order)":
   - binding: 0.993 r eliminations = 15.44 M x1 = 5.79x Open's steps, 1.548 r compositions;
   - budget: <= 0.94 ns a step checked, against BM8's 6.8-9.2;
   - status: inventor-only E0, reproduced here;
   - non-max_width orders leave self-loop nodes uneliminated.
5. **Guard laws.** Record the bounded exhaustive support for the W2 G1* law and the psi-cover/chase guard pair,
   now E0 supported beyond the spi-consumer proof sketch: 0/343,383 and 0/63,972.
6. **No exactness correction.** No W2 guard gap was found from this checkpoint.

## 8. Counterevidence and caveats

- **Placement noise.** My L2 and L3 counts differ from the checkpoint's by up to 8% on small L3 counts
  (allocation placement). This changes no figure by more than 0.1 ms x1.
- **The WS estimate is not a measurement.** It is arithmetic on E0 counts with assumed record sizes (12, 4 and
  16 B). Under a phase-split accounting with the front lists dropped after the merge, the chase phase alone
  (~970 KiB) plus the output would fit under 2 MiB. The frozen rule uses the block's set, as W2 did for B1, and
  the verdict does not depend on this.
- **Elimination at Open's per-step price may overstate unary steps** (91% of them), since a pure relink is
  cheaper than a Rauzy step. Even at 2.44 ns a step, about 2.8x below BM8, the 1.0x budget is only just met, and
  the checked budget needs 0.94 ns.
- **The core term (29.15) has no algorithm.** If a branchless head pass (~5 Ir a run) and a cheaper core
  existed, the floor could approach 77.05 at 1.0x. It still fails the frozen checked rule (-10.81 before any
  dictionary).

## 9. Open questions

- A Lean proof of the psi-cover guard law and of G1* sufficiency over the real word parse. Both are small. They
  would make the W2 guards formal rather than argued plus bounded-checked.
- A branchless merge (merge-path or SIMD boundary union) on the 24-block sample, to settle whether the 22-Ir
  merge floor in reopen (1) is attainable at all. A single E1 run would answer it. It cannot rescue SPI alone:
  the walk term binds.
- Whether any per-word mechanism exists whose O(r) part is a pure streaming pass, which is reopen (2). This
  checkpoint offers none.

## 10. Files

- `spi-math-foundations/COMMANDS.txt`: every command run, in order.
- `lean/`: SpiSpec.lean copy, `compile.log`, `audit.log` (59 `#print axioms` lines), the `kernel*.lean` and
  `.log` files (kernel re-checks), and `theorems.txt`.
- `scripts/`: the checkpoint's two scripts (copies), plus this reconcile's `ref_guards.py`, `bounded_guards.py`,
  `compare_census.py`, `ledger_map.py`, `ind_chains.py` and `price_reconcile.py`.
- `out/`: re-run census, multi-separator and comparison outputs, `ledger_map.txt`, `ind_chains_24.jsonl`,
  `bench_native_counts.txt`, Cachegrind logs and per-function tables, `price_reconcile.json` and
  `bounded_guards.txt`.
- `bench/`: copy of the checkpoint crate source. It was built only in a scratchpad target directory, never in the
  repository.
