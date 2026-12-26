# W2 reconciliation: checkpoint `ag/spi-math-basis` (c5561503), read and verified

Reader angle: an independent reading and verification of one preserved separator-parse (SPI) checkpoint against the
W2 ledger. I recompiled and audited its Lean file and re-ran its census and probe. I then ran its own counting code on
real TRAIN captures and lifted its counterexamples to admissible blocks, which I passed through W2's composed body
(constructor fk/fk2 -> consumer ck) unchanged. Every cost it uses is classified by evidence class. Nothing under the
checkpoint extraction or any branch was modified. There were no commits, pushes, CI or hardware runs, and no HELD
capture was read.

## 0. Result

- **The checkpoint is a sound, scoped piece of mathematics with an accurate copy of W2's economics.** Its Lean file
  compiles (Lean 4.37.1, 1.26 s, exit 0). It has no `sorry`, admit, custom axiom, `native_decide`, `unsafe`,
  `partial` or `implemented_by`, and every printed theorem depends on at most `propext`, `Classical.choice` and
  `Quot.sound`. Its census and probe sections A-D reproduce byte-identically.
- **It contributes no new constructor price.** It has no E1 measurement of its own. Every per-event, per-run and
  per-cell price is W2's (11.07 / 4.10 / 12.66 ns) or MODEL s2's (1.33 / 4.45 / 0.62). Its own timings are
  single-thread cloud wall times (E2 at best). Re-running them changed them by 10-25%, and they are not evidence.
- **All five of its own STOP verdicts are supported in direction, and each by W2's per-event price, not by the
  binding term the checkpoint states.** On real TRAIN blocks:
  - the dual separator set cuts forward cells by **3.5%**, not 10-17%;
  - psi^k pieces are **1.220 / 1.372 / 1.506 r** for k = 2 / 3 / 4, so they do not "cross 1.838 r by k = 3";
  - the Rice-coded target stream is **6.58 bits a run**, an achievable code length rather than an entropy floor.
  Every variant still enumerates at least ~0.89 x the forward events, each at ~11 ns.
- **No W2 exactness defect.** Every adversarial witness maps to an existing W2 guard. At admissible size and through
  W2's composed body:
  - the count byte ',' inside words is exact (case 41: 425 occurrences, 115 edited words);
  - a count ',' followed by three commas refuses under G1* (a safe false refusal, case 42);
  - the comma quartet refuses under G1* (case 43);
  - a hidden psi cycle with no X row refuses under psi-cover Σ w·rawlen == n, the only guard that can catch it there
    (case 44);
  - two cycles that both hold X rows are refused by the chase single-cycle guard (case 45). That required
    neutralising a harness-only oracle assert, which fires first. This is a W2 tooling correction, s7(d).
- **Effect on W2's reopen conditions (s7):**
  - (3) "events <= ~0.13 r" is **unsatisfiable**. Forward cells refine the run partition, so events >= r on every
    admitted block for every separator class. The checkpoint's Lean lemma, its census, W2's own RSF N1 and my
    recount all agree.
  - (1) is narrowed. Its "L1-resident per-event state" clause is arithmetically impossible for any run-indexed
    table on 352/352 blocks.
  - (2), per word or per piece, is **not** touched. The "o(r) impossibility" witness has constant r (6 and 8 for
    every k) and bears on nothing.
- **No genuinely different mechanism is proposed.** The checkpoint's "last reopen condition" restates W2's
  condition (1) at a looser all-in figure. Its four alternative factorizations are variants of the separator
  first-return map and its interval dictionary.
- **Destination ledger.** SPI contributes 0 ms x1 to both the incremental ledger and the route to the destination.
  The 79.78 ms x1 free-constructor ceiling, 61-73% of the 108.8-130.1 gap, remains a ceiling and not a body, and the
  checkpoint does not promote it.

## 1. Pins, inputs, commands

- Checkpoint: `origin/ag/spi-math-basis` = `c5561503ddf8ad45983f922743222ef73798e0c6`
  (`git -C /home/user/mibz2 rev-parse --short=8 origin/ag/spi-math-basis` -> `c5561503`). The research dir is
  `research/permutation-product-probes/spi-math-basis/`, extracted read-only under the scratchpad
  (`ag/ag-spi-math-basis/...`). The branch's blog, frontier and workstation files are master commits and were
  ignored. File hashes are in `ag-spi-math-basis/out/pins.txt`. The Lean file sha256 is `c9dd348a...dfd01`, identical
  to `git show origin/ag/spi-math-basis:.../SpiMathBasis.lean`.
- Census source: the checkpoint's script re-aggregates **this campaign's own committed records** at
  `af4605347cef` (W1 `interval-maps/out/*.jsonl`, W2 `w1-held-verify/out/*.jsonl`, `census/out/base-*.tsv`). It does
  not recount from captures, so its agreement with W2 holds by construction. I recounted independently in s4.2.
- W2 head at read time `709141a6e6` (`claude/focused-mayer-sr9l03`). Captures
  `UC_DATA=/tmp/claude-0/s/999598212557/scratchpad/uc/data` (`tools/blocks.py`); TRAIN x1 ord 0, 5, 37, 73, 90, 115.
- Reader directory `waves/W2/ag-reconcile/ag-spi-math-basis/`, containing:
  - `lean/` (a copy, plus `SpiMathBasisAudit.lean`);
  - `scripts/` (a copy of `census_bounds.py`; `compare_real.py`, `gen_witness.py`, `patch_final_n.py`,
    `adv_family_r.py`; copies of W2's `synth_check.py` and `malformed_run.py`);
  - `probe/` (a copy of the checkpoint crate);
  - `probe-real/`: a driver that `include!`s the checkpoint's functions verbatim (main.rs lines 21-725, sha256
    `7304b5e5...`) and reads captures;
  - `out/` (every output quoted here).

