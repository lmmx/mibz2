# R4 word-dag: band words as a shared suffix DAG built directly from the strip IET

Status: FINAL (2026-12-24). Worker: R4 inventor "word-dag". Build-free (Python + numpy on the captures).

**Verdict, short.**
- **Content suffix DAG built from the IET: STOP (cost-bound, scoped below).** The lockstep characterisation in the
  premise is exact, but it describes R2's backward tower (12% sharing), not the content suffix trie (47% sharing).
  Content sharing is a label quotient across row-disjoint pieces, with no interval-level form. Every realisation
  costs more than 39.79: 45.97, 55.15, at least 62.3 and 62.1 ms.
- **By-product: the mirror construction, a forward "same-past" tower (FT), is the exact row-space prefix DAG.** Its
  leaves are Open's bands. With chains precomposed it has **2.37M dependent walk events x1 = 0.887x Open's
  elimination steps**, the first interval-walk construction in this campaign below 1x. It needs 0.44 scalar exits
  per band, and 55% of bands leave through a branch-free merge.
  - Charged 27.82 ms pf under labelled allowances, against 39.79 (1.49 bars).
  - The scalar realisation leaves no bar (39.78).
  - Under P10's measured per-band scalar handling: 35.3-40.8.
  - It does not beat Open's floors (25.01).
  - **CONDITIONAL, about 1 bar at best**, the same family verdict as P8-SIMD and P10-SIMD.

## Question

- Band words total 12,072,613 B x1 (P8/R2 exact). Open's tape puts 32,908,218 B. Distinct long words are 206,078
  (7.5 MB).
- R2 cut-orbit-bands measured that a content-level suffix trie would share about 50% of per-band spelling steps
  (184,834 trie nodes against 368,904 band floors on 8 blocks), but it "needs the words first".
- Changed premise: build that trie or DAG from the strip IET itself (runs + primary row + n), without the words.
- Four questions:
  1. Is there a run/piece-space characterisation of shared suffix nodes? The proposed one is lockstep passage
     through the same F-pieces to the same LF(R) block.
  2. Is there an algorithm that creates each distinct node once, and what is its event count on fresh blocks?
  3. How does spelling read a word, so that the chase still spells inline16 and long words cheaply?
  4. What is the charged cost against Strips->Bands (39.79 ms pf)?

Changed premise against the stops: DE:164 (birth interning) and R2 interned words that already existed. Here the
nodes are to come from the IET. DE:15/16 (SLP during emission) is a spelling layout, and it is respected below:
spelling stays contiguous.

## Mechanism or bound (exact)

Conventions (R2):
- F = sorted(L); psi[j] is the L-row of F-row j; LF = psi^-1; T[t] = F[x_t] with x_{t+1} = psi[x_t].
- R = thin runs (width <= 16) plus p; a thick run containing p is split there. m = |R|. J = LF(R), and the I-rank
  is the rank in J.
- Strips are the thick L-runs. Roots are maximal J-blocks inside one F bucket.
- **F-segments** are the strip images LF(S) plus the roots. They tile [0, n) (asserted).

