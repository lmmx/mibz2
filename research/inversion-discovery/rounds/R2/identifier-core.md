# R2 identifier-core: a separate exact path for the identifier core (43% of visits)

Status: **FINAL (R2 inventor "identifier-core"), 2026-12-24. Verdict STOP** for the class decomposition at
current prices (the task's single-phase design D1 is a clear STOP; the two-phase variant D2 found here
models -8.98 ms of hop work but nets -6.42 (opt) / +9.59 (meas) ms against a -8.05 ms bar). It is an exact
constant-factor restructuring, and its ceiling is <= 15.9-22.8 ms (Runs->Output scope), <= 33% of the
69.74 ms 10 GB/s need. Build-free: Python + numpy on the captures, 233 blocks, each script < 1 min.

## Question

census-tour 2.2: 43.2% of Open's visits (I = 11,467,407) are 1-byte visits inside random identifiers
(SHA-1 "hash" values, statement GUIDs). That is 5.5% of bytes, with 65.7% of their rows in width-1 L runs.
Open charges each such visit pass1 + wiring + chase + spelling (~5 ns). The changed premise against BRIEF
s4 and R1 is to split the retained set by a CONTEXT CLASS decided locally. The class gets a compact
representation: an L2-resident link table, literal bytes fused into the chase output, and entry/exit
stitching to Open's tour. Open keeps the rest. The work required:
- an exact local rule;
- coverage, false inclusions, stitch events, table sizes against 256 KiB, and successor-in-class;
- floor and measured prices against ThinQ+Bands->Output 99.60 and Links->Output 90.61 (pf);
- a statement of whether this is a constant-factor change, and its ceiling.

## Mechanism (exact)

**Class rules.** Every rule excludes the primary row p, and A_id = [0-9a-fA-F$-].
- **p1AA_id** = thin run (w <= 16), with L byte and F byte both in A_id. Pass 1 decides it per run (per row
  where a thin run straddles an F-bucket boundary), given the byte counts.
- **rA_id** = R ∧ A_id[F]. This is the F-bucket class. All retained rows of one F bucket form one
  contiguous D-range, so K is a union of whole bucket D-ranges. There are 2,494 class changes in D order
  over all 233 blocks: bucket boundaries only, about 10.7 per block. No per-row test exists, and
  renumbering is one offset per bucket. Every band lies inside one F bucket, because all its rows share
  the first byte of their word, so wiring needs one offset per band. Of the rules measured (C1), this is
  the one that costs nothing to decide.

**D1, the task's premise: single phase.** Rows are renumbered K-first, giving a dense K table and a dense N
table. Open's lanes are kept. The bytes of K∧literal stretches of at least 16 visits are fused into the
chase output. Class flips are stitched in the chase.
- Structurally this is row renumbering by class, which is the #20 family. The changed premise is the
  class-first order rather than cycle order.
- C2 measures the chase gain at equal entry width: -0.03 ms.