```sh
R=/home/user/mibz2/research/uc-intermediate/waves/W2/ag-reconcile/ag-spi-math-basis
LEAN=/tmp/claude-0/s/999598212557/scratchpad/lean/lean-4.37.1-linux/bin/lean
cd $R/lean && $LEAN SpiMathBasis.lean          > ../out/lean_compile.txt   # exit 0, 1.26 s
cd $R/lean && $LEAN SpiMathBasisAudit.lean     > ../out/lean_audit.txt     # exit 0 (audit additions, s3.4)
cd /home/user/mibz2 && python3 -I $R/scripts/census_bounds.py              # out/census_bounds.{md,json}: identical
S=/tmp/claude-0/s/999598212557/scratchpad/agr-asmb
(cd $R/probe && CARGO_TARGET_DIR=$S/target cargo build --release --offline)
(cd $S/inputs && $S/target/release/spi-math-basis-probe) > $R/out/probe_rerun.txt   # inputs = checkpoint's own files
(cd $R/probe-real && CARGO_TARGET_DIR=$S/target-real cargo build --release --offline)
UC_DATA=/tmp/claude-0/s/999598212557/scratchpad/uc/data $S/target-real/release/agr-spi-math-basis-real x1 , 0 5 37 73 90 115 > $R/out/real_train_comma.jsonl
python3 -I $R/scripts/compare_real.py $R/out/real_train_comma.jsonl <W1 spi jsonl> <W1 fwd jsonl> > $R/out/real_train_compare.txt
python3 -I $R/scripts/gen_witness.py $S/synthw                              # cases 41-45 (s4.3)
FK=fk  python3 -I $R/scripts/w2_malformed_run_copy.py $S/synthw 41 42 43 44 45
FK=fk2 python3 -I $R/scripts/w2_malformed_run_copy.py $S/synthw 41 42 43 44 45   # -> out/witness_w2_body.jsonl
python3 -I $R/scripts/adv_family_r.py                                       # out/adv_family_r.txt
```

## 2. Verdicts stated by the checkpoint (step 1)

| # | verdict (checkpoint words) | binding term as stated | scope | my assessment |
|---|---|---|---|---|
| V0 | "INDEPENDENT REFUTATION & STRUCTURAL CLOSURE (no viable native body warranted)" | items 1-5 below plus W2's constructors | c = ','; x1 TRAIN/HELD and distinct via the census; frozen MODEL; W2 consumer | **Supported for the run-graph / interval-dictionary family, as W2 already closed it.** The "o(r)" and memory-floor legs are not proofs (s3, s6). The binding term is W2's 11.07 ns x 1.838 r |
| V1 | X_c consumer alone: "ceiling only" (+79.78 / +52.62 after W1 fixed) | assumes a free exact Psi_X and dictionary | W2 checked consumer | **Correct and correctly scoped.** It is not promoted ("not buildable") |
| V2 | dual Y_c (F-side separator): **STOP**, "< -300 ms (unsound RLE1)" | breaks word-local RLE1 when count = ','; still hits the r-table floor | toy corpora (probe) + census | **STOP supported, but by the per-event price.** On real TRAIN blocks the dual cuts forward cells by 3.5% (per block 3.4-4.0%; trie nodes -4.5%), not 10-17%. At W2's prices that gives ~375 ms and a checked net of about -408. The RLE1 split is real (Lean-checked) but guardable. "Unsound" means "needs a count-byte guard" |
| V3 | monotone-bucket succinct Psi (Rice ~6 b/r): **STOP**, "< -100 ms" | "fails L1d residency even at entropy lower bound"; decode > 20 Ir an event (asserted) | toy 5.99-9.47 b/r | **STOP supported in direction; the label is wrong.** Per-bucket optimal Rice is an achievable code length, not a lower bound. Real blocks give 6.58 b/r, i.e. 40.8-111.0 KiB = 1.27-3.47x L1d on 6/6. The decode cost is asserted, not measured |
| V4 | multi-separator tower X_{',:'} -> X_{','}: **STOP**, "< -400" | "proven dominated by 1.250x" (17.54 M vs 14.03 M TRAIN events) | x1 TRAIN, W1 records | **STOP supported; the "lower bound" is not one.** It charges one event per eliminated ':' row. Piecewise composition could eliminate at piece granularity. The robust reason: the X_{',:'} walk alone is 12.45 M TRAIN events (0.887x), about 281 ms x1 at 11.07 ns, with V/m 0.66 on the consumer side |
| V5 | multi-step Psi^k (k = 2-4): **STOP**, "< -400" | "multiplies pieces ... crossing 1.838 r by k = 3" (toy JSON 2.27 r at k = 4) | toy corpora | **STOP supported; the stated crossing is false on real blocks.** Psi^k pieces there are 1.000 / 1.220 / 1.372 / 1.506 r. The binding is output size: building Psi^2 and Psi^4 emits >= 2.73 r pieces before any walk. The "new identity" pieces(Psi^2) = run-graph edges holds 6/6 but is elementary and is W2's merge3 graph |
| V6 | permutation-only Psi_X (skip the Lambda copy): **STOP**, "< -280" | Lambda copy at 0.0399 ns/B (VM) is not the bottleneck | VM wall time | **STOP supported.** The copy is a fragment (W2 E1 charges it 0.92 [0.35, 3.67] ms). Spelling the dictionary happens inside the walk's trie events, which remain. The VM figure is not evidence (rerun 0.0361) |
| V7 | W2 merge3+dfs2: STOP (W2) | 11.07 ns x 28.58 M + 63.80 merge | W2 | quoted exactly (386.54 / 393.16; -422.72 / -431.33) |
| V8 | W2 K-iii: STOP (W2) | 12.66 ns a cell + 12.27 ns a run | W2 | quoted exactly (552.8; -638.8) |
| C1 | "Working-set impossibility (100% of real Open blocks)" | r·⌈log2 r⌉/8 > 32 KiB | 233 x1 + 119 distinct (census r) | **True arithmetic, mislabelled "information-theoretic".** A fixed-width array is not an information floor. Scope: random-access run-indexed tables only |
| C2 | "Event lower bound": cells_bwd >= max(r, N_suffix), cells_fwd >= max(r, \|P_strict\|) | projection-cardinality lemma | 5 classes (forward: 3) | **True but definitional.** The census check re-reads W1's counts and cannot fail if the counters are right. Its instantiation to cells is prose, not Lean. The census uses trie nodes with the root counted, which the probe itself shows fails on an absent separator |
| C3 | "Hard o(r) impossibility" | an explicit family with (V, D, \|P\|) = (2, 2, 2) | 2 toy pairs | **Not supported** (s4.4): r is constant, and r and p differ within each pair |
| C4 | "Memory floor kills even a zero-instruction L2 walk": 38.01 + 17.51 = 55.52 > 53.83 | 1.0 L1 miss an event at 1.33 ns | x1 ',' | **A model, not a bound.** It assumes one L2 gather an event, against a measured 0.78 D1 misses (dfs2) and 0.53-0.63 L1 misses (W2 rescue replay); margin 3%. W2's own bounds are stronger (s6) |
| C5 | Last reopen condition: a non-walk, MLP-saturated algorithm without per-event r-table gathers, or all-in < 1.88 ns an event | - | ',' | **A variant restatement of W2 condition (1)**, at the all-in 1.88 (W2: walk 1.02 after fixed terms). No new premise |