**Law W1 (lockstep = R2's tower; proof).**
- On a strip image LF(S), psi is the translation onto S, because S is an L-run.
- So the rows y whose next k F-segments are the same G_1..G_k, followed by the same root rho, form one interval.
  That interval is exactly a depth-k piece of R2's backward tower under rho.
- LF is a bijection, so pieces at one depth are row-disjoint.
- Therefore "same F-pieces in lockstep to the same LF(R) block" holds **iff** the rows share an R2 tower piece.
- Measured on 16 fresh blocks:
  - tower pieces / band floors = 0.878 (median 0.886, range 0.80-0.93): 12% sharing;
  - content suffix nodes / band floors = 0.533 (median 0.549): 47% sharing.
- **The premise's "exactly when" is false for content sharing.** Lockstep is sufficient but not necessary. 39% of
  tower pieces duplicate another piece's content.

**Law W2 (content node = label quotient; characterisation, and why it does not give an algorithm).**
- A content node u is the class of tower pieces that spell the same suffix u.
- Its row set is Z_u = SA(u) ∩ {τ = |u|}. Then Z_{cu} = LF(Z_u ∩ thick ∩ L^-1(c)), and Z_c = J ∩ bucket(c).
- This is the only run/piece-space characterisation, and it is scattered:
  - Merging row-adjacent pieces with equal content still leaves 0.918 of the pieces (median 0.927) as separate
    intervals, which is 1.51 intervals per content node.
  - I-coherent merges, which would let one record stand for several pieces, are 0.4% (median 0.996 of the pieces
    remain).
  - The SA interval contains 5.76x the rows of Z_u (median 5.93, 8 blocks with the SA oracle).
  - Z_u = SA(u) for only 32.8% of nodes (median 31.6%).
- Creating each content node once therefore needs one of:
  - (a) visiting every tower piece and interning (parent content, byte);
  - (b) backward search over SA intervals, which is at least 2 rank queries per node, plus a τ filter for the 67%
    of nodes where Z_u is not SA(u). τ is the quantity under construction, so this is circular.
  - (c) interning words at birth (DE:164).
- The compacted content trie is small (0.22M nodes x1), but it cannot be found without visiting the pieces. This
  is a cost bound, not an impossibility: all three routes cost more than 39.79 (see Charged budget).

**Mechanism W3: the forward same-past tower (FT).** This is the exact prefix DAG in row space.
- **Start.** Level 0 holds the R-blocks, as row intervals, with D = origin.
- **Step.** Intersect every piece with the F-segments. The F-segments are sorted and tile [0, n), so the overlaps
  are contiguous.
  - **Overlap with a root: a leaf (band).** D-start = piece D + offset; I-start = root I-start + offset; word
    length = level + 1; the word is the piece's prefix plus the root byte.
  - **Overlap with a strip image LF(S): a child.** psi translates it into S, keeping the same D-offset, and the
    child's prefix is the parent's prefix plus byte(S).
- **Proof.** The leaves are the maximal intervals of R rows whose full segment path (R-block, strip images ...,
  root) is identical. This relation is the same one R2's tower partitions by when read backward (W1). Both are
  maximal (splits happen only at segment and R-block ends), so **the FT bands equal R2's bands, which R2 proved
  and checked equal to Open's on 233/233.**
- Words come from the per-lane depth-first stack. A band's word is a contiguous slice of it.
- **Forward nesting (fn).**
  - A strip S is fn when its rows lie inside one F-segment. Then a piece entering S cannot split there.
  - Of the strips, 77.6% are fn (585,688 x1). Their chains have mean length 3.0 and maximum 44; 99.86% are <= 32
    bytes.
  - Chains are precomposed into the F-segment record as (composite translation, chain string).
  - A jump then costs a string push with no dependent lookup. The only dependent walk events are searches in
    non-fn strips, whose cut lists span at most 256 segments on these blocks.
- **Lanes.**
  - Each lane runs depth-first over the subtree of one step-0 child.
  - A piece that crosses an F-segment end (a split) takes the scalar path: it emits the root-overlap bands,
    continues with one child and pushes the others.
  - A lane ends when its piece lies in one root. That is one band and one exit.
- **Exit counts x1:**
  - lane starts 255,483: 191K step-0 children and 64K pushed siblings;
  - lane exits 255,342;
  - walk splits 108,782;
  - total scalar exits 364,124 = **0.440 per band** (range 0.41-0.47 per block).
  - Literal bands, 458,991 (55.4%), come straight out of the step-0 overlay, which is R2's overlay merge.
- **Merging in the forward DAG direction is not worth it.** Pieces touching in rows inside the same strip at the
  same level would merge only 2.6% of floors (fwd_sync_intervals / fwd_floors = 0.974). The FT stays a forest.

**Spelling.**
- The DAG is internal to construction. Every band leaves with a contiguous word, exactly as Open emits it:
  - **inline16** (<= 16 B): one 16-byte copy from the lane stack;
  - **LONG**: copied from the stack into the spelling buffer under Open's hash dedup.
- The chase is unchanged: one blind 16-byte store for inline16, and a copy for LONG.
- Segment-list spelling from DAG nodes is rejected by the SLP-during-emission KILL (DE:15/16: 1.08x slower than
  flat spelling, DFS 1.56x).
- A suffix-maximal contiguous layout would store 6.31M of the 7.69M distinct word bytes x1 (0.82). It saves storage
  only, and it needs content interning (W2). Rejected.

## Exactness

All 19 blocks pass every check. Oracles are used for counting and checking only.
- FT bands == R2 backward-tower bands as (D, I, w, len) arrays.
- Bands tile R (`fwd_ok_tile`).
- The I-target of every row equals the J-rank of its tour successor (`fwd_ok_map`, against `b.tour(R)`).
- Word length equals the tour gap (`fwd_ok_len`).
- **Forward word bytes match T.** A 64-bit polynomial hash of each band's word, accumulated along the FT path,
  equals the hash of T[sa(D) .. +len) (`fwd_words_ok`).
- Band count equals Open's (block-costs.tsv).
- Content-id partition == word partition.
- Forward floor widths sum to exactly n - m (`fwd_floor_widths_eq_thick`).
- Block 47 reproduces R2 exactly: pieces 34,499, floors 33,574, suffix-trie nodes 19,867, prefix trie 5,278.

Blocks checked:
- 47; 54 and 303 (p inside a thick run);
- the 16 fresh blocks: fit 7, 93, 162, 208, 19, 87, 137, 188; held-out 240, 279, 341, 421, 246, 297, 353, 403.

Edge cases:
- **Primary.** p is a singleton R-block, so its LF image is in J, and the tour through R passes p.
- **Periodic blocks (R1 contract).**
  - The FT walks only from R rows, so it visits only cycles of psi that meet R.
  - The chase takes the tour length from p back to p. If it is less than n, the R1 gcd contract applies
    (n % length == 0, repeat the primitive word).
  - The floor-width guard becomes "Σ widths <= n - m" (equality holds on all 19 blocks; 0 of the 233 corpus blocks
    are periodic).
- **RLE1 seams and CRC.** Band words are pre-RLE1 bytes. RLE1 decoding and the CRC run downstream on the chase
  output, unchanged.
- **Malformed input.** Any L gives a permutation psi, so every forward path from R returns to R within its cycle and
  the FT terminates.
  - Guards: Σ floor widths <= n - m; lane-stack depth capped (1 KiB per lane, with a scalar spill path; max depth
    981 B on these blocks); chain strings capped at 32 B per record (longer chains become several jumps).
  - An out-of-range origPtr is rejected upstream.
  - On any guard failure, abort to Open's path.

## Counts

16 fresh blocks: `fresh8.jsonl` (7, 93, 162, 208, 240, 279, 341, 421, with the SA oracle) and `fresh8b.jsonl` (19,
87, 137, 188, 246, 297, 353, 403). Totals are in `agg16.txt`, per-block spread in `stability.txt`, and x1 is
projected on the anchor printed beside each row.

| quantity | 16 blocks | x1 | ratio |
|---|---:|---:|---|
| Open elimination steps | 170,252 | 2,668,970 (exact) | 1 |
| P8 band floors / word bytes | 716,689 / 769,413 | 11,244,755 / 12,072,613 (exact) | |
| bands (literal) | 52,724 (30,281) | 827,858 (458,991) (exact) | |
| R2 tower pieces | 629,321 | 9,767,342 (exact) | 0.878 of floors |
| content suffix nodes | 382,050 | ~5.99M | 0.533 of floors |
| content compacted (branching) | 13,973 | ~0.22M | |
| content row intervals / I-coherent | 577,518 / 626,746 | | 0.918 / 0.996 of pieces |
| SA(u) rows / Z_u rows (8 blocks) | 41.48M / 7.20M | | 5.76x; Z_u = SA(u) for 32.8% of nodes |
| FT pieces / floors | 381,908 / 346,342 | ~5.93M / 5.38M | 0.533 / 0.483 of P8 floors; 0.607 of R2 pieces |
| FT prefix trie (content) | 197,297 | ~3.10M | |
| FT searches + jumps (no precomposition) | 277,356 | ~4.34M | 1.62x Open steps |
| **FT walk searches (precomposed chains)** | **151,021** | **~2.37M** | **0.887x Open steps** (median 0.886, range 0.63-1.09) |
| FT chain jumps (string pushes) | 90,769 | ~1.42M | |
| FT 16-ary levels / span > 16 | 183,083 / 32,062 | ~2.87M / 0.50M | |
| FT lane exits / walk splits / extra split overlaps | 16,262 / 6,928 / 10,251 | ~255K / 109K / 161K | 0.440 scalar exits per band |
| fn strips / chain length sum / max | 39,022 / 118,515 / 44 | ~586K | 77.6% of strips |
| per-band unshared events (P8 + same precomposition) | 548,354 | ~8.60M | FT events = 0.506 of it |
| distinct word bytes / suffix-maximal | 489,881 / 401,895 | ~7.69M / 6.31M | 0.82 |

Hierarchy of dependent walk events x1 (`price.txt`):
- P8 lookups 12.07M (4.52x Open steps)
- R2 tower 6.04M (2.26x)
- R3 rigid chains 5.06M (1.89x)
- P10 own lookups 4.96M (1.86x)
- FT searches + jumps 4.34M (1.62x)
- **FT walk searches 2.37M (0.887x)**

P10 has fewer own lookups than FT has pieces because it also reuses across R-block gaps. FT has no such reuse, but
it precomposes chains and leaves literal bands to the merge.

## Charged budget

x1 ms pf. Prices are from map/prices.md (rows cited), P9.3 for the realised interval-walk event, and P9/P10 VM
measurements (used only to reject). Counts are exact x1 where the operation is R2's (overlay 1,843,064; strips;
components; bands; LONG), and projected otherwise. Full table: `price.txt`.

