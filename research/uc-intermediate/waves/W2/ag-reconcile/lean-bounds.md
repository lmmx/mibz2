# W2 reconcile: independent reading of `research/spi-foundations-lean-bounds` (84a2b8b8)

Reader and verifier of one preserved separator-parse (SPI) checkpoint against the W2 ledger. The checkpoint's prose is
treated as claims; every number below is either re-run here or marked as not re-run. No HELD block was read. No
commit, push, CI or hardware run. Nothing under the extracted checkpoint directory or any branch was modified.

## 0. Result

- **No W2 verdict changes.** The checkpoint's E0 counts reproduce exactly. They agree with W2: V/m, D, Lambda,
  pieces, prefix-trie nodes 1.235 r, suffix trie 2.038 r and B_LR 0.219 r. Its E1 Cachegrind counts reproduce
  exactly, with identical Ir, misses and mispredicts on the same 24 TRAIN blocks.
- **Lean.** The file compiles under Lean 4.37.1 with exit 0, no warnings, no `sorry` and only the standard axioms. Four
  results are substantive:
  - the tour equivalence for any finite permutation;
  - single-cycle coverage;
  - prefix-freeness of separator-terminated return words;
  - LF monotonicity.

  The five "lower bounds" are counting identities about interval partitions, not costs. The claimed "Omega(r) read
  bound" (`run_byte_mutation_distinct`) proves only that `L.set j b != L`.
