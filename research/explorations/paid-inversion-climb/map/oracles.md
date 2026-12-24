# Map: exactness oracles and proof machinery

Mapping worker report for `explore--paid-inversion-climb`, 2026-12-24 (UTC). Checkout `10ffe9de12`
(origin/master, 2026-12-24T14:26:53Z). Read-only: no test, cargo build, Lean check or timing was run
for this map. One probe had a side effect outside the campaign tree, recorded in §7. References are
`path:line` at this checkout. Paths are relative to `/home/user/mibz2` unless they start with `/`.

## 0. Findings in brief

1. **The Lean library builds and contains no `sorry`.** The local `research/lean-bwt` tree
   (`b08828f38de1`) is byte-identical to the tree at `a216de665f`. That is the last upstream commit
   touching `research/lean-bwt` (2026-12-22, the LiteralMonotone lemma). CI's `lean-docs` job built
   that tree with `lake build LeanBwt` and reported success: job 157934502404, build step
   18:48:09–18:52:02Z, via `docs/scripts/build_lean_docs.py:11,106,141`, which uses `check=True`.
   A grep finds no `sorry`, `admit`, `axiom` or `native_decide` token outside one doc comment in
   NestedRef. Lean only *warns* on `sorry` and the docs build does not fail on warnings, so the
   zero-sorry status rests on that grep and on the journal record of 0 warnings at 1,881/1,881 jobs
   (`docs/journal/2026-12-20-backward-observability.md:81`). **There is no Lean toolchain here**:
   `command -v lean lake elan` returns 1 and `~/.elan` does not exist.
2. **"Any subset containing the mark gives a valid tour" is proved for arbitrary permutations.**
   - `subsetTourWords_spec` (`LeanBwt/TwoStepSelection.lean:80`): for any π, L, subset R and start
     x ∈ R, n first-return steps yield ≥ n symbols, and symbol u is `L (π.symm^[u+1] x)`.
   - With π = `lf L` this is exactly the Ψ walk that `invertBWT_eq_walk` (`Inversion.lean:463`)
     identifies with the inverse. That holds for any column, so periodic and multi-cycle blocks
     are covered.
   - `subsetTour_bwt` (`TwoStepSelection.lean:117`) is the specialisation to real BWTs.
   - What is *not* proved for a non-prefix R is a representation: `Represents`
     (`Elimination.lean:295`) is tied to `activePrefix n m`.
3. **The tower law and general contraction semantics are proved.**
   - `firstReturn_subset_one`/`_two` (`FirstReturn.lean:161,180`) cover one-hop and two-hop
     composition for T ⊆ S.
   - `nested_returnWord_exact` (`NestedRef.lean:140`) covers any T ⊆ S: the T-word is the expansion
     of S-tokens.
   - `twoStepLitElim_valid` (`TwoStepSelection.lean:177`) covers independent literal sets, and
     `intervalCut_valid` (`RankGapIntervals.lean:29`) gives a constructive sufficient condition.
4. **Conservation laws limit what subset choice can save.**
   - `sum_firstReturnTime_eq_card_of_singleCycle` (`NestedRef.lean:238`): on a single cycle the
     return times over any non-empty T sum to n. Every subset tour therefore spells exactly n
     bytes, and per-byte floors (first touch, CRC, stores) cannot be removed by changing S.
   - `nestedRef_chases_eq_m1` (`NestedRef.lean:299`): nested references cannot reduce level-1
     dereferences below m₁.
5. **A block-level specification covering RLE1, CRC, the primary index and fallback exists, but
   outside CI.**
   - `research/composition-probes/decoder-algebra/Decoder.lean`: `crcByte` :60, `settle`/`finish`
     (`.unfinished` when the streak is 4 at the end, `.crc`), `consume` :85, `route` and `route_eq`
     (Open = walk for every column, with the comment "never assume a single cycle"), `downstream`
     (`.error .primary`), and `decode_eq`.
   - `Settlement.lean`: `consume_eq` :106, `crc_affine` :158, `shift_crc` :172.
   - `Lanes.lean`: `lane_law` :99 (any segment lengths summing to k equal the serial
     read, RLE1 and CRC) and `follower_law` :114.
   - Its `check.sh` compiles with `-DwarningAsError=true` and fails on `sorryAx|_native|ofReduceBool`.
     No CI job runs it.
6. **The executable oracles, by scale:**

   | oracle | cases |
   |---|---:|
   | Python DSL exhaustive suite (`blocks.exhaustive_suite`) | 4,476 |
   | `b5.rs` every small column at every row | 111,438 |
   | `checks.rs` `all_port_arrows` | 26,135 column/mark/threshold triples × 6 audits |
   | `emit_matches_reference` random emissions | 200,000 |
   | `tests/decode.rs` crafted blocks against libbzip2 | 300 |
   | `lean_verify.py` small-block cases (committed results) | 22 |

   Also: the 233-block censuses, three pinned corpus SHA-256s, `examples/fuzz.rs` in 7 modes,
   `moonshot check` and the Miri suite.
7. **Critical route caveat.** On this 4-vCPU VM the public `decode_parallel` never takes the direct
   route. The thresholds are `DIRECT_FROM_CORES = 8` (`src/parallel.rs:3611`) and
   `whole_output_workers_here` (:3684–3692). It also returns None under a forced plan, and that is
   the only way fuzz reaches `decode_parallel`: the pipeline shape `PipeShape::Whole` runs under
   `with_plan(PIPELINED_PLAN, …)` (`tests/common/mod.rs:807`). The service `Whole` shape (:1051,
   which would substitute the i9 machine) is not in `service_candidates()` (:1088–1113, explicit
   shapes only). So **no fuzz mode exercises the direct route**.
   - A whole-call SHA check through the public API therefore tests the production pool, not the
     direct route.
   - Use `parallel::with_machine(Machine::of(10, 2, 20 << 20), ..)` with
     `observe_builds(..).1.is_empty()` (`tests/kernel_routes.rs:66,83–89`), or
     `parallel::with_general_from(1, ..)` (:3646), or call `attempt_budget` in-crate and assert `Some`.
8. **Direct-route semantics hide refusals.** `attempt_budget` returns the exact bytes or None on
   *any* refusal (`src/placed/contiguous/budget.rs:43–55`), and `decode_parallel` then redoes the
   whole call in production (`src/lib.rs:1261–1266`).
   - Exact output does not prove that the body ran.
   - One refusal on a Wikidata block costs a full production decode.
   - Only CRC (2⁻³² per block) stands between a wrong speculative body and wrong output. CRC is not
     an exactness oracle.
9. **Missing tooling locally:** Miri (no nightly with the `miri` component), `perf` and `just`.
   valgrind is present at `/usr/bin/valgrind`. The rustup toolchains are `stable` and `1.99.1`,
   pinned in `rust-toolchain.toml`.

## 1. Lean: toolchain, how it runs, what is proved

### 1.1 Toolchain and checking routes

- **Pins:** `research/lean-bwt/lean-toolchain` = `leanprover/lean4:v4.37.1`. `lakefile.toml` requires
  mathlib at rev `v4.37.1`, with `maxHeartbeats 200000` and `autoImplicit false`.
- **Size:** `LeanBwt.lean` imports 28 modules, 9,375 lines in all.
- **CI:** `.github/workflows/site.yml` job `lean-docs` runs only when `research/lean-bwt` changes.
  It calls `docs/scripts/build_lean_docs.py` (`lake exe cache get`, then `lake build LeanBwt`, then
  doc-gen4 Path B). The PRs that change Lean get the check; the campaign does not push, so it
  cannot use this route during rounds.