**A. Content suffix DAG.**

| route | charge | ms |
|---|---|---:|
| A1: R2 tower + content probe per piece | R2 Tier B 33.86 - LONG dedup 0.88 + 9,767,342 x 1.33 (rand_hop_mlp_open_l2 i9p:4961) | **45.97** |
| A1 with R2's events at the realised 2.85 ns (P9.3), not 1 MLP hop | | **55.15** |
| A2: SA-interval backward search, lower bound | 2 x 5.99M x 5.2 (rank_wavefront_op i9p:5096); τ filter, bands and bytes excluded | **>= 62.34** |
| A3: birth interning (DE:164, already STOP) | 827,858 x 75 (hash_intern_word i9p:5104) | 62.09 |

All three exceed 39.79: **STOP.**

**B. FT, variant V2: R2-style cut lists with 16-ary SIMD search.**

| op | count x1 | ns | ms | row / allowance |
|---|---:|---:|---:|---|
| strips bucketed by byte | 755,021 | 4.1 | 3.10 | radix_pass_8b i9p:5111-5118 |
| component records, D-starts | 1,299,633 | 0.52 | 0.68 | word_copy_le16 i9p:4975 [A5] |
| overlay merge, incl. literal bands, fn flags, cut lists | 1,843,064 | 2.9 | 5.34 | radix_pass_4b [A2] |
| forward chain precomposition (memo hop + string) | 585,688 | 3.91 + 1.02 | 2.89 | rand_hop_l2_128k i9p:4912; word_copy_le64_avx2 |
| **setup** | | | **12.00** | |
| walk search events | 2,367,494 | 2.85 | 6.75 | **P9.3 realised SIMD [C1]** |
| 16-ary search levels on L1 cut lists | 2,870,116 | 0.67 | 1.92 | rand_hop_mlp_open_l1 i9p:4954 [A3] |
| span > 16 mispredict | 502,623 | 3.65 | 1.83 | branch_miss i9p:5146 [A4] |
| chain-string pushes | 1,418,937 | 0.72 | 1.02 | word_copy_le32_avx2 |
| lane-stack byte store per search | 2,367,494 | 0.52 | 1.23 | word_copy_le16 (R2 did not charge this) |
| lane exit / walk split mispredicts | 255,342 / 108,782 | 3.65 | 1.33 | branch_miss [A4] |
| refill pops / split pushes | 255,483 / 160,958 | 0.67 | 0.28 | rand_hop_mlp_open_l1 |
| **walk** | | | **14.37** | |
| band records + inline16 + LONG (R2's rows) | 827,858 / 262,001 / 10.24M B | | **1.45** | [A5, A6] |
| **V2 total** | | | **27.82** | margin 11.97 = 1.49 bars against 39.79 |

**Variants and sensitivities:**
- **V1 (P9.3 balanced pieces, fixed 4-window):** 27.06-32.06. Balancing is 3-8 ms (P9.3 estimate); it replaces
  the 16-ary levels and the span mispredicts.
- **P9 applied: walk events at the scalar 7.9 ns (floor2 low end):** 39.78. No bar remains: **scalar STOP.**
- **P10 applied: measured scalar per-band handling, 25-40 ns VM, on the 364,124 scalar exits:** 35.32-40.78. This
  is at most 0.56 bar.
- **A2 fails** (overlay at interval_isect 7.4 ns): 36.11. **P10 exits and A2 failing together:** 43.61-49.07, over
  budget.
- **Break-even walk-event price:** 7.91 ns against 39.79; 1.66 ns against Open's floors.
- **Against Open:** saves 20.02 against stale Open 47.84, or 7.1-12.5 with P10 exits. Loses 2.81 against Open's
  floors 25.01.
- **Same convention for R2's tower:** with its 6.04M events at 2.85 ns it costs 43.04, over budget. FT is about 15
  ms cheaper.
- **Tier A (P8 convention, like-for-like only, not realisable per P9):** FT 13.93; R2 tower 23.77; P8 25.74.
- **VM-shaped reject check, with the principal's P10-SIMD method** (lookups + refills at about 24 ns + pieces and
  balancing 17):
  - FT = 6.75 + 8.8 + 17 + overlay 5-8 + precomposition 3-4 + stores 2-3 + bands 1.5-3, about 44-51 ms;
  - P10-SIMD is 50-55, and Open is about 55 (48-70).
  - FT is not rejected, but it is about 0.8-0.93x Open: about 1 bar.

