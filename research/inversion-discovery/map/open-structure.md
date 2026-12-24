# Map part "open": the shipped Open route as a mathematical object

Status: COMPLETE (worker "open", wave 1). Pins: every file:line is master@9792490c (byte-identical at
HEAD 7b8719b1 for src/, research/lean-bwt, docs/site/stages, bulk-operation-synthesis, cost-map). Shipped
build 0.5.35 = Cargo.toml default {retained-ranks, atlas-elim-bm8, atlas-settle-v6, atlas-magic-avx2,
out-scratch-flat, par-fused, worker-kernel-stack = chase-wide-const-bits+elim-v6b+spell-inline-long+
wire-branchless} (Cargo.toml:6-14,246-251). All kernel variants (classic/retained arena, plain/narrow/BM8
elimination, fused/unfused seal) have identical abstract traces; the math below is variant-free.
Verified: `map/open-structure/verify.py` re-implements R, arena, elimination and seal in Python, matches 17
block-costs.tsv columns exactly on 12 blocks, and checks every band and every row's word against the
oracle (sa, T used as oracle only) — §2.

## 1. The object, stage by stage

**1.1 Records.** MTF/RLE2 emits u16 records (byte<<8 | width), runs cut at **127** rows (src/runs.rs:30
`CAP = 127`; BRIEF's "255" is wrong). records = maximal runs + continuations: 16,320,934 = 15,141,602 +
1,179,332 (Pass1Induction.lean:310). Pass 1 requires `records_injective` (src/open.rs:446: adjacent records
share a byte only after a 127); `take_thick` (src/open.rs:398-438) merges every same-byte continuation after
a 127, so thin/thick is decided on the MAXIMAL run width and cuts never create thin rows.

**1.2 Retained set R, mark, and the two orderings of R.**
- R = rows of maximal L-runs with width <= LIMIT=16, plus p. A thick run [s,s+w) containing p is split into
  thick [s,p), retained {p}, thick [p+1,s+w); fragments are never reclassified by their shortened width
  (src/open.rs:420-436 = RankGaps.split RankGaps.lean:190 = dsl.py:63). m = |R| = 26,567,581 (n/m 7.89).
- **D-rank** (domain, "plain R-rank"): D(x) = #{y in R : y < x}. = Pass 1's running counter `m`, the index
  of `links`, a band's `dst`. mark = D(p), mark byte = L[p]; p in R, so the tour starts at p with offset 0.
- **I-rank** (image, "F-axis retained index"): I(x) = rank of x in R ordered by (L[x], x) = rank of LF(x)
  among LF(R) in F order = slot in the concatenated per-byte thin queues. Byte bucket a of the I-axis is
  [base_a, base_a+thin[a]), thin[a] = #{x in R: L[x]=a} (mark included), base_a = sum_{b<a} thin[b].
- **Thin queues** Q_a = increasing D-ranks of R-rows of byte a (Pass 1 stores m+iota, one 32-byte store per
  thin run, src/open.rs:516; u16 entries = D mod 2^16, high part from 65,536-rank fences, TicketWire.lean:27,
  102,165). Q := concat_a Q_a = D o I^-1 = Psi_{L_R}, the forward BWT map of the retained subcolumn
  L_R := (L[x]) over R in D order; its translation pieces = runs of L_R (verified, 0.512 m).

**1.3 Open-complement auxiliary arena, width m+n.** Strips = thick fragments (pos, byte c, width w,
tb = #R-rows of byte c before pos). Nodes: strip (word [c]); domain gap = maximal block of R-rows between
consecutive strips in row order (word empty); image gap = maximal block of F-rows of LF(R) between strip
images in F order (word empty). Zero-width gaps make no node, but the slot structure must keep them:
dropping them loses the strip/gap interleaving (Pass1Induction.lean:251 `dropped_zero_gaps_not_sound`).
- top (domain, side 0) = [image gaps, F order] ++ [domain gaps and strips, row order];
- bot (image, side 1) = [domain gaps, row order] ++ [image gaps and strips, F order; strip at rank base_c+tb].
  (dsl.py:153-211 = RankGaps.arena RankGaps.lean:73; classic build out_scratch_flat.rs:550-631; shipped
  retained-rank build out_scratch_flat/retained.rs:24; full vs retained coordinates: RankGaps.arena_eq:80.)
- Represented permutation (NOT stated in Lean; checked numerically in §2): sigma on [0,m+n) with
  sigma(r) = m+LF(I^-1 r) (r<m); sigma(m+j) = m+LF(j) (j thick); sigma(m+j) = D(j) (j in R); label L[j] on
  m+j for thick j, empty elsewhere. First return to [0,m): sigma_m = D o LF_R o I^-1, return word = the thick
  bytes T[sa[y], sa[x]-1) for x = I^-1 r, y = LF_R(x). init_nodes = strips + nonempty gaps = 1,802,974
  (755,021 strips + 1,047,953 gaps; 7,738/block).

**1.4 Right-end elimination** (WordIET.step Elimination.lean:162; out_scratch_flat.rs:1701-1761). While
removed < n: x = last(top), y = last(bot), aw, bw, w' = word(x)++word(y); remove min(aw,bw) rows.
selfClose x=y: pop x from both (0 on Wikidata). botWins aw<bw: move x right after y in top, width(y)-=aw,
word(x)=w'. topWins bw<aw: move y right after x in bot, width(x)-=bw, word(y)=w'. equal: x replaces y in
top, pop y from bot, word(x)=w'. Laws (Cost.lean:306,313,350): steps = sum of cases; sum removed = n;
selfClose+equal = init_nodes-final_nodes. Totals: 2,668,970 steps = 632,144 bw + 1,049,954 tw + 986,872 eq;
final_nodes 816,102 (3,502.6/block).
- Spirals (`power` :1684) batch q same-winner strict steps only when the widest node > CERTIFIED_WIDTH =
  32,768 (src/open/endpoint.rs:104); counts unchanged. Widest initial node on the 12 blocks <= 26,778.
- Tape (FlatSlice :45-130): append-only bytes in dead out[outq_end..], limit min(len-32, 512 KiB); handle
  u32 = len<<19 | pos (len >= 8191: 4-byte length prefix); byte atom (1<<19)|c with tape[0..256) = 0..255;
  put(x,y) copies only when both are nonempty (puts 1,647,746, put_bytes 32,908,218, 141 KB/block);
  overflow sets tape.failed, construction returns None (fallback route).
- After the loop: top = live nodes in I order, bot = in D order; assign_bottom (:1444) gives D-starts.

**1.5 Seal: bands and dictionary** (out_scratch_flat.rs:723-864). Walk live nodes in top order while k
sweeps the I-axis bucket by bucket. **Band** = node ∩ bucket a = (I-interval [k,k+w), dst = D-start of the
node + offset, code). It is one piece of the forward first-return Psi_R: the R-rows with D-ranks dst..dst+w-1
have successors with I-ranks k..k+w-1 (queue slots Q_a[k-base_a ..]) and share one edge word
W = nodeword ++ [a] = T[sa[x], sa[Psi_R x]); the terminating byte a = L[Psi_R x] comes from the bucket.
- code: wlen = |nodeword|. 0 -> literal code a (<256). 1..15 -> fresh inline code, 16-byte slot
  inline16[code] = W, lens = wlen+1 <= 16, never deduplicated. >= 16 -> LONG: W appended to `spelling`, slot
  (start,end), lens = 255, deduplicated by a 1024-entry content hash with exact compare. Codes 0..255 are
  pre-filled literals (:132); INLINE 16, LONG 255 (src/open.rs:3015-3017).
- bands = final_nodes + bucket splits: 827,858 = 816,102 + 11,756; literal 458,991, short 262,001, long
  106,866; BRIEF's "distinct words 368,867" = short+long = non-literal bands, not distinct words: distinct
  non-literal edge words W are only 53% of non-literal bands (9,942 of 18,852 on the 12 blocks).

**1.6 Wiring: a link per retained row** (src/open.rs:1858-1932; outq.rs:1114). For a = 0..255, for the
bands of bucket a in seal order: links[dst+i] = code<<bits | (next Q_a entry + epoch<<16), i < w;
bits = ceil(log2 m) (src/open.rs:1625; 17 or 18 on 99.6% of Open blocks); bit 31 clear
(TicketWire.packed_fields:180). Variants: `wide` (codes >= 2^(32-bits), src/open.rs:1626) keeps codes in a
side array; XOR links when !lanes::fits (wide, m < 256, or codes >= 2^(31-bits); src/open.rs:1636,
lanes.rs:48-53). Hence **links = psi := D o Psi_R o D^-1 = Q o tau**, tau the band IET D->I (writes
contiguous per band, reads contiguous per bucket queue).

**1.7 Chase: the tour of Psi_R** (out_tail_tour.rs:12-17, chase_pages :967, lanes :1603-1718,
trace_cycle :1958). root = mark; N = 96 anchors at D-ranks (root + i*m/96) mod m (:979) get a sentinel
link (stop<<bits | a). Shipped: 12 scalar lanes when bits in {17,18}, else 8 (:1592, :14); each lane owns
one segment, walks it in 32-step quanta writing u16 codes into 256-code pages (page budget max_pages),
and on reaching a sentinel records follower[seg] = anchor id and takes the next unstarted segment
(:1695-1712). Accepted only if taken == m AND the followers form one 96-cycle from root (trace_cycle);
output order = that chain. Otherwise None -> NotApplied/RetryFromRuns (:24-35) -> generic walk: this is
how a periodic T = u^k (k cycles) is handled (charge it as fallback). Tour length = m (Cost.lean:791).

**1.8 Spelling.** code -> W: lens <= 16 (literals included): one blind 16-byte store from inline16,
advance lens; LONG: copy spelling[start..end) (long_spells 1,707,792 visits). Byte shares on the 12
blocks: LONG 82.8%, inline 7.9%, literal 9.3% of n (literal rows are 81% of m). Track T (stream): pages
sit in out's tail; codes the cursor would overwrite are evacuated as packed u16 into the dead links array
(evac_codes; out_tail_tour.rs:1135). Track P (direct): Program::capture (out_tail_tour/program.rs:50)
keeps the paged tour, interval_rle::edited_length (interval_rle.rs:387) gives the exact post-RLE1 length,
Program::finish (:130) spells and settles into the caller's slice in 32 KiB tiles (:13). T = the words
along the tour from p.

**1.9 Settle and malformed input.** RLE1: greedy parse of T; 4 equal bytes x then a count k in [0,255]
-> x^(4+k); frames straddle words, pages, tiles and lanes (seams). out_bytes = n - rle1_runs + sum k.
CRC-32 MSB-first, poly 0x04C11DB7, init/final all-ones, over post-RLE1 bytes; fused AVX2 quartet filter +
4x128 PCLMUL fold per 64 B, bailing at the first quartet block (crc.rs:280), in 8 KiB local chunks
(stream, SETTLE_TARGET out_tail_tour.rs:20) or 32 KiB tiles (direct); stream CRC
C_i = rotl1(C_{i-1}) xor c_i. Errors: BadOrigPtr (orig_ptr > 10+max_len at header, block.rs:578;
orig_ptr >= n after MTF, lib.rs:608), RunUnfinished (T ends inside a quartet, lib.rs:390), BlockCrc
(lib.rs:760). The settle path retries from runs on short cycle, clamp, >2n expansion or terminal quartet
(out_tail_tour.rs:26-35), so errors match the generic path.

## 2. Coordinates in which the first return is a piecewise translation (verified)

Measure = MathBridges.transPieces (MathBridges.lean:115): 1 + #{k : f(k+1) != f(k)+1}. 12 blocks: fit
1,34,69,110,148,184; held-out 218,255,291,332,369,399; m = 1,245,663 in all.

| map (domain -> image coordinate) | pieces, 12 blocks | per block | m / pieces |
|---|---:|---:|---:|
| tau = Psi_R as D -> I (S.flip.eval; bands' translation) | 30,082 | 2,507 | 41.4 |
| LF_R as I -> D (S.eval, inverse; identical count) | 30,082 | 2,507 | 41.4 |
| tau with constant code (translation and word) | 30,783 | 2,565 | 40.5 |
| live nodes after elimination | 42,720 | 3,560 | 29.2 |
| bands (nodes + bucket splits) | 43,325 | 3,610 | 28.8 |
| links psi = D o Psi_R o D^-1 (plain R-rank, D -> D) | 640,408 | 53,367 | 1.95 |
| I o Psi_R o I^-1 (I -> I) | 643,554 | 53,630 | 1.94 |
| Q = Psi_{L_R} (I -> D queue permutation); = runs of L_R here, <= in general | 637,489 | 53,124 | 1.95 |
| Psi_R in time order (rank of sa within R) | 1 rotation | 1 | m (acquiring it IS the output) |

Reference counts on the same blocks: thin runs 642,283, maximal runs 682,107, steps 138,872, literal rows
1,009,730 (81.1% of m).
- **Few pieces only between two different orderings of R** (D on one side, I on the other): ~m/41, ~0.044
  per run. In any single ordering (plain R-rank D->D, or I->I) the map has ~0.51 m pieces: every link
  composes the coarse IET tau with Q = Psi_{L_R}, whose pieces are the runs of the retained subcolumn.
  **links = Psi_{L_R} o tau** is the decision-relevant identity: Open's per-row work is this composition.
- Elimination's nodes are 1.42x the minimal pieces: ~30% of node boundaries are not translation breaks
  (cf. wiring.md's 918 mergeable literal bands/block). Bucket splits ~50/block.
- All 12 blocks: diff vs block-costs.tsv empty for m, strips, init/final nodes, steps and the four cases,
  zorich_batches, puts, put_bytes, bands, bands_short, bands_long, removed_sum, removed_max; every band is
  exactly tau on its D-interval; all 1,245,663 rows' W == T[sa[x], sa[x]+|W|).
- Replay: `python3 research/inversion-discovery/map/open-structure/verify.py spread` (12 blocks, ~2 s) or
  `verify.py ID ...`; output in map/open-structure/verify-spread.txt.

## 3. Lean declarations a new construction can reuse (research/lean-bwt/LeanBwt; zero sorry)

BWT and LF (BWT.lean): `bwtPerm`:42, `bwtLast`:46, `bwtOrigPtr`:51 (stable rotation sort, L, origPtr);
`lf`:56 LF := (Tuple.sort L)^-1; `lf_lt_lf_iff`:61 order characterization; `lf_val_eq_count`:85 LF(i) =
#smaller + #earlier equal; `lf_step_eq_add_one`:118, `lf_const_run_translate`:140 LF is a translation on an
equal-byte run; `rotation_bwtPerm_lf`:207, `rotation_bwtPerm_iterate_lf`:231 LF^k shifts the rotation by -k
(primitive or periodic); `bwtLast_iterate_psi_origPtr`:248 Psi-walk from origPtr reads t forward.
First return (FirstReturn.lean, any perm on a finite type, any subset S): `exists_return`:30;
`firstReturnTime`:41 (+ `_pos`:46, `iterate_firstReturnTime_mem`:51, `iterate_notMem_of_lt_...`:56,
`firstReturnTime_eq_of_spec`:62 uniqueness); `firstReturn_symm_comp`:97 reversibility; `firstReturn`:116
pi_S as Equiv.Perm S (inverse = first return of pi^-1); `returnWord`:126 (forward order, length = return time
:132, entries :137); `firstReturn_subset_one`:161 / `firstReturn_subset_two`:180 tower laws (T ⊆ S; skipping
one removed row concatenates returnWord(y)++returnWord(x)); `firstReturnTime_eq_minimalPeriod_of_fixed`:229,
`returnWord_fixed_getElem`:247 closed orbits read cyclically.
IET (IET.lean): `locate`:22, `startOf`:27, `locate_eq_some_iff`:106 tilings; `WordIET`:180 (top, bot, width,
word); `WellFormed`:196; `flip`:204 inverse IET by swapping orders; `eval`:208; `wordAt`:214;
`eval_flip_eval`:247 exact two-sided inverse; `toPerm`:263 bijection Fin m; `ofColumn`:280 runs as an IET,
`ofColumn_eval_eq_lf`:533 it equals LF, `ofColumn_wordAt`:419 singleton words.
Elimination (Elimination.lean): `insertAfter`:24; `WordIET.step`:162 the four cases; `Represents`:295
(eval = firstReturn on the active prefix [0,M), wordAt = returnWord); `ofColumn_represents`:305 base case;
`step_wellFormed`:317; `step_totalWidth`:429 drops min(aw,bw); `step_eval_wordAt`:912 combinatorial spec;
`step_represents`:935 main invariant; `selfClose_orbit`:1002 popped rows are whole cycles (periodic blocks);
`preimage_in_removed_suffix`:1020; `wordAt_length_le_step`:1065 surviving words never shrink.
Cost (Cost.lean): `StepKind`:37, `stepKind`:53, `ElimCost`:176, `elimToWidth`:219, `elimToWidth_spec`:253,
elimToWidth_{`steps_eq_sum_cases`:306, `removed_sum`:313, `piece_count`:350, `represents`:358};
`zorichBatches`:392 (zorichBatches_{`le_length`:405, `ge_nonStrict`:421}); `tourLength`:451,
`spelledLength`:471, `spelledLength_bwt`:546 = n;
`tourLength_eq_totalWidth_of_singleCycle`:791 a full tour is m steps and spells n bytes.
Inversion (Inversion.lean): `tourWords`:34, `tourReadout`:43, `startOffset`:49, `startRow`:54,
`startRow_spec`:61; `tourReadout_eq_walk`:165 any column L, any representing S with nonempty words, equals
the Psi-walk; `tourReadout_bwt`:229 recovers t; `elimToPrefix`:245; `invertBWT`:450, `invertBWT_bwt`:478.
Arbitrary retained sets (TwoStepSelection.lean): `subsetTourWords`:44 + `subsetTour_bwt`:117 **for ANY
R ∋ origPtr, the forward first-return tour from origPtr spells t** (no prefix, no WordIET: the most
reusable exactness law); `firstReturn_eq_one_of_mem`:151 literal edges; `IsTwoStepLitElim`:142 +
`twoStepLitElim_valid`:177 removing an independent literal set E keeps exactness; `fwdReturn`:235;
`bwtFirst`:388, `bwtSecond`:392, `bwtLF_psi_eq_bwtFF2`:400; `oracleAltElim_not_local_LF`:609 alternating
selection is not a function of (L,F) or L-runs; `bipartite1Elim_zero_hole_pred`:682,
`debruijn2Elim_zero_hole_pred`:713. RankGapIntervals.lean: `intervalCut_valid`:29.
Arena laws (RankGaps.lean): `split`:190, `order`:40, `arena`:73, `arena_eq`:80 (full vs retained
coordinates, any limit/primary), `image_rank`:92, `scatter_rank`:156 strip image rank = thin base + same-byte
counter, `count`:225. Observability/Pass1Induction.lean: `GapProfile`:42, `scanDom`:67,
`scanDomAux_thin_byte_irrel`:72 a thin run's byte does not affect the domain scan, `buildAuxLists`:131,
`gapProfile_isCoarsest`:176, `mtfToDomGap_eq_scanDom`:294, `rawRunRecordCount_eq_merged_add_w127`:310.
Interfaces (Observability): InductionWiring `SameFuncView`:35, `tourReadout_eq_of_sameFuncView`:59 (only
(m, flip.eval, wordAt) matters), `funcView_isCoarsest`:88, `SealedBand`:99, `listBandMaps_perm`:157,
`listBandMaps_mergeCoherentBands`:166, `dead_tape_strict_gap_witness`:372; WiringChase `orbitOutput_conj`:71
(any renumbering of the m rows is free), `orbitOutput_off_orbit`:82; ChaseSpelling `spellTape_merge_two`:61
(code segmentation is free), `unrleList`:108, `rle1_collision_n10_valid`:122,
`preRLE1_strictly_finer_than_postRLE1`:141; FrontRigidity `bwt_pair_injective`:29.
Order and pieces: LiteralMonotone `psi_m_eq_psi_of_forward_literal`:27, `psi_m_strictMono_on_literal_bucket`:40;
MathBridges `lf_preserves_F`:48 F(LF x) = L x, `literal_returnWord_eq_F`:55, `transPieces`:115,
`descents_add_one_le_transPieces`:136 (descents force pieces), `bucketStart_add_bucketOffset`:368.
References and monoid folds: NestedRef `expandRef`:38, `nested_returnWord_exact`:140 (level-2 words as
references into level-1 words), `sum_firstReturnTime_eq_card_of_singleCycle`:238, `nestedRef_chases_eq_m1`:299
(nesting cannot cut total level-1 dereferences below m1), `refWordIET_step_expand`:329; BigLeaps
`laneSplitCRC_homomorphic`:259, `dictCRC_homomorphic`:272 (any monoid summary folds per word; CRC must be
supplied as such a monoid), `thinRunLFIntervals_le_card`:100. LawAwareMath `prefixPass1_eq_serialPass1`:227,
`clusteredAnchors_concat_eq`:296 (any anchor set stitches to the same tour).
Core-Lean (no Mathlib) copy target: WordIETMirror.lean:71 `WordIET`, :96 `step`, :135 `elimToWidth` (imports
Init only), bridged by AnnealBridge `mirror_step_represents`:340, `mirror_elimToWidth_represents`:352.
**Lean gaps**: the open-complement sigma (1.3), the seal-time terminating byte, bands-as-nodes∩buckets and
the queue composition Q are not formalized (Represents is for a prefix of the same row set and
tourReadout_eq_walk needs nonempty words; aux gap words are empty). Trust chain: dsl.py `_exec_induce_from_lf`
(dsl.py:718, 40/40 fixed suite), Rust tests, byte-exact output, and verify.py here.

## 4. research/cost-map/results/block-costs.tsv (431 rows = all Wikidata x1 blocks; 233 is_open=1)

Producer: cost_probe.rs + patch_wt.py injection; cost_driver.rs:99-114 asserts self_close+equal =
init_nodes-final_nodes, tour_len = m, spelled_len = n, self_close+equal <= zorich_batches <= steps.
Columns (233-block totals): `block` stream index; `is_open` Open-routed; `n` pre-RLE1 length (209,697,662);
`out_bytes` post-RLE1 = n - rle1_runs + rle1_extra_bytes (209,691,304); `huff_syms` Huffman symbols
(24,970,771); `mtf_runs` cap-127 run records (16,320,934 = manifest `records`; manifest `runs` = maximal runs
15,141,602); `m` |R| (26,567,581); `strips` thick fragments (755,021); `init_nodes` arena nodes w/o sentinel
(1,802,974); `final_nodes` live nodes (816,102); `steps` (2,668,970) and `self_close`/`bot_wins`/`top_wins`/
`equal` (0/632,144/1,049,954/986,872); `removed_sum` (= n), `removed_mean/med/p90/max` rows per step;
`zorich_batches` maximal same-winner strict runs + each self/equal (1,644,697, Cost.zorichBatches);
`puts`/`put_bytes` nontrivial tape concatenations and their bytes (1,647,746 / 32,908,218); `bands`
(827,858), `bands_short` node word 1..15 (262,001), `bands_long` node word >= 16 (106,866); literal =
bands-short-long; `tour_len` = m; `spelled_len` = n; `long_spells` LONG code visits in the tour (1,707,792);
`num_pages` 256-code tour pages (115,382); `evac_codes` Track T codes evacuated (8,143,545); `rle1_runs`
RLE1 frames in T (12,026); `rle1_extra_bytes` sum of count bytes k (5,668). Not in the file: r, thin runs,
gap split, P_DI (compute with verify.py).