## 3. Lean reference semantics (step 2)

### 3.1 Compile and audit

- `out/lean_compile.txt`: exit 0, 1.26 s, 13 `#print axioms` lines identical to the checkpoint's
  `out/lean_verify.txt` (order aside). `primal_dual_sep_equiv` uses no axioms. `lf_strict_mono_on_sep` and
  `dual_bucket_is_interval` use `[propext]`. The other ten use `[propext, Classical.choice, Quot.sound]`.
- `out/lean_audit.txt` (a copy plus appended checks): the 11 theorems the file did not print also use only standard
  axioms, among them `primal_rle1_count_then_three_commas`, `ex6_*`, `exMulti6_*`, `exOne_exact`, `unrleLoop_*`,
  `spiWalkRaw_eq_emitWord` and `length_le_of_nodup_subset`.
- `out/lean_grep.txt`: `sorry`, `axiom` and the like match only comments and `#print axioms` lines (5, 38, 810-823).
  There are no `admit`, `native_decide`, `ofReduceBool`, `unsafe`, `partial`, `implemented_by`, `@[extern]` or
  `opaque`. Concrete facts are proved by kernel `decide` (lines 391, 559, 570, 582, 591, 761-808). There are no
  `#eval` checks, although the header mentions them.

### 3.2 What the model is

- **Permutations.** `FinPerm n` is an arbitrary bijection of `Fin n` with an explicit inverse, for general `n`. psi
  is `π.toFun`. `iter` is k-fold application.
- **Text, F and L.**
  - In sections 1-3 and 5, `F : Fin n → α` is an **arbitrary labelling**. It is neither sorted nor tied to L. The
    "text" is `emitWord π F p n`, which reads F along psi from p.
  - In section 4, L is `Fin n → UInt8`, and LF is characterised by `IsLF`, the stable-sort rule
    `LF j < LF i ↔ L j < L i ∨ (L j = L i ∧ j < i)`. F is defined as `L ∘ lf.invFun` (psi = LF⁻¹). **This is the
    only place the BWT appears.**
- **Primary and separator set.**
  - p is any `Fin n` element. The separator set is an arbitrary `inS : Fin n → Bool` with `inS p` assumed.
  - In section 4, X_c is `{i | L i = c}` **without p**, and Y_c is `{y | F y = c}`.
- **First return.** `firstReturnTime?` is a bounded search (fuel n) for the first k >= 1 with
  `inS (π^k x)`. The return word is `emitWord π F x k`. Psi_X itself (`iter π.toFun k x`) is never shown to be an
  interval exchange in X-rank coordinates.
- **SPI readout.** It concatenates first-return words along the first-return orbit from p, then takes the first m
  bytes.
- **Cycles.**
  - `isSingleCycle` tests whether p's orbit has length n.
  - `spiCoverGuard` = (first-return cycle length from p == |X|) ∧ (Σ_{x∈X} τ(x) == n). Multi-cycle permutations are
    allowed in the model.
- **Word parse and RLE1.**
  - `splitPrimal'` cuts lists after each separator; `splitDual` cuts before each separator.
  - `unrle` is a list RLE1 decoder: a quartet followed by `extra` gives 4 + extra copies, and a quartet with no next
    byte gives `none`. It **matches `src/rle.rs::unrle_scalar`** (read: lines 29-47, the `RunUnfinished` case).
  - `unrleWords` decodes each word from the reset state and concatenates. RLE1 is applied only to explicit byte lists
    (`T = "xxxx,a"` etc.), never to a decoded BWT column.
- **Dictionary.** There is none: no distinct-word table, no pieces, no spelling, no chase.
- **Lower bound.** `dedup` cardinalities of projections over an arbitrary list.
- **Size of what is checked.** The theorems are stated for general n, but every concrete witness has n <= 6
  (permutations) or <= 9 bytes (RLE1).

### 3.3 Theorems