**Conditional allowances (labelled):**
- **C1:** FT's interval lanes (a piece width compare plus a split exit into a scalar path) run at P9.3's realised
  2.85 ns per event. This is measured for P8's balanced walk, not for FT.
- **A2:** the overlay is a branchless merge at one 4-bit radix pass per output piece. This is R2's A2, and the
  literal bands depend on it.
- **A3:** 16-ary SIMD levels on L1-resident cut lists cost one L1 gather.
- **A4:** each data-dependent exit mispredicts once. This is a model; P10's measured 25-40 ns per band is the reject
  check.
- **A5, A6:** as in R2.
- **L2 residency:** F-segment records with precomposed chains, about 175 KB per average block, plus cut lists,
  chain strings and 16 lane stacks, about 210 KB in all. That is marginal for the i9's 256 KiB L2. P10's 186 KB
  window table showed no hidden L2 advantage.

## Verdict

**1. Content suffix word DAG from the strip IET: STOP (cost-bound).**
- Scope: any construction of content suffix nodes from runs + primary row.
- The lockstep law (W1) characterises R2's tower exactly, and it gives only 12% sharing.
- Content nodes (47% sharing) are a label quotient (W2) with no interval form.
- The routes cost 45.97 (55.15 at the realised event price), at least 62.34, and 62.09 against 39.79.
- **Changed premise needed to reopen:** a source of content ids that is free in Pass 1, which none of the
  captures shows.