- **Local install route (not run):**
  `curl -fsSL https://elan.lean-lang.org/elan-init.sh | sh -s -- -y --default-toolchain none`,
  then `cd research/lean-bwt && lake exe cache get && lake build`. The Mathlib cache is several GB;
  56 GB are free on `/`.
- **`research/cost-map/lean_verify.py`** (478 lines) evaluates Lean directly against a Python port of
  `FlatSliceElim::<Narrow>::eliminate::<false>`.
  - It writes a program using `mkIET`, `runOfCol`, `runAux` and `checkWF`, puts `~/.elan/bin` on
    PATH (:417), and runs `lake env lean --run tmp.lean` in `research/lean-bwt` (:424–425).
  - It compares steps, selfClose/botWins/topWins/equal, removedPerStep, zorichBatches,
    readoutTourLength and spelledLength against `LeanBwt.elimToWidth`.
  - Cases: 18 `ofColumn` cases (banana, mississippi, abracadabra, periodic `abababab` at targets
    0/1/2/4, a 27-byte Wikidata JSON, a 43-byte pangram) and 4 Open-aux cases.
  - Output: `research/cost-map/results/lean-small-block-check.tsv`, committed, 22/22 `exact_match`
    true. The periodic targets t0–t2 end with `final_m = 0`: selfClose removed every cycle.
  - It cannot run here without elan.
- **`research/composition-probes/decoder-algebra/check.sh`** is the strictest checking pattern in the
  repository:
  1. `lake build` in `lean-bwt`.
  2. `lean -DwarningAsError=true` on 14 files.
  3. `lean --run Export.lean`.
  4. Fail on `sorryAx|_native|ofReduceBool` in the export.
  5. If `Observability` is absent, it imports that tree at pin `998e47f1`.

  Reuse this pattern for any new campaign theorem.
- **Anneal** (Rust-to-Lean) was trialled on the eliminate kernels
  (`docs/journal/2026-12-19-anneal-trial.md`). It produced a qualified receipt for an extracted
  `#![no_std]` crate. Its verdict (:123–131) is that it cannot replace B5 review: correspondence
  with `src/`, aliasing, the outer loop and malformed-input parity all stay outside the proof.
  `AnnealBridge.lean` and `WordIETMirror.lean` link that receipt to `LeanBwt.elimToWidth`.

### 1.2 `research/lean-bwt/LeanBwt` module survey

Conventions: `lf L` is LF (backward). `(lf L).symm` = `Tuple.sort L` is Ψ (forward).
`firstReturn π S` is the induced map LF_m, an `Equiv.Perm S`. `returnWord` is the forward-order list
of labels of one excursion. `FCol L i = L (Tuple.sort L i)`. Unless marked, a result holds for
arbitrary π or arbitrary columns L.

