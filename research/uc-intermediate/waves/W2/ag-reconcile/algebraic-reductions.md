# W2 reconcile: independent reading of `research/spi-algebraic-reductions` (d7822bc1)

Reader and verifier of one preserved separator-parse (SPI) checkpoint against the W2 ledger. The checkpoint's prose
is treated as claims. Every number below is either re-run here (with the file that holds it) or marked as not re-run.
Only x1 TRAIN blocks (ord < 117) and synthetic blocks were read. No HELD or distinct block was read. No commit, push,
CI or hardware run was made. Nothing under the extracted checkpoint directory or any branch was modified.
Working files are in `waves/W2/ag-reconcile/algebraic-reductions/`; exact commands are in `cmd/COMMANDS.sh` (s10).

## 0. Result

- **No W2 verdict changes, and no W2 exactness defect.** Every adversarial witness in the checkpoint is covered by a
  W2 guard or by W2's construction. So are the four cost witnesses found here.
- **E0 and E1 reproduce exactly.** The following re-run here and match the checkpoint:
  - the 117-block TRAIN census (0 differing fields out of every field in its JSON);
  - BCSC exactness, 117/117 under all five schedules, with identical output, cross-bucket and self counts;
  - the BCSC deep statistics for block 0;
  - the two-level number 5.0342 r;
  - the E1 counts for `v2 dec` (Ir 664.06 against 664.29 a run; L3 misses within 1%).

  Its census agrees with W2 on r, V, E_fwd 1.8383 r, D 3,619, Lambda 153.05 KiB and the 762,356 label pieces.
- **Lean.**
  - `lean/SPI.lean` compiles under Lean 4.37.1 with exit 0, no warnings and no `sorry`, `admit`, `axiom`,
    `native_decide`, `ofReduceBool`, `unsafe`, `partial` or `implemented_by`.
  - All 26 theorems use only `propext`, `Classical.choice` and `Quot.sound`. Three use none.
  - **Substantive** (stated for every n and any column L): the LF laws and the first-return / elimination-chain
    composition law. The latter is an abstract Schur-complement / Rauzy-induction law for any map psi.
  - **Trivial**: `absent_sep_singleton` (a `simp`). `common_refinement_bounds` is a length identity about list merges,
    not a cost bound.
  - **One direction only**: `singleCycle_exact_period` proves "no early return to p". Guard necessity is shown only
    by toy `#eval` examples.
  - **Not related to the proofs**: the executable BCSC (`spiSchur`). It is quadratic and checked on toy blocks only
    (n <= 41). A first-pass exhaustive fuzz checked it on every text of length <= 7 and every column of length <= 6
    over {a, b, ','}.
- **STOP verdicts.** STOP for every constructor examined is supported. The decisive evidence is the measured E1, not
  the "BCSC floor". The checkpoint prices fragments:
  - its headline `v2` (905.5 ms x1) builds pieces and rope pairs only: no word bytes, no dictionary, no X-rank
    coordinates, no raw_n or cycle guard;
  - its ROI is the exclusive symbol, so allocator and memcpy callees (+17% Ir) are left out;
  - its conversion prices L1-miss/L2-hit loads and writes at 0 and L3-miss reads at 15.0 ns, which is not a MODEL
    s2 price (W2 uses 27.9 for independent loads).

  The full constructor priced here:

  | step | x1 ms |
  |---|---:|
  | W2 formula, inclusive of callees | 1,488.0 |
  | + the checkpoint's own measured flatten/dedup/guard increment | 1,883.3 |
  | + an exact dictionary at MODEL's hash-intern price | **1,939.4** |
  | checked net | **-2,441.4** |

- **The "BCSC floor" (82.2-91.2 ms) is not a lower bound.**
  - Its sort volume is 1.113 r, but the checkpoint's own algorithm sorts 2.41 r items a run.
  - Its sort price (2.0 ns) is below MODEL's radix 2.85-4.1 ns.
  - Its dictionary term (6-15 ms) contradicts its own measured 395 ms flatten/dedup increment, and MODEL's
    hash-intern price gives >= 56.1 ms.

  Corrected on its own idealised terms it is 172.6-204.5 ms. With sorting free it is still 97.7 ms, above both
  budgets.
- **Two-level nested parse (`punct -> ,`).** The checkpoint's "REFUTED, 2.7x worse (>= 5.034 r)" charges S1 *rows*
  (V1 = 3.58 r) to the second level. Counted at piece level, the second level has 0.338 r cells: the two-level total
  is **1.791 r against one-level 1.849 r** (12 blocks), 3% fewer events. The STOP stands on a different binding: the
  level-1 forward walk alone is 1.453 r x 11.07 ns = 250 ms x1.
- **New cost and safety witnesses against BCSC.** These are not W2 defects.
  - `v2` accepts malformed columns: it returns ok on W2's synthetic cases 1-4, 7-9 and 19, and its bench path reports
    bad = 0.
  - BCSC's `dec` schedule is **quadratic on an encoder-producible, RLE1-valid block**: random words plus a
    255·m-byte run of 'x'. Ir a run goes from 34,166 to 67,634 when the block doubles (exponent 1.99). A raw-run
    variant goes from 350,603 to 700,794.
  - W2's B1 refuses all of these (MAXD/CAP class) and falls back to Open, so W2 is covered.
- **Implications.**
  - Nothing proved here invalidates a W2 reopen condition.
  - Condition (2) is narrowed. An exact constructor must scan the r input runs, and a constructor without free
    deduplication pays >= 56.1 ms for the dictionary at MODEL prices, which alone exceeds 53.83.
  - Condition (3) is corroborated as unattainable for elimination constructors: >= 0.92 r outputs on every measured
    block.
  - BCSC is a variant of the interval dictionary (the induced first-return map, built from the run IET instead of a
    forward walk). It is not a genuinely different mechanism, so under the owner's instruction it gets no further
    wave.
  - The checkpoint proposes no open mechanism. Its "last reopen condition" is a budget restatement (<= 67.5 Ir a run
    checked).

## 1. Pins and inputs

| item | value |
|---|---|
| checkpoint ref | `origin/research/spi-algebraic-reductions` = **d7822bc1** (`git rev-parse --short=8`, verified) |
| research dir | `research/spi-algebraic-reductions/`, read from the read-only extract `$S/ag/algebraic-reductions/...` |
| Lean file | `lean/SPI.lean`, 913 lines, sha256 `d7e59255...ecd636` (extract = `git show` at the ref = my copy `src/lean/SPI.lean`) |
| Rust crate | `bcsc-kernel/` main.rs `c73ccec0...`, bin/v2.rs `0a0eb756...`, Cargo.toml/lock equal; zero dependencies |
| scripts | analyze_spi.py `125879a7...`, nested_census.py `18e5a7ca...`, schur_deep.py `7e8e95c0...` (copies in `cmd/ckpt/`, unmodified; `nested_census_ids.py` adds only an `--ids` TRAIN subset option) |
| toolchain | Lean 4.37.1 (commit 6be762c4); rustc release build, `--offline`, fresh CARGO_TARGET_DIR (rebuilt twice) |
| captures | `UC_DATA=$S/uc/data`, x1 TRAIN ord < 117; W2 synthetic set `$S/spi-check/synth` (spi--check s6.1) |
| W2 basis | `spi--check.md` (frozen 386.54 / 393.16; admission 53.83; 1.0x 77.05), `spi-consumer.md` s3.1 (G1*), `spi-cell-kernel.md` (counts), `retained-set-frontier.md` (RSF), `model/MODEL.md` s2-s4, `model/CLOSURES.md` W2 rows |
| W2 constructor used for guard checks | `spi--check/fk2` (arena-guarded B1), binary sha256 `78e4d9e8...` |