| theorem | exact statement (faithful paraphrase) | kind | model scope | strength note |
|---|---|---|---|---|
| `spiReadout_eq_psiWalk` | For every `π : FinPerm n`, `F`, `inS`, p with `inS p`, and m: if every x in S has a first return within n steps (`hclosed`, a hypothesis), then the first m symbols of the concatenated first-return words from p equal the first m symbols of the psi walk from p | correctness law (first-return decomposition) | arbitrary permutation, arbitrary labels, general n | **True and general, but it does not say what the prose claims.** "SPI equals the decoder" would need psi walk = T. Here F and π are unrelated to L, and on multi-cycle π the walk is p's cycle, not the text. `hclosed` is assumed, though it holds for every permutation. Nothing about Psi_X being an interval exchange or about the dictionary |
| `tower_one` | If T ⊆ S and the S-first-return from x lands in T after k₁ steps, then the T-first-return time of x is k₁. The second conjunct, `emitWord … k₁ = emitWord … k₁`, is reflexivity | law | general | first conjunct meaningful; **second conjunct vacuous** (audit R2) |
| `tower_two` | If T ⊆ S, the first S-return misses T and the second lands in T with k₁ + k₂ <= n, then the T-return time is k₁ + k₂, the targets compose and the words concatenate | law | general | a two-step instance, not the k-step tower law the header announces |
| `lf_strict_mono_on_sep` | Under `IsLF`, L i = L j = c and j < i imply LF j < LF i | law (the LF property) | general n, UInt8 | textbook LF order preservation on one byte. Covers X_c **without p**. W2's Q' = id needs p handled separately (W1 `p_extra`) |
| `primal_dual_sep_equiv` | With F := L ∘ lf⁻¹: L x = c ⇒ F(LF x) = c, F y = c ⇒ L(lf⁻¹ y) = c, plus the two inverse laws | law | general | definitional unfolding (no axioms). Says nothing of the primary or of the parse |
| `dual_bucket_is_interval` | Under `IsLF`, rows with F = c are order-convex | law | general | correct; standard |
| `hidden_cycle_counterexample` | On `(0 1)(2 3)` with S = {0}: Psi_S's cycle from 0 covers S (length 1 = \|S\|), Σ τ = 2, `spiCoverGuard` = false, `isSingleCycle` = false | counterexample (`decide`) | n = 4 toy | shows the Psi_X single-cycle check alone is insufficient. Audit R1: `(0 1)(2 3)` **is** `IsLF` of the column `L = "badc"` (decide), so the witness is a parseable malformed column with p = 0 and no ',' in L. Lifted to V = 3000 in s4.3 (case 44) |
| `unrleLoop_acc`, `unrleLoop_fuel_eq` | accumulator law; any fuel above the length gives the same result | lemmas | general | sound helpers |
| `unrle_append_after_quartet` | For all c, extra, w₂: `unrle ([c,c,c,c,extra] ++ w₂)` equals the concatenation of `unrle [c,c,c,c,extra]` and `unrle w₂` | law | general c, extra, w₂ | **narrower than the prose.** It covers w₁ = exactly the 5-byte token, not "w₁ ending in a completed token". The general word-local law under G1* (spi-consumer s3.1) is **not** proved |
| `primal_rle1_count_eq_sep_exact` | `"xxxx,a"` splits primal as `["xxxx,", "a"]`; word-local decode = `unrle T` = 48 x ++ "a" | instance (`decide`) | 6 bytes | concrete. The README's "spi-consumer s3.1 is sound for primal X_c" rests on 4 such instances, not on a proof of the law |
| `dual_rle1_count_eq_sep_counterexample` | The same T splits dual as `["xxxx", ",a"]`; word-local decode = `none` ≠ `unrle T` | counterexample (`decide`) | 6 bytes | real: a dual (F-side) word parse separates a quartet from its count byte ','. Affects only a dual consumer; W2 is primal |
| `primal_rle1_four_sep_counterexample` | `",,,,\x00"` splits into 4 "," words and "\x00"; `unrle T` = 4 commas but word-local = 4 commas ++ [0] | counterexample (`decide`) | 5 bytes | G1* is necessary (W2 covers: case 15; s4.3 case 43) |
| `primal_rle1_count_then_three_commas` | `"xxxx,,,,a"`: word-local = `unrle T` | instance (`decide`) | 9 bytes | exact. G1* refuses it, a safe false refusal that W2 s3.1 does not list (case 42) |
| `distinctPairs_ge_max` | For any list xs and labels P₁, P₂: \|dedup(map (P₁,P₂))\| >= max(\|dedup(map P₁)\|, \|dedup(map P₂)\|) | lower bound (combinatorial) | general | **a projection lemma.** cells, r_reach, N_suffix and P_strict are not defined in Lean, so the "instantiation" is prose. Its content is a refinement-size bound, not an algorithmic lower bound |
| `length_le_of_nodup_subset`, `mem_dedup`, `dedup_nodup`, `mem_eraseDups_map` | helpers (the last and `cardDistinct` are unused) | lemmas | general | - |
| `adv_words_same_len_diff_bytes` | `advWordA k = "ab"^k ++ "ab,"` and `advWordB k = "ab"^k ++ "ba,"` have equal length 2k + 3 and differ | instance family | general k | **vacuous for the o(r) claim.** No BWT column, V, D, \|P\| or r appears. The header's `adversary_diff_word` (n = 2k + 4) does not exist. The probe's pair is a different string, `… ++ "ab,cd,"`, with n = 2k + 6 |
| `ex6_spi_eq_psi_{sep,absent,all}`, `ex6_cover_guard_true` | on a 6-cycle labelled to spell "ab,cd,": readout = walk for S = {0,1}, {0} and all; guard true, single cycle | instances | n = 6 toy | the labelling is not a sorted F (exF6 = a c b d , ,); a toy for the first-return identity only |
| `exMulti6_readout_exact_and_guard_refuses` | (0 1 2)(3 4 5) with S = {0,3}: readout = p's-cycle walk; guard false | instance | n = 6 | X on both cycles. W2's chase covers it (case 45) |
| `exOne_exact` | n = 1, S = all: readout [44], guard true | instance | n = 1 | - |

The header also announces **missing theorems**: `unrle_append_reset`, `no_four_sep_run_law` and
`adversary_diff_word` are not in the file.

### 3.4 Semantic gaps between the Lean model and the real decoder or W2

1. No link between π, F and L outside section 4. The SPI theorems hold for arbitrary labelled permutations, so
   "readout = psi walk" is not "readout = T".
2. Psi_X is not modelled as an interval exchange in X-rank coordinates. There are no pieces, no X-rank, no Q' and no
   tiling.
3. There is no word dictionary, no distinct-word spelling, no chase or tour order, no V >= 256 gate, no
   MAXD/CAP/FCAP and no CRC.
4. Stable-sort LF is modelled (`IsLF`), but only for the section 4 lemmas. p ∉ X_c there, and the primary's
   extra row is not modelled.
5. RLE1 is modelled exactly as `unrle_scalar`, but only on explicit short lists. The general word-local law and G1*
   (three consecutive "," visits) are not defined or proved. The `"xxxx,,,,a"` false refusal is noted only in a
   comment.
6. The psi-cover guard is defined. Its equivalence with "psi is one cycle" (W2 s3.2's prose argument) is **not
   proved**, only refuted for the half-guard by one counterexample and shown on two positive and negative instances.
7. Multiple cycles are modelled, multiple blocks are not, and a block's RLE1 state does not cross blocks (correct for
   bzip2).
8. No cost, working set, event, cell or trie node appears in Lean. Every economic claim is outside the proofs.

## 4. Witnesses (step 3)

### 4.1 Reruns of the checkpoint's own scripts

| script | result |
|---|---|
| `census_bounds.py` (UC_REF af460534) | `census_bounds.md` and `.json` **byte-identical** to the checkpoint's (`out/census_rerun.log`) |
| probe sections A-D (inputs: the checkpoint's own `tests/fixtures/induction-prose.txt` and `src/open.rs`; sha256 equal to this branch's) | **identical**, lines 1 to `=== E.` (`out/probe_rerun.txt`) |
| probe section E (VM micro-benchmarks) | **not reproduced, and not evidence**: 12-lane at 128 KiB 0.508 -> 0.407 ns; 1-lane 4.587 -> 3.726; Lambda copy 0.0399 -> 0.0361 ns/B (single-thread cloud wall time, 10-25% drift) |
| o(r) adversary family, k = 16 to 4096 (`out/adv_family_r.txt`) | **r_A = 6, r_B = 8 for every k**. Hamming(L_A, L_B) = 4; p_A = k + 2 vs p_B = 3. The pair differs in r and p, and r does not grow with n, so it cannot witness an Ω(r)-time lower bound |