**2. Forward same-past tower FT (by-product): CONDITIONAL, about 1 bar at best.** Scope: replacing arena +
elimination + seal with an AVX2 lane walk.
- Exact by law W3, and checked on 19 blocks.
- Charged 27.82 under C1 + A2-A6.
- STOP as a scalar realisation (39.78).
- At the bar under P10's per-band realisation (35.3-40.8).
- It does not beat Open's floors.
- Against the P10 family conclusion ("must emit FEWER bands or batch band records branch-free"): FT emits the same
  bands, but it moves 55% of them into the merge and cuts scalar exits to 0.44 per band. It also has the lowest
  dependent-event count of the family (0.887x Open steps).
- The fixed costs are unchanged: pieces table, overlay, and 827,858 records.

**Next step, only if the principal wants to test the exit lever: a native scalar FT body A/B in `lane.rs` against
`prb`.**
- Build: `prb`'s Mv32 window records + a depth-first split stack + precomposed forward chains + literal bands from
  the overlay.
- Measure B/C0 and mispredicts per band on the VM.
- Kill if all-in exceeds 0.457 C0, which is one bar under Open's replaced 0.549 C0.
- Prediction from P10-calibrated counts: 0.44-0.70 C0, central about break-even.
- Otherwise park it beside P8-SIMD and P10-SIMD.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/word-dag
python3 wdag.py 47 > check47.jsonl                                  # R2 regression (block 47), ~1 s
python3 wdag.py --no-sa 47 54 303 > exact3.jsonl                    # p in thick runs + 47
python3 wdag.py 7 93 162 208 240 279 341 421 > fresh8.jsonl         # with SA oracle
python3 wdag.py --no-sa 19 87 137 188 246 297 353 403 > fresh8b.jsonl
python3 agg.py fresh8.jsonl fresh8b.jsonl > agg16.txt               # writes agg.json
python3 stab.py > stability.txt
python3 price.py > price.txt                                        # reads agg.json, writes price.json
```

Each script runs in under 2 minutes, on at most 8 blocks.
