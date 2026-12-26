# W2 addendum: reconciliation of six independent separator-parse checkpoints with the W2 SPI ledger

Role: reconciler. Inputs are the six reader files in this directory (`spi-math-foundations.md`, `ag-spi-math-basis.md`,
`lean-bounds.md`, `algebraic-reductions.md`, `spi-foundations.md`, `spi-math-basis.md`), the W2 SPI record
(`../spi--check.md` whole; `../spi-consumer.md` s0-s3 and s8; `../spi-forest-kernel.md` s0-s3; `../spi-cell-kernel.md`
s0; `../retained-set-frontier.md` s0; `../destination-ledger.md` s0, s6, s7, s10.3, s13; `../RANKING.md` s0, s4, s5;
`../RESCUE.md` s0, s3, s4 item 1), `../../W1/interval-maps.md`, `model/MODEL.md` and `model/CLOSURES.md`. The
checkpoints' and readers' prose is treated as claims. Units are x1 ms (MODEL s0). The bar is the frozen **9.80 ms x1
net**, read as the checked central with the 1.3x margin on added work; it is not relaxed anywhere below. Evidence
classes: E0 exact capture counts, E1 Cachegrind at i9 geometry priced with MODEL s2, E2 VM timings (may only reject),
E3 prior i9 hardware. Cloud wall times are not evidence and are listed only to be rejected.

What this file re-ran itself (s9): all six Lean models recompiled from copies; eleven scaled adversarial witnesses
gathered from four readers (renumbered 141-402) re-run through W2's composed body (spi--check `fk2` checked and
unchecked constructor, bytes compared, then the `ck` checked consumer); the four the W2 driver labels MISMATCH
re-run with the harness-only oracle value neutralised; the ledger arithmetic (`reconcile/cmd/ledger.py`). No HELD
block was read (no checkpoint makes a HELD claim of its own). No commit, push, CI, hardware run or change under the
read-only checkpoint extractions or any branch.

## 0. Result

1. **No exact net survivor.** The best complete, exact, malformed-safe constructor anywhere in the seven records is
   still W2's B1 with the arena guard (run graph by one sequential merge, forward depth-first trie walk, CAP guard):
   **393.16 [219.65, 557.94] ms x1**. With the checked consumer (23.57 [18.29, 35.55]) the checked net is
   **-431.33 [-665.32, -106.62]** (1.0x -306.31), against an admission line of 53.83 (77.05 at 1.0x). No checkpoint
   contains a cheaper *complete* constructor. Substituting the only cheaper checkpoint primitive that could plausibly
   compute the same term (the measured merge proper of `research/spi-math-basis`, 29.82 against merge3's 63.80;
   interface to the walk unverified) gives 359.18 and **-387.15**. The most favourable all-in figure that any
   checkpoint supports at measured prices (the chain-collapse route of `research/spi-math-foundations`, with an
   assumed core term) is 181.80, checked **-156.56**.
2. **Full-constructor floor.** At the proved minimum forward event count (E_fwd >= r) priced at the issue cost alone
   of the cheapest complete exact event ever measured (dfs2, 73.6 Ir, zero misses, zero mispredicts, 3.768 ns), with
   the merge free and the fixed terms and cheapest guard added, the constructor is **62.67 ms x1: checked -1.69**.
   Adding the cheapest measured exact merge proper gives **92.49: 1.0x -5.64, checked -40.46**. So the bar closure
   holds at the frozen margin even at the proved count, and at 1.0x once the measured merge is charged. It does not
   rest on a free-constructor ceiling: 79.78 is reported only as a ceiling.
3. **Unified semantics agree; no W2 exactness defect.** The six Lean models (all recompiled here: exit 0, no `sorry`,
   only `propext`, `Classical.choice`, `Quot.sound`) are consistent with one statement of SPI (s1). Their disagreements
   are conventions, toy-scope fallback contracts or prose claims, all resolved. Every adversarial witness of the six
   checkpoints maps to a W2 guard or needs none (s2). The one defect found is in W2's **test harness**: its malformed
   driver reports `MISMATCH` when the E1 consumer port's oracle-only assertion (`fin == final_n`, ck main.rs:1284)
   fires before the production chase guard. Re-run here on four non-periodic two-cycle columns (cases 145, 241, 256,
   305): with the oracle value set to the consumer's own wired length, all four end in `chase refused`.
4. **Stops and narrowings.** The checkpoints add measured or exact STOPs for two-sided WordIET elimination to X_c,
   byte-class Schur complement (Rauzy-type) induction, chain contraction, chain collapse with lane chases,
   X-absorbing interval doubling, and several separator-set or representation variants. They retire W2 reopen condition
   (3) and narrow (1) and (2) with new numbers (s5.2). None of their own "lower bounds" is a cost theorem: the Lean
   bounds are counting identities, and their price floors are fragments or assumed prices (s3, s4.4).
5. **Closure.** The separator-parse family closes for this campaign (s6), with scoped lower bounds, a deduplicated
   counterexample set, the mathematics preserved by file, and explicit non-claims: **no universal inverse-BWT
   impossibility is claimed** (Open itself is an exact inverse BWT). Two reopen conditions remain, both needing a
   mechanism nobody has proposed.
6. **Remaining mechanism.** Nothing genuinely different remains inside SPI: every checkpoint mechanism is a variant
   of the separator first-return map and its interval dictionary. The only genuinely different open frame is the
   copy-phrase lane's **copy-length acquisition** (F2, anchored parse), which no checkpoint examines (s7).
7. **Destination.** SPI contributes 0 ms x1 of incremental gain and no route to 83.88 ms at ten workers (s5.3).

## 1. Unified reference semantics

### 1.1 One statement

- **Input.** A column L in [0, 256)^n with 1 <= n <= 900,000 and a primary p with 0 <= p < n (admission). For a bzip2
  block, L is the BWT of the RLE1-encoded block text T' and F is L sorted.
- **LF and psi.** C[b] = #{j : L[j] < b}. LF(i) = C[L[i]] + #{j < i : L[j] = L[i]} (stable counting sort: equal
  bytes keep row order). LF is a bijection of [0, n) **for every L**, valid BWT or not. psi = LF^-1. F[j] = L[psi(j)]
  is the byte whose bucket [C[b], C[b] + count_b) contains j. psi is increasing on each F bucket; LF is increasing on
  each byte class of L.