| module (lines) | main definitions and theorems (line) | a new operation can inherit |
|---|---|---|
| BWT (286) | `rotation`, `bwtPerm`, `bwtLast`, `bwtOrigPtr`, `lf` (:56); `lf_lt_lf_iff` :61; `lf_val_eq_count` :85; `lf_step_eq_add_one` :118; `lf_const_run_translate` :140 (LF translates a constant run); `rotation_bwtPerm_lf` :207; `bwtLast_iterate_psi_origPtr` :248 (`bwtLast t (Ψ^[j+1] origPtr) = t j`). Doc: RLE1 sits outside; MTF, RLE2 and Huffman sit before `bwtLast` | the reference semantics of the inverse; run translation (strip/band arithmetic) |
| FirstReturn (277) | `exists_return` :30; `firstReturnTime` :41 (`Nat.find`), `_pos` :46; `iterate_firstReturnTime_mem` :51; `iterate_notMem_of_lt` :56; `firstReturnTime_eq_of_spec` :62; `firstReturn_symm_comp` :97; `firstReturn` :116 (inverse = first return of π.symm); `returnWord` :126, `_length` :132, `_getElem` :137, univ lemmas :144–154; **`firstReturn_subset_one` :161, `firstReturn_subset_two` :180** (tower law for T ⊆ S: same time, image and word if the S-image is in T; summed times and concatenated words across one skipped S-row); `firstReturnTime_eq_minimalPeriod_of_fixed` :229; `returnWord_fixed_getElem` :247 | induced maps for **any** S and any π; composition across nested subsets; the vocabulary of every subset or contraction candidate |
| IET (698) | `locate`, `startOf`, tiling lemmas; `WordIET` :180 (top/bot orders, widths, words); `WellFormed` :196; `totalWidth`, `flip`, `eval`, `wordAt`; `eval_flip_eval` :247; `toPerm` :263; `ofColumn` :280; `ofColumn_wellFormed` :350; `ofColumn_totalWidth` :377; `ofColumn_wordAt` :419; **`ofColumn_eval_eq_lf` :533** | the run-level IET of any column is LF |
| Elimination (1075) | `insertAfter`; `step` :162 (selfClose / botWins / topWins / equal); `activePrefix` :289; **`Represents` :295** (wf, `width_le`, `eval_eq` = firstReturn on `activePrefix n m`, `wordAt_eq` = returnWord); `ofColumn_represents` :305; `step_wellFormed` :317; `step_word_pos` :393; `step_totalWidth` :429; `step_eval_wordAt` :912; **`step_represents` :935**; `selfClose_eval_eq` :976; `selfClose_orbit` :1002; `preimage_in_removed_suffix` :1020; `wordAt_length_le_step` :1065 | right-end Rauzy–Veech elimination preserves "represents the first return to the prefix [0,m)". **Prefix only**: a non-prefix retained set needs a new invariant |
| Inversion (483) | `tourWords` :34; `tourReadout` :43; `startOffset` :49; `startRow` :54, `_spec` :61; **`tourReadout_eq_walk` :165**; `tourReadout_startRow_eq_walk` :214; **`tourReadout_bwt` :229**; `elimToPrefix` :245, `_spec` :270, `_zero_fixed` :339; `readout` :370; `tourReadout_of_fixed` :403; `invertBWT` :450; **`invertBWT_eq_walk` :463** (any column: `L(Ψ^[j+1] origPtr)`, so a periodic block is the walk repeated); **`invertBWT_bwt` :478** | the tour from any represented prefix equals the walk; the start-row and offset construction for a primary outside the prefix |
| Cost (898) | `StepKind`, `stepKind`; `rowsRemoved`, `_eq_min` :78, `_pos` :89, `step_totalWidth_add_rowsRemoved` :105; `step_top_length` :135; `ElimCost`; `elimToWidth` :219, `_spec` :253; `steps_eq_sum_cases` :306; `removed_sum` :313; `ofColumn_removed_sum` :322; `steps_le_removed_sum` :340; `piece_count` :350; **`elimToWidth_represents` :358**; `zorichBatches`, `_le_length` :405, `_ge_nonStrict` :421; `tourLength` :451; `readoutTourLength` :465; `spelledLength` :471; `tourReadout_eq_take_tourLength` :520; `spelledLength_eq` :536, `_bwt` :546; `tourLength_eq_totalWidth_of_singleCycle` :791 | exact count identities for elimination (steps, removed rows, Zorich batches, tour and spelled lengths); compare a body's census counts against them |
| TwoStepSelection (721) | `subsetTourWords` :44; **`subsetTourWords_spec` :80** (any π, L, R, x ∈ R); **`subsetTour_bwt` :117** (any R ∋ `bwtOrigPtr`: `take n` = text); **`IsTwoStepLitElim` :142** (subset, not_mark, lit_in, lit_out, indep); `firstReturn_eq_one_of_mem` :151; **`twoStepLitElim_valid` :177** (R = S∖E: rows keep their word, or skip one eliminated literal with word `[L y, L z]` and time 2); `fwdReturn`, `oracleState`, `oracleAltElim`, `_isTwoStepLitElim` :336; `bwtFirst`/`bwtSecond`/F2 lemmas :396–404; `oracleAltElim_not_local_LF` :609 and `_ne_any_LF_pred` :643 (witness `$abxab`: no predicate of (L, F) or L-runs computes the oracle); `bipartite1Elim` :661, `_isTwoStepLitElim` :666, `_zero_hole_pred` :682; `debruijn2Elim` :689, :696, :713 | **any retained subset holding the mark inverts correctly**; a ready validity certificate for independent literal contractions; two always-valid local selections (1-gram and 2-gram bipartitions) with hole-free predecessors; a proof that the alternating oracle is not local |
| RankGaps (239) | `Piece`, `Node`, `gap`, `order`, `order_eq` :50; `arena`, `arena_eq` :80; `thin`; `image_rank` :92; `scatter_rank` :156 (a stable scatter's image coordinate = thin width of smaller bytes + same-byte counter); `runs`; `split` (primary split); `Counts`, `count` :225 | the rank-gap arena and scatter addressing |
| RankGapIntervals (92) | `eligible` :23; **`intervalCut_valid` :29** (H ⊆ eligible, E ⊆ H, `π x ∉ H` for x ∈ E ⇒ `IsTwoStepLitElim`); `Row`, `groups`, `prepare`, `cut`, `cost`, `counts` | a constructive, interval-local certificate for literal contraction |
| LiteralMonotone (69) | `psi_m_eq_psi_of_forward_literal` :27; `psi_m_strictMono_on_literal_bucket` :40; `no_descent_between_adjacent_literals` :61 (any S) | Ψ_S is monotone on forward-literal rows within an F-bucket (merge and scatter shortcuts). Independently reviewed in psi-closure-decay |
| MathBridges (416) | `FCol` :44; `lf_preserves_F` :48; `literal_returnWord_eq_F` :55 (any S); `first_emitted_byte_eq_F` :73; `returnWord_head_eq_F` :81; descent and transPieces bounds :120–147; `cyclicBreaks_shift` :217; `EdgeClass` counts :261–309; `packedEdgeBytes`; `monotone_FCol` :332; bucket factorisation :337–411 (`bridgeI_lfm_exact`; 24-bit pack when F-buckets are < 2^15) | literal words are F-determined; the first emitted byte is F; exact packing bounds |
| NestedRef (372) | `RefWord`, `expandRef` and its monoid laws :38–56; **`nested_returnWord_exact` :140** (T ⊆ S: level-2 word = `expandRef` of level-1 tokens); **`sum_firstReturnTime_eq_card_of_singleCycle` :238** (Σ_T times = n); **`nestedRef_chases_eq_m1` :299** (dereferences over one level-2 tour = m₁); `expandIET`; `refWordIET_wordAt_expand`; `refWordIET_step_expand` :329 | contraction to any T ⊆ S without expanding bytes; **conservation**: spelled bytes = n for every subset; nesting saves hops but not dereferences |
| BigLeaps (375) | L01–L14. Substantive: `directBandScatter_exact_per_byte` :211, `directBandScatter_writes_eq_m` :230. Monoid laws: `laneSplitCRC_homomorphic` :259, `dictCRC_homomorphic` :272. Near-tautological (do **not** cite as mechanism proofs): `tiledFront_saves_all` (traffic defined as 0), `indepSetContraction_exact` (arithmetic), `dictRLE1_clean_compose`, `thinRun_widths_sum_eq_m`, `nonOpenPartition_total` | per-byte band scatter exactness; associativity of lane summaries |
| LawAwareMath (314) | `dualStreamStep_eq`; u16 LUT packing; L1d fit facts; `affineMtfApply_eq_mtfMove` :106; `dualMtfStep_eq`; `wordIET_strictStep_symm` :178 (ℤ2 mirror); `b2_left_end` witness; `prefixPass1_eq_serialPass1` :227; `spellStream_lit_append` :264; `clusteredAnchors_concat_eq` :296 (trivial, h ⇒ h); `rle1Quartet_adj_eq` :310 | front-end (MTF) algebra, left/right mirror symmetry of elimination, prefix pass-1 equivalence |
| AnnealBridge (366), WordIETMirror (140) | a Mathlib-free mirror, SHA-matched to the Anneal receipt; `toWordIET_step` :163; `toWordIET_elimToWidth` :331; `mirror_step_represents` :340; `mirror_elimToWidth_represents` :352 | the only Rust↔Lean link (`eliminate_narrow_raw`, extracted crate) |
| HillClimbCounts (318) | count conservation (`inlinePutCountsOf_total`, `sealBandCountsOf_total`); `inline7_concat_eq`, `packLE` bounds; `mtfStep`, `pair_rot_eq` :187; `firstLongPartition_eq` :223; bm8/v6c bounds; i1b stripe lemmas | seal and put count identities for auditing censuses |
| CarriedFacts (346), AdditionalFacts (166) | trace-count definitions, cross-checked by `research/composition-probes/carried-facts`; AdditionalFacts: `shared_test` :87, `ramp_of_span` :109, `tail_bytes` :152 | count identities only |
| CertifiedInterior (91) | `count_le_ideal`, margins, `keep`, `triple_iff`, `clean_iff`: skipping RLE1 quartet comparisons inside clean words; CRC input bytes unchanged | RLE1 detection shortcuts inside certified-clean words |
| TicketWire (204) | `Clip`, `edge`; `split` :35; `wire_iff` :87; fence lemmas :102–123; `valid_of_between`; `wire_of_counters` :165; `packed_fields` :180 | counter-based link wiring |
| Observability/Basic (92) | `ObsEquiv`, `IsCoarsestQuotient`, `PushbackLaw`, `StepCongruence` | the quotient framework |
| Observability/Pass1Induction (322) | GapProfile soundness; `dropped_zero_gaps_not_sound` :251; `mtfToDomGap_eq_scanDom` :294; `rawRunRecordCount_eq_merged_add_w127` :310 | what pass-1 may forget |
| Observability/InductionWiring (388) | **`tourReadout_eq_of_sameFuncView` :59**; `funcView_isCoarsest` :88; `listBandMaps_mergeCoherentBands` :166; `dead_tape_strict_gap_witness` :372 | any two IETs with the same functional view give the same tour (a free re-representation of bands and links) |
| Observability/WiringChase (138) | **`orbitOutput_conj` :71** (any relabelling σ of wired nodes preserves output); **`orbitOutput_off_orbit` :82**; `orbitOutput_isCoarsest` :105; `orbitOutput_not_coarser` :114; `contraction_drops_retained_count` :124; `contraction_strictly_reduces_m` :131. The header (:20) names `contract_conserves_output_drops_m`, which **does not exist**: only the cardinality arithmetic is proved, and output preservation comes from `twoStepLitElim_valid` plus `subsetTour_bwt` | node renumbering and layout freedom of the chase; edits off the marked orbit are irrelevant |
| Observability/ChaseSpelling (148) | spellTape relabel, unused-dict and `merge_two` invariance; `spellTape_isCoarsest`; `unrleList` (mirrors `unrle_scalar`); `rle1_collision_n10_valid`; `rle1_collision_n5_unfinished`; `preRLE1_strictly_finer_than_postRLE1` | dictionary relabelling of spelled words; RLE1 collision witnesses |
| Observability/FrontRigidity (116) | `bwt_pair_injective` :29; `bwt_pair_not_coarser` :40; `column_distinct_separable` :56; `sorted_col_separable_by_origPtr` :70; `mtf_list_rigid` :93 | no quotient of (L, primary) or of the MTF list is free |
| Primitives/Catalogue (195) | `exclusivePrefixSum`, `filterPack`, `segmentedScanAdd`, `mergeSorted`, rank/select, wavelet, `gapProfile_sum_add_thick` :157, `isRle1Quartet`, `pointerJump`, `fseStep`. Compiled in CI lean-docs on #3839 (`docs/journal/2026-12-21-primitive-catalogue.md:8`) | specifications of standard bulk primitives |

### 1.3 Lean outside `lean-bwt` (61 `.lean` files repo-wide; the ones checked have no `sorry`)

| file | main results | use for the campaign |
|---|---|---|
| `research/composition-probes/decoder-algebra/Decoder.lean` (168) | `Error` :9 (`weight`, `tooLong`, `symbol`, `missingEnd`, `primary`, `unfinished`, `crc`); `Block`; MTF `step`, `front`, `mtf`; `crcByte` :60 (MSB-first, poly 0x04c11db7); `Sink`, `emit`, `settle` (RLE1 count after 4 equal), `finish`, `consume` :85; `walk`; `State := WordIET ℕ ℕ`; `wire := flip.eval`; `chase`; `spell`; `spell_chase`; `pass1`, `induce`; `initial`; `read`; `route` (Open, with the plain walk as total fallback "never assume a single cycle"); `route_eq`; `roundtrip`; `downstream` (primary < length, else `.error .primary`); `decode`; `decode_eq` (Open decode = plain decode for every block) | **the block-level specification** a replacement of `read` or `induce` must preserve, covering the primary check, RLE1, unfinished runs and CRC |
| `.../decoder-algebra/Settlement.lean` (176) | `Phase` (idle, one … count); `Transfer`, `assoc` :31; `act`, `append` :48; `one_step` :67; `implements` :77; `observe`; `check`; **`consume_eq` :106**; `bit_linear` :132; `bits_linear` :152; **`crc_affine` :158**; **`shift_crc` :172** | exact RLE1-and-CRC settlement as a phase machine; CRC affinity (the basis for lane CRC combination) |
| `.../decoder-algebra/Lanes.lean` (157) | `offer`, `compose`, `compose_offer` :18; `segment`, `segment_eq` :30; `splitChase` :37; `itinerary`, `ordered_eq` :56; `Slice`, `pooled` :81; `slot_order` :90; `run`; **`lane_law` :99**; `follow`; **`follower_law` :114**; `cuts_sum` :136; `joins` :140; `joins96` :146; `sink_eq` :153 | **the citation for lane- or anchor-split chase with fused RLE1 and CRC**: any segment lengths summing to the tour length, joined in order (or in follower order from out-of-order records), give the serial result |
| other decoder-algebra (Laws 158, Separation 216, Synchronize 93, Stream 93, TapeAudit 96, FlatPairs 268, GraphView 27, Program 237, PaidPairs 283, Audit 59, Refinements 81, Export 262) | fold fusion, ordered splitting, data refinement ("No commutation of CRCs"); minimality of the settlement observer; paid pair representation (PaidPairs retains every `ElimCost` branch); the export of a ground rewrite relation | read by header only |
| `research/explorations/bounded-inversion/Bound.lean` | `collision` :23; `periodReads` :42; `cellReads` :83; `area` :155; `rent` :171; `spaceTime` :182; `cross`; **`balance` :194, `quarter` :203, `independent` :226, `totalRows` :232** (with a 2-colouring, false→true edges are independent; under the half condition a level loses ≥ ¼; levels shrinking by ¾ cost ≤ 4n rows); `producers` :246 | the combinatorial basis for **colouring or list-contraction inversion** (removal by independent sets); read lower bounds from the period (README: all but ≤ 8 aligned column lines forced on the 233 blocks; ×4 ledger 19.293 → 23.540 ms) |
| `research/explorations/decoder-floor/Floor.lean` | `replay` :26; `necessary` :36; `attainable`; `packing` :67; `delivery` :98; `deliverable` :111; `exactWrites` :128; `requiredBits` :142; `checkedField` :156; `eobHit` :175; `allFlips` :211; `everyBit` :216 | lower bounds: 733,009 of 740,934 aligned input cells on ×4 are compulsory; with fresh output that is 14.541 ms of active CPU at ×4 (README) |
| `research/permutation-product-probes/alphabet-dag-literal-contraction/AlphabetDagElim.lean` (imports LiteralMonotone) | `dagOrderElimLitIn_subset` :44; `dagOrderElim_growth` :51; `_bound` :66; `_no_full_cycle` :79; `dagOrderElimLitIn_no_full_cycle` :90; `same_if_incoming_literal` :106; `afterNonliteral_growth` :116; `afterNonliteral_cycle` :139; `lf_pow_order` :152; `psi_m_strictMono_of_eq_return_word` :166; **`order_of_equal_words` :182**; **`colex_lf_pow_iff` :208**. `verify_theorems.py` panels: 112,568 and 102,396 cases, 0 violations | **non-literal (alphabet-DAG-ordered) contraction** on any S; order preservation for equal return words (co-lex) |
| `research/composition-probes/fenced-prefix-links/Fence.lean` (imports LeanBwt.Cost) | `min_add` :19; `missing_gap` :34; `frame` :38; `exterior` :49; `pin_visible` :64; `hidden` :67; `balance` :79; **`path_cap` :93** (first-return time to heads ≤ max 1 (layer x)); **`cost_partition` :119** (from `Represents`); `solve_until` :151; `live_step` :179 | layered or fenced subsets with bounded return time |
| `research/permutation-product-probes/gap-unimodular/Gap.lean` | `interval` :19; `placed` :52; `missed` :73; `integralInverse` :105 | integral gap labelling, a unimodular inverse |
| `research/explorations/representation-programme/Affine.lean` | `recordLF` :10; `recordPsi` :14; `splitCursor` :20; `packed` :25; `moveHint` :30; `bucketFilter` :45; `levelStable` :56; `matrixStable` :64; `massCount` :100; `matrixMass` :108; `bias32` :115; `segmentWork` :137 | run-record LF and Ψ algebra, wavelet-level stability |
| others (`composition-probes/implicit-first-link/Adjacent.lean`, `ordered-phrase-column/Ordered.lean` (511 lines, monotone phrase columns), `rank-gap-streams/Verify.lean`, `carried-facts/Verify.lean`, `psi-closure-decay/lean/LiteralMonotone.lean`) | headers only | — |

### 1.4 Which theorems back which candidate class, and what is missing

| candidate class | cite (mathematical basis) | new theorem needed before a body relies on it |
|---|---|---|
| **subset choice** (a retained set R other than `[0,m)` ∪ {primary}: by bytes, contexts, F-buckets, layers) | `subsetTourWords_spec` (TwoStepSelection:80) with `invertBWT_eq_walk` (Inversion:463), for any column; `subsetTour_bwt` (:117); conservation `sum_firstReturnTime_eq_card_of_singleCycle` (NestedRef:238), with all 233 Open blocks single-cycle (census asserts "one cycle": `synth-operation-holes/census/src/bin/adjacent.rs:61`, `twins.rs:59`, `twinscreen.rs:55`); `literal_returnWord_eq_F`, `returnWord_head_eq_F` (MathBridges:55,81); LiteralMonotone :40,:61; `path_cap` (Fence:93) | a `Represents`-style invariant for a **non-prefix** R (the induced map on a union of intervals, re-indexed by rank, is still an IET, but its piece-count bound and the Rust representation are unproved); start row and offset when the primary's orbit leaves R (the analogue of `startRow_spec`); a multi-cycle statement for the body's own route (else fall back as `route` does) |
| **contraction** (removing E ⊆ S∖{mark}, in one step or by levels) | validity for any T ⊆ S: `nested_returnWord_exact` (NestedRef:140), `firstReturn_subset_one/_two` (FirstReturn:161,180); certificates: `IsTwoStepLitElim`/`twoStepLitElim_valid` (TwoStepSelection:142,177), `intervalCut_valid` (RankGapIntervals:29), `bipartite1Elim`/`debruijn2Elim` (:661–713), AlphabetDagElim (:44–208); level cost: Bound `independent`/`quarter`/`totalRows` (:226,203,232); token words: `refWordIET_step_expand` (NestedRef:329); limit: `nestedRef_chases_eq_m1` (:299) | correctness of the **algorithm** that computes the contracted map and words (pointer jumping or list contraction to T; k-step chains; non-literal eliminations composed with F-order), not of the semantics; an IET or piece-count bound after contraction; a statement composing contraction with RLE1 and CRC settle (else cite `lane_law` on the final tour) |
| **re-representation** of bands, links or tape (relabelling, layout, quotients) | `tourReadout_eq_of_sameFuncView` (InductionWiring:59); `orbitOutput_conj`, `orbitOutput_off_orbit` (WiringChase:71,82); ChaseSpelling relabel and merge invariance; limits: `FrontRigidity` (:29–93), `dropped_zero_gaps_not_sound` (Pass1Induction:251) | none for semantics, if the new representation has the same functional view; a refinement lemma linking the new layout to `SameFuncView` |
| **lane or anchor parallel tour with fused RLE1 and CRC** | `lane_law`, `follower_law`, `joins96` (Lanes:99,114,146); `consume_eq`, `crc_affine`, `shift_crc` (Settlement:106,158,172); `laneSplitCRC_homomorphic` (BigLeaps:259); CertifiedInterior | exactness of lanes whose anchors are **arbitrary rows** (Lanes uses `wire s` on a WordIET `State` built from the prefix); a periodic or multi-cycle variant (the spec falls back to `walk`) |
| **elimination variants** (different step order, batching, mirror) | `step_represents` (Elimination:935), `elimToWidth_represents` (Cost:358), `wordIET_strictStep_symm` (LawAwareMath:178), Cost count identities, `lean_verify.py` | for a non-right-end order: a new `step` whose invariant still implies `Represents` |
| **front (MTF/RLE2) or F-bucket packing** | MathBridges bucket factorisation (:337–411); Affine (`recordLF`, `recordPsi`, `packed`); `affineMtfApply_eq_mtfMove` (LawAwareMath:106); `prefixPass1_eq_serialPass1` (:227); RankGaps `scatter_rank` (:156) | — |

## 2. Executable exactness oracles

### 2.1 Reference implementations

- `src/open/b5.rs:9` `plain(l, p)`: the oracle is `bwt::Plain` (the plain walk).
- `src/open/b5.rs:21` `shipped`: runs `Kernel::run::<true,true>` (LIMIT 16) into an output poisoned
  with the complement of the expected bytes, so a stale byte cannot pass.
- `tests/common/mod.rs`:
  - `oracle` :13 is libbzip2 1.0.8 through the `bzip2` crate.
  - `compress` :42.
  - `ours` :50 is `decode_with::<Segmented>`.
  - `reference` :272 is the plain inverse plus RLE1: None if `orig_ptr ≥ n` or on an unfinished run.
  - `crc32` :318 is bytewise.
  - `craft` :323 writes arbitrary columns as valid streams; `Spec` :213 holds `ll`, `orig_ptr`,
    `crc`, `randomised`, `syms` and `in_use`.
  - `candidates` :668, `pipeline_candidates` :851, `service_candidates` :1088.
- `src/rle.rs:9` `unrle`, :29 `unrle_scalar`; `src/crc.rs:43` `crc32(data, k)`, all public.
- `src/stream.rs:30` `Event::Block { symbols, .. }`. `Symbols` (`src/block.rs:128`) carries `crc`,
  `orig_ptr`, `syms` and `max_len`.
- `src/open.rs:3247` `repeat(n, out)` asserts `!out.is_empty() && out.len() <= n`. Production emits the
  marked cycle and then repeats it.

### 2.2 Exhaustive small-block suites

| suite | where | generation | count | compares | covers / misses |
|---|---|---|---:|---|---|
| DSL exhaustive | `research/explorations/bulk-operation-synthesis/blocks.py:122` `exhaustive_suite()` | binary n=1..6: every primary at limit 1, plus p=0 at limit 2 (768); binary n=7,8: p ∈ {0, n//2, n−1} at limit 1, plus p=0 at limit 2 (1,536); ternary n=1..6: p=0, plus p=n//2 for n≥3, limit 1 (2,172). Arbitrary columns, not only BWTs | **4,476** (`test_synthesis.py:141`) | the DSL chain (`dsl.execute_program(CHAIN, …)`); `holes.py:186` `possible()` refutes a signature when two blocks agree on header (primary, limit) and reads but differ on writes | thick runs through limits 1 and 2; DSL semantics only, not libbzip2. `holes.py:202–206` checks the real-BWT orientation only up to reversal on 3 texts. `fixed_suite()` (:58) adds 40 named blocks including the Lean witnesses. The 20-block Wikidata sample loads from `/tmp/mibz2-corpora/sample-20.json` (:153), which is absent here |
| every small column, every row | `src/open/b5.rs:58` | binary n ≤ 12, ternary n ≤ 7, every row, arbitrary columns | **111,438** (`assert_eq!(cases, 90_114 + 21_324)` :81) | `shipped` against `plain` | **production LIMIT 16 only**: with n ≤ 12 no run exceeds 16, so strips, bands and the thick paths are never exercised |
| arrow audit | `src/open/checks.rs:87` `all_port_arrows` | binary n ≤ 8, ternary n ≤ 5, every row, thresholds {0,1,2,4,16}, 6 audits each (`audit<INDUCE,QUEUE>` :6, Narrow and forced Wide) | **26,135** triples (156,810 audits) | every induced arrow independently, on all cycles | thick and strip paths through low thresholds; Wide links |
| others in `checks.rs` | `capped_runs_and_shifted_marks` :122; `residual_segments_on_short_cycles` :148 (against Plain); `emit_matches_reference` :185 (200,000 random emissions: inline16, LONG, narrow and wide codes, several cycles, marks off-cycle, n above and below the cycle, stale longer or shorter outputs; panics must match) | | | | the emission and `repeat` clamp |

### 2.3 Larger arbitrary columns and full blocks (Rust)

- `src/open/b5.rs` (481 lines):
  - `arbitrary_columns_through_one_kernel` :88: 64–70,000 rows, runs up to past the 127 record
    cap, 1–256 bytes, at the first, last, middle and random rows, through one reused kernel.
  - `wide_links_on_full_blocks` :113, `queues_in_out_overflow_and_epochs` :150,
    `queues_fit_in_out_on_full_blocks` :193, `open_cells_admits…` :210, `open_cells_gate_edges` :257.
  - `worst_case_scratch_per_row` :301: ≤ 40 B a row.
  - `miri_open_kernel_small_columns` :342.
  - `stress_streams_decode_exactly` :367: `decode_with::<OpenCells>` and
    `BzReader::parallel_workers(…, 4, 16, k, true)` over 7 corpora.
  - `scratch_search` :441 is `#[ignore]`.
- `src/open/direct_spell_tests.rs` (628 lines) is compiled only with
  `cfg(all(test, feature = "out-scratch-flat"))` (`src/open.rs:3569–3570`), a default feature.
  - `miri_clmul_detect_rle1_boundaries` :25 (lengths 0..=160).
  - `page_settlement_seams_expansion_and_crc_parity` :103.
  - `miri_slot8_avx2…` :164, `miri_spell_codes_until_long…` :229, `miri_runs_reuse…` :329.
  - **`placed_contiguous_direct_spell_all_arms_exact_and_malformed` :408**:
    - Three inputs: a 240 KB seam payload with RLE1 quartets at ±4×17 bytes around 28 8-KiB
      seams; high expansion (180-byte runs); periodic `abcd`×4000.
    - `attempt_budget(&bz, 4, usize::MAX)` must be exact when it is Some, and must be Some for
      the seam input. The high-expansion and periodic inputs may be refused (`expect_placed`
      false, :438–442).
    - `decode_parallel(&bz, 4)` must be exact.
    - With `bad[11] ^= 0xFF` (the block CRC), `attempt_budget` must be None and the error must be
      `ErrorKind::BlockCrc`.
  - `worker_kernel_stack_large_open_block_parity` :599.
- `src/placed/contiguous/budget/pooled_budget_tests.rs` also calls `attempt_budget`.
- `tests/` holds 28 Rust integration tests plus `common/` and `fixtures/`, and 21 Python tests of the
  frontier tooling. `tests/decode.rs` (14 tests; header "malformed streams, which must fail as
  libbzip2's do"):
  - `every_level_and_shape` :22, `parallel_any_chunking` :41, `multi_stream` :76.
  - **`crafted_blocks_match_libbzip2` :99**: 300 cases of random (multi-cycle) and periodic
    columns, n from 1 to 900k, any `orig_ptr`, the RunUnfinished path, compared across oracle,
    Plain and ours.
  - `block_size_levels` :162.
  - `oversized_runs` :207: RunTooLong, BlockTooLong, a 900k one-byte run.
  - `bad_header_fields` :236: BadOrigPtr at 14 and 900,011; an empty block gives BadOrigPtr;
    NoSymbols; SelectorOverrun.
  - `randomised_blocks_refused` :285.
  - `crc_errors` :302: BlockCrc with `e.bit == Some(b)`; StreamCrc.
  - `truncation_and_trailing_bytes` :350: Truncated, Empty, TrailingData, NotBz2.
  - `corrupted_tables_and_selectors` :407: more than 2,900 both-error cases; where both decode,
    the bytes must be equal.
  - `corrupted_symbols` :434, `block_ranges` :491, `reader_stops_early` :540.
- Other suites: `in_place.rs` (8), `read_api.rs` (7), `corpus.rs` (2), `cooperative.rs`,
  `lazy_workers.rs`, `admission.rs`.
- **`tests/kernel_routes.rs`** (feature `kernel-hits`;
  `MIBZ2_WIKIDATA=wikidata.bz2 cargo test --release --features kernel-hits --test kernel_routes -- --nocapture --test-threads 1`)
  is the **route-coverage oracle**.
  - At `Machine::of(10, 2, 20 << 20)` (:66), `decode_parallel` must build no stream decoder (:83–89).
    Its fingerprint must equal the par_fused engine's, with 209,700,196 B (:78).
  - Every Open block must be captured as a Program for the deferred interval tour:
    `ProgramCaptured == OpenConstruct`, `RankSkipProgram == OpenConstruct`,
    `ElimBm8 == OpenConstruct` (:172–180).
  - On the direct route, settle-v6 does not run: `Program::emit` checks its CRC per tile with
    `crc::update_with` (:132–137).

### 2.4 Per-block censuses on the 233 Open blocks of ×1

- **Open mask:** `research/cost-map/results/block-costs.tsv`, column 2 `is_open` (431 rows).
  - Open totals: n 209,697,662; output 209,691,304; m 26,567,581; RLE1 runs 12,026, extra bytes
    5,668 (output = n − runs + extra).
  - All 431 blocks: n 209,706,557, output 209,700,196.
  - Counts in `holes.py`'s N: syms 24,970,771; runs 16,320,934; strips 755,021; bands 827,858.
- **The predicate behind the mask:** `takes_runs && within_cap_passed` (`is_open_10t`,
  `research/cost-map/census_corpora.py:477`), computed in a scratch copy built with
  `--release --locked --features par-fused,split-flatq` (:1–8).
- **No per-block Open table exists for `wikidata-distinct`.**
- **`research/explorations/synth-operation-holes/census`** (a crate with a mibz2 path dependency and
  `#![forbid(unsafe_code)]`).
  - Template (`src/main.rs:12–31`): `Scanner::new(SliceSource(&data))`, `Event::Block`,
    `mtf::mtf(&b, &mut l, &mut counts, k)` to get the column `l`, and `b.orig_ptr`. The Open mask
    comes from the TSV.
  - Its binaries assert exactness facts: `assert_eq!(i, p, "one cycle")` (`adjacent.rs:61`,
    `twins.rs:59`, `twinscreen.rs:55`); `"band wrong"` (`hops.rs:117`, `nested.rs:177`);
    `"cycle without a retained row"` (`nested.rs:52`); digest and step parity (`twinscreen.rs:117–118`).
  - `body/stage.py COPY v1|v2` stages a body beside the shipped constructor in a copy; it asserts
    the copy is not the repository. `body/pair.rs` checks bands row by row.
- **`research/cost-map/results/lineage-233.tsv`**: per-block elimination counts (steps, self_close,
  bot_wins, top_wins, equal, puts, Zorich statistics) and a **`trace_hash`**. Use it as an exact
  oracle for any body that claims to preserve the elimination trace.
- `research/explorations/elimination-chain-production/harness/` (a copied-kernel harness with screen
  results in two layouts) is the precedent for running an extracted kernel on the 233 blocks.

### 2.5 Whole-corpus pins

| corpus | file SHA-256 | blocks | decoded bytes | decoded SHA-256 (libbzip2) | source |
|---|---|---:|---:|---|---|
| `corpora/wikidata.bz2` | `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (11,854,933 B) | 431 (233 Open) | 209,700,196 | `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf` | `bench/wikidata.json`; e.g. `research/composition-probes/quantum-tag-shared-pool-tour/README.md:7` |
| `corpora/wikidata-x4.bz2` | `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e` (47,419,732 B) | 1,724 | 838,800,784 | `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf` | `research/explorations/reused-worker-arena/results/exactness.txt:1`; `worker-resident-decode/results/i9/exactness.txt:27`. The value `86f0f142…` in `first-call-output-memory` comes from a custom `hash256` (`kernel_probe.rs:31`), **not SHA-256** |
| `corpora/wikidata-distinct.bz2` | `cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00` (268,259,591 B) | 3,532 | 2,671,200,000 | `91036a885aaad4f9ee23ab778e352c24e73000d70bf040d51735db34356e9a6f` | `bench/wikidata-distinct.json` (built by `examples/cut.rs`) |

### 2.6 Malformed input, fuzz, Miri, moonshot

- **`examples/fuzz.rs`** runs a mutation loop against libbzip2: bits flipped, bytes set, cut,
  spliced, inserted, deleted.
  - Rules: errors must be errors; never different bytes; never bytes where libbzip2 fails; never a
    panic.
  - Pipeline, service and teams cases are also held to the plain parallel decoder: bytes before
    the error, error kind, block and bit.
  - Usage: `fuzz SECONDS [SEED] [OUT_DIR|-] [MODE]`, with modes mixed, classic, pipeline, service,
    teams, cells and read-api.
  - Build: `cargo build --profile fuzz --example fuzz` (`Cargo.toml:305–308`: debug-assertions and
    overflow-checks on).
  - CI `fuzz-smoke` (`.github/workflows/test.yml:262–282`) runs 30 s per mode at seed 1
    (classic, pipeline, service, teams) and seed 42 (cells).
  - **Gap:** the only `decode_parallel` call among the live fuzz candidates is `PipeShape::Whole`
    (`tests/common/mod.rs:806–807,862`), which runs under `with_plan(PIPELINED_PLAN, …)`. A forced
    plan disables the direct route (`src/parallel.rs:3685`). The service shape `SvcShape::Whole`
    would run `with_machine(Machine::of(10, 2, 20 << 20), || decode_parallel(data, 10))` (:988,
    :1051), but `service_candidates()` (:1088–1113) lists explicit shapes only ("the default entry
    points no longer reach the service core"). **No fuzz mode reaches the direct route.**
- **Miri**: `.github/workflows/miri.yml` uses `RUSTUP_TOOLCHAIN: nightly` with components
  `miri, rust-src`.
  - It runs `cargo miri test --lib -- miri_` plus feature steps (memory-lever, mtf-fold,
    a6b-endpoint-redesign, forward-anchor-lanes, and the AVX2 list).
  - A required-test list check guards against renames.
  - Precedent for B5 (`research/explorations/elimination-chain-production/README.md:76–99`): Miri
    under stacked borrows and under `-Zmiri-tree-borrows -Zmiri-strict-provenance`; fuzz
    `examples/fuzz 900 20261219` (106,208 cases, 0 failures); 57 hand mutants with `mutate.py`
    (cargo-mutants skips unsafe fns), 53/55 caught in the first run and both survivors then covered;
    clippy and fmt clean.
  - **Not available locally.**
- **`bench/moonshot`**: `python3 bench/moonshot/moonshot.py score CANDIDATE.rs` (`just moonshot-score`
  at `.just/bench.just:2137`; `just` is not installed). The check is
  `moonshot check [--wikidata FILE] [--quick] [--arm candidate]` (`bench/moonshot/README.md:162–187`).
  - It checks bytes against libbzip2 and recomputes block and stream CRCs.
  - Coverage: samples, crate corpora, multi-stream and mixed-level inputs, and 300 crafted cases
    (60 with `--quick`: random multi-cycle, periodic, 1–900,000 rows, run-ending refusals, Cells
    witnesses).
  - It also decodes the Wikidata corpus and 600 mutated inputs (120 with `--quick`), which must
    match 0.5.6's bytes or error kind and never panic.
  - It runs sequentially on both kernel sets and through the workers at 1, 2 and every CPU.
  - **Limits:** the candidate is an `InverseBwt` kernel. The check is pre-RLE1 and does not cover
    the fused settle or the direct route.

## 3. Proof obligations a new inversion operation carries to production

Sources: `docs/team/RULES.md:77–98` and `docs/team/PERFORMANCE-POLICY.md:9–20,386–392`.
`frontier/OPERATIONS.md` adds merge mechanics (`coord.py head-sha`, ready, checks), not new exactness
obligations.

1. **B1, byte-exact always** (RULES:81), with the malformed-input, safety and API obligations. Policy
   §1 requires byte-identical output on every bench corpus, passing equivalence and differential
   tests, and the same error as before on corrupt input (PERF:13–16).
2. **Semantics to preserve**:
   - **Ψ walk.** Output is the post-RLE1 bytes of the n-step walk from `orig_ptr` (Inversion:463,
     Decoder.lean `route_eq`/`decode_eq`).
   - **Periodic and multi-cycle columns.** Emit the marked cycle, then `repeat` (`src/open.rs:3247`).
     A body may refuse these and fall back, as the Open admission and the direct route do
     (`direct_spell_tests.rs:438–442`), but must never assume a single cycle.
   - **Primary index.** `orig_ptr ≥ n` gives `BadOrigPtr`, and so does an empty block
     (`tests/decode.rs:236`; Decoder `.error .primary`).
   - **RLE1.** After 4 equal bytes the next byte is a count 0..255. A block ending at streak 4 gives
     `RunUnfinished` (Decoder `finish`; ChaseSpelling `rle1_collision_n5_unfinished`).
     `RunTooLong` and `BlockTooLong` limits apply (`tests/decode.rs:207`).
   - **CRC.** The block CRC is the bzip2 CRC32 (MSB-first, poly 0x04c11db7, init all ones, final
     complement) over post-RLE1 bytes. A mismatch gives `BlockCrc{stored, computed}` with the
     block's bit. The stream CRC is `combined = combined.rotate_left(1) ^ block_crc`, and a mismatch
     gives `StreamCrc` (`src/lib.rs:331`, `tests/decode.rs:302`).
   - **Malformed input.** The same error kind and bit as before. On the pipeline and service APIs,
     the same bytes before the error. Never a panic.
3. **Direct-route contract.** The route is `decode_parallel` → `decode_parallel_direct` →
   `attempt_budget` (`src/lib.rs:1261–1279`).
   - The body returns exact bytes or refuses: "only the RLE1 plan and final chain ever establish a
     valid output" (`budget.rs:2`). Production then gives the result or the exact error.
   - A refusal is legal but is priced as a full production decode.
   - A body must not rely on CRC to catch its own errors.
4. **B5 for new or changed `unsafe` code** (RULES:85; PERF:17):
   - a written safety argument, stating the invariant and the proof scope;
   - Miri, differential, fuzz and mutation testing;
   - an adversarial review by an agent other than the implementer, whose own involvement is stated.

   "The test names alone don't satisfy it."
   - **B6 immediate stops** (RULES:86): unresolved UB, an unjustified unsafe access, a violated
     invariant, an obligation outside the registered design, or a mutation that misses its target.
     Each opens a flag in `frontier/flags/`.
   - **B7** (RULES:87): a Miri timeout or partial run is partial coverage, never a PASS.
5. **Memory bounds.**
   - Scratch per row: the shipped Open kernel stays ≤ 40 B a row (`b5.rs:301`).
   - The construction's asserts must hold on arbitrary non-BWT columns (`b5.rs:55–57`).
   - The direct route reserves lazily zeroed output and grows only for blocks of known size
     (`budget.rs:46–51`).
6. **Two layouts.** Both the default build and JCC-32B
   (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`) must be exact. Paired research
   comparisons need an `objdump -d` parity check archived in the bundle (PERF:19,388). Any mechanism
   claim needs a counter prediction checked alongside the timing (PERF:386).
7. **The stock construction** must still pass: `cargo test --release --no-default-features --lib`
   (`test.yml:84`). Clippy must be clean: `--all-targets --all-features -D warnings` (`test.yml:77`).

## 4. Recommended exactness protocol for the campaign

Run everything in a scratch copy (`/home/user/scratch/pic/<round>/<body>`) with the body wired in at
its seam. A tier is passed only with its counts recorded in the round bundle: command, pin, output
and SHA. The tiers are ordered by cost; a candidate leaves at its first failure.

**E0. Signature and impossibility screen (seconds, Python).**
- Run `python3 research/explorations/synth-operation-holes/holes.py`.
- The candidate's typed hole (reads → writes) must be among the 198 possible signatures, not the 36
  refuted on the 4,476-block suite.
- For a DSL-expressible body, add it as an op and require equality with `dsl.execute_program(CHAIN, b, OPS)`
  on all of `blocks.exhaustive_suite()` (4,476) and `blocks.fixed_suite()` (40).

**E1. Proof obligation (before a body is built).**
- Name the theorems from §1.4 the candidate relies on.
- Write any missing statement in Lean against `FirstReturn` or `TwoStepSelection` (or Decoder,
  Lanes or Settlement for the output stage).
- If elan is installed, check it with the `decoder-algebra/check.sh` pattern
  (`-DwarningAsError=true`, grep for `sorryAx|_native|ofReduceBool`). Otherwise record it as
  "stated, unchecked" and do not let it gate adoption.
- Re-run `lean_verify.py` for any candidate that changes elimination counts.

**E2. Exhaustive small columns in Rust (seconds to minutes).**
- In the scratch copy, add the body to the `b5.rs` harness: every binary column to n=12 and every
  ternary column to n=7, at every row, against `plain`, with poisoned output. That is 111,438 cases.
- Repeat at lowered thresholds {0, 1, 2, 4} as `all_port_arrows` does (26,135 triples). At the
  production LIMIT of 16, small blocks never reach strips.
- Commands:
  - `cargo test --release --lib open::b5:: open::checks:: open::direct_spell_tests::`
  - `cargo test --release --no-default-features --lib`

**E3. Arbitrary columns at size, and crafted streams.**
- Port `b5.rs:88`: 64–70,000 rows, past the 127 record cap, 1–256 bytes, four row choices.
- Run `cargo test --release --test decode`, which includes 300 crafted cases (random multi-cycle,
  periodic, n to 900k, any primary, unfinished run).
- A body that refuses periodic or multi-cycle blocks must show that the fallback output is exact and
  count its refusals.

**E4. The 233 Open blocks of ×1, per block.**
- Use a census in the style of `synth-operation-holes/census` (Scanner, `mtf::mtf`, Open mask from
  `block-costs.tsv`). For every Open block, assert:
  1. the hole's intermediate artefacts agree with the shipped ones where the signature says they
     must (bands and links row by row, as in `body/pair.rs`; `lineage-233.tsv` trace_hash when
     elimination is claimed unchanged);
  2. the pre-RLE1 output equals `plain(l, orig_ptr)`;
  3. `unrle` of it gives the bytes whose `crc32` equals `Symbols::crc`.
- Reproduce the totals: Σn 209,697,662; Σoutput 209,691,304; Σm 26,567,581; 12,026 RLE1 runs and
  5,668 extra bytes.
- Record any changed counts (m, bands, hops, spelled words) as the paid census. They feed the
  pricer.

**E5. Whole call ×1 and ×4 on the actual direct route.**
- Write an in-crate test or example in the scratch copy:
  `with_machine(Machine::of(10, 2, 20 << 20), || observe_builds(|| decode_parallel(&data, 10)))`.
  - Assert `built.is_empty()`.
  - With `--features kernel-hits`, assert `ProgramCaptured == OpenConstruct`, plus a new `Site` for
    the body equal to the Open block count (233 on ×1, 932 on ×4).
  - The SHA-256 must equal `3f075e30…5cdaf` (×1) and `02949df2…3577bf` (×4).
- Also assert `attempt_budget(&bz, workers, usize::MAX).is_some()` with exact bytes.
- Run it in both layouts. A plain `decode_parallel(&data, 4)` on this VM does **not** reach the
  direct route.

**E6. Held-out blocks.**
- Run `wikidata-distinct.bz2` through the E5 harness: 3,532 blocks; the output SHA-256 must be
  `91036a88…6e9a6f` (2,671,200,000 B).
- Run the E4 census over its blocks with the Open predicate computed per block, either by the
  shipped admission (`takes_runs && within_cap`) or by a hit counter. Record the Open count and the
  body's refusal count; it must be 0 or priced.
- This is also the realistic held-out set for the serial timing layout.

**E7. Malformed input.**
- Run `cargo test --release --test decode` (bad headers, CRC flips with bit positions, truncation and
  trailing data, corrupted tables, selectors and symbols, oversized runs).
- Run `direct_spell_tests::placed_contiguous_direct_spell_all_arms_exact_and_malformed`.
- Build the fuzzer with `cargo build --profile fuzz --example fuzz`. Then run
  `target/fuzz/examples/fuzz 30 1 - classic|pipeline|service|teams` and
  `target/fuzz/examples/fuzz 30 42 - cells`, longer (900 s) for B5.
- Because fuzz never reaches the direct route, add a **direct-route mutation differential**. Mutate
  Wikidata and crafted streams with the fuzz mutators, decode under `with_machine(i9)` with the body,
  and compare with origin/master's `decode_parallel` under the same machine and with libbzip2. Match
  bytes or error kind, block and bit, and never panic.
- For an `InverseBwt`-shaped kernel, also run `moonshot check --quick --arm candidate`.

**E8. Unsafe only (B5).**
- Write the safety argument.
- Add `miri_*` tests sized for Miri. Run `cargo +nightly miri test --lib -- miri_` and the same
  under `MIRIFLAGS='-Zmiri-tree-borrows -Zmiri-strict-provenance'`. This needs
  `rustup toolchain install nightly --component miri rust-src`, which the principal must approve
  because it changes the shared VM.
- Use hand mutants, as `mutate.py` does, and an independent reviewer.
- Until then a body stays `#![forbid(unsafe_code)]` or is recorded as "exact, B5 pending".

**E9. Bundle.**
- Record the pins (checkout, scratch diff SHA, corpora SHAs), every command, the counts from E0–E7,
  both layouts, and the objdump parity check for any later timing.

## 5. Open points for the principal

- Whether to install elan with the Mathlib cache (a few GB) so that new campaign theorems can be
  machine-checked during rounds. The CI route needs a push, which is outside campaign scope.
- Whether to install nightly with `miri` and `rust-src` locally, for any body with `unsafe`.
- Whether any round-1 candidate needs a non-prefix `Represents`. If a body still builds a prefix IET
  and only changes downstream representation, the existing theorems suffice.
- The Open census of `wikidata-distinct`: no committed table exists, so E6 must compute one.
- Whether the decoder-algebra Lean files currently build: `check.sh` is not in CI, and its
  Observability pin `998e47f1` predates the current tree.

## 6. Not covered

- Nothing was executed: no cargo test or build, no Lean, no fuzz, no Miri. Counts are from code,
  `assert_eq!` constants and committed records. Only the arithmetic of the suite sizes was
  recomputed: 4,476 = 2,304 + 2,172; 111,438 = 90,114 + 21,324; 26,135 = 5,227 × 5.
- Lean modules AnnealBridge, WordIETMirror, HillClimbCounts, CarriedFacts, AdditionalFacts,
  TicketWire and Catalogue are listed by declaration name, not read proof by proof.
- decoder-algebra: only Decoder, Settlement and Lanes were read in detail; the other 12 files were
  read by header.
- Of the other `.lean` files, only Bound, Floor, Affine, AlphabetDagElim, Fence and Gap were read
  beyond the header.
- The internals of `src/placed/contiguous`, `out_tail_tour::program` (`Program::emit`'s per-tile CRC)
  and the seam where a body would attach were not mapped. That belongs to the code-seams map.
- Whether the classic fuzz candidates (`tests/common/mod.rs:668`) reach any whole-block route
  (`parallel_in_memory`, par_fused) was not traced call by call. Only the absence of a
  direct-route `decode_parallel` call was confirmed.
- The `miri.yml` required list was not reconciled against current test names.
- The Python research harnesses that read `block-costs.tsv` (law-aware-mathematics `census_233`,
  atlas-hill-climb, psi-closure-decay, big-leaps and others) were not inventoried one by one.
- No census of `wikidata-distinct` blocks was run.

## 7. Incident

At about 15:03Z a probe meant as read-only (`cargo +nightly miri --version`) made rustup auto-install
`nightly-x86_64-unknown-linux-gnu` (1.103.0-nightly 2026-12-23: rustc, cargo and rust-std, 587 MB, no
`miri` component) under `~/.rustup/toolchains/`. I removed it at once with
`rustup toolchain uninstall nightly-x86_64-unknown-linux-gnu`. `rustup toolchain list` again shows only
`stable` (the default) and `1.99.1` (active). Nothing else changed. Future probes should use
`rustup toolchain list` and `rustup component list --toolchain …`, never `cargo +TOOLCHAIN`.