The branch's blog, frontier and workstation files are master commits after the campaign branch point and are not part
of this research. The checkpoint was cut from master d870a2a50 and read W2's interim (af460534), so some of the W2
figures it quotes are pre-freeze (s6).

## 2. Verdicts stated by the checkpoint (task 1)

| # | verdict (checkpoint words) | binding term | scope | my assessment |
|---|---|---|---|---|
| V1 | **STOP for native admission of every known SPI constructor, including BCSC** | constructor <= 77.05 ms x1 (1.0x) / 53.83 checked | c = ','; x1 TRAIN; MODEL s2 prices; W2 consumer 23.57 | **Supported for the constructors examined**, by E1 measurement. "Every known" means the enumerated list, not every possible constructor. |
| V2a | W2 K-ii, K-iii, merge3 + dfs2, K-floor, dfs2 zero-misp floor: STOP (W2) | W2's numbers | W2 | Supported (W2's own verdicts). Two quoted figures are pre-freeze: B1 383.7 (W2 frozen 386.54 [218.82, 548.01]) and dfs2 floor 85.7 (W2 re-derived 80.4 on 24 blocks). The "net" column mixes 1.0x (-296.9) and checked (-638.8) figures. |
| V2b | **Two-level nested SPI (`punct -> ,`): STOP, "REFUTED: 2.7x worse than 1-level"** | ">= 5.034 r" = E_fwd(S1) + V1 (12 blocks) | x1 TRAIN, 12 blocks, S1 = `,:"{}[]` | **STOP supported; binding wrong.** V1 counts S1 rows. A second level that works on Psi_{S1}'s 0.129 r label pieces has 0.338 r cells, so the total is 1.791 r vs one-level 1.849 r (s4.3). The STOP binds on the level-1 walk: 1.453 r forward events x 11.07 ns = 250 ms x1. |
| V2c | **BCSC-v1 STOP**, 1,784.1 [1,466.9, 2,757.4] ms x1 | E1 issue + misp + misses | 4 TRAIN blocks (0, 37, 73, 90) | Supported. v1 is near-complete: words flattened, 64-bit-hash word count, raw_n and cycle guards; no exact dictionary. |
| V2d | **BCSC-v2 STOP**, 905.5 [660.8, 1,767.7] ms x1 | E1 | same 4 blocks | Supported, but the figure is a **fragment** priced optimistically. Re-priced and completed: 1,130.6 (W2 formula, exclusive), 1,488.0 (inclusive of callees), >= 1,883-1,939 with words, guards and a dictionary (s5.3). |
| V2e | **BCSC-floor STOP**, 82.2-91.2 ms x1 (WS > 2 MiB) | init 17.5 + sort 34.6 + merge 24.1 + flat 6-15 | analytic | **Not a lower bound** (s5.4). Its terms are assumptions, and two of them are under-counted against the checkpoint's own data. Corrected, the idealised floor is 172.6-204.5 ms, or 97.7 with sorting free, so STOP holds. As stated, the floor's STOP against 77.05 hinged on the sort term (without it, 47.6-56.6 ms). |
| V3 | "all four distinct exact SPI constructor paradigms are now closed or bounded above 77.05" | per paradigm | as above | Supported as an enumeration of four paradigms. The two-level entry rests on a wrong count, and BCSC is a variant of the same first-return dictionary (s7). |
| V4 | "Last surviving reopen condition: <= 67.5 Ir/run checked / <= 96.7 Ir/run 1.0x all-in, <= 1.12 MiB WS beside 0.88 MiB output" | 53.83 / 15.549 M runs / 0.05125 ns an Ir | x1 | Arithmetic correct (53.83 / 15.549 M = 3.462 ns = 67.6 Ir). It is a budget restatement, not a mechanism. With the dictionary charged it is tighter (s7). |
| V5 | "By `absent_sep_singleton`, worst-case O(D + P) independent of r is mathematically impossible for any exact generic SPI constructor (closing W2 s8.3 reopen condition 2 in the worst case)" | Lean theorem + prose | worst case | **Over-claim.** The theorem says only that X = {p} when no byte is a separator. The impossibility is an informal output-size and input-dependence argument. W2's condition (2) is an E1-on-TRAIN economic condition, and worst-case blocks fall back to Open. Narrowing only (s7a). |
| V6 | "`raw_n == n` and `trace_cycle == V` are both necessary and sufficient to reject every multi-cycle invalid column L" | `singleCycle_exact_period` + two `#eval`s | any L | **Partly supported.** Lean proves the no-early-return half. Necessity of each guard is shown by one toy column each. "Invalid" is wrong for periodic columns: they are multi-cycle but valid bzip2 blocks, which Open decodes by an n-step walk, so refusal must route to fallback, as W2 does. The fuzz refuses exactly the 54 non-primitive texts of length <= 7 (s3.4). |
| V7 | "word-local RLE1 requires the G1* guard" | `rle1_cross_sep` `#eval` | toy | True, but not shown by the checkpoint: Lean has no RLE1 at all. W2's own law (spi-consumer s3.1) is the evidence. |
| V8 | "Strictly monotone shrinkage (zero fill-in) ... follows from the common-refinement bound" | E0 (`nonmono = 0`) | 12 TRAIN blocks + 2 controls | **Empirical only.** No theorem links `common_refinement_bounds` (list lengths) to BCSC's live count. The live count shrinks, but work does not: outputs reach 7.43 r on W2's case 36, and Ir is quadratic on the advr blocks (s4.4). |
| V9 | BCSC "beats both forward and backward trie event counts" (1.509 r vs 1.838 r / 3.500 r); duality: other/r identical for LF and psi (1.2489 r) | E0 | x1 TRAIN 117 | Supported (reproduced 117/117). |

## 3. Lean reference semantics (task 2)

### 3.1 Compilation and audit

```
$ lean --version   -> Lean (version 4.37.1, x86_64-unknown-linux-gnu, commit 6be762c4..., Release)
$ lean SPI.lean    -> exit 0, real 2.1 s, no warnings     (out/lean-compile.txt; re-run identical: out/lean-compile-rerun.txt)
```

`#print axioms` lines printed by the file (12):

```
'SPI.lf_lt_lf_iff' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.lf_injective' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.lf_run_translate' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.lf_mem_bucket' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.lf_mono_on_sep' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.lf_sub_bucketStart_eq_rank' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.psi_iter_lt_of_same_prefix' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.absent_sep_singleton' depends on axioms: [propext]
'SPI.elimChain_isFirstReturn' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.elimChainWord_eq_rawWord' depends on axioms: [propext, Quot.sound]
'SPI.singleCycle_exact_period' depends on axioms: [propext, Classical.choice, Quot.sound]
'SPI.common_refinement_bounds' depends on axioms: [propext, Classical.choice, Quot.sound]
```

The file does not print 14 theorems, so I compiled a copy with them added (`cmd/SPI_axioms.lean`,
`out/lean-axioms-all.txt`, exit 0). All use standard axioms only: `iterFn_succ_right`, `IsFirstReturn.unique` and
`tower_one_step` use none, `iterFn_add` uses `propext`, `rawWord_add` uses `propext, Quot.sound`, and the rest use
all three.

The forbidden-construct grep (`grep -nwE 'sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by|extern|opaque'`,
`out/lean-grep2.txt`) hits only the doc comment's two mentions of "zero `sorry`" (lines 4 and 14). The 14 `decide`
occurrences are Bool `decide` inside counting predicates, with 0 `native_decide`. Termination of `sortedUnion` and
`sortedInter` is by `termination_by` on the sum of lengths. `#eval` uses the compiled interpreter, which is fine for
executable checks and is not part of any proof.