- **STOP verdicts.** The checkpoint closes SPI with "every exact SPI constructor from (runs, p) ... exhausts the
  checked 53.83 (and 77.05) ms x1 budget before word/piece assembly". That is broader than its evidence:
  - Its E1 floors are fragments that build per-run LF starts and an F-order copy. They are priced with random-gather
    prices on sequential streams.
  - At its own prices the headline pair (lfst + packed scatter) is 51.1 ms, which is below both budgets. At W2's
    stream convention it is 26.0 ms.
  - Its closure is correct for the checked bar only because W2's measured complete bodies (merge3 63.8 ms; dfs2 316
    ms) already close it. The checkpoint corroborates the merge side with an independent implementation at the same
    issue cost (3.55 vs W2's 3.54 ns a run).
- **Witnesses.** Every adversarial witness of the checkpoint, and every Lean witness, is covered by a W2 guard. I ran
  them through W2's own checked constructor (fk2) and checked consumer (ck), with scaled versions so that the guards
  behind the consumer's V >= 256 gate are exercised. **No W2 exactness defect was found.**
- **New W2 harness finding.** W2's malformed driver labels a non-periodic two-cycle column "MISMATCH". The stop is a
  harness-only oracle assertion (`fin == final_n`, where final_n is computed from T), not a production failure. With
  the oracle removed, the production chase guard refuses all nine two-cycle witnesses (s3.3).
- **Reopen conditions.**
  - W2 condition (3), "events <= ~0.13 r", cannot be met as written. W2's own RSF N1 (E_fwd >= r for every X)
    contradicts it, as does the checkpoint's formal refinement bound for refining constructors. It collapses into (1):
    <= 1.87 ns an event at the r-event floor.
  - Conditions (1) and (2) are narrowed, not invalidated (s6).
- **No new open mechanism.** The checkpoint's reopen clause 2 ("front-emitted separator-anchored records") is W2's
  front_emit + merge3 premise. Its stated per-event price (<= 1.02 ns) is W2 condition (1). It is not a genuinely
  different mechanism.

## 1. Pins and inputs

| item | value |
|---|---|
| ref | `origin/research/spi-foundations-lean-bounds` = `84a2b8b826f9c692c13b65bcae4eca8cea1b505f` (commit 2026-12-26 21:58Z) |
| research dir | `research/explorations/spi-foundations/` (21 files; each extracted file's sha256 equals `git show` of the ref) |
| Lean file | `lean/SpiFoundations.lean` sha256 `46802743...e517`, 1,124 lines, 49 theorems (13 `#print axioms`) |
| captures | UC_DATA `/tmp/claude-0/s/999598212557/scratchpad/uc/data` (TRAIN x1 ord < 117, DEV distinct ord % 50 == 0) |
| W2 binaries used | `waves/W2/spi--check/{fk2,ck}/target/.../spi-check-{fk2,ck}` (read-only use; not rebuilt) |
| this reader's dir | `waves/W2/ag-reconcile/lean-bounds/` (`lean/`, `scripts/` copies, `floor-probe/` copy, `cmd/`, `out/`) |

The branch's blog, frontier and workstation files are master commits and were ignored.

## 2. Verdicts stated by the checkpoint (task 1)

| # | verdict (checkpoint words) | binding term | scope | my assessment |
|---|---|---|---|---|
| V0 | "Closed (refutation + proof-and-price synthesis; no native prototype warranted)" | "information-theoretic, partition-refinement, and E1 primitive floors that exhaust the checked 53.83 ms x1 budget (and 77.05 1.0x) before word/piece assembly" | c in {',', ':', ',:', ',['}; x1 TRAIN 117, distinct DEV 60; frozen MODEL; constructors from (runs, p) | **Conclusion supported, stated reason not.** SPI is closed at the bar, by W2's measured complete bodies. The checkpoint's own floors do not exhaust either budget: 51.1 < 53.83 < 77.05 at its prices, 26.0 at W2's stream prices. "Information-theoretic" rests on a trivial lemma (s4, T16). Also "every exact constructor" is unproved: the floors apply to constructors that start from L-order runs and build an r-sized F-order/LF table in separate passes |
| V1 | W1 plain SPI: STOP (W1) | 28.58 M cells at <= 1.88 / 2.70 ns | ',' x1 | imported from W1 (194.56, net -98.94): agree |
| V2 | W2 K-iii: STOP | 552.8, checked net -638.8 | ',' | imported from spi--check: agree |
| V3 | W2 K-floor: STOP | 181.7 (net -86.1) | ',' | imported from spi-cell-kernel s0 (against W1's 85.8 budget): agree |
| V4 | W2 forest merge3 + dfs2: STOP | 386.5, checked net -422.7, +6.6 guard | ',' | imported from spi--check: agree |
| V5 | W2 retained-set frontier: STOP | ',[' 27.3 M cells, 1.87 all-in, net -28.2 | 37 families | imported (RSF-1 -28.15; ranker "now a stop"): agree |
| V6 | minimal DAFSA (prefix + suffix): **STOP (bound)** | 14.52 M edges x1, budget <= 3.71 / 5.31 ns an edge; "even at 3.85 K-floor: 55.9 + u64 scatter 32.0 = 87.9+" | ',' x1 | **Not a measured stop.** 3.85 ns is W2's idealised cell floor applied to DAFSA edges without a kernel. The DAFSA is an oracle structure built from the words, so it presupposes the dictionary. A budget, not a cost. Plausible, not shown |
| V7 | unique-interior bytes (oracle split): **STOP (bound)** | 12.17 M bytes, <= 4.42 / 6.33 ns a byte | ',' x1 | **Budget only** ("oracle lower bound only"). The count is a lower bound on bytes not covered by a lexicographic neighbour's prefix or suffix. It is not a bound on work: LZ-type sharing inside the dictionary is not excluded |
| V8 | optimal mixed cover P_L U P_F: **STOP (bound)** | 12.40 M intervals, <= 4.34 / 6.21 ns | ',' x1 | **Budget only.** Exact E0 count (greedy farthest-reach cover is optimal), but nothing shows that a constructor must touch each interval |
| V9 | two-pass lfst + packed u64 scatter: **STOP (E1 floor)** | "51.1 ms before ANY target lookup / trie / dict" (95% of 53.83) | ',' x1, 24 TRAIN blocks | **Counts reproduced; the pricing and the necessity are not supported.** It is a fragment of two partly redundant passes: the forward walk needs F-order pieces or LF starts, not both. lfst omits its own required histogram pass (8.01 Ir a run). Streaming LL misses are priced at the L3 random-gather 4.45; W2 prices streams at 0.61 a line. W2-convention total 26.0 ms; issue + mispredict 22.1 ms |
| V10 | 2-pointer seq_psi_row (no target id): **STOP (E1 floor)** | 55.2 ms issue + mispredict, 81.4 all-in | same | **Reproduced.** The issue + mispredict part (55.2 > 53.83) is the least disputable E1 term. It matches W2 merge3's 3.54 ns a run. All-in at W2's stream convention 58.8 (< 77.05) |
| V11 | compressed dictionary (LZ77 0.276 Lambda): note only | "42 KB / blk, shrinks +2.05 residency" | consumer | **Mislabelled.** 0.276 Lambda is a greedy token count (an upper bound on tokens), not bytes; no decoder cost is priced. "+2.05" is W2's consumer figure (spi-consumer s5.4), not re-measured |
| V12 | safe generic fallback contract: "verified" | empty, p >= n, multi-cycle, G1*, V < 256, p_extra strict-prefix splits -> Open | generic | **Verified in its Python/Lean reference only.** The W2 binaries cover every witness (s3). The listed "p_extra strict-prefix" refusal must not be taken literally: 6/6 sampled p_extra TRAIN blocks have that shape (`out/p-extra-prefix.txt`), and W2 decodes them exactly (case 43). Only a domain-gap refusal (0 corpus blocks for ',') is harmless |
| R1, R2 | reopen conditions (SYNTHESIS s6) | (1) pieces <= 34.7 ns or words <= 62.4 ns without r-sized transitions or random lookups over 0.783 r unshared bytes; (2) a different representation (front-emitted separator-anchored records) avoiding the 51.1 floor at <= 1.02 ns an event | - | (1) is W2 condition (2) with an E0 rider; (2) is W2 condition (1); see s6 |

## 3. Witnesses (task 3)

### 3.1 Re-runs against the checkpoint's recorded outputs

| witness / census | command (from this dir) | result |
|---|---|---|
| adversarial suite (13 cases) | `python3 -I scripts/adversarial_census.py > out/adversarial-rerun.jsonl` | **identical** to `out/adversarial.jsonl` (sorted-key JSON diff empty) |
| structural census, x1 TRAIN 0 37 73 90 | `UC_DATA=... python3 -I scripts/spi_structural_census.py x1 0 37 73 90 --out out/census-x1-train-rerun.jsonl` (import path patched only) | **4/4 records identical** (`out/census-rerun-compare.txt`) |
| census, distinct DEV 2750 and 0 | same, `distinct 2750 0` | **2/2 identical**; the domain-gap witness reproduces: block 2750 class ',:' dom_gap_words 1, other classes 0 |
| word multiplicity, x1 0 10 20 | `python3 -I scripts/run_word_mult.py 0 10 20` | **3/3 identical**; pooled 3 blocks: pairs 2.399 r, Lambda 2.480 r (checkpoint 12 blocks: 2.309 / 2.375) |
| Lean `runAllChecks`, CE3, CE4 | `lean lean/SpiFoundations.lean` | 16/16 pairs agree (11 OK, 5 REFUSE), CE3 and CE4 print as recorded (`out/lean-compile.txt`) |
| CE3 shape on real blocks | `python3 -I cmd/p_extra_prefix.py 0 3 5 10 37 73 90 115` | 6/6 p_extra blocks: the last chunk is a strict prefix of 1-2,848 distinct ','-words |

### 3.2 Each witness against W2's guards (W2 fk2 checked constructor + ck checked consumer)

`cmd/w2_guard_synth.py` writes the cases in W2's synth format, with T = W2's reference decode. It rebuilds each case
with the checkpoint's own `bwt_from_text` and seed. `cmd/w2_guard_run.py` is W2's `malformed_run.py` with only its
docstring changed. Outputs: `out/w2-guard-synth-cases.txt`, `out/w2-guard-fk2.jsonl`, `out/w2-guard-fk2-cycle2.jsonl`,
`out/w2-guard-patched.txt`.

| witness (checkpoint label) | ψ cycles / V | W2 outcome | covering W2 guard | at scale (V >= 256) |
|---|---|---|---|---|
| non_json_absent_sep | 1 / 1 | constructor exact, consumer refuse | V >= 256 | W2 case 6: V < 256 |
| random_binary_00_ff | 1 / 16 | exact constructor, refuse | V >= 256 | W2 case 20 (100 KB random): exact |
| non_json_text_with_comma | 1 / 11 | refuse | V >= 256 | - |
| comma_dense_high_fanout (n 4,473) | 1 / 1,500 | **exact** (arena high-water 2,222 of 65,536) | none needed | overflow needs 200-300 KB: W2 cases 33-36, CAP guard (fk2) |
| all_comma_periodic (',' x 500) | 500 / 500 | refuse | G1* | W2 case 4 |
| all_sep_valid_cycle | 1 / 1 under ',' | refuse | V >= 256 | the all-bytes class is outside W2 (',' only) |
| periodic_sum_eq_n = **CE1** `bb,,aa` | 2 / 3 | refuse | V >= 256 | **case 42**, (',ab') x 2000, 2,000 cycles, sum tau == n: **chase** |
| hidden_disjoint_cycle = **CE2** `,ab`, p = 1 | 3 / 2 | constructor covered_ok false; refuse | V >= 256 | **case 40**, eBWT{A with commas, B without}: Psi_X one cycle on X, hidden cycle B: **psi-cover** (sum w x rawlen == n) |
| two cycles, both holding X rows (not in checkpoint; CE1's non-periodic form) | 2 / 1,101-1,200 | refuse | **chase** | cases 41, 50-57; 41 and 56 need s3.3 |
| periodic_text_refused | 10 / 11 | refuse | V >= 256 | W2 case 1: chase |
| comma_run_cross_word `abc,,,,def,,,,ghi,` | 1 / 9 | refuse | V >= 256 | **case 44**, BWT-level ',,,,' + count byte: **G1*** (cross-word, as W2's interval test requires) |
| adversarial_long_word (3,001 B) | 1 / 4 | refuse | V >= 256 | W2 case 5 (> 64 KiB): MAXD |
| empty_input | n = 0 | refuse | admission (n >= 1) | - |
| bad_primary (p = n) | - | refuse | admission (p < n) | W2 case 12 |
| Lean json_comma, repeated_words, runs_and_seps, binary_00_ff, single_nonsep | 1 / <= 6 | constructor exact, refuse | V >= 256 | - |
| Lean all_sep_periodic `,,,,,,,,` | 8 / 8 | refuse | V >= 256 (G1* at scale, case 5) | - |
| **CE3** `x,abx,ab` (p_extra strict prefix) | **2** / 3: the text is periodic, (`x,ab`)^2 | refuse | V >= 256 | **case 43**, single-cycle, ends in `ab` (prefix of `abx,`): **exact**, no guard needed; also 6/6 real TRAIN blocks |
| **CE4** `ab,aa:ab,ac:ab,ad,` (image-side gap) | 1 / 4 | refuse | V >= 256 | piece splitting only; the consumer's tiling guard handles any split |
| RLE1 count byte == ',' ending a word (not in checkpoint) | 1 / 3,290 | **exact** | word-local RLE1 law | case 45 |
| three commas at the end of T (G1* conservative case) | 1 / 3,002 | exact | - | case 46 |

**No witness falls outside W2's guards.** The checkpoint has no "same-length different-byte words" witness. Its
domain-vs-image (CE4) and domain-gap (distinct 2750, class ',:') witnesses change piece counts, not exactness. Class
',:' is outside W2's built body.

### 3.3 Harness finding: an oracle assertion that W2's driver reports as MISMATCH

Cases 41 and 56 are eBWT{A, C}: two non-periodic cycles, both holding X rows. On them `malformed_run.py` reports
`MISMATCH`, which the W2 driver defines as "wrong bytes or length without refusal". The stop is
`assert_eq!(fin as usize, s.final_n)` at `ck/src/main.rs:1284`:

- `fin` is the consumer's wired length, Σ w x len over both cycles' pieces;
- `final_n` is written by fk2's xport from the oracle T (`unrle_len_crc(&b.t)`), i.e. p's cycle repeated.

A production decoder has no final_n. With final_n set to the consumer's own `fin` (`cmd/w2_patch_final_n.py`), both
cases end in `chase refused`. The other seven two-cycle cases (50-55, 57) already refuse at the chase. So the W2 body is safe on
these inputs. But the driver conflates a harness oracle assertion with a production mismatch, and none of W2's 27
cases was a non-periodic multi-cycle column with X rows in every cycle.

## 4. Lean reference semantics (task 2)

Compile: `/tmp/claude-0/s/999598212557/scratchpad/lean/lean-4.37.1-linux/bin/lean SpiFoundations.lean` (Lean 4.37.1,
commit 6be762c4): exit 0, 2.0 s, no warnings, no errors (`out/lean-compile.txt`). `#print axioms`:

```
spi_tour_eq_psi_walk, spi_covers_all_of_single_cycle, sep_returnWords_prefix_free, lfCount_strict_mono_same_byte,
lfCount_step_eq_add_one, returnWord_lf_mono, refines_card_ge, common_refinement_card_eq, bwd_cells_ge_max,
mixed_cover_width_lb, ce1_two_3cycles_sum_eq_n, ce2_hidden_cycle_witness : [propext, Classical.choice, Quot.sound]
run_byte_mutation_distinct : [propext, Classical.choice]
```

My audit file `lean/SpiFoundationsAudit.lean` is the original plus additions. It adds the same result for
exists_return_le_n, firstReturnTime_spec, firstReturn_left_inv/right_inv, returnWord_eq_psiWalkBytes,
returnWord_sep_structure, interiorBounds_nodup and unionBounds_nodup (`out/lean-audit.txt`). Grep for
`sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by|extern`: **none**. `decide` appears only as
kernel `decide` in CE1 and CE2 (lines 1001, 1008) and as the `decide` coercion in predicates (`out/lean-grep.txt`). The
16 "checks" are `#eval` tests run by the compiler, not kernel proofs.

**Model.**

- **L.** An arbitrary label function `L : Fin n -> α` in the general theorems; `Array UInt8` in the executable
  reference; `List UInt8` in the LF specification `lfCount`.
- **F.** Not modelled; it is implicit in the counting sort.
- **LF and psi.** In the theorems, π is an arbitrary `FinPerm n` (a bijection with its inverse) standing for LF, and
  Ψ = π⁻¹.
  - Executable: `buildLfArray` is a stable counting sort (C[b] + occurrences before i) and `invertPermArray` gives psi.
  - Specification: `lfCount L i = #{j : L[j] < L[i]} + #{j < i : L[j] = L[i]}`.
  - **No theorem links `lfCount` or `buildLfArray` to a `FinPerm`.** That LF is a permutation is never proved.
- **Primary.** `p : Fin n` in the prefix-freeness theorems; `p : Nat` with refusals `n == 0` and `p >= n` in the
  executable code.
- **Separator set.** X is an arbitrary predicate `inX` in the general theorems; `z = p || isSep (L z)` in the
  prefix-freeness theorems and the executable code. Any separator predicate is allowed.
- **Ψ_X.** `firstReturnInv`, the first return of π⁻¹, built as `firstReturnPerm π.symm`. The return time comes from a
  bounded search proved minimal.
- **Word parse.** `returnWord x = [L(π^(τ-1) x), ..., L(π x), L(x)]`, which ends with L(x).
- **Dictionary.** Executable only: the list of distinct words, `dictBytes` = Lambda, and a maximal-pieces count. There
  are no codes, no spelling, no chase and no interval-exchange or tiling theorem.
- **RLE1.** **Absent.**
- **Cycles.** `fullPsiDecodeRef` refuses if the walk returns to p before n steps or does not return. `spiDecodeRef`
  refuses unless every X row returns within n steps, Σ τ = n, and the chase from p closes after emitting n bytes.
- **Sizes.** Theorems are for general n. Executable checks use n <= 25; my differential test uses n <= 24.

| theorem | exact statement (faithful paraphrase) | kind | scope | strength note |
|---|---|---|---|---|
| T1 `exists_return_le_n` | ∀ π : FinPerm n, inX, x with inX x: ∃ k, 0 < k <= n, inX (π^k x) | semantics law (finite pigeonhole) | general n, any π | sound, non-trivial, standard |
| T2 `firstReturnTime_spec` | τ(x) := bounded search; 0 < τ <= n, π^τ x ∈ X, and π^j x ∉ X for 0 < j < τ | semantics law | general | sound |
| T3 `firstReturn_left_inv` / `right_inv` | first-return of π⁻¹ inverts first-return of π on the subtype X | semantics law (Ψ_X is a bijection of X) | general | sound |
| T4 `returnWord_eq_psiWalkBytes` | returnWord x = the τ(x) bytes of the Ψ-walk from π^τ(x) x | semantics law (one step) | general | sound |
| T5 **`spi_tour_eq_psi_walk`** | ∀ s: concatenating returnWord over s steps of Ψ_X from x equals the Ψ-walk bytes of total length Σ τ, and ends at Ψ^(Σ τ) x | correctness law (tour equivalence) | **any** finite permutation, any labels, any X | the core exactness law; holds without BWT structure. It is not a decode-correctness theorem: nothing proves spiDecodeRef = fullPsiDecodeRef |
| T6 `spi_covers_all_of_single_cycle` | if every y is π⁻¹^k x0 for some k < n, every x ∈ X is reached by the Ψ_X tour from x0 | correctness law | general | sound; the converse (the guards imply a single cycle) is only tested |
| T7 `returnWord_sep_structure` | for separator x: every byte of returnWord x except the last is a non-separator, the last is a separator | structure law | X = seps ∪ {p} | sound |
| T8 **`sep_returnWords_prefix_free`** | for separator rows x, y: returnWord x a prefix of returnWord y implies they are equal | structure law | X = seps ∪ {p} | sound; says nothing about the p_extra word (CE3) |
| T9 `lfCount_strict_mono_same_byte` | i < j, L[i]! = L[j]! implies lfCount i < lfCount j | LF law | any List UInt8 | sound (stated with `!` indexing, no bounds hypothesis) |
| T10 `lfCount_step_eq_add_one` | L[i]! = L[i+1]! implies lfCount (i+1) = lfCount i + 1 | LF run-translation law | any list | sound |
| T11 `returnWord_lf_mono` | if π preserves order on equal bytes (hypothesis), equal k-byte forward sequences preserve x < y under π^k | conditional order law | abstract π | the hypothesis is never discharged for the real LF (no `lfCount -> FinPerm` link) |
| T12 `refines_card_ge` | if every interior boundary of P (positive widths) is one of C, then \|P\| <= \|C\| | counting lemma | lists | trivial; a bound on partition size, not on work |
| T13 `common_refinement_card_eq` | \|union of boundary lists\| + 1 + shared + 1 = \|P\| + \|Q\| | counting identity | lists | pure list-length arithmetic. Its "117/117, 60/60 verified" is circular: the census *defines* `ref_LF = 2r - 1 - shared` and then asserts this identity. Only `shared_LF` is measured |
| T14 `bwd_cells_ge_max` | a common refinement C of lRuns and fragments has \|C\| >= max(\|lRuns\|, \|fragments\|) | conditional cardinality bound | lists | binds only constructors whose events are cells of such a refinement; prices nothing |
| T15 `mixed_cover_width_lb` | n <= Σ widths and every width <= W implies n <= \|C\| W | arithmetic | lists | trivial; unused numerically. The census's mixed-cover count rests on greedy optimality, not on T15 |
| T16 `run_byte_mutation_distinct` | j < length, b != L[j] implies L.set j b != L | trivial list fact | lists | **does not give the claimed "Omega(r) read lower bound"**. That needs injectivity of decode on valid inputs and a model of reading. Even granted, Omega(r) at 0.38-0.66 ns a run is 6-10 ms |
| T17 `ce1_two_3cycles_sum_eq_n` | `decide`: lfCount of `bb,,aa` maps 0->4->2->0 and 1->5->3->1; 3 + 3 = 6; rows 2, 3 are ',' and row 0 is not | counterexample (kernel `decide`) | n = 6 | sound; "two cycles, Σ τ = n" follows by reading. The column is the BWT of the **valid periodic** text `,ab,ab` (audit A1: `bwtOf` gives it with p = 1; walking n psi steps from p = 0 reproduces the text). So CE1 is not malformed: the shipped decoder decodes it, and SPI must fall back |
| T18 `ce2_hidden_cycle_witness` | `decide`: lfCount of `,ab` is the identity; L[2] is not ','; 1 + 1 < 3 | counterexample | n = 3 | sound as stated. **The prose "so Ψ_X is a single cycle on X" is false for the stated p = 1**: X = {0, 1} and Ψ_X is the identity on X (audit A2: `psiXNext` gives (0, 1)). The correct witness needs p = 0, or the scaled eBWT case 40 |

**Executable reference.**

- `spiDecodeRef` and `fullPsiDecodeRef` agree on the 16 checks. They also agree on my **800 randomized cases**: 400
  BWTs of random texts and 400 random columns with random p, n <= 24, all agreeing (454 both decode, 346 both refuse;
  audit A3).
- Two labelling issues:
  - The case named `all_sep_periodic_refused` (`,,,,,,,,`) refuses as `psi_cover_mismatch` on the SPI path and as
    `multi_cycle` on the full path. It is a valid periodic block.
  - The case named `p_extra_prefix` (`ab,abx,`) ends in ',', so L[p] = ',' and it is not a p_extra case. The real one
    is CE3.
- **CE3's text `x,abx,ab` is itself periodic**, (`x,ab`)^2 with 2 ψ-cycles. So the prefix-freeness break is shown only
  on a block that both references refuse. It is real on single-cycle blocks (case 43; 6/6 real TRAIN blocks).
- `bwtOf` sorts with a strict `<` comparator, so equal rotations come out in reverse index order. L is unchanged; p
  becomes another tied row (immaterial).

**Semantic gaps against the real decoder.**

1. No RLE1 at all: no count bytes, no G1*, no word-local RLE1 law. The checkpoint's Python `g1_star` (four separators
   inside one word) can never fire on separator-terminated words. It reports false on `abc,,,,def`, the very case its
   comment says needs cross-word detection.
2. Valid periodic blocks are refused (a fallback contract), but the prose calls them malformed. bzip2 decodes them by
   walking n steps (W2's reference T does the same).
3. No theorem that the executable SPI decoder equals the full walk, and no theorem that LF from `buildLfArray` is a
   permutation. These are tested only (16 + 800 cases).
4. No pieces or interval-exchange theorem (maximality, tiling, in-rank coordinates), no dictionary codes, no
   chase/anchor/lane model, no consumer guard semantics (Σ w x rawlen, taken == V).
5. No admission bound (n <= 900,000), word cap (MAXD) or arena, and no Huffman/MTF front, CRC or randomised-block
   flag.
6. The lower-bound lemmas carry no cost model. They bound cardinalities of partitions or refinements, not running
   time.

## 5. Primitive costs (task 4)

All E1 costs come from the checkpoint's `floor-probe`: an isolated crate, `#[inline(never)]` kernels, Cachegrind
`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64`, ROI = the per-function totals,
24 TRAIN blocks (ord 0, 5, ..., 115; r = 1,596,718, equal to W2's sample).

- **Conversion.** `Ir/4 x 0.2048 + Bcm x 3.65 + (D1m - LLm) x 1.33 + LLm x 4.45`. Reads and writes are priced alike.
  Every L2(256 KiB) miss is priced as an MLP-inclusive L3 gather. There is no 2 MiB LL run, so no DRAM term.
- **Raw files.** The checkpoint ships no raw Cachegrind files, only the summaries `out/e1-*.txt`.
- **Re-run.** I rebuilt the crate unchanged in my copy and re-ran the 7 modes (`cmd/e1_floor_rerun.sh`;
  `CARGO_TARGET_DIR` in the scratchpad; 14 s). I parsed and priced them with my own parser (`cmd/e1_floor_price.py`
  -> `out/e1-floor-rerun.txt`). **Every count reproduces to the printed digit.** Headers and run lines are in
  `out/cg/`.
- **Re-derived conversion** (packed u64 scatter): 15.76/4 x 0.2048 = 0.807; + 0.0001 x 3.65; + (0.157 + 0.130 - 0.152
  - 0.127) x 1.33 = 0.011; + 0.279 x 4.45 = 1.242. Total **2.06 ns a run x 15.549 M = 32.0 ms x1**, as printed.

| primitive | Ir a run | Bcm a run | checkpoint ns / x1 ms | IB only (ns / ms) | W2 stream convention (LL lines 0.61) | class | complete or fragment |
|---|---:|---:|---:|---:|---:|---|---|
| kernel_read_floor (4 B packed read + histogram) | 7.51 | 0.0001 | 0.66 / 10.3 | 0.38 / 6.0 | 0.42 / 6.6 | E1, reproduced | fragment (input read) |
| kernel_lfst_seq (per-run LF start, sequential) | 12.00 | 0 | 1.23 / 19.1 | 0.61 / 9.6 | 0.70 / 10.8 | E1, reproduced | fragment; **omits its required histogram pass** `kernel_byte_hist_only` 8.01 Ir, 0.41-0.76 ns, 6.4-11.8 ms, measured in the same run but not reported |
| kernel_packed_u64_scatter (F-order copy, 8 B) | 15.76 | 0.0001 | 2.06 / 32.0 | 0.81 / 12.6 | 0.98 / 15.2 | E1, reproduced | fragment |
| kernel_packed_single_in | 19.76 | 0.0001 | 2.40 / 37.4 | 1.01 / 15.7 | 1.20 / 18.7 | E1, reproduced | fragment |
| kernel_f_scatter (2 x u32) | 22.64 | 0.0001 | 2.67 / 41.6 | 1.16 / 18.0 | 1.36 / 21.2 | E1, reproduced | fragment |
| kernel_seq_psi_row (ψ at each run start, 2-pointer; F-order input built outside the ROI) | 53.00 | 0.2295 | 5.23 / 81.4 | 3.55 / 55.2 | 3.78 / 58.8 | E1, reproduced | fragment: no target-run id, no events, no trie/dictionary/pieces/guards. Same issue cost as W2 merge3 (3.54 ns a run), a complete run graph |
| kernel_sample_lookup (n/16 sample built in ROI + target run id) | 114.60 | 1.4454 | 15.58 / 242.3 | 11.14 / 173.3 | 11.67 / 181.5 | E1, reproduced | fragment (target run only) |
| "lfst + packed scatter = 51.1 ms" | 27.76 | - | 3.29 / 51.1 | 1.42 / 22.1 | 1.67 / 26.0 | E1 sum | fragment; two partly redundant representations of one map |
| "packed scatter + seq_psi_row" (a non-redundant pipeline) | 68.76 | 0.23 | 7.29 / 113.4 | 4.36 / 67.8 | 4.76 / 74.0 | E1 sum (mine) | still a fragment |
| DAFSA 3.85 ns an edge, "55.9 + 32.0 = 87.9+" | - | - | - | - | - | **none**: W2's idealised cell floor transplanted | hypothetical |
| per-unit budgets (3.46, 3.71, 4.34, 4.42, 42.68, 34.66, 62.41 ns) | - | - | - | - | - | arithmetic, 53.83 / count | not costs |
| consumer 23.57, removed 110.42, bars 53.83 / 77.05, forest 386.5, K-iii 552.8, K-floor 181.7, RSF -28.15, W1 194.6 | - | - | - | - | - | imported W1/W2 (E1/E0) | as in W2 |

**Pricing bias.** The probe's LL misses are compulsory streaming lines (about 0.125 write lines per 8 B record). The
frozen MODEL's L3 4.45 ns is an MLP-inclusive *random gather* price. W2 prices prefetched streams at 0.61 a line (the
measured CPU value of a line, MODEL s4). So the checkpoint's all-in column overstates sequential fragments by
1.8-2.3x. It also has no DRAM term, which understates out-of-L3 traffic; there is little at these sizes. No VM or cloud
wall time is used anywhere in this checkpoint.

**Full-constructor accounting.** The checkpoint prices no complete constructor. Its fragments omit:

- target-run identification (except the lookup kernel), the event walk, the dictionary and spelling, pieces and
  wiring order;
- the guards (admission, MAXD, CAP, chase, psi-cover, G1*);
- allocation and first-touch beyond Cachegrind's write misses;
- the working set.

On W2's counts, its own minimal tables alone sum to 1,339 KiB a block: F-order u64 509.7 + LF-start u32 254.8 +
packed input 254.8 + bytes 63.7 + dictionary 153.1 + pieces 103.0 (`out/ledger-arith.txt`). That exceeds the s4
credit line of 2 MiB - 0.88 MiB = 1,147 KiB, so **no traffic credit is available even at fragment level**, before the
walk's records, edges and frames (W2 B1 1,591 KiB).

## 6. Ledger map (task 5)

| quantity | checkpoint | W2 | agree | note / resolution |
|---|---|---|---|---|
| TRAIN n, r, m, scale | 105,298,817; 7,632,909; 13,042,101; 2.0371 | same | yes | - |
| r x1 | 15.549 M | 15.549 M | yes | - |
| 24-block sample r | 1,596,718 | 1,596,718 | yes | same blocks |
| events | uses 28.58 M (1.838 r) | 28.583 M; HELD 1.9467 r; distinct HELD 2.17 r | yes | not re-measured by the checkpoint |
| V/m (',') | 0.2723 | 0.2723 | yes | - |
| pieces | pc/m 0.0585 = 6,515.8 a block = **1.553 M x1** (maximal) | 1.577 M x1 (raw walk-order, spi--check) / 1.553 (W1, RSF) | yes (definitions) | block 0: 5,253 maximal (census rerun) vs W2 5,308 raw; per-piece budget 34.66 vs 34.13 ns |
| D | 3,619 a block, 0.863 M x1 | 3,619, 0.863 M | yes | block 0: 2,895 both |
| Lambda | 153.1 KiB a block (2.402 r) | 153.1 KiB (Open 30.6) | yes | block 0: 120,673 both |
| prefix-trie edges | pref/r 1.2354 | RSF 1.235 ("nodes"), per-trie-node reopen <= ~2.7 ns | yes | same object; prefix trie of the distinct words |
| suffix trie | 2.038 r | RSF 2.038 | yes | - |
| B_LR | 1 - shared/r = 0.2188 | RSF N2 B_LR 0.219 r | yes | shared_LF measured; the "identity check" is circular (T13) |
| branchings / Patricia | Patricia nodes 0.0811 r (1.261 M x1) | RSF N2 branchings 0.086-0.126 r | consistent | different objects: compacted trie of distinct words vs forward cell branchings |
| lf_single / psi_single | 0.9296 / 0.9075 | W1: >= 0.942 fragments per thin run | not comparable | different units; probe single count 0.9074 r on 24 blocks agrees with the census |
| chains / contracted nodes | 0.1395 r chains (p50 3, p90 11, max 51); contracted 0.375 r | dfs2 chain steps 0.8002 r | not comparable | run-graph ψ-single chains vs trie single-child steps |
| mixed cover, DAFSA, unique-interior, LZ tokens | 0.797 r, 0.934 r edges, 0.783 r bytes, 0.664 r tokens (0.276 Lambda) | none | new (E0, reproduced on 4 blocks) | budgets only (s2) |
| distinct (run, word) pairs | 2.309 r (12 blocks); 82.7% of runs in exactly one word | none | new (E0, reproduced on 3 blocks) | about 41.6 run-word incidences a distinct word |
| distinct DEV | r 117,611 a block; D 6,936; Lambda 277.9 KiB; scale 2.1869 | distinct HELD: r 117,886, words 6,901, Lambda 277.5 KiB, pieces 13,753 | consistent | DEV vs HELD splits; within 0.5% |
| consumer / removed / bars | 23.57 / 110.42 / 53.83 / 77.05 | same | yes | free-constructor 79.78 called "NOT end-to-end" in both |
| constructor ms | fragments 10.3-242.3 (own prices) | B1 386.54 [218.82, 548.01] (+6.62 guard); K-iii 552.8; merge3 63.80 | not comparable | fragments vs complete; checkpoint seq_psi_row IB 55.2 ≈ merge3 IB 55.0 |
| ns an event | not measured; budget 1.02 / 1.83 (W2's) | dfs2 11.07 [6.06, 15.34] | yes (imported) | - |
| WS KiB | none | B1 1,591; Open ~1,464 | - | checkpoint's own tables >= 1,339 KiB (s5) |
| traffic | none | >= +2.37 B/B | - | - |

## 7. Implications (task 6)

**(a) What this checkpoint narrows or invalidates.**

- **W2 condition (1).** <= ~20 Ir an event, ~0 mispredicts, L1-resident state, merge <= 22 Ir a run. **Narrowed on the
  merge clause**, by measured E1 reproduced here:
  - computing the per-run LF start alone takes 12.00 Ir a run, plus 8.01 Ir a run for its byte histogram unless the
    front already holds the counts. That is 20.0 of the 22-Ir allowance before any target run is identified;
  - the checkpoint's independent 2-pointer ψ-at-run-start pass costs 53.0 Ir and 0.23 mispredicts a run, the same
    issue cost as W2 merge3;
  - its lookup form costs 114.6 Ir and 1.45 mispredicts.

  A 22-Ir merge therefore has to be fused into the front, not run as a separate pass over L-order runs. The
  per-event clause is untouched; the checkpoint measures no events.
- **W2 condition (2).** <= ~62 ns a distinct word or <= ~34 ns a piece. **Narrowed**, by E0 reproduced here:
  - The dictionary is 2.40 r bytes. About 0.783 r of them are not shared with any lexicographic neighbour's prefix or
    suffix, and distinct run-word incidences are 2.31 r, about 41.6 a word.
  - A word-proportional constructor that reads runs per incidence therefore has <= 1.50 ns an incidence. One that
    walks the prefix trie has about 33 events a word, so <= 1.88 ns an event.

  Condition (2) is distinct from (1) only for a word-discovery operation with o(Lambda) run accesses. None is named.
- **W2 condition (3).** "events <= ~0.13 r". **Invalidated as written**, by W2's own RSF N1 (E_fwd >= r for every X,
  E0 + argument). The checkpoint's formal T14 says the same for any constructor whose cells refine the L-run
  partition, and its class table gives prefix-trie edges >= 1.10 r for ',', ':', ',:', ',[' (x1; >= 1.145 r on
  distinct). At the N1 floor the walk budget 29.14 ms gives **<= 1.87 ns an event** at r events, so (3) is (1) with a
  milder price. The only non-cell unit below 0.13 r is the Patricia branching node (0.081 r, <= 42.7 ns a node). It
  needs a priced skip over the ~1.15 r unary trie edges, and that skip is again a per-run primitive under (1).
- **Composition variant.** No new information; W2's closure stands.
- **DAFSA, mixed-cover and unique-interior constructors.** "STOP (bound)" here means a budget of 3.7-4.4 ns a unit with
  no kernel. They are variants of the same interval dictionary and need no further wave.

**(b) Mechanisms the checkpoint leaves open.**

- Reopen 1, per-piece or per-word work without r-sized transitions: W2 condition (2), a variant.
- Reopen 2, "front-emitted separator-anchored records ... <= 1.02 ns an event": the premise is already W2's
  `front_emit` (per-byte run lists from the front, charged 3.10 ms) + merge3, and the price is W2 condition (1). A
  variant, not a new premise.
- The checkpoint names **no genuinely different mechanism**. The campaign's only formally open frame remains outside
  SPI: the anchored copy-phrase parse (F2), which this checkpoint does not touch.

**(c) Over-claims.**

1. "Every exact SPI constructor from (runs, p)" and "information-theoretic floors". The floors are fragments of one
   decomposition; "information-theoretic" is T16, a list fact. Correct scope: constructors that start from L-order
   runs, build r-sized F-order/LF tables in separate passes and walk cells, for the classes and corpora censused.
2. "exhaust the checked 53.83 ... (and the 77.05 1.0x) budget before word/piece assembly". Their own 51.1 is below
   both; only seq_psi_row's all-in 81.4 exceeds 77.05, and only at the stream-pessimistic price (58.8 at W2's). The
   1.0x closure rests on W2's dfs2 (316 ms), not on this checkpoint.
3. "Omega(r) read lower bound" (T16): not proved.
4. "Lean identity ... verified 117/117 and 60/60": circular, as the census defines ref_LF by the identity.
5. CE2: "Ψ_X is a single cycle on X" is false for the stated p = 1.
6. CE3: "valid BWT(`x,abx,ab`)" is a periodic block, refused by both references.
7. `comma_dense_high_fanout` is "the exact case that overflowed W2's ... arena". At n = 4,473 it does not overflow:
   W2 fk2 is exact, high-water 2,222 of 65,536. W2's overflow needs 200-300 KB.
8. The `floor-probe` header says "Exactness verified against a direct O(r) reference on every block!" The code contains
   no reference check, only a checksum.
9. LZ77 "0.276 Lambda = 42 KB" counts tokens, not bytes.
10. The fallback contract's "p_extra strict-prefix" refusal would, taken literally, refuse almost every corpus block.
11. **No universal inverse-BWT impossibility is claimed in so many words.** But V0's sentence reads as one, and should
    be scoped as above.

**(d) Corrections W2's records need.**

1. **CLOSURES W2 SPI row and spi--check s8.3 condition (3).** Replace "events <= ~0.13 r at 11.3 ns" with: "subsumed
   by (1) given RSF N1 (E_fwd >= r): <= ~1.87 ns an event at r events. Otherwise a non-cell work unit (Patricia /
   branching nodes 0.081-0.126 r) with a priced unary-path skip".
2. **spi--check `tools/malformed_run.py` classification.** "MISMATCH" must exclude the consumer's harness-only
   oracle assertion `fin == final_n` (main.rs:1284). The guard table should list non-periodic multi-cycle columns
   with X rows in every cycle (eBWT witnesses, this file's cases 41 and 50-57) as covered by the chase. The periodic
   case 1 is not enough.
3. **spi--check s4 wording.** The constructor's `g1` flag is "no one-byte ',' word" (the stricter G1), not "comma
   run >= 4 in the dictionary". G1* is only the consumer's interval test. Wording only.
4. **Pieces basis.** Reopen (2)'s "<= ~34 ns a piece (1.577 M)" uses raw walk-order pieces; maximal pieces are 1.553 M
   (34.66 ns). Label which; immaterial to any verdict.
5. **Nothing else.** No W2 count, price, verdict or exactness claim is contradicted.

## 8. Counterevidence and caveats

- My stream re-pricing (0.61 a line) is W2's convention, not a new measurement. If the hardware prefetcher fails on
  the 256-way scatter, the truth sits between the W2S and CKPT columns. The verdict does not depend on it.
- The guard runs use W2's binaries as built. I did not rebuild them, and they are the E1 ports (no production front).
- The scaled witnesses are synthetic and small (6-24 KB). The comma-dense overflow regime is W2's cases 33-36, not
  re-run.
- The E0 reproductions cover 4 x1, 2 distinct and 3 word-multiplicity blocks. Pooled figures are the checkpoint's
  117/60/12-block files, which I re-pooled from its JSONL (`out/census-rerun-compare.txt`) but did not regenerate.

## 9. Open questions

- Is there an exact unary-path skip in the forward trie whose cost is per branching node (0.081-0.126 r), not per run?
  That is the only unit below RSF N1. Without it, every SPI clause reduces to condition (1).
- Can a front-fused emitter produce byte-relative LF records (byte, occurrence) at <= 2 Ir a run, removing the
  20-Ir lfst + histogram fragment? This is a front question, shared with Open's front ranks. It does not touch the
  11 ns a event walk.

## 10. Commands (all from `waves/W2/ag-reconcile/lean-bounds/`)

```sh
LEAN=/tmp/claude-0/s/999598212557/scratchpad/lean/lean-4.37.1-linux/bin/lean
(cd lean && $LEAN SpiFoundations.lean)          > out/lean-compile.txt     # exit 0
(cd lean && $LEAN SpiFoundationsAudit.lean)     > out/lean-audit-full.txt  # A1-A3 + extra #print axioms
grep -nE '\b(sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by|extern|decide)\b' lean/SpiFoundations.lean > out/lean-grep.txt
python3 -I scripts/adversarial_census.py > out/adversarial-rerun.jsonl
UC_DATA=/tmp/claude-0/s/999598212557/scratchpad/uc/data python3 -I scripts/spi_structural_census.py x1 0 37 73 90 --out out/census-x1-train-rerun.jsonl
UC_DATA=... python3 -I scripts/spi_structural_census.py distinct 2750 0 --out out/census-distinct-dev-rerun.jsonl
UC_DATA=... python3 -I scripts/run_word_mult.py 0 10 20 > out/word-mult-rerun.jsonl
UC_DATA=... python3 -I cmd/p_extra_prefix.py 0 3 5 10 37 73 90 115 > out/p-extra-prefix.txt
(cd floor-probe && CARGO_TARGET_DIR=/tmp/claude-0/s/999598212557/scratchpad/lb-floor-target cargo build --release --offline)
sh cmd/e1_floor_rerun.sh && python3 -I cmd/e1_floor_price.py > out/e1-floor-rerun.txt
python3 -I cmd/w2_guard_synth.py /tmp/claude-0/s/999598212557/scratchpad/lb-synth > out/w2-guard-synth-cases.txt
python3 -I cmd/w2_guard_synth2.py /tmp/claude-0/s/999598212557/scratchpad/lb-synth >> out/w2-guard-synth-cases.txt
FK=fk2 python3 -I cmd/w2_guard_run.py /tmp/claude-0/s/999598212557/scratchpad/lb-synth 1 2 3 4 5 6 7 8 9 10 11 12 13 20 21 22 23 24 25 26 27 28 40 41 42 43 44 45 46 > out/w2-guard-fk2.jsonl
FK=fk2 python3 -I cmd/w2_guard_run.py /tmp/claude-0/s/999598212557/scratchpad/lb-synth 50 51 52 53 54 55 56 57 > out/w2-guard-fk2-cycle2.jsonl
python3 -I cmd/w2_patch_final_n.py /tmp/claude-0/s/999598212557/scratchpad/lb-synth 41 56 50 42 40 > out/w2-guard-patched.txt
python3 -I cmd/ledger_arith.py > out/ledger-arith.txt
```

Only `scripts/spi_structural_census.py` and `scripts/run_word_mult.py` differ from the checkpoint, and only in their
`sys.path` line, which points at this campaign's `tools/blocks.py`.