- **Decode (bzip2 semantics).** T'[t] = F[psi^t(p)] for t = 0, ..., n-1, which wraps around p's psi-cycle when psi
  has several cycles. A valid periodic text u^k with k > 1 has k psi-cycles under the stable tie rule, and this walk
  still emits u^k. Output = unrle1(T'), then CRC.
- **Separator set.** For the class c = ',': X = {x : L[x] = c} + {p}, V = |X|, X-rank = rank in row order. p is always
  in X, so p's cycle is always constructed.
- **First return.** For x in X, tau(x) = min{k >= 1 : psi^k(x) in X} <= n; Psi_X(x) = psi^tau(x)(x); the return word
  w(x) = F[x] F[psi x] ... F[psi^(tau-1) x]. Psi_X is a bijection of X for every L. Concatenating return words along
  s steps of Psi_X equals the psi-walk bytes of length sum tau (tower law).
- **Word parse (primal).** If L[x] = c, x is the row of a rotation whose predecessor byte is c, so w(x) is the text
  from just after one c up to and including the next c: words end at their first c (prefix-free). Two exceptions,
  both single rows: the p-word (from T'[0] to the first c) and the **wrap word** (the one return that lands on p: the
  tail of T' after its last c, no terminal c). The wrap word can be a strict prefix of another word and can sit
  strictly inside another word's X-rank interval.
- **Dictionary.** The distinct return words, Lambda bytes in all, each with its raw length (= tau) and its
  RLE1-edited length.
- **Interval exchange.** Because psi is increasing on F buckets, two X rows with the same k-step byte sequence keep
  their order for k steps. So Psi_X in X-rank coordinates is an interval exchange: maximal pieces (dom, img, w, word
  id) with consecutive domain ranks, consecutive image ranks and one word. Same-word domain buckets are contiguous and
  monotone except around the wrap row. Their count equals the word-level BWT run count (p_self, 762,352 on TRAIN;
  stated in prose, not formalised). For a single byte c the X_L to X_F (= LF(X_L)) coordinate change has <= 3 shift
  pieces; for a multi-byte class it can have V.
- **RLE1.** T' is the RLE1 stream (four equal bytes, then a count byte 0-251). **Word-local law (primal parse
  only):** if T' has no run of >= 4 c-bytes, every quartet and its count byte lie inside one word and decoding each
  distinct word from the reset state is exact, so RLE1 becomes a per-word dictionary edit. G1* (refuse a comma run
  >= 4, as an interval test on three consecutive ","-word pieces) enforces the premise. It has safe false refusals
  (three commas at T'[0] or across the wrap; a count byte ',' followed by three commas). The law fails for the dual
  parse (words cut before c).
- **Cycles.** psi is one n-cycle **iff** (a) Psi_X is one V-cycle (the chase from p's X-rank takes V steps) **and**
  (b) sum over X of tau(x) = n (W2: sum over pieces of w x rawlen == n). Both are necessary (s1.4). A column that
  fails either is refused and the block falls back to Open, which also decodes valid periodic blocks by walking.
- **Stable ties.** Every model computes LF with equal bytes in row order, as `blocks.py` and Open do. The test-input
  generators differ (unstable qsort, reversed strict comparator, index tie-break); that changes only which tied row
  is p for periodic texts, never L.

### 1.2 Model scopes (all recompiled here; `reconcile/out/lean-recompile.txt`)

| checkpoint (file, sha256 prefix) | theorems | n | what it models | what it does not |
|---|---:|---|---|---|
| research/spi-math-foundations (`SpiSpec.lean`, e89b1796) | 59 | general | LF/psi bijection for any L; fAt buckets; first return (time, target, word) for any isSep, with p; lfX inverse, Psi_X injective; spelling (tower) law; single-byte word structure, prefix-freeness; same-word sandwich and monotonicity under a p-avoidance hypothesis; refinement counts; 11 executable witnesses (the reader re-proved them with `decide +kernel`) | dictionary, pieces, tiling; RLE1 composed with inversion; guard-law proofs; round trip; cost |
| ag/spi-math-basis (`SpiMathBasis.lean`, c9dd348a) | 37 | general / toy | arbitrary bijection and labels (F unrelated to L except in its s4); first-return readout = psi walk; one- and two-step tower; IsLF stable rule; dual bucket convexity; RLE1 as an exact list decoder on explicit 5-9 byte lists (primal exact, dual counterexample, comma quartet counterexample, count then three commas); projection bound distinctPairs_ge_max | Psi_X as an interval exchange; dictionary; general word-local RLE1 law; guard equivalence; cost |
| research/spi-foundations-lean-bounds (`SpiFoundations.lean`, 46802743) | 49 | general; executable n <= 25 | arbitrary FinPerm (LF) with Psi = its inverse; first return and its inverse; tour equivalence; single-cycle coverage; separator word prefix-freeness; lfCount laws; refinement cardinality bounds; executable reference that refuses non-single-cycle p, sum tau != n, failed chase | RLE1; dictionary codes, pieces theorem; link between lfCount and FinPerm; cost |
| research/spi-algebraic-reductions (`SPI.lean`, d7e59255) | 30 | general; executable n <= 41 | stable LF characterised (lf_lt_lf_iff); LF run translation; psi same-prefix order law; first-return uniqueness, towers; abstract elimination-chain (Schur complement / Rauzy induction) composition law with word concatenation; no-early-return guard lemma; sorted-union counting | RLE1; refinement from the executable eliminator to the chain law; guard necessity; cost |
| research/spi-foundations (`SpiFoundations.lean`, 44cf20f4) | 16 | general; executable n <= 40 | bounded first-return search spec; decodeByReturns = walk (soundness given success); lex order lemmas; prefix-freeness of separator-terminated words; pigeonhole refinement bound; 12 executable round trips/refusals | RLE1; multi-cycle (refused, so valid periodic blocks are refused); end-to-end decodeSpi = refInvertBwt; cost |
| research/spi-math-basis (`SpiRef.lean`, 2ae11396; reader extension `SpiRefPlus.lean`, 59e99a1f) | 50 (+r1-r5) | general; decide n <= 6 | stable LF and bucket laws; Q' closed form <= 3 pieces (formula only); word-lex = byte-lex for c-terminated words; generic conjugacy; orbit-length certificate (S = n iff the orbit is surjective); inclusion-exclusion; separator-initial words on X_F; multi-cycle modelled | correctness of its executable constructor/consumer beyond 8 toy cases; Q' bridge to columns (census and bounded only); RLE1; caps; cost |

None of the six proves a cost bound, an event bound for an algorithm, a round trip inverse-BWT(BWT(T)) = T, the RLE1
word-local law in general, or the guard pair in the exact form W2 uses. Every economic statement in the checkpoints
lies outside their proofs.

### 1.3 Disagreements, resolved

| # | disagreement | between | resolution |
|---|---|---|---|
| D1 | valid periodic blocks (e.g. `abab`, `,ab,ab`, `x,abx,ab`, `abc,` x 1000): decoded by walking n steps from p, or refused | bzip2 / W2 reference decode vs the Lean references of spi-foundations, lean-bounds, algebraic-reductions, spi-math-basis (refuse) | SPI semantics are "exact on single-cycle columns, refuse otherwise"; the composed decoder recovers bzip2 semantics by falling back to Open. The refusing references are fallback contracts, not bzip2 semantics. W2 case 1 and CE1 at scale: chase refusal |
| D2 | output orientation | spi-math-basis walks from lf(p) (T rotated right by 1); the others from p | convention; each model checks against its own reference; W2 checks against the captured T and the CRC (233/233 x1, 119/119 distinct) |
| D3 | word orientation and side | lean-bounds lists return words in LF order; spi-math-basis words are separator-initial on X_F; W2 and the others are primal (end at c) | the same cyclic tiling read in different directions or shifted by one LF step. Only the primal parse carries the RLE1 word-local law (D6). W2 is primal |
| D4 | p in X | ag/spi-math-basis s4 X_c excludes p; all others include it | the decode needs p in X; without it the wrap needs separate handling. W2 includes p |
| D5 | labels independent of L | ag/spi-math-basis s1-3, s5 | a generalisation: readout = psi walk for any labels; equality with T needs F = L o LF^-1 |
| D6 | RLE1 word locality | primal exact (`primal_rle1_count_eq_sep_exact`; #guard 10) vs dual counterexample (`dual_rle1_count_eq_sep_counterexample`: `xxxx` and `,a` split a quartet from its count byte ',') | the law is primal-only; W2 is primal. A dual consumer would need a "previous word ends in a quartet" refusal |
| D7 | "every distinct word occupies one contiguous X-rank interval" | prose of spi-foundations checkpoint s1, W2 spi-forest-kernel s2, W1 interval-maps I1/6 vs witness C3 (`b,d,ab,c,ab,e,a`) | false for the wrap word; spi-math-foundations' sandwich lemma carries the p-avoidance hypothesis for exactly this reason. Exactness is unaffected (cases 401/402 exact here); the root-chunking bound (at most M-1 duplicated words) still holds because the wrap word is one row |
| D8 | "p_extra strict-prefix splits must refuse" | lean-bounds fallback contract vs W2 | taken literally it would refuse nearly every corpus block (6/6 sampled p_extra TRAIN blocks have the shape); W2 decodes them exactly. Not part of the unified semantics |
| D9 | the psi-cover certificate | W2: sum over pieces (all X rows) + chase single-cycle; spi-math-basis: sum along the chase alone | equivalent formulations (s1.4); in W2's form both halves are load-bearing |
| D10 | constructor g1 flag vs consumer G1* | spi--check s4 calls the constructor's flag "comma run >= 4 in the dictionary" | the flag (fk2 main.rs:1441) is "no one-byte ',' word" (the stricter G1); G1* is the consumer's test. TRAIN ords 9 and 70 have a one-byte ',' word and decode exactly. Wording only |
| D11 | Q' <= 3 pieces | spi-math-basis states it for "arbitrary separator predicates" | single bytes only; class {0, 44} on `[44,0,44,0,44,0]` has 6 pieces (reader r4). W2 builds ',' only |
| D12 | `#guard` witnesses "pass in the kernel" | spi-math-foundations | `#guard` runs compiled code; the reader re-proved all 11 with `decide +kernel` |
| D13 | piece, trie and event counters | p_self 762,352 / BCSC 762,356 (4 wrap pieces) / W2 raw 774,363 / spi-foundations unmerged 6,698 a block; trie 1.2354 r (W1, leaves) / 1.2036 r (root + continuing prefixes) / +1 root (probe) / N_pref 1.7422 r (split at non-X gaps; 1.2304 r on W1's definition); forward events 14,031,173 (W1) / 14,031,293 (W2 dfs2) | definitions; budgets per piece 34.1-34.7 ns, immaterial |

### 1.4 The guard pair (paper proof; the Lean models prove only halves)

Let pi be any permutation of [0, n), X a subset containing p, tau the first-return time to X, Psi_X the first-return map.
- The sum of tau over the X rows of one pi-cycle equals that cycle's length (the orbit segments between consecutive X
  visits partition the cycle). So sum_{x in X} tau(x) = total length of the pi-cycles that meet X, and it equals n
  **iff no pi-cycle avoids X**.
- Psi_X restricted to the X rows of one pi-cycle is one cycle, so Psi_X is a single V-cycle **iff X lies on one
  pi-cycle**.
- Both together: exactly one pi-cycle meets X and none avoids it, so pi is one n-cycle. Conversely a single n-cycle
  satisfies both.

An X-free cycle breaks only the sum (cases 144, 240, 303 here: `covered_ok` false, `refuse: pieces/psi-cover`; the
chase alone would pass). X on two cycles breaks only the chase (cases 145, 241, 256, 304, 305; Lean r1 `[44,44,44]`).
Lean support: spi-math-basis `psi_cover_eq_n_iff_surjective` (abstract orbit form), lean-bounds
`spi_covers_all_of_single_cycle`, algebraic-reductions `singleCycle_exact_period` (no early return). Bounded exhaustive
support: 0 mismatches in 63,972 cases (alphabet 3, n <= 7, every p and c; spi-math-foundations reader).

## 2. Counterexample union (deduplicated)

"Re-run" names this file's own run of the case through W2's composed body (`reconcile/out/rerun-fk2.jsonl`,
`rerun-patched.txt`): fk2 checked and unchecked constructors (byte-identical on every case), then the checked
consumer. Toy witnesses (n <= 41, V < 256) all stop at W2's admission or V >= 256 gate; their phenomenon is listed with
the W2 case that exercises the specific guard at scale.

| # | phenomenon | witnesses (checkpoint, toy) | admissible-size input | what it breaks | W2 guard | outcome |
|---|---|---|---|---|---|---|
| X1 | psi-cycle with no X row (Psi_X single-cycle, sum tau < n) | `hidden_cycle_counterexample` (L = `badc`, realisable), `ex_malformed_hidden_nonsep` `[44,97,98,97]`, CE2 `,ab` p = 1, `multi_no_sep_stray` `[1,0,2]`, #guard 6 | **144** (n 21,080, V 3,000, comma-free 3,000 B second cycle), **240** (n 6,749, V 1,100), **303** (n 79,776, V 20,000); W2 cases 8, 9, 19 (corrupt L) | a decoder that trusts Psi_X spells a wrong text | psi-cover sum w x rawlen == n (the only guard that catches it) | re-run: all three `refuse: pieces/psi-cover`, covered_ok false |
| X2 | several psi-cycles, every one holding X rows (sum tau = n, chase short) | `exMulti6`, `ex_malformed_hidden_sep` `[44,44,97]`, `ex_all_sep_periodic` `[44,44,44]` (passes the sum, r1), CE1 `bb,,aa`, `multi_with_sep_stray`, #guard 7, `periodic_multi_cycle`, all-separator | non-periodic eBWT columns **145** (n 22,815), **241** (7,234), **256** (6,545), **304** (79,777), **305** (79,777; p's cycle comma-free); periodic W2 case 1 and lean-bounds 42 | same | chase single-cycle (taken == V) | re-run: 304 `refuse: chase`; 145, 241, 256, 305 reported `MISMATCH` by the driver because the oracle assert fires first (wired fin 24,148 / 7,678 / 6,910 / 134,857 vs oracle final_n 24,276 / 7,734 / 6,867 / 299,373); with final_n := fin all four `chase refused`. **W2 harness defect, not a production defect** |
| X3 | comma quartet crossing words | `,,,,\x00`, #guard 9 (6 commas + b), `rle1_cross_sep` `,,,,X,a`, `comma_run_cross_word` `abc,,,,def,,,,ghi,` (that checkpoint's own word-local g1_star misses it) | ag case 43, lean-bounds 44; W2 cases 4, 15 | word-local RLE1 | G1* (cross-word interval test) | refuse: G1* (readers); G1* sufficiency 0 violations in 343,383 bounded streams |
| X4 | count byte ',' inside or ending a word | `primal_rle1_count_eq_sep_exact` `xxxx,a`, #guard 10 | **141** (n 24,497, 425 occurrences, 115 edited words), lean-bounds 45, spi-math-basis 107 | nothing (law holds) | none needed | re-run: exact. First end-to-end count-44 test (W2 case 16 used counts 3, 0 and 'z') |
| X5 | count ',' followed by three commas `xxxx,,,,a` | `primal_rle1_count_then_three_commas` | ag case 42 | exact word-locally, but a comma run of 4 in T' | G1* | refuse: G1* (safe false refusal, zero corpus incidence) |
| X6 | dual parse splits a quartet from its count byte ',' | `dual_rle1_count_eq_sep_counterexample` (`xxxx` and `,a`) | Lean (recompiled here) | a dual (cut-before-c) consumer | none needed: W2 is primal | not applicable to W2; recorded for any future dual consumer |
| X7 | wrap word a strict prefix of, or inside the X-rank interval of, another word | `wrap_prefix` `ab,a`, CE3 `x,abx,ab` (periodic as a toy), `wrap_p_check`, `wrap_proper_prefix`, C3 `b,d,ab,c,ab,e,a` | **401** (n 38,478, V 9,003, wrap `a` between two `ab,` rows), **402** (wrap `ab` inside `abc,`), lean-bounds 43; 6/6 sampled p_extra TRAIN blocks | the prose interval claim (D7) and any constructor that assumes it | none needed (dfs2's p-split) | re-run: both exact, 327 / 331 deduplicated words |
| X8 | non-contiguous same-word images; domain-side or image-side gaps | #guard 8 (n = 15), CE4, distinct 2750 class ',:' | - | an "image is one interval" assumption; piece counts | consumer tiling (dom ranges, sum) | piece splitting only; W1's piece count equals p_self on every TRAIN block |
| X9 | p_psi < r | T = `abc` (r 3, p_psi 2) | - | the prose "p_psi = r" (a checkpoint's Theorem 7 docstring) | none: N1 is on destination L-runs, not psi slope pieces (p_psi >= r - 255) | no defect |
| X10 | arena overflow on comma-dense valid text | comma_dense_high_fanout (n 4,473, high-water 2,222), comma_dense_adv (n 800 / 200,000, high-water 8) | W2 cases 30-36 (200-300 KB; 36 inside Open's r/n band) | out-of-bounds write in the unguarded B1 | CAP per emit (fk2, +6.62 ms) | the checkpoints' cases do not reach overflow; W2's do |
| X11 | word longer than 64 KiB | `adversarial_long_word` (3,001 B) | W2 case 5; spi-foundations case 103 (70,000 B) | path buffers | MAXD | W2 refuses; **the spi-foundations prototype panics** (`range end index 65541 out of range for slice of length 65536`), a checkpoint defect |
| X12 | n = 0, p >= n | every checkpoint | W2 case 12 | out-of-bounds read | admission n in 1..=900,000, p < n (load-bearing) | refuse: admission |
| X13 | degenerate parses: absent separator (V = 1), n = 1, binary, one repeated byte, prose with no ',' | all six | W2 cases 2, 3, 6, 13, 14, 18, 20; spi-math-basis 106 | nothing (exact) | V >= 256, D <= stop | refuse to Open (exact where admitted, case 20) |
| X14 | cost and safety witnesses against byte-class Schur complement induction (BCSC) | - | W2 synthetic 1-4, 7-9, 19; W2 case 36; RLE1-valid tail `adv_rle1.py`; raw-run tail `adv_bcsc.py` | BCSC v2 returns a wrong map without refusal; its dec schedule is quadratic (Ir a run 34,166 -> 67,634 as the block doubles; 350,603 -> 700,794 raw); 7.43 r outputs on case 36 | W2 refuses each (chase, V gate, G1*, psi-cover; CAP; MAXD class) or is exact (raw adv 1) | BCSC defects only; **add these to W2's "checks must include"** |
| X15 | adversary pairs `ax,by,` / `az,by,`, `advWordA/B` | ag/spi-math-basis, spi-math-foundations | - | presented as an Omega(r)-time witness | none needed (both valid) | r is 6 and 8 for every k, and r and p differ within each pair: not a lower-bound witness |

**W2 exactness defects with a concrete input: none.** One W2 tooling defect (X2: harness oracle assertion classified as
MISMATCH; inputs 145, 241, 256, 305). Two checkpoint defects (X11 prototype panic; X14 BCSC). The spi-consumer E1
port's chase dispatch gap (bits outside 9-20) was already recorded by spi--check s6.3.

## 3. Exact primitive costs, by evidence class

"Complete" means the figure prices a whole constructor or consumer term that the next term can consume; "fragment"
means it prices part of a term, or a term with outputs missing. W2 conventions (spi--check s2): issue Ir/4 x 0.2048;
mispredict 3.65; D1-miss/L2-hit 1.33 (dependent 2.87); L2-miss/L3-hit 4.45 (14.0); L3 miss 27.9 (87.8); streams 0.61
an L3-hit line, 18.9 a DRAM line; LL write line 0.61.

### 3.1 E1 (Cachegrind at i9 geometry), measured

| source | primitive | per unit | x1 ms (W2 conventions unless stated) | complete or fragment |
|---|---|---|---:|---|
| W2 spi--check | merge3 run graph (records + edges for the walk) | 57.44 Ir, 0.163 Bcm, 4.10 [2.86, 6.05] ns a run | 63.80 [44.41, 94.13] | **complete term** |
| W2 spi--check | dfs2 forward trie walk (pieces + deduplicated words) | 73.6 Ir (stats removed), 0.588 Bcm, 0.779 D1, 0.393 L2; 11.07 [6.06, 15.34] ns an event | 316.39 [173.21, 438.44] | **complete term** |
| W2 spi--check | CAP arena guard | +4.03 Ir, +0.007 Bcm; 0.232 ns an event | 6.62 [0.83, 9.93] | complete term |
| W2 spi--check | B1 constructor (frozen; guarded) | - | 386.54; **393.16 [219.65, 557.94]** | **complete constructor** |
| W2 spi--check | K-iii cell DFS | 12.66 ns a cell + 12.27 a run | 552.8 [285.2, 871.1] | complete constructor |
| W2 spi-consumer | checked consumer (RLE1 edit 3.02, wiring 8.38, tape 1.64, chase 4.34, spelling B 4.13, dictionary residency 2.05) | - | **23.57 [18.29, 35.55]** | **complete consumer** |
| W2 spi-forest-kernel | dictionary copies from the path buffer | 12.8 Ir a word | 0.92 [0.35, 3.67] | complete term, conditional on the walk |
| spi-math-foundations | merge_deg_only (intersection count, no writes) | 28.52 Ir, 0.247 Bcm a run | 38.44 | fragment |
| spi-math-foundations | merge_compact (4 B next table + flags) | 45.55 Ir, 0.257 Bcm, 0.299 D1, 0.259 L2 | 56.28 (checkpoint 60.71) | fragment |
| spi-math-foundations | collect_chain_heads | 19.42 Ir, 0.361 Bcm, 0.576 D1 | 37.29 (issue + Bcm 35.97) | fragment |
| spi-math-foundations | chase_chains_12 (12-lane relay walk, XOR checksum only) | 22.49 Ir, 0.358 Bcm, 0.729 D1, 0.114 L2 a hop | 35.84 (2.61 ns a hop; issue + Bcm 2.46) | fragment: emits nothing |
| lean-bounds | kernel_read_floor / byte_hist_only / lfst_seq | 7.51 / 8.01 / 12.00 Ir a run | 6.6 / 6.4-11.8 / 10.8 | fragments |
| lean-bounds | packed_u64_scatter / packed_single_in / f_scatter (2 x u32) | 15.76 / 19.76 / 22.64 Ir a run | 15.2 / 15.7 (issue+Bcm) / 21.2 | fragments |
| lean-bounds | seq_psi_row (2-pointer psi at run starts, no target id) | 53.00 Ir, 0.230 Bcm | 58.8 (issue + Bcm 55.2; checkpoint 81.4) | fragment; issue + Bcm 3.55 ns = merge3's 3.54 |
| lean-bounds | sample_lookup (n/16 sample + target run) | 114.6 Ir, 1.445 Bcm | 173.3 issue + Bcm (242.3 all-in) | fragment |
| spi-math-basis | f_order_count_pass (histogram + 256-bucket scatter = W2's front lists, standalone) | 29.01 Ir checked; 14.51 unchecked | 24.8; **13.2** unchecked | fragment (front term) |
| spi-math-basis | compact_4b_merge (passes 1-3) | 62.60 Ir checked; 38.53 unchecked | 66.9; 48.1 | fragment (= merge3 + front in total) |
| spi-math-basis (reader) | **merge pass 3 alone (merge proper)** | 29.57 Ir checked; **18.00 Ir, 0.242 Bcm, 0.188 seq L2** unchecked | 38.7; **29.82** | fragment: writes first target + single flag only |
| spi-math-basis | oracle_dict_spell_4b (per-byte LF steps, free word starts) | 63.59 Ir, 0.580 Bcm, 3.98 D1, 1.341 L2 a byte | 555-1,186 (checkpoint 267.6-344.8) | fragment: spelling only |
| spi-math-basis (reader) | same with a galloping search | 48.88 Ir, 0.769 Bcm a byte | 449-905 (checkpoint 248.6-306.5) | fragment |
| algebraic-reductions | BCSC-v1 psi dec / psi inc / lf dec (words, hash count, raw_n and cycle guards; no exact dictionary) | 1,273.4 Ir, 7.09 Bcm a run (dec) | 1,784.1 / 1,825.5 / 1,793.2 (checkpoint conversion) | near-complete |
| algebraic-reductions | BCSC-v1 flatten/dedup/guard increment | 166.0 Ir, 3.40 Bcm a run | 395.2 | fragment |
| algebraic-reductions (reader) | BCSC-v2 dec, exclusive / inclusive of callees | 664.06 / 776.97 Ir a run | 1,130.6 / 1,488.0 (checkpoint 905.5) | fragment: pieces and rope pairs only |
| algebraic-reductions (reader) | BCSC full: v2 inclusive + v1 increment + hash-intern dictionary | - | **1,939.4** | complete (cheapest dictionary case) |
| spi-foundations | merge_packed / chase_11_packed / dfs_11_packed (1->1 contraction) | 167.3 Ir a run / 112.6 a hop / 362.0 a contracted event | 412.4 / 327.8 / 391.7-598.3 (checkpoint 214.0 / 157.2 / 308.6) | fragments: per-piece dictionary (1.805x D), no guards |
| spi-foundations | prototype total | - | 1,138.4-1,344.9 (checkpoint 686.10) | fragment constructor |

Two checkpoints (spi-foundations, spi-math-basis) priced Cachegrind's L2 misses (LL = 256 KiB, i.e. accesses served by
L3) at the L2-hit price, leaving D1-miss/L2-hit accesses free: every miss one cache level too cheap. One
(algebraic-reductions) used a 15.0 ns L3-miss price that is not in MODEL s2, with L1-miss loads and writes at 0. The
readers re-priced each at W2 conventions; every re-pricing moved the figure **against** the mechanism.

### 3.2 E0 counts (exact; reproduced by the readers unless noted)

r 7,632,909 TRAIN (15.549 M x1); forward events 1.8383 r (28.583 M x1; per block >= 1.226 r; HELD 1.9467 r; distinct
HELD 2.17 r); run-graph edges = psi^2 pieces 1.2188 r; prefix-trie nodes 1.2354 r; Patricia nodes 0.0811 r; D 0.0555 r
(3,619 a block); Lambda 2.4023 r (153.05 KiB a block, 37.35 MB x1); p_self 0.0999 r; two-sided WordIET elimination
(max_width) 0.993 r eliminations, 1.548 r compositions, 0.903 r unary; BCSC outputs 1.509 r (cross-bucket 1.2489 r;
>= 0.92 r on every measured block); two-level punct -> ',' total 1.791 r against one-level 1.849 r (12 blocks;
the checkpoint's 5.034 r counted rows); X-absorbing doubling 6.89-7.31 r active pieces; degree-1 splices 1.09-1.13 r;
chain heads 0.266 r, mean chain 3.19-3.33; dual Y_c / primal cells 0.9647; psi^k pieces 1.000 / 1.220 / 1.372 /
1.506 r (k = 1-4); Rice-coded target stream 6.577 bits a run (40.8-111 KiB a block, 1.27-3.47x L1d); unique-interior
dictionary bytes 0.783 r; mixed cover 0.797 r; DAFSA edges 0.934 r; distinct (run, word) incidences 2.31-2.40 r;
singleton words 82.3% of D (82.2% of Lambda); unique-prefix-pruned walk 0.965 r events; G1* refusals 0/117.

### 3.3 Estimates and assumptions (not evidence; never used as a body price here)

| source | figure | why it is not evidence |
|---|---|---|
| spi-math-foundations | core elimination 0.625 r x 3.0 ns = 29.15; "zero-mispredict floor" 69.68 | no algorithm; head pass and dictionary free |
| spi-foundations | 1->1 floor 62.29, out_deg == 1 core floor 58.73 | assumed 22-Ir merge, 1.10 ns a hop, 2.0 ns an event |
| algebraic-reductions | BCSC floor 82.2-91.2 | sort volume 1.113 r vs its own 2.41 r; sort below MODEL radix; dictionary 6-15 vs its own 395 |
| ag/spi-math-basis | zero-instruction L2 walk memory 38.01; dual memory ~50 | 1.0 L1 miss an event assumed (measured 0.53-0.78) |
| lean-bounds | DAFSA at a "3.85 K-floor" | W2's idealised cell floor transplanted; the DAFSA presupposes the dictionary |
| spi-math-basis | "bounds checks elided" 33.02 / 13.01 Ir; zero-branch spell floor 53.6 | file attribution; arithmetic (measured unchecked twins 38.53 / 14.51) |
| W2 | front run-record emission 3.10 [0, 7.10]; order-free wiring 1.05 | inventor estimate (incremental over the queue store); argued |

### 3.4 Rejected (cloud wall times)

ag/spi-math-basis probe section E (sequential, 1-lane and 12-lane hops 0.33-12.8 ns at seven table sizes; Lambda copy
0.0399 ns a byte; 10-25% drift on rerun); census `elapsed_s` (187.73 s, 111.84 s); Lean compile times. None is used.

## 4. Full-constructor ledger

### 4.1 Term by term (TRAIN x1, central [lo, hi])

| term | what it must deliver | price used | source, class | cheaper checkpoint primitive and why it is or is not substituted |
|---|---|---:|---|---|
| front run records | row-order run list + per-byte run lists | 3.10 [0, 7.10] | W2 estimate (fused into the front) | measured standalone count + scatter 13.2 (unchecked) is the price if fusion fails: kept as a sensitivity (+10.1) |
| run graph / merge | per-run record (target run, delta, byte, flags) + out-edges with end rows | 63.80 [44.41, 94.13] | merge3, E1 complete | merge proper 29.82 writes only first target + single flag; whether the walk can run on it is unverified: shown as a sensitivity (s4.2). merge_compact, seq_psi_row and merge_deg_only compute less |
| roots + chunk copy | X rows in X-rank order, chunked | 0.42 [0.42, 0.84] | W2 E1 | - |
| walk (all forward events) | every forward cell; pieces; path buffer | 316.39 [173.21, 438.44] | dfs2, E1 complete | none: the chain chase (2.61 ns a hop) emits nothing; contracted, cell and elimination walks cost more |
| dictionary build | D deduplicated words, Lambda bytes, flat | 0.92 [0.35, 3.67] | dfs2 path-buffer copies | valid only inside the walk. Non-walk routes pay >= 56.1 (hash intern) or >= 248.6 (per-byte LF spelling) |
| pieces + word meta + raw lengths | consumer interface | 0.86 [0.43, 1.73] | W2 | - |
| ordering | pieces usable in walk order | 1.05 [0, 2.10] | argued order-free wiring | radix pass 4.49 [4.49, 6.47] if not accepted (+3.44) |
| guards | admission, MAXD, FCAP, chunk (inside Ir); CAP per emit | 6.62 [0.83, 9.93] | E1 | - |
| **constructor** | | **393.16 [219.65, 557.94]** | complete, exact 233/233 + 119/119, malformed-safe | |
| consumer | RLE1 edit under G1*, wiring with tiling and psi-cover guards, 12-lane chase with single-cycle guard, spelling B | 23.57 [18.29, 35.55] | E1 complete | - |
| working set beside the 0.88 MiB output | s4: credit only if WS + 901 KiB < 2,048 KiB | **0** | B1 peak 1,591 KiB (1,129 in the walk); consumer 532 | every SPI route is above the 1,147 KiB line (s4.4 LB8); credit is 0 and is taken once. At the frozen 3-cycle line value the **whole** 2-16 MiB cliff (963.5 MB x4 writes plus equal refetch reads) is worth at most 4.62 ms x1, so no s4 credit could decide any SPI verdict |
| traffic | B/B delta | >= +2.37 B/B | B1 constructor, LL 2 MiB, one process (lower bound) | destination term, not a bar term; even with the forbidden OutQ16 + edge cliff credit, >= +1.60 against the needed <= 3.39 total |
| removed | lane stages replaced | 110.42 [106.22, 131.32] | spi-consumer, rule-4 basis | - |

**Net:** 1.0x 110.42 - 23.57 - 393.16 = **-306.31**; checked 110.42 - 1.3 x (23.57 + 393.16) = **-431.33
[-665.32, -106.62]**. HELD at frozen per-unit prices (spi--check s5): x1 -427.5, distinct -699.2.

### 4.2 Sensitivities and composites

| composite | constructor | net 1.0x | net checked |
|---|---:|---:|---:|
| B1 guarded (as above) | 393.16 | -306.31 | -431.33 |
| with the measured merge proper in place of merge3 (merge range scaled by merge3's: [20.76, 44.00]; interface unverified) | 359.18 [196.00, 507.80] | -272.33 | **-387.15 [-600.14, -82.97]** |
| with the front at its measured standalone 13.2 | 403.26 | -316.41 | -444.46 |
| with a radix ordering pass | 396.60 | -309.75 | -435.80 |

### 4.3 Other routes, priced all-in at measured prices

| route (checkpoint) | constructor | net checked | what is measured and what is not |
|---|---:|---:|---|
| K-iii cell DFS (W2) | 552.8 | -638.8 | complete |
| chain collapse + 12-lane chase + core (spi-math-foundations) | 181.80 | -156.56 | measured fragments 137.99 (W2 formula) + assumed core 29.15 + segment dictionary 14.66; no exactness check, no pieces or words emitted |
| that route's own "zero-mispredict floor" with only the measured head-pass issue added | 85.14 | -30.90 (1.0x +1.71) | still free dictionary and assumed core; + segment dictionary 99.80, checked -49.96 |
| 1->1 chain contraction (spi-foundations) | 1,138.4-1,344.9 | -1,400 to -1,669 | per-piece dictionary, no guards |
| 1->1 contraction at the cheapest measured price of every term (merge proper, chain hop issue + Bcm 2.456 ns, contracted events at dfs2 issue only) | >= 113.1 | <= -67.3 | idealised; all-in events 195.2 |
| out_deg == 1 core at the same cheapest measured prices | >= 106.5 | <= -58.7 | idealised; all-in events 174.4 |
| BCSC (algebraic-reductions) | 1,939.4 | -2,441.4 | complete in its cheapest dictionary case; quadratic on encoder-producible input |
| two-sided WordIET elimination to X_c (spi-math-foundations) | >= 105.0-142.0 (elimination alone at Open's BM8 6.8-9.2 ns) | <= -56.7 | counts E0; plus merge, compositions and a non-deduplicated dictionary (>= 56.1) |

### 4.4 Lower bounds (each a max over count x cheapest price, scoped)

| # | statement | x1 ms | model | proved or measured |
|---|---|---:|---|---|
| LB1 | E_fwd >= r for every retained set X | count | constructors whose events are cells of a common refinement of the destination L-runs (every forward cell-refining walk) | proved as a counting lemma (spi-foundations `cell_refinement_lower_bound`; lean-bounds `bwd_cells_ge_max`; ag `distinctPairs_ge_max`; algebraic-reductions `common_refinement_bounds`); its instantiation to the run graph is W2 RSF N1 (argued). Measured 1.838 r |
| LB2 | walk at r events x dfs2 issue (73.6 Ir, 4-wide, 0 misses, 0 mispredicts = 3.768 ns) | 58.59 | the per-event instruction mix of the cheapest complete exact event measured | proved count x E1 |
| LB3 | LB2 + fixed terms without the front (3.25) + cheapest guard (0.83), merge free | **62.67** (checked -1.69 < 9.80) | as LB2 | proved count x E1 |
| LB4 | LB3 + the cheapest measured exact merge proper (18.0 Ir + 0.242 Bcm a run) | **92.49** (1.0x -5.64, checked -40.46) | branchy two-pointer merge; no branchless merge has been measured | E1 (6 TRAIN blocks, mean r 13% below TRAIN: favours the mechanism) |
| LB5 | r events at the cheapest measured complete event all-in (11.07 [6.06, 15.34]) | 172.13 [94.23, 238.52] | dfs2 per-event mix | proved count x E1 |
| LB6 | walk memory under any order (depth-first or level) and layout (kernel or F-indexed) >= 0.229 L2 misses an event on every block | 16.84 [7.37, 28.10] at 1.838 r | deterministic LRU replay of the walk's two tables at E1 geometry (tables only: a lower bound) | measured (replay, 7 TRAIN blocks; RESCUE s3) |
| LB7 | events at Open's own 12-lane chase-hop price (1.10 ns) + merge proper + fixed + cheapest guard | 68.44 at 1.838 r (checked -9.19; 1.0x +18.41); 54.10 at r (checked +9.45, at the line; 1.0x +32.75) | each event at least one dependent load and test into a >= 510 KiB table (argued) | MODEL price x counts |
| LB8 | working set: no run-indexed random-access table fits 32 KiB L1d on any of 352 blocks (ceil(log2 r) bits 2.93-12.36x; Rice-coded 1.27-3.47x); every measured or derived SPI constructor exceeds the 1,147 KiB s4 line (B1 1,591; minimal tables >= 1,339; chain route ~1,734; contraction 2,684; BCSC ~3,277) | credit 0 (whole cliff <= 4.62) | MODEL s4, E0 sizes | arithmetic |
| LB9 | elimination: 0.993 r eliminations (max_width; other orders leave self-loop nodes) x BM8 6.8-9.2 ns; BCSC >= 0.92 r outputs x measured 48.2 ns | 105.0-142.0; 1,130.6 | elimination schedules as implemented (counts not proved minimal) | E0 x MODEL / E1 |
| LB10 | dictionary without deduplication by construction: one hash intern a distinct word at 65-75 ns (per piece 100.9-116.5); per-byte LF-step spelling even with free word starts >= 6.65 ns a byte (288 ns a word) | 56.1-64.7; >= 248.6 (449.1 at W2 conventions) | MODEL s2 hash price; E1 spelling kernel | MODEL / E1 |
| LB11 | input read r x 0.38-0.66 ns | 6.0-10.3 | E1 read kernel | trivial; the Lean "Omega(r) read" theorems prove only that different lists differ |

**Comparison to the lines.** Admission is 53.83 checked (77.05 at 1.0x); the bar 9.80. The checked closure holds
for any forward cell-refining constructor at the proved minimum count if its events cost at least dfs2's issue
(LB3, merge free), and holds at the line (LB7 at r, +9.45 against 9.80) if they cost only Open's own chase hop with
the measured merge. The 1.0x closure needs the measured merge and dfs2's issue (LB4); at chase-hop events it would not
hold (LB7). So the 1.0x closure rests on measured per-event prices, not on counting. Non-walk routes are closed by
LB9 and LB10 alone. No free-constructor ceiling enters any of these figures.

## 5. Decision

### 5.1 Survivor

**None.** No exact constructor plus consumer reaches a checked central of 9.80 ms x1. The best is -431.33 measured
(-387.15 with an unverified cheaper merge); every figure in any checkpoint that charges the full constructor at
measured prices is negative at both margins. Native admission: nothing.

### 5.2 Stopped or narrowed by the checkpoints' proofs or measurements

STOP (new rows or new evidence for existing ones):
1. Two-sided WordIET elimination to X_c, any order: 15.44 M eliminations x1 = 5.79x Open's 2,668,970 steps; 105-142 ms
   at Open's own BM8 price; break-even 0.94 ns a step checked.
2. Byte-class Schur complement / Rauzy-type induction of the run IET onto X_c (BCSC v1, v2): complete >= 1,939.4 ms;
   1.548 ns an output budget against 48.2-63.4 measured; WS ~3.2 MiB; >= +14.5 B/B; quadratic dec schedule on
   encoder-producible input; v2 accepts malformed columns.
3. 1->1 chain contraction (a W2 B2 member, now E1-measured independently): 1,138-1,345 ms at W2 conventions (686.10 at
   the checkpoint's); >= 113 at the cheapest measured price of every term. Its out_deg == 1 core: >= 106.5.
4. Chain collapse with a 12-lane relay chase: 132.52 ms of measured fragments before any core, dictionary or pieces;
   181.80 all-in with an assumed core.
5. X-absorbing interval doubling: 6.89-7.31 r active pieces written, >= 107 ms at 1.0 ns a piece.
6. Degree-1 state elimination: 1.09-1.13 r random splices (unpriced; >= 4 ns each at measured random-operation prices).
7. Separator-set and representation variants: dual Y_c (-3.5% events, a new RLE1 refusal needed); Rice-coded Psi
   (6.58 b/r, still 1.27-3.47x L1d; decode unmeasured); multi-separator tower X_{',:'} -> X_{','} and two-level
   punct -> ',' (level-1 walk alone ~250-281 ms); psi^k jumps (>= 2.73 r pieces emitted); permutation-only Psi_X;
   two-byte separators (dominated by N1); unique-prefix pruning with cold singleton words (0.965 r events remain).
8. Oracle structures stopped on budgets only (not costs): minimal DAFSA (0.934 r edges), unique-interior bytes
   (0.783 r), optimal mixed P_L / P_F cover (0.797 r). Each presupposes the dictionary.
9. W2 B1, K-iii, K-ii, K-floor, B2, B3: confirmed; their counts reproduce in every checkpoint that re-ran them.

Narrowed (new numbers):
- **W2 reopen (3), "events <= ~0.13 r at 11.3 ns": retired.** Unreachable for forward cell-refining constructors by
  LB1 (per block >= 1.226 r measured); elimination constructors give >= 0.92-0.99 r. The "0.13" itself subtracts the
  6.35 ms of fixed terms twice; the stated terms give 0.166 r, and 0.096 r with the measured merge.
- **W2 reopen (1): narrowed to "a branchless merge and sub-chase-hop events".** The assumed 22-Ir, zero-mispredict
  merge (17.51) is replaced by the cheapest measured merge proper (29.82): walk budget **1.02 -> 0.589 ns an event**
  at 1.3x (1.40 at 1.0x), 1.08 at the proved minimum count, below Open's own chase hop (1.10). RESCUE's replayed walk
  memory, 0.589 [0.258, 0.983] ns an event, leaves about 0 Ir at the central. "L1-resident per-event state (records
  <= ~4 B a run)" is inconsistent: 4 B a run is ~255 KiB (L2), and a 4 B edge record still needs starts, LF starts
  and the byte to step (13 B a run, 828 KiB).
- **W2 reopen (2): narrowed to word sources without per-byte inversion.** "All-in" includes one pass over the r runs
  (>= 6.0-10.3 ms read; >= 17.5 merge floor, 29.8 measured), a flat deduplicated dictionary (37.35 MB x1, <= 1.44 ns a
  byte at the full budget) with words deduplicated by construction (a hashed dictionary alone is 56.1-64.7 ms), and no
  per-byte LF or psi steps (>= 288 ns a word measured with free starts). 82% of distinct words are singletons and
  their unique tails carry 48% of forward events.
- **Front term:** if fusion into the front fails, the measured standalone count + scatter is 13.2 ms (unchecked), not
  3.10.
- **Psi-cover guard:** necessary, not sufficient; with the chase single-cycle guard it is the exact single-cycle
  certificate (s1.4).
- **Composition (Psi_X induced from Psi_R):** untouched (<= 0.94 ns an induction event; 0.35 with copy-on-branch).
  BCSC is the same induced first-return map from the free run IET, at 1.548 ns an output against 48.2 measured.

### 5.3 Destination-feasibility ledger for the ranker

| item | incremental gain at the bar (checked net, x1 ms) | route to 83.88 ms at ten workers | traffic | kind |
|---|---:|---|---|---|
| B1 guarded (best complete exact body) | -431.33 | no | >= +2.37 B/B | STOP body |
| B1 with the measured merge proper | -387.15 | no | same | hypothetical cost cut inside a STOP body |
| chain-collapse route (best checkpoint composite) | -156.56 | no | WS ~1,734 KiB, no credit | fragment with an assumed term |
| BCSC; 1->1 contraction; WordIET elimination | -2,441; <= -1,400; <= -56.7 | no | >= +14.5; >= +7.53; - | STOP |
| SPI consumer at a free constructor | ceiling 79.78 checked (86.85 at 1.0x), **not a body** | no: the lane left is 84.5 ms against 76.2 at the most generous corner; with the owner's reused output the destination target becomes the bar target (<= 1.46 ns a cell), 7.6x below the measured 11.07 ns event | consumer WS 532 KiB | ceiling only |
| checkpoint primitives (merge proper, chase, scatter, spelling) | 0 (components of STOP bodies) | no | - | lower-bound evidence |
| copy phrases F2 (not SPI) | open at the bar: 14.1 ns a phrase rule-4 (about 11.2 anchored; 6.4-7.7 for the length) | essentially closed: needs every non-lane family at overlapping paper ceilings, probably the s1 spelling basis, a length at 0.1-1.3 ns a phrase, c >= 0.88 on 10t_direct and <= 3.39 B/B | unknown | the only open frame (s7) |

**SPI adds 0 ms x1 of incremental gain and is not a route to the destination.** A useful incremental gain would be a
positive checked net (a composition element) or >= 9.80 (a body); a destination route needs 108.8-130.1 ms x1 with
traffic <= 3.39 B/B. SPI meets neither, and its traffic moves the wrong way.

## 6. Closure draft (no survivor)

### 6.1 Scoped lower bounds

| bound | model | class | residency | holds for | does not cover |
|---|---|---|---|---|---|
| E_fwd >= r (LB1); measured 1.838 r TRAIN, >= 1.226 r per block, 1.947 r HELD, 2.17 r distinct | events are cells of a refinement of the destination L-runs | proved counting lemma (four files) + argued instantiation (RSF N1) | - | forward cell-refining SPI constructors, any separator class, any order | constructors whose unit is not a cell (per word, per piece, per Patricia node) |
| bar closure at the proved count: 62.67 ms (checked -1.69), 92.49 with the measured merge (1.0x -5.64) | each event at least dfs2's measured issue; merge at least the cheapest measured branchy merge | proved count x E1 | zero-miss (issue only) | the same family, c = ',' x1 TRAIN | an event under ~20 Ir with ~0 mispredicts; a branchless merge (both unmeasured) |
| walk memory >= 0.229 L2 misses an event, any order or layout | LRU replay of the walk's tables | measured replay | L1 32 KiB / L2 256 KiB | depth-first and level-synchronous walks, kernel and F-indexed layouts | schedules whose accesses are L1 hits by construction (none known) |
| elimination >= 0.993 r (WordIET, max_width), >= 0.92 r outputs (BCSC) | elimination schedules as implemented | E0 counts x MODEL / E1 price | - | elimination and induction constructors from the WordIET or run IET | a proved minimum elimination count (not shown) |
| dictionary >= 56.1 ms without deduplication by construction; >= 248.6 by per-byte LF spelling | MODEL hash intern; E1 spelling kernel | MODEL / E1 | L2-L3 | non-walk routes | a copy-class word source (none proposed) |
| s4 credit 0 for every SPI route; the whole cliff <= 4.62 ms x1 | MODEL s4 frozen rule and line value | arithmetic on E0 sizes | 2 MiB share beside 0.88 MiB output | all measured or derived SPI layouts | a different line value (an E3 question) |

All bounds are for Wikidata x1 (TRAIN, HELD) and distinct blocks at the frozen MODEL prices.

### 6.2 Counterexample synthesis

The fifteen phenomena of s2 fall into four groups:
1. **Cycle structure** (X1, X2). Psi_X alone cannot certify the decode. The certificate is the pair "sum tau = n" and
   "Psi_X single-cycle", and each half has an admissible counterexample (144, 240, 303 against the chase alone; 145,
   241, 256, 304, 305 and `[44,44,44]` against the sum alone). Valid periodic blocks are multi-cycle and must fall back.
2. **RLE1 orientation** (X3-X6). Word-local RLE1 needs the primal parse and the no-comma-quartet premise. G1* is
   necessary (`,,,,\x00`), sufficient on bounded streams, and conservative (`xxxx,,,,a`); a dual parse breaks it
   (`xxxx` | `,a`); a count byte ',' is harmless (case 141 exact).
3. **The wrap word** (X7-X9). The one return that lands on p breaks interval and prefix claims (it can sit inside
   another word's X-rank interval and be a strict prefix of another word) but not exactness.
4. **Resource bounds** (X10-X14). Comma-dense valid text overflows an unguarded arena; long words overflow path
   buffers; induction schedules can go quadratic on encoder-producible blocks. Each needs a work or size cap with a
   refusal on the priced path.

### 6.3 Mathematics to preserve (what each file really establishes)

- `research/spi-math-foundations` `SpiSpec.lean`: the exact first-return semantics for an arbitrary column (time,
  target, word; `firstReturn_spec`), Psi_X a permutation for every L (`lfX_psiX`, `psiX_injective`), the spelling
  tower law (`spellPsiX_eq_spellPsi`), single-byte word structure and prefix-freeness, and the same-word sandwich
  (`psi_sandwich`, `psiX_same_word_mono`): word buckets are contiguous and monotone wherever the walk avoids p. This
  explains p_word_only = D. Plus the reader's bounded exhaustive checks of G1* (0/343,383) and the guard pair (0/63,972).
- `ag/spi-math-basis` `SpiMathBasis.lean`: the first-return decomposition for any permutation and labels
  (`spiReadout_eq_psiWalk`), the realisable hidden-cycle counterexample, and the primal/dual RLE1 asymmetry on
  explicit instances, including the general append law after a completed quartet token.
- `research/spi-foundations-lean-bounds` `SpiFoundations.lean`: tour equivalence for any finite permutation
  (`spi_tour_eq_psi_walk`), single-cycle coverage, separator-word prefix-freeness, LF counting laws, and refinement
  cardinality (`bwd_cells_ge_max`), the formal core of N1 for refining constructors.
- `research/spi-algebraic-reductions` `SPI.lean`: the stable-LF characterisation (`lf_lt_lf_iff`), the psi same-prefix
  order law that makes Psi_X an interval exchange, and the abstract elimination-chain law (`elimChain_isFirstReturn`,
  `elimChainWord_eq_rawWord`): Schur-complement / Rauzy-type induction composes first returns and concatenates words
  for any map. It is the formal statement that every elimination order computes the same Psi_X.
- `research/spi-foundations` `SpiFoundations.lean`: soundness of decoding by repeated first returns given success
  (`decodeByReturns_eq_walkLabels`) and the pigeonhole refinement bound (`cell_refinement_lower_bound`).
- `research/spi-math-basis` `SpiRef.lean`: stable-LF bucket laws, word-lex = byte-lex for c-terminated words
  (sorting by words is sorting by bytes), and the orbit-length certificate (`psi_cover_eq_n_iff_surjective`). The
  reader's extension adds that the sum guard is necessary, not sufficient (r1), and the single-byte scope of Q' (r4).
- s1.4 of this file: the paper proof that the W2 guard pair is exactly the single-cycle certificate.

Open formal items (research value, no wave): a Lean proof of the guard pair in W2's form; a refinement proof from an
executable eliminator to the chain law; the RLE1 word-local law under G1* for general streams; a word-level BWT object
with "pieces = L_word runs".

### 6.4 Non-claims

1. **No universal inverse-BWT impossibility.** Open is an exact inverse BWT; these results bound one family of
   intermediate representations, the separator first-return map with its interval dictionary.
2. No claim that every exact SPI constructor costs more than 53.83 ms x1. The count bound covers forward
   cell-refining constructors; the price floors are measured on specific kernels; the elimination counts are not
   proved minimal.
3. No claim that fewer than r events are impossible for a constructor whose unit is not a cell; none is known.
4. The Lean "Omega(r)" statements prove that different inputs differ, not a time bound. No Lean file contains a cost
   semantics.
5. The 1.0x closure rests on measured per-event prices; at Open's chase-hop price the 1.0x line would be met (LB7).
6. Scope: c = ',' built and priced; E0 laws for the censused classes only (10 single bytes, ':', ',:', ',[', '"');
   Wikidata x1 and distinct; i9-10900K ten-worker prices; fresh output.
7. The 79.78 free-constructor figure is a ceiling, never a body; no part of this closure uses it.
8. Nothing here bears on the copy-phrase frame F2 beyond the per-byte stepping price (s7).
9. Working-set statements are about measured or derived layouts; the Rice length is achievable, not an entropy floor.
10. No claim that a branchless merge is impossible; it is unmeasured.

### 6.5 Reopen conditions that remain

- **R1 (was 1).** E1 on TRAIN, malformed-safe, of a forward exact constructor whose merge costs <= ~22 Ir with ~0
  mispredicts a run (branchless merge-path or cmov, or fused into the front) **and** whose walk costs <= 0.589 ns an
  event all-in at 1.838 r (<= 1.08 at r), below Open's own 12-lane chase hop, with per-event accesses that are L1
  hits by access order rather than run-indexed gathers.
- **R2 (was 2).** A constructor whose work is per distinct word (<= ~62.4 ns, 0.863 M x1) or per piece (<= ~34.1-34.7
  ns, 1.577 M raw / 1.553 M maximal) **all-in**: one r-scan included, a flat deduplicated dictionary from a
  copy-class source (no per-byte LF or psi steps, no hash dictionary), X-rank images for the pieces, and a working set
  under 1,147 KiB for any traffic credit.
- **R3 (was 3).** Retired into R1.
- Composition (Psi_X from Psi_R): <= ~0.35 m events at <= 1.10 ns, or <= 0.94 ns an event all-in. Distinct blocks also
  need <= 1.79 ns per Open visit (measured 22.65).
- **Checks every future SPI body must pass:** comma-dense valid text (W2 30-36); X-free hidden cycles at V >= 256
  (144, 240, 303); non-periodic multi-cycle columns with X on every cycle (145, 241, 256, 304, 305); count byte ','
  inside words (141); the wrap word inside another word's interval (401, 402); words > 64 KiB; encoder-producible
  separator-free RLE1 count chains (`adv_rle1.py`); all of them on the priced path, with harness oracle assertions
  classified apart from production mismatches.

## 7. Remaining mechanism

**Inside SPI: nothing genuinely different.** Every mechanism in the six checkpoints re-derives the separator
first-return map and its interval dictionary: by forward walk (chain collapse, contraction, doubling, singleton
pruning), by elimination (WordIET to X_c, BCSC), by changing the separator set (dual, tower, two-level, multi-byte),
or by re-encoding it (Rice, psi^k, permutation-only, DAFSA, mixed cover). Their reopen clauses restate W2 conditions
(1) or (2). Under the owner's instruction none gets a further wave. The incremental same-family question (a
branchless merge, falsifiable by one E1 run of a merge-path pass 3 on the same 6 TRAIN blocks) cannot rescue SPI on
its own, because the walk binds (R1).

**Outside SPI: the copy-phrase lane's copy-length acquisition (F2, anchored parse).**
- **New premise.** In the anchored parse (every copy source is one of the decoder's own earlier phrase starts; 1.154 z
  records, 3,367,101 on TRAIN, mean 31.3 B a phrase), the copy length l = LCP(target suffix, source-anchor suffix) can
  be obtained from facts a row-sparse decoder already holds (held anchors' ranks and times, their own phrase
  extents, run-table facts at the two rows) in a bounded number of probes, without stepping rows or comparing bytes.
- **Cost window.** At the bar: about 14.1 ns a phrase on rule-4 for length + source + resume (about 11.2 anchored),
  so <= ~6.4-7.7 ns for the length after R10's proved 2.19 ns resume floor and one or two 1.33 ns source probes, i.e.
  ~5-6 L2 probes. For the destination only in the generous corner: <= ~0.1 ns (rule-4) to 1.26 ns (s1 basis).
- **Cheapest falsifying experiment.** An E0 census on TRAIN (extend `destination-ledger/anchored.py`, sa/lcp as
  oracle only) that records, for each anchored phrase, the number of dependent probes the cheapest exact length rule
  needs. Candidate rules: the source anchor's own phrase end (inherited length), the neighbouring held anchors' times,
  and the run-boundary co-travel depth of the (target, source) rank pair. If the best exact rule averages more than
  ~5 probes a phrase, or needs any per-byte step (>= 6.65 ns a byte measured here, ~208 ns a phrase), the premise
  fails at the bar. If it averages <= ~2, it earns an E1 kernel. A cell-probe bound in R10's model with l not given
  would falsify it outright.
- **Why it is not the interval dictionary.** Its unit is the phrase (~0.44 r), not the separator return; it builds no
  Psi_X, word dictionary or run-graph walk; its binding unknown is one LCP value a phrase. N1, the walk price and the
  dictionary floors do not apply to it.
- **Checkpoint bearing.** None of the six examines anchors, predecessor queries or LCP acquisition. The only number
  that bears on it is spi-math-basis's measured per-byte LF-step spelling price, which re-closes length acquisition by
  stepping (already closed by W1's offset recurrence and the anchor-plus-tail walk at >= 15.1 probes). lean-bounds'
  LZ-type token count (0.664 r) compresses the SPI dictionary, not the text. The one W2 fact that bounds a candidate
  rule is not from a checkpoint: precomputing co-travel depth over the run-boundary forest costs >= 0.90 r x 1.10 =
  15.3 ms x1 (RESCUE s4), which fits the bar window (~44-53 ms for the length over 6.86 M anchored phrases) but not
  the destination window.

## 8. W2 corrections (proposed; the principal owns the files)

### 8.1 model/CLOSURES.md

1. W2 SPI row, reopen conditions: replace (1)-(3) with R1, R2 and the R3 retirement of s6.5, including the
   arithmetic (walk budget 0.589 ns an event with the measured merge; 1.40 at 1.0x; 1.08 at r) and the extended
   "checks must include" list.
2. Add one row, "SPI by elimination or induction from the WordIET or the run IET (two-sided WordIET elimination to
   X_c in any order; byte-class Schur complement / Rauzy-type induction v1, v2; two-level nested parses)". Binding:
   >= 0.993 r eliminations = 15.44 M x1 at 6.8-9.2 ns = 105-142 ms; BCSC >= 1,939.4 ms complete, 1.548 ns an output
   budget against 48.2; non-deduplicated dictionary >= 56.1 ms. Status: inventor E0/E1, reproduced by readers.
   Reopen: none in-family.
3. Add one row, "SPI walk and representation variants (1->1 chain contraction, chain collapse with lane chases,
   X-absorbing doubling, degree-1 splices, dual Y_c, Rice-coded Psi, multi-separator towers, psi^k, permutation-only
   Psi_X, two-byte separators, singleton pruning; DAFSA, unique-interior and mixed-cover oracle structures)", with
   the s5.2 bindings. Status: reproduced by readers. Reopen: R1 or R2 only.
4. W2 SPI row, B2 status: cite the independent E1 of a 1->1 chain-contracted walk (686 ms x1 at the checkpoint's
   conversion, 1,138-1,345 at spi--check's level mapping, >= 113 at the cheapest measured price of every term).
5. W2 amendment "Psi-cover guard: sum of w x rawlen == n": add "necessary, not sufficient; with the chase single-cycle
   guard (taken == V) it is the exact single-cycle certificate; each half has an admissible counterexample".
6. W1 SPI row and spi-forest-kernel s2: "each word's origins form one X-rank interval" holds except for the wrap word;
   exactness and the root-chunking bound are unaffected.
7. W2 composition row: cross-cite BCSC as the same induced first-return map from the free run IET.
8. W2 SPI row reopen (2): state the piece basis (1.577 M raw walk-order, 774,363 TRAIN; 1.553 M maximal).

### 8.2 model/MODEL.md Corrections (append-only; no frozen price changes)

1. E1 level mapping (clarification): with `--LL=262144,4,64` the LL miss count is an **L2 miss** (served by L3 or
   DRAM). Price D1 misses that hit L2 at 1.33 (2.87 dependent), L2 misses that hit L3 at 4.45 (14.0), L3 misses at
   27.9 (87.8), streams at 0.61 / 18.9 a line, LL write lines at 0.61 (spi--check s2). Two checkpoints priced every
   level one step too cheap; 15.0 ns is not a MODEL L3-miss price.
2. s4 consequence: at the frozen ~3 cycles a line, the whole 2-16 MiB cliff (963.5 MB x4 of write misses plus a
   similar volume of refetch reads) is worth at most ~4.6 ms x1 of CPU, so a traffic credit cannot decide a body more
   than ~4.6 ms from the bar, and it is credited once.
3. New measured primitives (E1, W2 conventions): exact branchy two-pointer merge proper 18.0 Ir + 0.242 Bcm a run =
   1.92 ns (29.8 ms x1); per-byte LF-step spelling through run tables >= 6.65 ns a byte at the checkpoint's conversion
   (12.0 at W2's) even with free word starts; standalone per-byte run-list pass (histogram + scatter) 0.85 ns a run
   unchecked.

### 8.3 waves/W2/spi--check.md (and its tools)

1. s4: the constructor's g1 flag is "no one-byte ',' word" (fk2 main.rs:1441), not "comma run >= 4 in the
   dictionary"; G1* is the consumer's test.
2. s6.1 / `tools/malformed_run.py`: classify the consumer port's oracle-only `assert_eq!(fin, s.final_n)`
   (ck main.rs:1284) separately from production MISMATCH; add cases 141, 144, 145, 240, 241, 256, 303, 304, 305, 401,
   402 (this file's re-run) to the malformed set with their outcomes.
3. s6.4 guard table: psi-cover sum "necessary, not sufficient"; name which half catches which class.
4. s8.3 condition (3): "~0.13 r" subtracts the fixed terms twice (0.166 r from the stated terms; 0.096 r with the
   measured merge); retired.
5. s8.3 condition (1): replace the assumed 22-Ir merge with the measured merge proper; restate the residency clause.
6. s3.3 front term: cite the measured standalone 13.2 ms as the hi if fusion fails.
7. s3.3 E0: forward events 14,031,293 (dfs2) vs 14,031,173 (W1 fwd_build), +120 by the p-cell convention.

### 8.4 Other W2 files

- spi-consumer s3.1: add "a count byte ',' followed by three commas" to G1*'s safe false refusals; record case 141
  (count byte ',' inside words) as the first end-to-end count-44 test.
- retained-set-frontier N1 wording: "each psi piece holds a cell" should name destination L-run classes (psi slope
  pieces can number below r by at most the 255 bucket boundaries).
- RANKING s5 and destination-ledger s6/s7: no change in verdict; SPI is closed at the bar by measured complete bodies
  and by LB3/LB4, and as a destination route by its free ceiling.

## 9. Files and commands

- `reconcile/cmd/gather_witnesses.py`: copies the readers' scaled witnesses into a fresh dir with new ids (141-402).
- `reconcile/cmd/w2_patch_final_n.py`: copy of lean-bounds' patcher (sets the oracle CHECK value final_n to the
  consumer's wired length and reruns).
- `reconcile/cmd/ledger.py`: every composite, floor, budget and the s4 cliff ceiling in s4 (`reconcile/out/ledger.txt`).
- `reconcile/cmd/COMMANDS.sh`: the exact sequence. Outputs: `reconcile/out/rerun-fk2.jsonl`, `rerun-fk2.err`,
  `rerun-patched.txt`, `lean-recompile.txt`.

```sh
# SCRATCH = the session scratchpad holding the readers' synthetic dirs (literal path in reconcile/cmd/COMMANDS.sh)
S=$SCRATCH/rec; R=research/uc-intermediate/waves/W2/ag-reconcile/reconcile
python3 -I $R/cmd/gather_witnesses.py $SCRATCH $S
FK=fk2 python3 -I research/uc-intermediate/waves/W2/spi--check/tools/malformed_run.py $S 141 144 145 240 241 256 303 304 305 401 402
python3 -I $R/cmd/w2_patch_final_n.py $S 145 241 256 305     # -> 4 x "chase refused"
python3 -I $R/cmd/ledger.py
lean <copy of each checkpoint .lean>                         # Lean 4.37.1: 6 x exit 0, standard axioms only
```