### 4.2 The checkpoint's counting code on real TRAIN captures (`out/real_train_compare.txt`)

`probe-real` runs the checkpoint's `eval_spi` (X_c and Y_c), `measure_monotone_bucket_entropy` and
`count_psi_k_pieces` unchanged on x1 TRAIN ord 0, 5, 37, 73, 90, 115 (r = 417,259 in total, E0).

| check | result |
|---|---|
| raw psi walk from p == captured T | 6/6 |
| X_c: V, max pieces, D, Lambda, N_frag (suffix fragments) vs W1 `spi/fwd-x1-train-comma.jsonl` | **identical 6/6**. Trie nodes = W1 + 1 on every block (the checkpoint counts the root) |
| SPI exact, Psi_X single cycle, full single cycle, Σ rawlen == n, G1* off | 6/6 |
| probe `cells_fwd` (distinct (L-run, prefix) pairs) vs W1 forward events (psi-piece-cut, origin-tracked cells) | **1.454 r vs 1.867 r (ratio 0.779; per block 0.740-0.802)**. The probe's README "fwd_ev" column is this coarser quantity. The 1.838 r in its prose is W1's |
| probe `cells_bwd` vs W1 origin-tracked cells | 2.205 r vs 3.406 r (ratio 0.647) |
| bounds in the probe's semantics: cells_fwd >= max(r, strict prefixes), cells_bwd >= max(r, N_suffix) | 6/6 |
| dual Y_c / primal X_c | cells_fwd **0.9647** (per block 0.9601-0.9663), trie nodes 0.9547, cells_bwd 1.0202 |
| run-graph edges (L-run ∩ F-piece) = pieces(psi^2) | **equal 6/6**; 1.2204 r (W2: 1.2188 r pooled TRAIN) |
| psi^k pieces, k = 1-4 | 1.000 / 1.220 / 1.372 / **1.506 r** (block 0: 1.000 / 1.214 / 1.360 / 1.490) |
| optimal per-bucket Rice target stream | **6.577 b/r** pooled (6.449-6.678). 40.8 / 42.4 / 48.9 / 46.5 / 111.0 / 45.3 KiB = 1.27-3.47x L1d. Fitting L1d needs <= 4.0 b/r at the mean r and <= 5.47 at the smallest x1 block |

### 4.3 The checkpoint's counterexamples at admissible size, through W2's composed body

`gen_witness.py` writes cases 41-45 in spi--check's synthetic format. T is the reference decode: n psi steps from p,
wrapping on p's cycle. Cases 44-45 use an extended BWT (ω-order of infinite rotations) of two primitive words, so
that psi has one cycle per word. W2's `malformed_run.py` (a copy, same binaries; hashes in `out/pins.txt`) runs the
checked constructor, the unchecked one with a byte comparison, and the checked consumer.

| case | lifted from | n / V / psi cycles | constructor fk and fk2 | consumer (checked) | guard |
|---|---|---|---|---|---|
| 41 | `primal_rle1_count_eq_sep_exact` ("xxxx,": count byte ',' inside a word, 288 + 137 occurrences) | 24,497 / 4,425 / 1 | ok; unchecked bytes identical | **exact** (rle_hits 115 edited words, len 43,613) | none needed: the W2 s3.1 law. W2's case 16 used counts 3, 0 and 'z' only, so this is the first end-to-end count-44 test |
| 42 | `primal_rle1_count_then_three_commas` ("xxxx,,,,a") | 23,917 / 3,987 / 1 | ok | **refuse: G1\*** | G1* (a safe false refusal) |
| 43 | `primal_rle1_four_sep_counterexample` (",,,,\x00") | 23,899 / 4,001 / 1 | ok | **refuse: G1\*** | G1* |
| 44 | `hidden_cycle_counterexample` (a 3,000 B comma-free cycle beside an 18,080 B T1 cycle; p on T1) | 21,080 / 3,000 / 2 | ok; covered_ok = false | **refuse: pieces / psi-cover** | **psi-cover Σ w·rawlen == n**. Psi_X is a single cycle here, so the chase would pass: the sum is load-bearing on an admissible block |
| 45 | `exMulti6_readout_exact_and_guard_refuses` (two cycles, both with commas) | 22,815 / 3,800 / 2 | ok | runner label "MISMATCH": the harness's **oracle** assert `fin == final_n` (ck main.rs:1284; final_n is a CHECK value from T, fk main.rs:1347) fires first (24,148 vs 24,276) | with the oracle value set to the consumer's own (a copy, `patch_final_n.py`): **"chase refused"** (`out/witness_case45_patched.txt`). Guard: chase single-cycle (taken == V) |

### 4.4 Coverage of every adversarial witness by W2 guards

| witness (checkpoint) | W2 guard | status |
|---|---|---|
| hidden cycle avoiding X (Lean n = 4; case 44) | psi-cover Σ w·rawlen == n | covered (also V >= 256 at n = 4) |
| multi-cycle, X on both cycles (exMulti6; probe periodic "abc," x 100; case 45) | chase single-cycle (taken == V); W2 case 1 | covered (case 45 needs the tooling note, s7(d)) |
| corrupt 1-byte L (probe) | psi-cover / chase (W2 cases 8, 9, 19) | covered |
| p >= n (probe) | admission p < n (W2 case 12) | covered |
| comma quartet ",,,,\0" (Lean; case 43) | G1* | covered |
| count byte = ',' (Lean primal "xxxx,a"; case 41) | none needed (word-local law) | exact |
| count ',' + three commas (Lean; case 42) | G1* (false refusal) | safe |
| dual Y_c count-split ("xxxx" \| ",a") | **no W2 guard, and none needed**: W2 is primal | relevant only to a dual consumer, which would need a "previous word ends in a quartet" refusal |
| all-separator 4 KiB | G1* (W2 case 4) | covered |
| absent separator (V = 1), random binary (V = 74), n = 1 | V >= 256 (W2 cases 2, 3, 6, 13, 14, 20) | covered |
| comma-dense 16 KiB (V 5,121, D 11) | exact at 16 KiB; at 200-300 KiB, CAP arena guard (W2 cases 33-36, fk2) | covered |
| o(r) pair (both valid) | none needed (both decode exactly) | not an exactness witness |
| absent-separator off-by-one (trie 8,193 > cells 8,192) | none (a counting definition, the root) | no exactness impact |