### 3.2 Reference semantics, exactly

- **Column and LF.** The column is `L : Fin n → Nat`, arbitrary and not assumed to be a valid BWT. Bytes are `Nat`;
  the executable part uses 0..255. LF is the stable counting-sort rank,
  `lfVal L i = #{j | L j < L i} + #{j | L j = L i ∧ j < i}`, packaged as `lf : Fin n → Fin n`.
- **F and psi.** F = sort(L) is implicit. Psi is not constructed in the proof layer: every theorem that needs it
  takes a `psi : Fin n → Fin n` with hypothesis `∀ k, lf L (psi k) = k`. Its existence follows from the proved
  injectivity of `lf` on `Fin n`, but that step is not packaged.
- **Executable psi.** `psiArray` is O(n^2) and sets `psi[LF(i)] := i`. `colF` gives `F[x] = L[psi x]`.
- **Primary and text.** The primary is p, and `T[k] = F[psi^k(p)]`. The BWT is built by `bwtOf`: a cyclic rotation
  sort with tie rule "equal rotations by index", p = the row of rotation 0, and `L[i] = T[(s_i - 1) mod n]`. This
  matches W2's reference decode (spi--check s6.1: "n psi steps from p, wrapping on p's cycle; equal rotations
  ordered by index").
- **Separator set.** `X = {x | x = p ∨ isSep (L x)}` for an arbitrary byte predicate `isSep`, so classes are allowed.
  W2 uses c = ',' only.
- **Psi_X and words.** `spiReference` builds Psi_X by direct chasing: for each x in X (rank order), it walks psi
  until the next X row, at most n steps, otherwise "no_return". The word is `[F[x], F[psi x], ...]`, imgOf is the
  X-rank of the destination, and rawSum is the sum of the return times.
- **Guards** run in this order:
  1. `rawSum != n` refuses with `raw_n_mismatch`;
  2. the chase from p over imgOf must see all V points, else `multi_cycle_in_X`;
  3. n = 0 refuses with `empty`; p >= n refuses with `orig_ptr_oob`.
- **Pieces.** Pieces are maximal runs of consecutive X-ranks with consecutive images and equal words.
- **Dictionary.** The dictionary is the list of distinct words (`List.contains`). There are no word ids, offsets or
  layout.
- **BCSC.** `initialIetPieces` gives the run IET: one piece per L-run, `dom = lfst_j` (F-row start), `img = s_j`,
  `word = [byte_j]`, sorted by dom. `eliminateBucket lo hi` eliminates one contiguous non-X row interval:
  1. split pieces at the interval;
  2. sort the outgoing pieces by dom;
  3. repeatedly qsort the incoming queue by img and two-pointer merge against the outgoing pieces, concatenating
     words;
  4. re-queue segments whose image is still inside the interval (self-loops), up to width + 1 iterations, else
     `none`.

  `spiSchur` eliminates every maximal non-X interval in row order, then expands pieces per element in X-rank
  coordinates. Note `keep = isX[i]`, the fix the README reports.
- **Not modelled.**
  - **RLE1:** neither encode nor decode. `all_sep_rle1` and `all_a_rle1` are hand-written post-RLE1 blocks.
  - **The rest of the decoder:** MTF, Huffman, the front, the CRC and the container.
  - **Consumer-side limits:** spelling, the V >= 256 gate, MAXD/CAP.
  - **Multiple cycles:** modelled only as a refusal reason.
- **Model scope.** The theorems are stated for every n (`Fin n`, or arbitrary α for the first-return section). The
  executable checks run on toy blocks, n <= 41.

### 3.3 Theorems

| theorem | exact statement (faithful paraphrase) | kind | model scope | strength note |
|---|---|---|---|---|
| `iterFn_succ_right`, `iterFn_add` | `f^(k+1) x = f(f^k x)`; `f^(a+b) x = f^b(f^a x)` | helper | any α | standard |
| `countFin_lfPred_eq_lfVal`, `lfVal_lt_n` | the count of `L j < L i ∨ (L j = L i ∧ j < i)` equals `lfVal`; `lfVal L i < n` | helper | any n, L | makes `lf` total on `Fin n` |
| `lf_lt_lf_iff` | `LF j < LF i ↔ L j < L i ∨ (L j = L i ∧ j < i)` | semantics law | any n, any L | strong: characterises LF as the stable rank |
| `lf_injective` | LF is injective (so a bijection of `Fin n`) for every L | semantics law | any n, L | strong; holds for invalid and multi-cycle columns too |
| `lf_step_const_L` | `L i = L (i+1) → LF(i+1) = LF(i) + 1` | semantics law | any n, L | standard |
| `lf_run_translate` | on a constant-symbol interval `[s, s+len)`, `LF(s+d) = LF(s) + d` | semantics law | any n, L | the run-IET translation BCSC starts from |
| `lf_mem_bucket` | `C(L i) ≤ LF i < C(L i) + count(L i)` | semantics law | any n, L | standard |
| `lf_mono_on_sep` | `L i = L j = c ∧ i < j → LF i < LF j` | corollary | any n, L | trivial corollary of `lf_lt_lf_iff` |
| `lf_sub_bucketStart_eq_rank` | `LF i − C(L i) = #{j < i : L j = L i}` | definitional identity | any n, L | by unfolding + `omega`. The README's "X-rank = F-bucket offset up to a shift of 1 at p" is only `#eval`ed (`f_bucket_iso`, one toy block); the p shift is not proved |
| `psi_mono_of_eq_F_spec` | psi right-inverse of LF, `x < y`, `L(psi x) = L(psi y)` → `psi x < psi y` | semantics law | any n, L | standard |
| `psi_iter_lt_of_same_prefix` | same with k equal forward symbols → `psi^k x < psi^k y` | semantics law | any n, L | **substantive**: order preservation on equal words, i.e. why Psi_X is an interval exchange labelled by words; for any column |
| `origPtr_retained` | `isRetained L p isSep p = true` | trivial | executable Array | `simp` |
| `absent_sep_singleton` | `(∀ i, isSep (L i) = false) → ((x = p ∨ isSep (L x)) ↔ x = p)` | trivial | any n | `simp`; **says nothing about cost**. The README's "no O(D+P) constructor independent of r" is prose, not this theorem |
| `IsFirstReturn` (structure), `IsFirstReturn.unique` | `k > 0`, `S(psi^k x)`, `∀ 0<j<k, ¬S(psi^j x)`; such k is unique | definition / law | any α, any map psi (not only permutations) | standard |
| `tower_one_step` | `X ⊆ S`, first return to S at k lands in X → first return to X at k | law | any α | standard |
| `tower_two_step` | S-return at k1 outside X, then S-return at k2 into X → X-return at k1 + k2 | law | any α | standard |
| `elimChain_isFirstReturn` | any finite `ElimChain` (chain of S-first-returns with intermediate points outside X, ending in X) gives `IsFirstReturn psi X x k` and destination `psi^k x` | correctness law (Schur / Rauzy-type induction) | any α, any map | **substantive** at the abstract level. It is **not** connected to `eliminateBucket` or to the Rust kernels (no refinement proof) |
| `rawWord_add` | `word(x, k1 + k2) = word(x, k1) ++ word(psi^k1 x, k2)` | law | any α | standard |
| `elimChainWord_eq_rawWord` | concatenated words along an `ElimChain` = the raw forward word | correctness law | any α | abstract justification of rope concatenation |
| `singleCycle_exact_period` | `X p`; `hsteps 0 = 0`, `hsteps m = T_sum`; each step t < m is a first return to X; no intermediate (0 < t < m) point equals p ⟹ `∀ 0 < j < T_sum, psi^j x ≠ p` | guard-soundness lemma | any α | Proves "no early return to p". It neither assumes `psi^T_sum x = p` nor concludes single-cycle. With "the chase returns to p" and `T_sum = n` it gives a single n-cycle (sufficiency). **Necessity of either guard is not a theorem** (two `#eval`s only) |
| `sortedUnion_add_sortedInter`, `sortedUnion_ge_left/right` | `|∪| + |∩| = |xs| + |ys|`; `|∪| ≥ |xs|, |ys|` for the merge functions on any lists | counting identity | lists of Nat | correct for any lists; meaningful as "boundaries" only for strictly sorted, duplicate-free lists |
| `common_refinement_bounds` | `cells := |a ∪ b| + 1` satisfies `cells + |a ∩ b| = (|a|+1) + (|b|+1) − 1 ∧ cells ≥ max(|a|+1, |b|+1)` | counting identity, not a lower bound on work | lists | the formal form of the identity E_fwd = r + N_pref − shared (1 + 1.7422 − 0.9039 = 1.8383) and of W2 RSF N1 (E_fwd ≥ r). The link between the lists and the real forward cell process is not formalised. No cost model exists in the file |