**D2, a new variant: two-phase contraction.** Its changed premise is that the class is never chased mixed
with the rest. The order is as follows.
1. **Wiring.** Wiring writes K rows into the dense K table and N rows into the dense N table. While wiring
   a row z ∈ N whose target x is in K (a range compare on x's D-rank), it appends (z, x) to a stitch list.
   That list is in wiring discovery order, which is the I (queue) order of x.
2. **Phase 1.** Twelve lanes take stitch entries in list order. Each lane walks K links from x and appends
   each visited row's word to a stretch buffer: the literal byte is the code; a non-literal word is copied
   from the code page. The walk stops at the first target y outside K. The lane then writes a descriptor
   (offset, length) for stretch s. It patches z's N link to point to y and carry "unit s": in the code
   field if there is room, otherwise in a side array. If z is literal, its byte is prepended to unit s, so
   z then emits one code.
3. **Phase 2.** Open's chase runs on the N table (96 anchors over N-ranks, from p). Each patched visit emits
   z's code (unless folded) and unit s.
4. **Spelling.** Spelling is Open's, plus a unit copy: <= 16 B branch-free like inline16, 17-64 B by
   le32/le64 plus a dispatch, and > 64 B as a long visit.
5. **Settle.** Settle (RLE1 + CRC fused) is unchanged.

The hop count is still m. Only the order and the table sizes change.

**D0, a class-free control.** This is an Open-internal spelling change with no class and no chase change.
Runs of 8 (or 16) consecutive literal codes on the code tape are detected by one compare against 256 and
stored as one packed 8 (or 16) byte write. It measures whether the spelling saving needs a class at all.

## Exactness

- **Law.** TwoStepSelection.subsetTour_bwt says any retained set containing origPtr spells t. Apply it to
  N ⊂ R with p ∈ N. The first-return tour on N spells t, with return words
  W_N(z) = W_R(z) · W_R(x_1) ··· W_R(x_l). That is the concatenation along the psi orbit from z to its first
  return to N, and its last byte is L[y].
- Phase 1 computes exactly psi_N(z) = y and W_N(z) by walking psiR through K, because the first return of
  a first return is the first return. Renumbering K and N separately is free by
  WiringChase.orbitOutput_conj. Units against codes is free by ChaseSpelling.spellTape_merge_two. D1 and D0
  use only those two laws.
- **Primary row.** p is excluded from K. This was asserted on all 233 blocks for both rules (the tour's
  first visit is never in K). So every stretch has an entry predecessor z ∈ N on p's cycle, and phase 2
  starts at p.
- **Acceptance and fallback.**
  - Phase 1 must take exactly |K| K-hops summed over all stretches; a lane is bounded by |K|.
  - Phase 2 keeps Open's test: taken == |N| and the followers form one 96-cycle.
  - On either failure, Open runs unchanged. If K is empty, the block is Open. If |N| is too small for 96
    anchors, use fewer anchors or Open.
- **Counterexamples.**
  - (a) If p were in K, its stretch would have no entry. Excluded.
  - (b) A K-only psi cycle has no stitch entry and is never walked. It arises only for non-primitive or
    invalid input, and the phase-1 count catches it.
  - (c) There are non-literal K rows: 614,303 for rA_id, 36,852 of them longer than 16 B. Their whole word
    goes into the unit. That is exact and charged.
  - (d) Stretch ids can exceed the link code field: 46/233 blocks have more stretches than half of
    2^(32-bits). These use the side array, which is charged.
- **Periodic blocks.** The R1 Q1 contract applies first:
  1. check p < n;
  2. g = gcd of the maximal run widths (merging cut records);
  3. if g > 1, reduce to (L'', p div g), decode, emit W^inf cut at n;
  4. RLE1 and CRC run over the replicated T.

  All 233 blocks have g = 1. If an unreduced g > 1 block reached D2, phase 1 would complete (the stitch
  list covers every cycle), but phase 2's taken == |N| would fail and Open would run.
- **RLE1 seams and CRC.** The output byte sequence is identical, so the fused settle runs unchanged in
  output order. A seam across a unit boundary is an ordinary byte position. The CRC covers the final
  output once, and stretch-buffer bytes are not CRC'd. laneSplitCRC still holds if lanes split.
- **Malformed input.** The class is a pure function of (F bucket, L byte, w), so any input gives a valid
  partition. With the checks above, the failure behaviour is Open's.

## Counts

All counts are for 233 blocks (C233; m 26,567,581; n 209,697,662). The tour, sa and psi are used only as
analysis oracles, to place visits in time. Raw outputs are in `rounds/R2/identifier-core/`.

### C1. Class census (`census.py all out_all233.jsonl; agg.py out_all233.jsonl > agg_all233.txt`, 43 s)
Literal visits are 21,672,913 (0.816 m). **I** (the census-tour reference: literal visits in maximal
literal streaks of at least 32, in tour order) is **11,467,407 = 0.4316 m**, which reproduces census-tour
2.2 exactly. A "stretch" is a maximal cyclic run of K visits. Entries equal exits equal stretches, which
are the stitch events.

| rule (decided at) | K | K/m | cov of I | K \ I | stretches | /block | mean | K step stays in K | **I step's successor in K** | non-lit K | K table @4 B KiB mean/max | blocks > 256 KiB @4 B / @3 B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| lit (seal) | 21,672,885 | 0.816 | 1.000 | 10,205,483 | 2,459,410 | 10,555 | 8.81 | 0.887 | 0.975 | 0 | 363/751 | 229/79 |
| litAA_id (seal + L) | 17,114,918 | 0.644 | 0.971 | 5,974,987 | 1,896,306 | 8,139 | 9.03 | 0.889 | 0.952 | 0 | 287/650 | 112/40 |
| **p1AA_id (Pass 1)** | **17,409,699** | 0.655 | **0.971** | 6,269,768 (36.0%) | **1,812,226** | **7,778** | 9.61 | 0.896 | **0.953** | 294,781 | **292/650** | **141/42** |
| p1AA1_id (Pass 1, w = 1) | 8,801,880 | 0.331 | 0.661 | 1,218,157 | 1,803,356 | 7,740 | 4.88 | 0.795 | 0.658 | 34,875 | 148/559 | 16/1 |
| **rA_id (F bucket, free)** | **19,247,353** | 0.724 | **0.982** | 7,982,730 (41.5%) | **2,613,914** | **11,219** | 7.36 | 0.864 | **0.959** | 614,303 | **323/682** | **218/55** |
| p1AA_hex / rA_hex | 15.03M / 18.02M | | 0.781 / 0.887 | | 2.93M / 3.76M | | 5.13 / 4.80 | | 0.764 / 0.864 | | 252 / 302 | 58 / 175 |

- Stitch events per block for p1AA_id are p0 3,675, p10 5,400, median 7,094, p90 11,400, p100 19,234
  (`irs.py`); for rA_id, median 10,116 and max 28,276.
- I touches 8,782,057 runs (0.766 per visit), and 66.5% of I rows are width-1.

Readings:
1. The best local rules cover 97-98% of I. They are 1.5-1.7x larger than I, because dates, Q-numbers,
   coordinates and short ids share the alphabet.
2. The class is not a closed sub-walk. There are 1.8-2.6M stitch events, and 10-14% of K steps leave K.
   Restricting to width-1 rows, the "65.7%" population, halves K but shatters stretches to 4.9 visits.
3. **The K table is not L2-sized**: 292-323 KiB mean, with 141-218 of 233 blocks over 256 KiB. Random
   identifiers hop uniformly across the alphabet buckets, so no L2-sized sub-partition is local.

### C2. Single-phase split (D1 chase side; `cachesim.py`, `cacheagg.py`)
**Model.** There is one link load per visit in Open's lane order: 96 anchors at D-ranks
root + i*m//96, and 12 round-robin lanes. The cache is a fully associative LRU of 32 KiB / 256 KiB / 1 MiB
on 64 B lines, the projector's own machine (research/distillate/README.md step 2).
ns/row = (1-a32) 0.67 + (a32-a256) 1.33 + a256 4.45 (rand_hop_mlp_open_l1/l2/l3 10T, prices.md s4
i9p:4954-4968), where a = load misses / line accesses per row (2.316, footprint-233.tsv).
**Calibration (Open, C233):** miss 0.380 / 0.142 against the projector's 0.376 / 0.150 (i9f:56-57), and
1.364 ns/hop against the projector's 1.386 and the chase stage's 1.390.

| layout (p1AA_id) | K hop ns | non-K hop ns | all ns | delta x1 ms |
|---|---:|---:|---:|---:|
| open (one D-indexed table, 4 B) | 1.379 | 1.334 | 1.364 | 0 |
| split4 (dense K + dense N, 4 B) | 1.378 | 1.334 | 1.362 | **-0.03** |
| split3 (K entries 3 B) | 1.208 | 1.278 | 1.232 | -3.49 |
| open3 control (S12: every link 3 B, NO class) | 1.220 | 1.200 | 1.213 | -4.67 (S12-scaled) |

- In Open's chase, identifier hops cost only 3% more than the others.
- A class-separated table at equal width is worth nothing.
- The 3 B gain comes from entry width, not class: open3 beats split3. That is the narrow-link STOP
  (stops-ledger J, DE:277/186).
- For the class `lit`, split4 changes the hop by +0.0005 ns/visit (S12).

### C3. Two-phase D2 hop work (`cachesim2.py all 4 ix [rule]`, `cacheagg2.py`; same machine, cache carried across phases)

| rule, phase-1 order | K entry | K hop ns | patch ns | N hop ns | hop work ms (Open model 36.23) | delta x1 ms |
|---|---:|---:|---:|---:|---:|---:|
| p1AA_id, I order of x (wiring discovery order) | 4 B | 0.983 | 0.821 | 0.943 | 27.24 | **-8.99** |
| p1AA_id, I order | 3 B | 0.907 | 0.815 | 0.939 | 25.86 | -10.37 |
| p1AA_id, D order of z (needs a sort) | 4 B | 0.955 | 0.805 | 0.938 | 26.68 | -9.55 |
| **rA_id, I order** | 4 B | 0.963 | 0.821 | 0.898 | 27.25 | **-8.98** |
| rA_id, I order | 3 B | 0.893 | 0.817 | 0.894 | 25.86 | -10.37 |
| S12 controls (p1AA_id, 4 B): random order / tour order | | 1.323 / 1.122 | | 0.964 | | -2.45 / -6.57 |

The gain has two separately measured parts:
- **Table size.** The N table is small: 154 KiB mean (p1AA_id, 19 blocks over 256 KiB) and 123 KiB
  (rA_id, 8 over). Phase-2 hops therefore become L2 hits. In random order this part is worth about
  -2.5 ms.
- **Co-travel.** Phase-1 lanes start queue-adjacent stretches, which co-travel (census-tour 2.8) and share
  lines. That is about -6.5 ms. These are not twin merges (the #283 premise): no load is removed, and only
  the order changes.

The 3 B rows are the narrow-link family and are not used in the budget.

### C4. D2 structure (`d2counts.py all d2counts_all233.json`, 4 s)

| | p1AA_id | rA_id |
|---|---:|---:|
| stretches (units) | 1,812,226 | 2,613,914 |
| entry z literal (folded: one code) / non-literal (second code) | 846,823 / 965,403 | 911,044 / 1,702,870 |
| non-literal K rows (at exits; > 16 B; their bytes) | 294,781 (100,813; 30,761; 4.98M) | 614,303 (231,171; 36,852; 6.70M) |
| K bytes into the stretch buffer | 22,095,600 | 25,335,184 |
| units by bytes: <= 16 / 17-32 / 33-64 / > 64 | 1,440,560 / 9,931 / 340,088 / 21,647 | 2,229,263 / 20,371 / 340,199 / 24,081 |
| stretches by visits: 1 / 2-3 / 4-7 / 8-15 / 16-31 / 32-63 / >= 64 | 578,388 / 557,961 / 284,721 / 45,450 / 6,090 / 339,607 / 9 | 1,105,319 / 652,851 / 352,199 / 156,037 / 7,538 / 339,958 / 12 |
| class changes in D order (renumbering cost driver) | 693,196 | 2,494 |
| N table KiB mean / max (> 256) | 154 / 390 (19) | 123 / 326 (8) |
| blocks whose stretch count > half the link code room | 35 | 46 |

The distribution is bimodal. About 340K stretches of 32-63 visits (the 40-hex SHA-1 and 32-hex GUID
bodies) carry 13.2M visits. The rest are 1.4-2.1M short stretches of 1-7 visits.

### C5. Literal spelling counts (class-free; `spell.py all spell_all233.jsonl`)
- Literal visits: 21,672,913 in 2,459,412 streaks.
- Packable in 16-code blocks: 11,122,128 (401,240 streaks of at least 16). In 8-code blocks: 15,242,688
  (728,367 streaks of at least 8).
- K∧lit (p1AA_id): 17,114,918 visits in 1,896,306 stretches. Of these, 12,365,384 are in stretches of at
  least 16 (341,288 stretches), which is the D1 fused set.

### C6. What does a literal visit cost in Open's spelling? (`regress.py`, REJECT-ONLY evidence)
- **Fit.** OLS over the 233 blocks: VM `spelling_med_us` (stage-times-vm.tsv @9792490c, non-fused spelling)
  against per-block literal visits, inline (2-16 B) visits, long visits and long bytes.
- **Without intercept** (R² 0.967): literal **0.80 ± 0.06** ns VM; inline 2.39 ± 0.26; long 31.0 ± 1.2;
  long byte 0.007.
- **With intercept:** literal 1.15 ± 0.20; inline 4.74 ± 1.32; long 31.9 ± 1.3.
- **Scaled to pf.** Dividing by the VM / pf ratio of the spelling part, 79.22 ms / (60.43 x 0.76) = 1.725,
  gives **0.47-0.67 ns per literal visit**.
- **Comparison.** The model split charges every visit 0.493 x 60.43 ms / m = **1.121 ns** (prices.md s3).
  That split is a count-weight model on a **stale** stage price, which "ranks ideas, does not size a
  saving".
- **Use.** The VM rejects sizing literal savings at 1.121. Literal visits are 22-31% of the VM spelling
  time while being 81.6% of the visits, against 40% under the split. The current primitive word_copy_le16,
  0.48/0.52 (i9p:4975, H), agrees with the VM. This evidence only rejects; it sizes nothing.

## Charged budget

Every count is C233 x1 ms (`price.py > price.out`; full line items with citations are in `price.out`).
- **opt** prices new work at 1T primitives or floors and removed Open work at its pf stage or model price.
  This is the most generous column.
- **meas** uses the 10T prices.
- Prices are from prices.md: s3 stage rows; s4 i9p rows rand_hop_mlp_open_l1/l2/l3 4954-4968,
  word_copy_le16 4975, le32/le64 4996-5004, long visit release-prices:43, branch_miss 5146,
  wire_row/wire_band 5075-5082, pass1_thin_run 5167, crc 5234; s5 cmp8_ssse3 0.175 and cmp32_avx2 0.282
  per run, rank512 5.07; s0 byte-store floor 0.017 ns/B.
- Both holes have the same bar, 8.05 ms (107.65 - 99.60 = 98.66 - 90.61). Every wiring-side or Pass-1
  item is charged even though it lies outside Links->Output, because the representation must be acquired.
  So the pass/fail verdict is identical for both holes.

**D2, rA_id (the best design), line items. The Open literal spell is shown at the stale split 1.121; see
the sensitivity table.**

| item | count | price ns opt / meas (source) | ms opt | ms meas |
|---|---:|---|---:|---:|
| hop work, phases 1+2 + patches vs Open (C3 model) | | rand_hop_mlp_open_l1/l2/l3 | -8.16 | -8.98 |
| spelling removed: K∧lit visits + folded literal entries | 19,544,094 | 1.121 (s3 split, stale) | -21.92 | -21.92 |
| unit copies <= 16 / 17-32 / 33-64 / > 64 B | 2.23M / 20K / 340K / 24K | le16 0.48/0.52; le32 or le64 + branch_miss; long 8.685/9.43 | 2.81 | 3.07 |
| fetch the unit (descriptor + bytes, random in tour order) | 2,613,914 | hop_l1 0.60 / hop_l2 1.33 | 1.57 | 3.48 |
| second code at non-literal entries | 1.70M (meas) / 7.32M hops (opt) | branch_miss 3.65 / ESTIMATE select 0.10 | 0.73 | 6.22 |
| dispatch of non-literal K words | 614,303 | branch_miss 3.36/3.65 | 2.06 | 2.24 |
| phase-1 lane refill | 2.61M (meas) / 19.25M hops (opt) | branch_miss 3.65 / ESTIMATE 0.10 | 1.92 | 9.54 |
| stretch-buffer bytes + 8 B descriptors | 25.3M B + 2.61M | store floor 0.017/B | 0.79 | 0.79 |
| stretch id via side array (code room exceeded) | 2,613,914 | 0 / hop_l1 0.67 | 0 | 1.75 |
| stitch-list append while wiring N rows | 7,320,228 | ESTIMATE 0.10/0.15 | 0.73 | 1.10 |
| per-band F-bucket offset in wiring | 827,858 | hop_l1 0.60/0.67 | 0.50 | 0.55 |
| class test | 0 | (F-bucket class: none) | 0 | 0 |
| settle (RLE1+CRC fused, same output bytes) | 209,691,304 B | unchanged (s0 / i9p:5220) | 0 | 0 |
| **net** | | | **-18.96** | **-2.17** |

p1AA_id adds a Pass-1 class test (14,386,587 thin runs x 0.175/0.282 = 2.52/4.06 ms), a per-row class
select (+wire_row, 4.92/5.69 ms) and band-start ranks (0.99/4.20 ms). Its net at the split is
-11.25 / +4.23 ms.

**Sensitivity to the per-literal-visit spelling price.** Each cell is net ms, opt / meas; the bar is -8.05.

| design | 1.121 (stale split) | 0.667 (VM+icpt, reject-only) | 0.48/0.52 (word_copy_le16, current) | 0.466 (VM, reject-only) |
|---|---:|---:|---:|---:|
| **D2 rA_id** | -18.96 / -2.17 | -10.08 / +6.71 | **-6.42 / +9.59** | -6.14 / +10.65 |
| D2 p1AA_id | -11.25 / +4.23 | -3.09 / +12.39 | +0.27 / +15.03 | +0.52 / +16.01 |
| D1 (task premise, branchy flips: 3.79M x branch_miss) | +8.94 / +15.69 | +14.56 / +21.31 | +16.87 / +23.13 | +17.05 / +23.80 |
| D1b (branch-free flips, ESTIMATE 0.10/0.15 per hop) | -1.15 / +5.83 | +4.47 / +11.45 | +6.78 / +13.27 | +6.96 / +13.94 |
| D0 pack8 (class-free) | -10.62 / -9.44 | -3.69 / -2.52 | -0.84 / -0.28 | -0.62 / +0.55 |
| D0 pack16 (class-free) | -7.60 / -6.19 | -2.54 / -1.14 | -0.46 / +0.50 | -0.30 / +1.10 |

- **Break-even for D2 rA_id.** It clears the bar at opt only if a literal visit costs at least 0.563 ns. At
  meas it needs at least 1.42 ns, which is above even the stale split.
- **Hole bodies, D2 rA_id at current prices:**
  - ThinQ+Bands->Output: 101.23 (opt) / 117.24 (meas) against 99.60.
  - Links->Output: 92.24 / 108.25 against 90.61.
  - Both 10 GB/s caps (37.91, 28.92) are missed by a factor of more than 2.

**Ceiling.** The identifier floor is one L2-resident hop per byte (P6) plus store and CRC, then wire_row,
then pass1_thin_run per run. Open's Pass 1 cost per thin run is (33.41 - 755,021 x 12.1) / 14,386,587 =
1.687 ns.

| scope | Open charges I (split / le16) | floor for I | ceiling saving (split / le16) | share of 69.74 ms |
|---|---:|---:|---:|---:|
| Links->Output (chase + spell + settle) | 30.09 / 23.19 | 16.00 | 14.09 / 7.19 | 20% / 10% |
| ThinQ+Bands->Output (+ wiring) | 33.97 / 27.07 | 18.45 | 15.51 / 8.62 | 22% / 12% |
| Runs->Output (+ Pass 1 of I's 8.78M runs) | 48.78 / 41.89 | 26.00 | 22.78 / 15.88 | 33% / 23% |

**Conditional allowances (labelled).**
- (A1) The hop prices come from the projector's fully associative LRU model, calibrated to Open's chase
  within 2%. No hardware validation exists for the phase-1 co-travel order.
- (A2) The ESTIMATE select price (0.10/0.15 ns) has no catalogue row. A cmov refill needs about 5 µops per
  hop, so the 0.10 is likely generous.
- (A3) In the opt column, removed Open work is priced at the pf stage or model price.
- (A4) The VM regression is used only to reject.
- (A5) The Pass-1 class test is priced at cmp8/cmp32 per thin run.
- (A6) sa, tour and psi are used only to measure. The decoder finds stretches by wiring and phase 1.

## Verdict

**STOP.** The decomposition is exact (subsetTour_bwt on N ⊂ R with p ∈ N, orbitOutput_conj,
spellTape_merge_two) and is a constant-factor restructuring. It does not pay at current prices.

- **D1, the task's design: STOP.**
  - The class table is not L2-sized: 141-218 of 233 blocks are over 256 KiB.
  - A class-separated table at equal width gains -0.03 ms. That is renumbering, and identifier hops are
    not the chase's expensive part.
  - The fused-byte saving is smaller than the flip handling: branchy +8.9 / +15.7, branch-free -1.2 / +5.8
    even at the stale split.
- **D2, the two-phase contraction with an F-bucket class: STOP at current prices.**
  - It is the one new effect here. Queue-ordered phase-1 lanes plus a small N table cut modelled hop work
    by 25% (-8.98 ms).
  - Units, dispatch, lane refill and fetches consume the gain: -6.42 opt / +9.59 meas against -8.05.
  - It reopens only if Open's literal visit is shown to cost at least 0.56 ns *and* a branch-free refill or
    dispatch at no more than 0.10 ns/hop is demonstrated.
- **The spelling side does not need a class.** D0, packing 8 literal codes per store, gets the same
  literal saving with no class. Its value depends on the same unknown: -10.6 ms at the stale split, -0.8
  at the current primitive.
- **Ceiling.** Even at the floor, an identifier path saves at most 7-14 ms (Links->Output), 9-16 ms
  (ThinQ+Bands) or 16-23 ms (Runs->Output). That is at most a third of the 69.74 ms the 10 GB/s target
  needs.

**Single most informative next step.** Make a native paired measurement of the shipped spell_settle cost
per literal visit on the S12 blocks: the code tape as is, against the same tape with runs of 8 literal
codes packed (the D0 pack8 arm). It decides three things at once:
- D0: -10.6 against -0.8 ms;
- D2's only path to the bar (a literal visit costing at least 0.56 ns);
- the identifier ceiling: 14.1 against 7.2 ms in Links->Output.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/identifier-core
python3 census.py all out_all233.jsonl && python3 agg.py out_all233.jsonl > agg_all233.txt      # C1, 43 s
python3 irs.py irs_all233.json                                                                   # C1 percentiles
python3 cachesim.py all p1AA_id > cachesim_all233_p1AA_id.jsonl                                  # C2, ~60 s
python3 cacheagg.py cachesim_all233_p1AA_id.jsonl footprint-233-chase.tsv > cacheagg_all233_p1AA_id.txt
for r in p1AA_id rA_id; do for k in 4 3; do sfx=$([ $r = rA_id ] && echo _rA)
  python3 cachesim2.py all $k ix $r > cachesim2_all233_k${k}_ix$sfx.jsonl                         # C3, ~30 s each
  python3 cacheagg2.py cachesim2_all233_k${k}_ix$sfx.jsonl cachesim_all233_p1AA_id.jsonl footprint-233-chase.tsv \
    > cacheagg2_all233_k${k}_ix$sfx.txt; done; done
python3 d2counts.py all d2counts_all233.json                                                     # C4, 4 s
python3 spell.py all spell_all233.jsonl > spell_all233.txt                                       # C5, 4 s
git -C /home/user/mibz2 show 9792490c:research/cost-map/results/stage-times-vm.tsv > stage-times-vm.tsv
python3 regress.py > regress.out                                                                 # C6, 2 s
python3 price.py > price.out; python3 price.py 0.52 | sed -n '/### Ceilings/,$p' > price_ceiling_052.out
```
footprint-233-chase.tsv holds the chase rows of research/distillate/results/footprint-233.tsv, obtained by
read-only `git show`. The S12 controls use `cachesim2.py s12 4 {rand,tour,dz}`.