**No W2 exactness defect was found.**

## 5. Primitive costs (step 4)

| primitive | value | unit | class | method | complete or fragment | note |
|---|---:|---|---|---|---|---|
| admission all-in constructor | 53.83 | ms x1 | derived (W2 E1 consumer, frozen MODEL) | (110.42 - 9.80)/1.3 - 23.57 = 53.827 | complete budget | re-derived exactly |
| raw 1.0x all-in | 77.05 | ms x1 | derived | 110.42 - 23.57 - 9.80 | complete budget | exact |
| free-constructor ceiling | 79.78 (52.62; W1 +61.4) | ms x1 | derived | 110.42 - 1.3 x 23.57 | ceiling, not a body | correctly labelled |
| break-even per unit (53.83 / unit) | 1.88 an event; 3.46 a run; 2.80 a trie node; 1.44 a Lambda byte; 34.66 a piece (1.553 M max); 62.41 a word | ns | derived, E0 counts | units from W1 TRAIN x 2.03706 | complete (all-in) budgets | match W2 (W2 uses raw pieces 1.577 M: 34.13) |
| after the 22-Ir merge floor | 36.32 ms -> 1.27 an event | ms, ns | derived | 53.83 - 17.51 | budget | W2's 1.02 also subtracts the fixed 6.35 and the guard 0.83: (36.32 - 7.18)/28.58 M = 1.0196 |
| 22-Ir merge floor | 17.51 | ms x1 | derived (W2) | 22/4 x 0.2048 x 15.549 M | **fragment** (merge only) | exact |
| dfs2 per event | 11.07 | ns | E1 (W2) | Cachegrind at i9 geometry, ROI isolated, W2 formula | fragment (walk); W2's total 386.54 is complete | **re-derived** from W2's 24-block per-event counts: issue (76.22 - 2.64)/4 x 0.2048 = 3.767; mispredict 0.5882 x 3.65 = 2.147; chain memory 0.1957 x 2.87 + 0.1921 x 14.0 + 0.0065 x 87.8 = 3.821; other loads 0.1899 x 1.33 + 0.1861 x 4.45 + 0.0086 x 27.9 = 1.321; LL writes 0.0229 x 0.61 = 0.014; **total 11.07** |
| merge3 per run | 4.10 | ns | E1 (W2) | as above | fragment | quoted |
| K-iii per cell | 12.66 | ns | E1 (W2) | as above | fragment | quoted |
| K-T16 lookup floor | 2.00 | ns | VM (prior P11.1, MODEL s6 "1.99-2.08 VM") | prior | fragment (a lookup) | listed, unused |
| L2 random gather (MLP, 10T) | 1.33 | ns | MODEL s2 frozen | atlas | fragment (a load) | used in C4 |
| L3 random gather | 4.45 | ns | MODEL s2 frozen (MLP-inclusive, ~3.15 lanes) | atlas | fragment | distinct note |
| sequential DRAM write (10T) | 0.62 | ns/B | MODEL s2 | atlas | fragment | listed |
| removed visit, links wired | 1.956 | ns | MODEL Correction | - | - | listed |
| "zero-instruction L2 walk" | 38.01 (+17.51 = 55.52) | ms x1 | derived (model) | 28.583 M x 1.33, assuming 1.0 L1 miss an event | **fragment** (memory of a bare walk) | measured 0.78 D1 misses an event (dfs2) and 0.53-0.63 L1 misses an event (W2 rescue): at 0.78 the figure is 29.7 ms. W2's measured-miss walk memory is 74.8 ms |
| dual memory "≥ 50 ms" | ~50 | ms x1 | derived (model) | ~1.6 r x 1.33 + merge | fragment | rough; per-event price gives ~375 ms |
| Lambda copy | 0.0399 (rerun 0.0361) | ns/B | **cloud wall time, not evidence** | 153 KiB warm copy x 2000 | **fragment** (copy only) | 1.49 ms x1 vs W2 E1 0.92 [0.35, 3.67] |
| seq / 1-lane / 12-lane hop at 7 geometries | 0.33-0.66 / 1.95-12.8 / 0.51-1.22 (rerun -10 to -25%) | ns | **cloud wall time, not evidence** | med-3, 1 thread | fragments | E2 may only reject; these are below MODEL prices, so they reject nothing |
| Rice / gamma / varint target bits | 5.99-9.47 toy; real 6.58 (mine) | bits a run | E0 (sizes) | per-bucket optimal k | a size, not a cost | an achievable code length, not a lower bound |
| succinct decode "> 20 Ir an event" | - | Ir | asserted | none | - | unmeasured |

No complete constructor or consumer is priced by the checkpoint itself. Its only complete figures are W2's.

## 6. Ledger map (step 5)