### 3.4 Executable witnesses (re-run identical) and first-pass fuzz

| `#eval` case | output | what it shows |
|---|---|---|
| json (n 26), english (41), binary (12), absent_sep "banana" (6), one_nonsep / one_sep (1), all_sep_rle1 `,,,,\x02` with class {',', 2} (5), all_a_rle1 `aaaa\x02` (5), rle1_cross_sep `,,,,X,a` (7) | `ref=true spell_eq_T=true schur_eq_ref=true` | reference spelling == T, and BCSC == reference, on these toy blocks |
| all_sep_raw_periodic `,,,,,,`, all_a_raw_periodic `aaaaaa` | `ref=false` (`multi_cycle_in_X` / `raw_n_mismatch`) | periodic columns are refused (valid bzip2 blocks: fallback, not error) |
| wrap_prefix `ab,a` | `words=[[97], [97,98,44]]` | the word ending at p can be a strict prefix of another word |
| multi_no_sep_stray `L=[1,0,2], p=2, sep=2` | `raw_n_mismatch V=1 rawSum=1` | a cycle disjoint from X is caught only by the raw-sum guard |
| multi_with_sep_stray `L=[1,0,2], p=2, sep=0` | `multi_cycle_in_X V=2 rawSum=3` | two cycles both meeting X (sum = n) are caught only by the chase |
| empty, oob | `empty`, `orig_ptr_oob` | safe refusal |
| f_bucket_iso | `ok=true count_comma=4 cStart=8` | X-rank / F-bucket identity on one toy block |
| **fuzz A** (first pass, `cmd/lean-fuzz/SPIFuzz.lean`): every text over {a, b, ','} of length 1..7 | 3,279 texts; 3,225 accepted, 3,225 spelled == T, 3,225 BCSC == reference; **54 refused** | 54 = exactly the number of non-primitive (periodic) words of length 1..7 over 3 letters (3+3+9+3+33+3). Refusals are precisely the valid periodic blocks |
| **fuzz B**: every column over {a, b, ','} of length 1..6, every p | 6,015 cases; 1,041 accepted, all with BCSC == reference; 3,426 raw_n_mismatch, 1,548 multi_cycle_in_X, 0 other | the executable BCSC agrees with the reference on every accepted small column, valid or not |

### 3.5 Semantic gaps between the Lean model and the real decoder

1. **No RLE1.** Word-local RLE1 (W2's G1*), count bytes and quartet edits are absent. The "RLE1" cases are
   hand-written blocks.
2. **No front.** The model has no MTF, Huffman, block CRC or container, and L is given directly. Run ingest (W2's
   "front" term) is not modelled.
3. **Multi-cycle columns are refusals.** The decoder's behaviour on them (an n-step walk from origPtr, correct for
   periodic blocks, CRC-checked otherwise) is not modelled. "Invalid" in the prose conflates them.
4. **Tie rule is executable only.** The rotation tie rule (index order) is matched to W2's reference, but only
   executably; no theorem is about `bwtOf`.
5. **Toy sizes.** Executable checks cover n <= 41 (plus fuzz to n = 7 or 6); psiArray is O(n^2) and BCSC's
   elimination is quadratic. There are no bounded-n theorems, but nothing about real block sizes is checked in Lean.
6. **No consumer-side model.** There are no dictionary ids, offsets or spelling, no V >= 256 gate, no MAXD or arena
   limits and no output ordering.
7. **No refinement proof.** Nothing connects `eliminateBucket` / `spiSchur` (or the Rust v1/v2) to `ElimChain`, so
   BCSC's correctness rests on toy `#eval`, the fuzz and the Rust 117/117 E0 check.
8. **No cost model.** The "lower bounds" are counting identities. No instruction, memory or probe model exists, so no
   cost claim in the README is formal.
9. **Prose-only claims.** The p shift in the X-rank / F-bucket identity and "monotone shrinkage" are not proved.

## 4. Witnesses (task 3)

### 4.1 Re-runs against the checkpoint's recorded outputs

| witness | checkpoint record | re-run here | result |
|---|---|---|---|
| Lean `#eval` suite + 12 axiom lines | `out/lean-verify.txt` | `out/lean-compile.txt`, `-rerun.txt` | identical |
| BCSC exactness 117/117 TRAIN: v1 psi dec / psi inc / lf dec, v2 dec / inc | README s3 table | `out/bcsc-x1-train117.txt`; fresh rebuild `out/bcsc-x1-train117-rerun.txt` | identical: out 1.5089 / 1.5416 / 1.5420 r, other 1.2489 / 1.1128 / 1.2489, self 0.1602 / 0.3290 / 0.1933, final 762,356, bad 0 |
| 5-block per-block check (0 10 37 73 90) | README | `out/bcsc-x1-check.txt` | consistent (x1:0 out 1.484 r psi dec) |
| census, 117 TRAIN (`nested_census.py`) | `out/train117-summary.json` | `out/nested-census-train117.json` (2 min 30 s) | **0 differing fields** (every scalar and every per-sample record) |
| `schur_deep.py` on x1:0 (lf/psi x dec_freq/dec_init_out/inc_freq) | `out/bcsc-x1-deep.json` rows id 0 | `out/schur-deep-x1-0.json` | identical (out, other, splits, max_live 51,198, nonmono 0, final 5,253, sum_out/q lengths) |
| two-level LB (12 blocks) | 5.0342 r | `out/two-level-cells-12.txt`: 5.034223682749414 | identical (then corrected, s4.3) |
| E1 counts, v2 dec bench, blocks 0 37 73 90 | Ir 664.29, Bcm 1.8117, L2rm 2.1446, L3rm 0.7617 a run | `out/cg-v2dec.{262144,2097152}.json`: 664.06, 1.8132, 2.1381, 0.7551 | within 0.04% Ir, 0.1% Bcm, 0.3% L2, 0.9% L3 (2 MiB ASLR noise, as W2 s9) |
| non-JSON controls (records, random, text) | README s3 rows | not re-run | those corpora are not in the campaign captures (`out/bcsc-controls.txt`) |

### 4.2 Every checkpoint witness against W2's guards

W2's production path is the fk2 constructor plus the ck consumer (spi--check s6.4). A refusal falls back to Open.
The toy blocks have V < 256, so W2's V >= 256 gate refuses them before the specific guard is reached. The specific
guard is therefore named together with the W2 case that exercises it at scale.