| quantity | checkpoint | W2 | agree | note |
|---|---|---|---|---|
| r, TRAIN x1 | 7,632,909 (65,239 a block) | 7,632,909 | yes | same records |
| r at x1 scale | 15.549 M | 15.549 M | yes | scale 2.03706 |
| forward events, TRAIN | 14,031,173 (W1 `fwd_build.py`) | 14,031,293 (checked dfs2, E0) | yes (+120, 8.6 ppm) | two counters; immaterial |
| events / r, TRAIN / HELD | 1.838 / 1.947 (per block [1.446, 2.136] / [1.229, 2.284]) | 1.8383 / 1.9467 | yes | - |
| events x1 | 28.58 M | 28.583 M (28.648 M exact over 233) | yes | - |
| probe "fwd_ev" (its own semantics) | 1.454 r on real blocks (mine) | W1 1.867 r on the same 6 blocks | **not comparable** | distinct (L-run, prefix) pairs vs psi-piece-cut, origin-tracked cells. The README tables mix the two |
| trie nodes | 1.235 r, 19.21 M x1 (W1, no root) | 1.2354 r | yes | probe +1 a block (root) |
| backward cells | 3.500 r (W1 origin-tracked) | 3.500 r | yes | probe's own 2.205 r: not comparable |
| V/m | 0.2723 | 0.2723 | yes | - |
| pieces | 1.553 M x1 (max), 6,515.8 a block, 0.0999 r | raw 1.577 M; max 1.553 M | yes by definition | max vs raw (34.66 vs 34.13 ns break-even) |
| words D | 3,619 a block, 0.8625 M x1, 0.0555 r | 3,619; 0.863 M | yes | - |
| Lambda | 153.05 KiB a block, 37.35 M x1 | 153.1 KiB; 37.35 MB | yes | - |
| run-graph edges | "1.339-1.587 r" (toy) | 1.2188 r TRAIN | conflict -> resolved | real 6 blocks 1.2204 r = psi^2 pieces |
| dual Y_c saving | "10-17% fewer events" (toy) | - | conflict -> resolved | real 3.5% (6/6 blocks 3.4-4.0%) |
| psi^k pieces | 1.45 / 1.87 / 2.27 r (toy JSON) | - | conflict -> resolved | real 1.220 / 1.372 / 1.506 r |
| tower X_{',:'} events | 12,448,099 TRAIN + 5,092,866 ':' rows | - | not comparable | W2 has no tower body. The X_{',:'} walk alone, at W2's price, is ~281 ms x1 |
| consumer / removed / admission / 1.0x / ceiling | 23.57 / 110.42 / 53.83 / 77.05 / 79.78 | same | yes | quoted |
| constructor / net | 386.54, 393.16 / -422.72, -431.33; K-iii 552.8 / -638.8 | same | yes | quoted |
| ns an event, ns a run | 11.07, 4.10 | 11.07, 4.10 | yes | re-derived (s5) |
| walk budget | 1.27 (after merge only) | 1.02 (after merge, fixed, guard) | yes after the fixed terms | (36.32 - 7.18)/28.583 = 1.0196 |
| working set | W_target 130.2 KiB mean x1 (an r⌈log2 r⌉ array); 4 B a run 255 KiB; distinct 246.5 KiB | B1 1,591 KiB a block (rec 510 + edges 317 + front 765 + ...); Open ~1,464 | not comparable | a fragment floor vs the measured full WS. Consistent (floor << implementation). The checkpoint omits the s4 credit test; W2 grants no credit |
| traffic | none | >= +2.37 B/B | not addressed | gap in the checkpoint |
| distinct | r 117,747; 4 B a run > L2 on 118/119; <= 1.79 ns per Open visit | r 117,886 HELD; 22.65 measured vs 1.794 | yes | quoted |
| memory floor | 38.01 ms (1.0 L1 miss an event) | 74.8 ms at the measured misses (spi--check s3.3); 31.4 ms at the chase price (rescue s3) | not a conflict | the checkpoint's is the weaker model |

## 7. Implications (step 6)

### (a) What this checkpoint invalidates or narrows

1. **Reopen condition (3), "events <= ~0.13 r at 11.3 ns", is unsatisfiable.**
   - Cells refine the L-run partition (`distinctPairs_ge_max` with P₁ = run id). On an admitted, single-cycle block,
     every row lies on exactly one X-path, so events >= r for every separator class.
   - Census per-block minima: forward 1.226 r (',:', HELD) to 1.982 r; backward >= 1.288 r. My recount gives 1.454 r
     even in the coarsest (run, prefix) refinement.
   - W2's own RSF row N1 ("E_fwd >= r for every X") already says this, so CLOSURES W2 row 1 contradicts itself.
   - Condition (3) collapses into (1): >= r events at <= ~1.47 ns.
2. **Reopen condition (1) loses its "L1-resident per-event state" clause.**
   - Any random-access table indexed by run exceeds L1d on 352/352 blocks: at r⌈log2 r⌉ bits it is 2.93-12.36x, and
     the entropy-coded target stream measured here is 1.27-3.47x on 6/6 TRAIN blocks.
   - W2's walk budget of 1.0195 ns an event is already used up by the 20 Ir it allows (1.024 ns at 4-wide), so (1)
     leaves no allowance for any L1 miss. W2 measured 0.78 D1 misses an event (dfs2); the rescue replay found
     0.53-0.63 L1 and >= 0.229 L2 misses an event under any order or layout.
   - So (1) survives only for a schedule whose per-event accesses are L1 hits by construction (streaming or
     bucket-ordered sweeps with no run-indexed gather). That is the checkpoint's own "last reopen condition". The
     one such schedule measured, K-iii, costs 153.6 Ir a cell.
   - The narrowing is derived from E0 sizes and W2's E1 counts, not from a theorem.
3. **Variants closed by the per-event price:** dual Y_c, Rice-coded Psi, tower peeling, Psi^k jumps and the
   permutation-only Psi_X. Each still enumerates >= 0.89 x the forward events, or emits >= 2.7 r pieces, at the
   measured ~11 ns. None needs another wave.
4. **Not invalidated: condition (2)** (<= ~62 ns a distinct word or <= ~34 ns a piece, all-in), the composition
   variant (<= 0.94 ns an induction event), the distinct-regime line, and the F2 copy-phrase frame. Nothing in the
   checkpoint prices or bounds a mechanism whose work scales with words or pieces. The "o(r)" argument, even if
   repaired, would only say that a decoder must read its r-run input, which the all-in budgets already include
   (front 3.10 ms).

### (b) Mechanisms still open in the checkpoint

None that is genuinely different. Its last reopen condition ("a branch-free, non-walk, MLP-saturated exact algorithm
for Psi_X + dictionary without per-event r-table gathers, or all-in < 1.88 ns an event") restates W2's condition (1).
Its alternative factorizations (dual, succinct, tower, Psi^k, permutation-only) are all the separator first-return
map with its interval dictionary.

For the closure synthesis (my reading, not the checkpoint's): condition (2) would need a new premise. Such a
constructor would obtain each distinct word's bytes (Lambda 37.35 MB x1, about 1.44 ns a byte all-in) and its
X-rank image **without one psi step per distinct prefix**. A letter-by-letter speller touches >= 1.235 r trie nodes
(2.80 ns a node all-in), which is condition (1) again. The falsifying experiment: an E0 count on TRAIN of the psi
steps (or LF/select queries) any proposed per-word source needs per distinct word. If it is >= ~43 (the mean word
length), (2) is closed for that source.

### (c) Over-claims

1. "Hard o(r) impossibility … no algorithm can recover exact SPI in o(r) time on arbitrary BWT inputs":
   - in the witness family r = 6 / 8 for every k, and r and p differ within each pair;
   - Lean proves only that two byte lists differ, and the header's `adversary_diff_word` is absent;
   - the true residue ("an exact decoder reads its input") is trivial and does not separate SPI from Open.
   The checkpoint claims no universal inverse-BWT impossibility outright, but "o(r) is impossible in general" in its
   last paragraph reaches beyond its model.
2. "Information-theoretic working-set floor" and "fails L1d residency even at entropy lower bound": the first is a
   fixed-width array and the second is an achievable Rice length. Neither is a lower bound. The census prose
   "3.0x to 12.7x" does not match its own table (2.93-12.36x).
3. "Event lower bound (100% of real Open blocks & all 5 separator classes)": forward data exists for 3 classes. The
   census check re-reads W1's counts, so it is tautological. The Lean lemma is a projection bound whose
   instantiation is not formalised.
4. "Memory floor kills even a zero-instruction L2 walk": it assumes one L1 miss an event (measured 0.53-0.78) and
   has a 3% margin. It is a model, not a bound.
5. "Dual cuts fwd_events by 10-17%", "crossing 1.838 r by k = 3", "succinct 6.0 b/r -> 1.5-2.8x L1d": these hold
   only on toy corpora, in the probe's own cell definition. Real values are in s4.2.
6. "Tower peeling proven dominated by 1.250x": it charges per-row elimination. That is not a lower bound.
7. Lean prose:
   - "spi-consumer s3.1 is sound for primal X_c (machine-checked)" rests on 4 `decide` instances of <= 9 bytes;
   - "general word-local RLE1 soundness" is proved only for w₁ = exactly the 5-byte token;
   - `tower_one`'s word conjunct is reflexivity;
   - `spiReadout_eq_psiWalk` does not relate psi to L or the walk to T;
   - three announced theorems do not exist, and the "#eval checks" are `decide` theorems.
8. "233+119 real Open-block census verification": a re-aggregation of this campaign's records, not a recount. My
   6-block recount confirms the records.

### (d) Corrections W2's records need

1. **CLOSURES W2 row 1, reopen (3).** Drop it, or restate it as "(1) at >= r events": events >= r for every
   separator class on every admitted block (W2's own RSF N1; this checkpoint's `distinctPairs_ge_max`; census minima
   1.226 r forward and 1.288 r backward). "Events <= 0.13 r" cannot occur.
2. **CLOSURES W2 row 1, reopen (1).** "L1-resident per-event state (records <= ~4 B a run)" is internally
   inconsistent: 4 B a run is 255 KiB, which is L2. No run-indexed table fits L1d on any block: 130 KiB mean at
   ⌈log2 r⌉ bits, and 41-111 KiB entropy-coded at 6.58 b/r. Restate it as "per-event accesses L1 hits by access
   order (no run-indexed random gather), <= ~20 Ir, ~0 mispredicts". With 20 Ir = 1.024 ns against a 1.0195 ns walk
   budget, the condition has no memory allowance at all.
3. **spi--check malformed runner.** It classifies the E1 harness's **oracle** assert (ck main.rs:1284,
   `fin == final_n`, where final_n is a CHECK value computed from T) as MISMATCH. On a block whose psi has two cycles
   that both hold X rows, and whose cycles' RLE1 expansions differ, that assert fires before the chase. The consumer's
   own chase then refuses (case 45). Classify oracle asserts separately and add case 45 to the malformed set. A
   production consumer has no oracle final_n.
4. **spi-consumer s3.1** lists the G1* false refusals as "3 commas at T[0] or across the cyclic wrap". Add "a count
   byte ',' followed by three commas" (case 42; zero corpus incidence; safe).
5. **spi--check s6.1.** No malformed case tested count byte = ',' end to end (case 16's counts are 3, 0 and 'z').
   Case 41 here is exact: 425 occurrences, 115 edited words. Record it as an exactness witness.
6. **spi--check s6.4.** Record that psi-cover Σ w·rawlen == n is load-bearing on an admissible block: in case 44,
   with V = 3,000, Psi_X is a single cycle and a 3,000 B comma-free psi cycle is hidden.
7. Minor: TRAIN forward events are 14,031,173 (W1 fwd_build) vs 14,031,293 (W2 dfs2). Cite which counter a ledger
   line uses (8.6 ppm, immaterial).

## 8. Counterevidence and biases

- The real-block recount covers 6 TRAIN blocks (r = 417,259), including the largest TRAIN block (ord 90,
  r = 136,178). Pooled ratios match W1/W2's 117-block pools where both exist (edges 1.2204 vs 1.2188 r), but the
  dual's 3.5% and psi^k's 1.506 r are sample figures.
- The Rice rate is one code's length. A better code could go below 6.58 b/r, but reaching L1d needs <= 4.0 b/r at
  the mean r, and any decode adds Ir to a walk that is already 7x over budget.
- Cases 41-45 are 21-24 KB synthetic blocks: admissible (V >= 256), but small. They test guards, not prices.
- The case-45 patch alters only an oracle value in a copy of the SPI1 file. The consumer code and binaries are W2's
  unchanged.
- I did not read HELD captures. The checkpoint's HELD and distinct figures come from committed W2 records and
  reproduce through its census.

## 9. Open questions

1. Is there an exact source for whole distinct words (condition 2) that needs O(1) psi/select queries per word
   rather than one per byte? If not, condition (2) reduces to (1). The falsifying E0 count is in s7(b).
2. A true lower bound on the run-graph target stream (for instance Σ_b log2 C(r, e_b) per F-bucket, or the
   block's entropy) would turn the L1d statement from "every known code" into a bound.
3. Can the general word-local RLE1 law under G1* be proved in this Lean model? That needs a G1* definition and a
   seam lemma. It would replace four instances with a theorem.
4. The checkpoint gives no traffic or s4 analysis for its succinct variant. A smaller table could lower W2's
   +2.37 B/B, but no constructor exists to carry it.

## 10. Files

`waves/W2/ag-reconcile/ag-spi-math-basis/`:
- `out/lean_compile.txt`, `out/lean_audit.txt`, `out/lean_grep.txt`;
- `out/census_bounds.{md,json}`, `out/census_rerun.log`;
- `out/probe_rerun.txt`, `out/real_train_comma.jsonl`, `out/real_train_compare.txt`;
- `out/witness_gen.txt`, `out/witness_w2_body.jsonl`, `out/witness_case41_detail.txt`,
  `out/witness_case45_patched.txt`;
- `out/adv_family_r.txt`, `out/pins.txt`;
- `lean/`, `scripts/`, `probe/`, `probe-real/`.

Synthetic blocks regenerate with `gen_witness.py` (seed 4110).