| witness | phenomenon | W2 guard that covers it | W2 evidence at scale |
|---|---|---|---|
| absent_sep `banana` | no separator, V = 1, one word = whole text | V >= 256 gate (MAXD if the word > 64 KiB) | cases 6, 18: refuse V < 256; case 5: refuse MAXD |
| all_sep_raw_periodic `,,,,,,` | periodic, comma run >= 4 | G1* (comma run >= 4); chase | case 4 (`,` x 5000): refuse G1* |
| all_sep_rle1 `,,,,\x02`, class {',', 2} | two-byte class | outside W2's scope (c = ','); for ',' G1* refuses the quartet | case 15 (8 commas): refuse G1* |
| all_a_raw_periodic, all_a_rle1 | V = 1, psi = identity or periodic | V >= 256 | case 3: refuse V < 256 |
| one_nonsep / one_sep (n = 1) | minimum block | V >= 256 (admission allows n >= 1) | cases 13, 14 |
| binary (bytes 0, 128, 255) | full alphabet | by construction (no byte assumptions) | case 20 (uniform random bytes): exact |
| rle1_cross_sep `,,,,X,a` | RLE1 quartet of commas crossing word boundaries | **G1*** (spi-consumer s3.1 law: only comma runs >= 4 carry RLE1 state across words) | case 15: refuse G1*; case 16 (quartets and count bytes inside words): exact |
| wrap_prefix `ab,a` | the word ending at p is a strict prefix of another word | by construction (cells split at p's image; exact 233/233 x1 + 119/119 distinct) | every corpus block has one p-word |
| multi_no_sep_stray | a psi cycle disjoint from X (rawSum < n) | **psi-cover sum w x rawlen == n** | cases 8, 9, 19 (corrupt L): refuse psi-cover |
| multi_with_sep_stray | two cycles, both meeting X (sum == n) | **chase single-cycle (taken == V)** | case 1 (periodic, 1000 cycles): refuse chase. The sibling reader `lean-bounds.md` s3.3 also ran nine non-periodic two-cycle columns through the production chase: all refused (not re-run here) |
| empty / oob | n = 0, p >= n | admission (n in 1..=900,000, p < n) | case 12 (p = n): refuse admission; proved load-bearing |

**No W2 exactness defect.** Every phenomenon the checkpoint constructs maps onto a W2 guard that W2 has already
exercised at scale.

### 4.3 Two-level parse: the corrected count (recomputation on our captures)

`cmd/two_level_cells.py` counts the level-2 forward cells:
- coordinates are X1-ranks;
- Psi_{S1} is given as label pieces;
- start intervals are maximal runs of consecutive X1-ranks that are in X2;
- cells split at piece boundaries and at p's image, and terminate when the image is in X2.

Checks: every X1 point is visited exactly once (sum of widths == V1), terminated cells cover V2 exactly, and with
S1 = all bytes the walk reproduces the one-level E_fwd exactly (block 0: 93,348 = 93,348,
`out/two-level-selfcheck.txt`). Results on the checkpoint's own 12 blocks (`out/two-level-cells-12.txt`; the 4-block
run `out/two-level-cells.txt` was re-run identical):

| quantity (12 TRAIN blocks, r 819,491) | /r |
|---|---:|
| E_fwd(S1 = `,:"{}[]`) | 1.4527 |
| P1 label pieces of Psi_{S1} | 0.1287 |
| level-2 cells E2 | 0.3385 |
| **two-level total** | **1.7912** |
| one-level E_fwd(',') | 1.8487 |
| checkpoint "LB" E_fwd(S1) + V1 (V1 = 3.5815 r) | 5.0342 |

### 4.4 New cost and safety witnesses against BCSC (not W2 defects)

| witness | input | BCSC outcome | W2 outcome |
|---|---|---|---|
| no guard in v2 | W2 synthetic cases 1-4, 7-9, 19 (periodic, one-byte, random L, corrupt L) | v1: refuses (`multi_cycle`, `raw_n_mismatch`). **v2: `ok=true exact_t=false`; bench path `bad=0`** (it returns a wrong first-return map with no refusal) | B1 + consumer refuse (chase, V gate, G1*, psi-cover) |
| case 36 (W2's Open-admissible valid block, filler runs of 40-400 bytes) | n 900,000, r/n 0.122 | exact; out **7.43 r**, self 6.64 r, 224,821 self-loop rounds (`out/bcsc-synth.txt`, `out/schur-deep-synth.txt`) | refuse CAP |
| raw-run tail (decodable, not encoder output) `adv_bcsc.py` | random 1-4-letter words over `abx` + 'x' x k | v2 dec Ir a run **350,603 -> 700,794** for r 59,367 -> 118,679 (exponent 2.00) (`out/adv-ir.txt`) | refuse (adv 2-5), exact (adv 1) |
| **RLE1-valid tail (encoder-producible)** `adv_rle1.py` | words over {a, b, 0xFB} with no 4-runs + `('xxxx' + chr(251)) x m` = RLE1 output of a 255·m-byte run | exact (`out/advr-run.txt`). **dec schedule: Ir a run 34,166 -> 67,634** for r 65,949 -> 131,612 (exponent 1.99); inc schedule linear (615 a run) (`out/advr-ir.txt`). n = 400 K costs 8.90 G Ir = 456 ms issue for one block, against ~2.2 ms for a TRAIN block | refuse (MAXD class: a 100-200 KB comma-free word) -> fallback (`out/advr-w2-fk2.txt`) |

Mechanism of the blow-up: in `v2.rs` each self-loop iteration restarts the outgoing-piece scan at `j = 0`, so its
cost is O(outgoing pieces of the bucket). A psi chain of length m inside one bucket therefore costs
O(m x out-degree). The only cap is `iters > width + 1` (termination, not work). Two conditions make the bucket
receive the chain under `dec` order:
- the count byte 251 occurs in many contexts;
- eliminating 'x' first composes the tail into a chain inside bucket 0xFB.

A production BCSC would need a work cap with fallback. It would not matter unless BCSC were viable.

## 5. Primitive costs (task 4)

### 5.1 What the checkpoint measures or uses

Conversion used by the checkpoint, reverse-engineered and confirmed on all seven rows (`out/price-bcsc.txt` s1):
- issue = Ir/4 x 0.205;
- mispredict x 3.65;
- (L2-miss - L3-miss) reads x 4.45 (lo 1.33);
- L3-miss reads x 15.0 (hi 87.8, lo 0);
- D1-miss/L2-hit loads 0 and writes 0;
- runs at x1 = 50.6624 x 306,914 = 15.549 M.

| primitive | value | unit | evidence | method | complete or fragment | note |
|---|---:|---|---|---|---|---|
| BCSC-v1 psi dec | 1,273.4 Ir, 7.091 misp, 3.264 L2rm, 0.860 L3rm a run -> **1,784.1** [1,466.9, 2,757.4] | ms x1 | E1 counts (Cachegrind, i9 geometry), checkpoint conversion | 4 TRAIN blocks 0 37 73 90; ROI = exclusive symbol `bcsc_construct` | near-complete: pieces + flattened words + 64-bit FNV hash count + raw_n and cycle guards; no exact dictionary (hash count, collisions unchecked), no consumer layout | slowest schedule-independent row |
| BCSC-v1 psi inc | 1,311.0 Ir -> **1,825.5** | ms x1 | E1 | same | near-complete | |
| BCSC-v1 psi inc noflat | 1,145.0 Ir -> **1,430.3** | ms x1 | E1 | same | fragment (no words, no guards) | flatten increment = 166.0 Ir, 3.40 misp a run = **395.2 ms** |
| BCSC-v1 lf dec | 1,290.0 Ir -> **1,793.2** | ms x1 | E1 | same | near-complete | |
| **BCSC-v2 dec** (headline) | 664.29 Ir, 1.8117 misp, 2.1446 L2rm, 0.7617 L3rm -> **905.5** [660.8, 1,767.7] | ms x1 | E1 | ROI = exclusive symbol `bcsc_v2` (callees excluded) | **fragment**: pieces + rope pairs only; no word bytes, no dictionary, no X-rank conversion, no raw_n or cycle guard (only in `check` mode) | 38.6 ns an output |
| BCSC-v2 inc / inc norope | 675.0 / 653.4 Ir -> 917.2 / 893.9 | ms x1 | E1 | same | fragment (norope: no word identity at all) | |
| floor: init | 22 Ir a run -> 17.5 | ms x1 | analytic | W2's merge3 22-Ir floor, assumed for a 256-way scatter | fragment | BCSC init not measured separately |
| floor: sort | 1.113 r at 2.0 ns -> 34.6 | ms x1 | analytic | the volume is block 0's lf out-lists only; the price is below MODEL radix 2.85-4.1 | under-counted | own algorithm sorts 2.41 r (s5.4) |
| floor: merge + emit | 1.509 r x 20 Ir -> 24.1 | ms x1 | analytic | assumed 0 misses, 0 mispredicts | fragment | measured is 440 Ir an output (664 Ir/r over 1.509) |
| floor: flatten + dedup | 6.0-15.0 | ms x1 | analytic | assumed | contradicted | own v1 increment 395.2 (above); MODEL hash intern 65-75 ns gives 56.1-64.7 per distinct word |
| WS | ~3.2 MiB (in_q 24 B + out_q 16 B + rope 8 B) | per block | estimate | struct sizes | - | 40 B a live piece x max_live 1.0003 r + 12 B a run of input = 3.39 MB = 3.2 MiB a TRAIN-mean block; > 1.12 MiB s4 limit and > B1's 1,591 KiB |
| W2 figures quoted | K-ii 777.3, K-iii 552.8, B1 383.7, K-floor 181.7, dfs2 floor 85.7 | ms x1 | E1 (W2) | W2 records | complete (B1, K-iii) / floors | B1 and the floor are pre-freeze (frozen 386.54; 80.4) |
| budgets | 77.05 [65.53, 98.57] (1.0x), 53.83 checked, 89.09 (s1 cost map) | ms x1 | arithmetic | - | - | [65.53, 98.57] is W1's fixed-term interval [41.10, 74.14] shifted by +24.43, not a W2 interval; 89.09 uses the s1 basis, which is not admissible (MODEL corrections: rule 4 stays the frozen central) |

No wall time appears anywhere in the checkpoint, so no figure needed an E2/E3 label. Its L3-miss price of 15.0 ns
central is not in MODEL s2. MODEL gives random L3 gather 4.45 and a DRAM dependent hop 87.8; W2 charges 27.9
(87.8 / 3.15) for independent loads. Its zero prices for L1-miss/L2-hit loads (MODEL 1.33) and for LL write misses
(W2 0.61 a line) are both optimistic.

### 5.2 Re-derivation of one E1 conversion (v2 dec, from the checkpoint's per-run counts)

```
issue = 664.29 / 4 x 0.205 ns x 15.549 M runs            = 529.4 ms
misp  = 1.8117 x 3.65 x 15.549                           = 102.8
L2    = (2.1446 - 0.7617) x 4.45 x 15.549                =  95.7
L3    = 0.7617 x 15.0 x 15.549                           = 177.6
total                                                    = 905.5 ms x1   (checkpoint 905.52; lo 660.8, hi 1,767.7 reproduced)
```

The same seven rows recomputed from the checkpoint JSON agree to 0.1 ms (`out/price-bcsc.txt` s1). My own
measurement, the same four blocks and geometry with ROI = symbol `bcsc_v2`, priced with W2's spi--check s2 formula:

| ROI | Ir/r | Bcm/r | D1mr/r | L2rm/r | L3rm/r | L3wm/r | checkpoint formula | W2 formula | ns a run | ns an output |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| exclusive (Cachegrind) | 664.06 | 1.8132 | 5.2593 | 2.1381 | 0.7551 | 1.1838 | 903.9 | **1,130.6** | 72.71 | 48.19 |
| inclusive of callees (Callgrind: alloc, memcpy, realloc, free) | 776.97 | 2.0028 | 6.6105 | 3.0360 | 1.2443 | 1.9097 | 1,147.0 | **1,488.0** | 95.70 | 63.42 |

### 5.3 Full-constructor ledger (`out/bcsc-full-ledger.txt`)

Removed is 110.42, the consumer 23.57 and the margin 1.3 on added work. Admission needs a constructor <= 53.83 ms x1
checked (77.05 at 1.0x).

| constructor (x1 ms, central) | ctor | net 1.0x | net checked |
|---|---:|---:|---:|
| checkpoint headline: v2 dec, exclusive, checkpoint formula | 905.5 | -818.7 | -1,097.4 |
| reproduced v2 dec, exclusive, W2 formula | 1,130.6 | -1,043.8 | -1,390.0 |
| reproduced v2 dec, inclusive of callees, W2 formula | 1,488.0 | -1,401.2 | -1,854.7 |
| + word flattening, hash word count, raw_n + cycle guards (the checkpoint's own measured v1 increment) | 1,883.3 | -1,796.4 | -2,368.5 |
| + exact dictionary at MODEL hash intern 65 ns, once per distinct word (0.863 M; the cheapest case of that route) | **1,939.4** | -1,852.5 | **-2,441.4** |

- **Dictionary alone** at MODEL's 65-75 ns: 56.1-64.7 ms per distinct word, or 100.9-116.5 ms at one lookup per
  final piece (1.553 M x1). Either alone exceeds the 53.83 line. W2's B1 does not pay this: its forward trie walk
  yields deduplicated words (W2 charges dictionary copies 0.92 ms). BCSC's ropes do not, because equal words arise
  from different compositions.
- **Traffic** (W2 s7 convention: reads + 2 x writes at LL 2 MiB, one process, lower bound):
  - v2 exclusive: >= 3,108 MB x1 = **+14.5 B/B**;
  - v2 inclusive: 5,039 MB = +23.5 B/B;
  - B1 for comparison: +2.37 B/B;
  - needed: 3.39 B/B in total.

  The WS of ~3.2 MiB is above the s4 limit, so no cliff credit is available.
- **Per-output budget** after a 22-Ir init floor: **1.548 ns** checked (2.538 at 1.0x), against 48.19 measured
  (exclusive) or 63.42 (inclusive). The analogue of W2's walk budget is 1.02 ns an event.

### 5.4 The BCSC floor, corrected on its own idealised terms

The checkpoint's own `bcsc-x1-deep.json` (blocks 0, 37, 90) shows that the elimination sorts both the out-lists
(once per bucket) and the incoming queue (once per self-loop iteration). Total sorted items: **2.4104 r** for psi dec
(2.4312 lf), not 1.113 (`out/bcsc-sort-volume.txt`).

| floor term | checkpoint | corrected |
|---|---:|---:|
| init (22 Ir a run) | 17.51 | 17.51 |
| sort | 1.113 r x 2.0 ns = 34.64 | 2.4104 r x 2.0 ns = 75.0 (MODEL 2.85 ns: 106.8) |
| merge (20 Ir an output, 0 misses) | 24.05 | 24.05 |
| dictionary | 6.0-15.0 | 56.1 (MODEL hash intern, per distinct word) |
| **total** | **82.2-91.2** | **172.6** (204.5 at MODEL radix); **97.7 with sorting free** |

The corrected idealised floor exceeds 77.05 even with sorting free. The sort volume is the checkpoint's algorithm,
not a proven minimum: the initial out-lists arrive partly dom-ordered.

## 6. Ledger map (task 5)

| quantity | checkpoint | W2 | agree | note / resolution |
|---|---|---|---|---|
| r, TRAIN 117 | 7,632,909 | 7,632,909 | agree | |
| V (comma rows + p) | 3,551,230 (V/n 0.03373) | 30,352.4 a block = 3,551,231 | agree | +-1 (p counting) |
| forward events | E_fwd 1.838247 r (14,031,173) | 14,031,293 = 1.838263 r | agree | 120 events in 14 M (p-cell convention) |
| D | 3,619.03 a block | 3,619.0 (423,427) | agree | block 0: 2,895 both |
| Lambda | 153.05 KiB a block | 153.05 (18,336,766 B) | agree | block 0: 120,673 both |
| pieces | P_label 762,352 | census 762,356 (6,515.9 a block); BCSC final 762,356 | agree | 4 wrap pieces |
| pieces (raw) | - | 774,363 (6,618.5 a block, 1.577 M x1; dfs2 walk-order raw pieces) | not comparable | condition (2)'s 34 ns uses raw pieces (label pieces: 1.553 M x1, 34.7 ns) |
| P_unlab | 681,671 (label-split overhead 10.58%) | - | no counterpart | |
| prefix nodes | N_pref 1.7422 r (prefix classes per maximal run of consecutive X rows) | trie nodes 9,429,522 = 1.2354 r (spi-cell-kernel) | **different definitions** | Recomputed here: distinct prefixes of the dictionary on blocks 0 10 37 73 = **1.2304 r** (`out/trie-nodes.txt`), matching W2's definition. The checkpoint's count splits a prefix class wherever non-X rows separate X runs (1.42x more) |
| compacted trie | patricia_ub 2D - 1 = 0.1109 r | RSF N2 branchings <= B_LR 0.219 r (measured 0.086-0.126) | consistent | |
| single-run shares | fwd 0.9075, bwd 0.9296 | W1 I4 0.9075 / 0.9296 | agree | |
| non-jumped forward events | 0.49999 r | W1 I4 0.601 r | **definition** | Resolved exactly: checkpoint (3,816,358 non-final stop cells) + W2's final cells (774,250) = 4,590,608 = 0.6014 r |
| backward cells | E_bwd 3.500 r (cited) | RSF E_bwd 3.500 | agree | |
| V/m | - | 0.2723 | not comparable | the checkpoint never uses m (Open visits) |
| consumer, removed, budgets | 23.57, 110.42, 77.05, 53.83 | same | agree | its interval [65.53, 98.57] and the 89.09 s1 figure are not W2 figures (s5.1) |
| B1 constructor | 383.7 [217.6, 540.5]; net -296.9 | **386.54** [218.82, 548.01]; 1.0x -299.69, checked -422.72 | conflict (minor) | the checkpoint quotes a pre-freeze figure; W2 frozen governs |
| dfs2 zero-misp floor | 85.7 | inventor 85.7 (4 blocks); checker 80.4 (24 blocks) | partial | W2's checked figure is 80.4 |
| ns a unit | BCSC 38.6 ns an output (checkpoint formula) | dfs2 11.07 ns an event | not comparable (units) | BCSC at W2's formula: 48.19 (excl) / 63.42 (incl) ns an output; budget 1.548 vs W2's 1.02 an event |
| BCSC cross-bucket outputs | other 1.2489 r = 19.42 M x1 | RSF-2 composition: 19.36 M exact induction events | not comparable | Same magnitude, different source IET (the run IET vs Open's Psi_R'). Both are induced first-return maps (s7) |
| WS | ~3.2 MiB | B1 1,591 KiB; Open ~1,464 | BCSC worse | no s4 credit for either |
| traffic | not measured | B1 >= +2.37 B/B | BCSC worse | BCSC >= +14.5 B/B (s5.3) |
| sort volume | 1.113 r (floor) | - | internal conflict | own algorithm: 2.41 r (s5.4) |
| two-level events | >= 5.034 r | - | corrected | 1.791 r (s4.3) |

## 7. Implications (task 6)

### (a) What this checkpoint invalidates or narrows in W2

- **Nothing in W2 is invalidated.** The checkpoint proves no fact that contradicts a W2 verdict or reopen condition.
- **Condition (1)** (forward constructor at <= ~20 Ir an event, ~0 mispredicts, L1-resident state) is unaffected,
  because BCSC is not a forward walk. The checkpoint adds a sibling bound. Elimination constructors do >= 1.509 r
  outputs on x1 TRAIN, against W2's 1.838 r forward events. So the 18% event reduction was bought with:
  - 2.41 r sorted items;
  - a 256-way scatter;
  - a ~3.2 MiB working set.

  Their budget is <= 1.548 ns an output all-in (2.538 at 1.0x), against 48.19-63.42 measured. "Fewer events" alone is
  not a route.
- **Condition (2)** (<= ~62 ns a distinct word or <= ~34 ns a piece, all-in) is **narrowed, not closed**.
  `absent_sep_singleton` and the worst-case prose do not touch an E1-on-TRAIN condition: adversarial blocks fall back
  to Open. The checkpoint does make two real points:
  - An exact constructor must read the r input runs. Charging that scan at the 22-Ir floor (17.51 ms), the rest of
    the constructor gets <= **42.1 ns a distinct word**, or <= **23.0 ns a raw piece** (23.4 a label piece).
  - A constructor that does not get deduplicated words for free pays for the dictionary: >= 56.1 ms x1 at MODEL's
    hash-intern price, alone above 53.83.
- **Condition (3)** (events <= ~0.13 r) is **corroborated as unattainable for elimination constructors**. BCSC
  outputs are >= 0.92 r on every block measured:
  - x1 TRAIN 1.509 r;
  - W2 synthetic cases 20 / 31 / 32 / 34: 1.000 / 1.001 / 0.962 / 0.924 r;
  - checkpoint records / random: 0.999 / 1.004 r.

  This agrees with RSF N1 (E_fwd >= r) and with the sibling reader's conclusion. It is not a proof; the elementary
  argument that each non-final initial piece must be composed at least once is not formalised.
- **SPI composition row** (Psi_X induced from Psi_R'). BCSC is the same induced first-return construction with the
  run IET, which costs nothing to obtain, as its source. Its budget is therefore the whole 53.83 line (1.55 ns an
  output), not the 0.94 ns of that row. It still misses by more than 30x.
- **Two-level parses.** The closure holds, but on the corrected count (1.79 r; level 1 alone is 250 ms x1), not on
  "2.7x worse".

### (b) Is a mechanism still open, and is it genuinely different?

The checkpoint's "last surviving reopen condition" is a **budget**, not a mechanism: emit the exact word IET in
<= 67.5 Ir a run checked, all-in, within 1.12 MiB. Charging the dictionary makes it tighter: at most
(53.83 - 56.1 for a hashed dictionary) leaves nothing, so the words must come deduplicated by construction, as in a
trie walk.

BCSC is **not genuinely different from the interval dictionary**. It computes the same Psi_X word IET (the
separator first-return map) by a different elimination order, Schur complement / Rauzy-type induction on the run
IET. The Lean law it rests on (`elimChain_isFirstReturn`) is exactly the first-return composition law. Under the
owner's instruction it gets no further wave. **No open mechanism remains in this checkpoint.**

### (c) Over-claims

1. "No exact SPI constructor can have worst-case complexity O(D + P) independent of r" and "closing W2 reopen
   condition 2". The Lean theorem is a one-line `simp` about X = {p}. The impossibility is an informal
   input-dependence and output-size argument, the bound is worst-case only, and W2's condition is economic on TRAIN
   with fallback. Broader than its model.
2. "raw_n == n and trace_cycle == V necessary and sufficient to reject every multi-cycle invalid column":
   - only sufficiency (no early return) is proved;
   - necessity is shown by two toy columns;
   - periodic multi-cycle columns are valid blocks and must fall back, not be rejected.
3. "Strictly monotone shrinkage ... follows from the common-refinement bound": empirical, and no theorem connects
   them. Work does not shrink: 7.43 r on case 36, and quadratic Ir on an RLE1-valid block.
4. "BCSC-floor 82.2-91.2 ms" presented as an irreducible floor. Its terms are assumed, and two are under-counted
   against its own data.
5. "Zero unsafe" presented beside "malformed" claims. v2 is memory-safe but has no malformed-input guard on its
   priced path, and it has an unbounded-work path on encoder-producible input.
6. The two-level "REFUTED: 2.7x worse": wrong count (s4.3).
7. The headline STOP figures are fragment prices (s5.1). This understates the STOP rather than overstating it.
8. There is **no claim of a universal inverse-BWT impossibility**. All claims are scoped to SPI constructors, c = ','
   and x1 TRAIN. Item 1 is the only bound stated more broadly than its model supports.

### (d) Corrections W2's records need (proposed, not applied)

1. **CLOSURES, W2 SPI rows.** Add a row: "SPI by bucket elimination (byte-class Schur complement, Rauzy-type
   induction of the run IET onto X_c)". Contents:
   - outputs 1.509 r (TRAIN 117/117 exact, reproduced; lf 1.542 r; inc 1.542 r);
   - E1 v2 fragment 1,130.6 ms (W2 formula, exclusive) / 1,488.0 (inclusive);
   - full constructor >= 1,939 ms x1, checked net <= -2,441;
   - budget <= 1.548 ns an output all-in;
   - WS ~3.2 MiB, traffic >= +14.5 B/B;
   - quadratic under its `dec` schedule on RLE1-valid input;
   - status: checked by a reader;
   - reopen: none in-family. It is a variant of the induced first-return dictionary.
2. **Condition (2) wording.** Charge the input scan and the dictionary: "<= ~42 ns a distinct word or <= ~23 ns a
   piece beyond a 17.5 ms r-scan, with deduplicated words produced by construction; a hashed dictionary alone is
   56.1-64.7 ms at MODEL s2".
3. **Piece-count definition.** State that condition (2)'s 1.577 M are dfs2 raw walk-order pieces (774,363 TRAIN).
   The census and label pieces are 762,356 (1.553 M x1). The difference is immaterial (34.1 vs 34.7 ns).
4. **Check list for future constructor checks.** CLOSURES' "Checks must include comma-dense valid text (cases 30-36)"
   should add encoder-producible separator-free RLE1 count-byte chains (`cmd/adv_rle1.py`; they trigger
   elimination-order blow-ups). It should also require that malformed checks run on the priced (bench) path, not only
   on a check mode.
5. **No change to any W2 number or verdict.** The frozen 386.54 / 393.16, -422.72 / -431.33 and 53.83 stand.

**Destination feasibility (for the ranker).** This checkpoint does not change the SPI destination picture. Even with a
free constructor, SPI(',') leaves 84.5 ms of lane (destination-ledger s0 item 3) and fits no destination corner.
The family could at most have been an incremental gain, and only with a constructor <= 53.83 ms x1. The best
complete constructor anyone has measured is W2's B1 at 386.54. BCSC is >= 1,130.6 as a fragment and >= 1,939 complete.

## 8. Counterevidence and caveats

- My E1 uses the checkpoint's four blocks, which W2 showed are above the TRAIN mean in r and L3 miss rate. BCSC was
  not re-measured on W2's 24-block sample. It exceeds the bar by 17-36x, so the bias cannot change a verdict.
- W2's formula prices all of BCSC's L3 misses as independent loads (27.9 ns). BCSC's misses are mostly
  scatter/queue traffic with available MLP, so 27.9 rather than 87.8 is the fair choice. The checkpoint's 15.0 is
  lower.
- The inclusive (Callgrind) figure includes allocator growth that a production kernel would pool. The exclusive
  figure omits it. Both are far above the bar.
- The v1 flatten increment was measured on psi inc only; the checkpoint has no dec noflat row.
- The RLE1-valid blow-up is shown for the `dec` schedule. The `inc` schedule is linear on this block. A block built to
  target `inc` (bucket widths are input-controlled) was not tried.
- The 2.41 r sort volume belongs to the checkpoint's implementation, not to any proven minimum.
- The non-JSON control rows (records, random, text) were not reproduced.
- The two-level E2 uses my level-2 definition. It is self-checked against the one-level count with S1 = all bytes,
  and is not the checkpoint's.
- The interrupted first pass of this reading produced several outputs; their command lines are reconstructed in
  `cmd/COMMANDS.sh` from recorded headers. The key ones were re-run in this pass and are identical:
  - the Lean compile;
  - BCSC 117/117 from a fresh build;
  - the two-level 4-block run.

## 9. Open questions

1. A proved lower bound on elimination outputs (for example, outputs >= initial pieces - final pieces - comma runs)
   would close condition (3) formally for this family. Research value only: it would not change a verdict.
2. A refinement proof connecting `eliminateBucket` / `spiSchur` to `ElimChain` would turn BCSC's correctness from
   tested into proved. Research value only.
3. Canonical composition ids (hash-consing ropes, so that each word's composition tree is fixed by the elimination
   order) could deduplicate at composition time. That still needs one lookup per output (1.509 r = 23.5 M x1). It is
   an interval-dictionary variant, so no wave is proposed.

## 10. Commands and files

All commands are in `waves/W2/ag-reconcile/algebraic-reductions/cmd/COMMANDS.sh`.

| file | content |
|---|---|
| `src/` | byte-identical copies of the checkpoint's `lean/`, `bcsc-kernel/`, `scripts/`, `out/` (as `out-checkpoint/`) |
| `cmd/ckpt/*.py` | unmodified copies of the checkpoint's scripts (+ `nested_census_ids.py` with a TRAIN `--ids` option) |
| `cmd/SPI_axioms.lean`, `cmd/lean-fuzz/SPIFuzz.lean` | copies of SPI.lean plus extra `#print axioms` / an exhaustive fuzz section |
| `cmd/two_level_cells.py`, `cmd/two_level_selfcheck.py` | level-2 piece-cell count and its self-check |
| `cmd/adv_bcsc.py`, `cmd/adv_rle1.py` | raw-run and RLE1-valid adversarial block generators (exact BWT, T == text asserted) |
| `cmd/price_bcsc.py`, `cmd/bcsc_full_ledger.py`, `cmd/cg_parse.py`, `cmd/trie_nodes.py` | conversion re-derivation, full-constructor ledger, Cachegrind parser, dictionary-trie count |
| `out/lean-*.txt` | compile, re-run, all-axioms, grep, fuzz |
| `out/bcsc-*.txt` | 117/117 (and re-run), 5-block, synthetic set, controls (absent), sort volume, full ledger |
| `out/cg-*.json`, `out/v2dec.*.log`, `out/callgrind-v2dec-inclusive.txt`, `out/price-bcsc.txt` | E1 (Cachegrind i9 geometry, Callgrind inclusive) and pricing |
| `out/nested-census-*.json`, `out/schur-deep-*`, `out/two-level-*`, `out/trie-nodes.txt` | census reproductions and recomputations |
| `out/adv-*.txt`, `out/advr-*.txt` | adversarial generation, BCSC runs, Ir counts, W2 fk2 refusals |

Raw Cachegrind/Callgrind outputs, the adversarial blocks and the Rust target directories are in
`/tmp/claude-0/s/999598212557/scratchpad/agr-alg/` (regenerable).
