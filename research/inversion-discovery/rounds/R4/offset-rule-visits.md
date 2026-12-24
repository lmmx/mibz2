# R4 offset-rule-visits: bookkeeping-free visit skipping (a0, a1, S_B, and the rule that survives)

State: COMPLETE. Build-free. Scripts, raw outputs and the Lean file are in `rounds/R4/offset-rule-visits/`.
Fresh blocks: fit 9 57 99 143 178 206; held-out 237 280 342 380 413 427 (checked against `B.split()`).

## Question

R1's visit-lower-bound check left two windows UNDECIDED:

1. The offset-granular retained-set rules a0 and a1. With time bookkeeping, a1 was "dead on pf" by only 0.7 ms. Without bookkeeping it fitted pf at 56.2 ms.
2. S_B stepping without bookkeeping, which fitted direct at floors by 5.2 ms.

The changed premise is a rule that lets the chase compute the next retained row's D-rank (or skip k visits) from the current visit's band record and offset alone: no stores, no per-visit lookups beyond what Open loads, and no oracle.

This round decides a0, a1 and S_B under that premise. It also asks whether any such rule removes some of Open's paid visits (m = 26.57M at x1) for less than those visits cost.

## Mechanism or bound (exact)

### 1. What a0, a1 and S_B are

Reconstructed from R1's `analysis.py`, `analysis2.py`, `lz.py` and `gaps2.py`, and re-derived in `defs.py`:

- **S_A** = isa[starts of LZ77 variant-A phrases] (longest previous factor, or a fresh letter). z_A = 6.00M at x1.
- **S_B** = isa[last position of each variant-B phrase]. This is the classic copy + literal triple, and the row is the literal row. z_B = 4.59M. 99.79% of B phrases have a non-empty copy (`zb_copies.jsonl`: 145,620 of 145,931), so 4.58M phrases need a source.
- **a0**: R' = {x : key0(x) ∈ K} ∪ {p}.
  - key0 = (byte, width of x's maximal L run, offset of x in that run).
  - K = key0(S_A) of the **same** block.
- **a1**: as a0, with key1 adding the (byte, width) of runs i-1 and i+1.
- Both a0 and a1 are retained sets for a phrase-start-rank constructor (R1 C2/B1), which must contain S_A. R1 priced them as navigation (`families_priced.json`), at floors:

  | | nav floor | with bookkeeping | arena law |
  |---|---:|---:|---:|
  | a0 | 63.2 ms | 68.3 ms | +29.0 ms |
  | a1 | 56.2 ms | 58.4 ms | +31.2 ms |

  The budgets are 57.67 ms pf and 82.87 ms direct.
- **S_B stepping** (R1 C4): a tour of R(L) (runs <= L retained), plus psi gap steps to each S_B row at rank_wavefront_op 5.2 ns. The best L is 128:
  - 81.4 ms without bookkeeping;
  - 92.1 ms with bookkeeping (one time store per visited row at the 0.2151 wiring floor);
  - the budget is 86.56 ms direct.

The re-derivation on 8 fresh blocks (fit 9 57 99 143; held-out 237 280 342 413) agrees with R1:

| measure | here | R1 |
|---|---:|---:|
| tailored X_a0 / m | 0.887 | 0.897 |
| tailored X_a1 / m | 0.385 | 0.401 |
| S_A rows inside Open's R | 85.2% | 85.4% |

### 2. Lemma T: no time without stores (closes bookkeeping-free S_B)

**What a copy phrase needs.** A copy needs its source's text position (or its distance), that is, sa(x) of a row x visited earlier.

**What Open's representation holds.** It holds no per-row time (open-structure §1.6-1.8):
- links = code<<bits | next;
- the inline16 and spelling dictionary;
- p.

The chase holds O(1) registers. Up to z sources can be pending at any moment, because copy distances are long.

**Where a source time can come from.** There are three options:
1. **A store at x's visit.** This is R1's bookkeeping. A selective store needs a flag saying "x will be a source", which presupposes the future parse. A branchless conditional store is a per-visit store.
2. **A constructed sample table.** Building it needs the times at construction, which means a walk.
3. **A walk** (psi/LF steps).

**Under the no-stores premise only option 3 remains.** It needs at least one walk event per copy phrase, at the realised price of 2.85 ns or more (P9.3):
- 4.58M x 2.85 = 13.05 ms, more than the 5.15 ms floor margin (86.56 - 81.4);
- with option 1, the cost is 92.1 ms (R1).

Both are excluded at floors. At stage prices, V(128) alone is 50.00M x (1.433 + 0.338) = 88.6 ms > 86.56, before any gap step.

### 3. Lemma L2: chase-time skipping is dominated by a construction-time rewrite

**What the chase loads.** Open's chase loads one word per visit: links[x] = code(x)<<bits | next(x) (§1.7). The band record is not part of that load.

**What skipping y = next(x) requires.** The chase must obtain links[y] without loading it. That is possible from (code(x), next(x)) only if every row reached from code c has one successor code c' and an affine successor y -> y + delta_c. Call this per-code rigidity.

**Why that costs a lookup.** A 32-bit link cannot carry delta_c (17-18 bits) next to the code bits, so the chase needs a per-code table T[c].
- That is an extra load: rand_hop_mlp_open_l1 0.67 or _l2 1.33 ns (i9p:4954/4961). Under P9, a band or piece lookup realises at 2.85 ns or more (SIMD) and 7.9 ns or more (scalar).
- The saving is at most the chase hop, 1.433 ns pf.
- y's word must still be spelled, either through a composite code (a construction-time dictionary entry) or through a second spell.
- Per-code rigidity is rare: psi_D has P_1 = 14.35M pieces for 0.83M bands, about 17 pieces per band (census-tour).

**Conclusion.** The only realisation with zero per-visit cost writes the skip into links[x] at construction. That is RIF (section 4).

The same applies to a0 and a1 read as chase-time rules. For x with pi_R(x) ∉ R', pi_{R'}(x) needs either gap steps (priced in the Charged budget section) or a construction-time contraction, which is R1's nav price.

### 4. RIF (rigid-image fusion): the bookkeeping-free skip rule

Notation: Open's retained rows in D-order, ranks 0..m-1. succ = pi_R in D-ranks (the `next` field of links). W(x) is the return word.

**Definitions.**
- **Twin**: tw(a) ⟺ succ(a+1) = succ(a) + 1 and W(a) = W(a+1). The realisable test is links[a+1] == links[a] + 1 (same code, next + 1). The counts below use word equality (oracle), and code equality is a sufficient subset of it; see Uncertainty.
- **Fusable**: f2(a) ⟺ tw(a) and eq(succ a), meaning the image rows also carry equal words.
- **Units** are maximal D-runs of f2. F(Wmin) = rows of units of width >= Wmin.
- **Removed set** Y = succ(F) minus the protected rows (p and the 96 chase anchors).
- **Kept set** R* = R \ Y. **Heads** = F \ Y.

**Construction**, after Open's wiring. Removed rows keep their link slots and nothing is renumbered.
- **C1, twin scan**: fused into the per-band wiring loop, or one 32-bit run scan over links.
- **C2, selection**: per twin run of width >= Wmin, one access at its image. It reads the eq bits and sets the Y bits; both bitmaps are m bits, 12-21 KiB.
- **Walk**: an interval walk from the head units through Y, breadth-first by depth.
  - One event per glued interval: removed rows at the same depth with consecutive predecessors.
  - Rows inside an interval are read sequentially.
  - A head's chain ends at its first kept row; links[head] := (composite code, that row).
- **Codes**: one composite code per group, where a group is a maximal D-run of heads with equal part sequences.
  - Inline composites (<= 16 B) take a fresh 16-byte slot.
  - Long composites are appended to spelling without deduplication.

**Chase and spelling.** The code is unchanged. Acceptance becomes taken == m* = m - |Y|, plus the existing 96-cycle test.

**Families.**
- static(Wmin), for Wmin ∈ {2, 3, 4, 6, 8, 12}.
- adapt(g): the static(2) walk truncated where an interval narrows below g.

**Changed premise against earlier STOPs**:
- **DE:21** (post-Open row-graph contraction chases all row edges, 3.3x Open's constructor): RIF chases no per-row edges. Its random accesses are 2.06M at x1 for static6 (1.23M events + 0.83M selected runs), which is 7.8% of m.
- **DE:135** (packed pair walk, about 1 gather per row): RIF batches intervals, so there are 0.154 events per removed row, and rows are composed 5.2 deep per head.
- **DE:145** (1.90 rows per affine piece against a bar of 6.1): RIF selects only the wide-piece tail, 9.8 rows per selected twin run of width >= 6. It is the "elimination retaining longer words" that DE:145 calls for.
- **DE:104** (Open^2(16,4): -34.4% visits at 295 KiB/block of spelling, with INLINE = 16 spills):
  - RIF static6 removes 30.1% of visits;
  - its dictionary is about 3.2x Open's (+82 KiB/block);
  - long visits fall by 1.22% of m instead of spilling.
  - The DE:104 law 4 walk-wall failure is still unmeasured here, and the next step is its gate.
- **RS:4395** (10-15% of visits removed, 96.5% of them near-reuse, with publication arrays): RIF removes 30% at 68% near-reuse, and the reuse adjustment is priced. It needs no publication arrays.
- **P7, #283, R1 cut-orbit-copy-lengths**: RIF uses no time stores and no chase-time copies.

## Exactness

**The law.** Along the time-ordered tour from p, each removed row's word is appended to the open composite of the preceding kept row. `RifMerge.lean` (core Lean, `lean +leanprover/lean4:v4.37.1`) checks clean with no sorry or axiom. It proves:
- `cat_go`;
- `contracted_spells`: the contracted tour spells the same text;
- `length_go`: visits = 1 + kept rows, which gives taken == m*;
- `composite_eq_of_parts`: heads with equal part sequences share one code.

With the repository's tower law (`FirstReturn.firstReturn_subset_one`) and `TwoStepSelection.subsetTour_bwt` (any R* ∋ origPtr spells t), the R*-tour with first-return words spells T.

**Replay.** `rif.py` rebuilds R*, walks it from the mark via succ through Y, concatenates the R words and compares the result with T. It is byte-exact on 8/8 blocks x Wmin {2, 4, 8}, 24/24 cases (`rif_mix8.jsonl`, `replay_exact`).

**Primary row and anchors.** Both are protected (never in Y). Root and lane output offsets are therefore unchanged, and a protected row only shortens a chain.

**Periodic T = u^k.** Open's trace_cycle rejects the block (k cycles) and falls back to RetryFromRuns (§1.7), which rebuilds from runs and never reads RIF links.
- On a non-periodic block the single cycle passes through p ∈ R*, so every removed row is reached from a head.
- On a periodic block a fully removed cycle is caught by taken != m*, which leads to the same fallback.
- RIF work on such blocks is wasted and is charged as fallback. The R1 Q1 contract is unchanged.

**RLE1 seams and CRC.** T is byte-identical. Settle runs on the spelled stream, which already straddles words, pages and tiles (§1.9).

**Malformed input.** RIF runs after Open's validated wiring. psi is a bijection, so each removed row is walked once, and the walk is bounded by |Y| <= m. Any inconsistency, such as a chain longer than |Y|, aborts RIF and keeps Open's links.

**Code space.** Packed links without the XOR or wide variants need codes < 2^(31 - bits) (§1.6). The table shows (Open codes + groups) / limit, maximum over the 12 blocks; the worst is block 380 (bits = 18):

| family | codes / limit |
|---|---:|
| static2 | **1.58** (overflow) |
| static3 | **1.02** (overflow) |
| static4 | 0.82 |
| static6 | 0.61 |
| static8 | 0.51 |

**a0 and a1 without the oracle: counterexample to containment.** With keys pooled leave-one-out from the other 7 blocks:
- a0 misses **25,039 of 190,617** phrase starts (13.1%);
- a1 misses **104,567** (54.9%). For example, block 9 misses 12,084 of 20,988 and block 280 misses 17,380 of 35,469.

Learning curve for block 9 with pools of 1 / 3 / 7 blocks (the other blocks are similar, `defs_mix8.jsonl` `curve_*`):

| rule | S_A coverage | \|R'\| / m |
|---|---|---|
| a0 | 0.78 / 0.82 / 0.85 | 0.77 / 0.95 / 1.10 |
| a1 | 0.24 / 0.37 / 0.42 | 0.17 / 0.25 / 0.29 |

The tailored rules are exact only with K = keys(S_A) of the block itself, that is, with the parse (the output) in hand.

## Counts

### a0 / a1 / S_B on 8 blocks

Sources: `defs_mix8.jsonl`, `defs2_mix8.jsonl`, `zb_copies.jsonl`. "Transfer" means leave-one-out keys; "steps" are psi steps from the last retained text position to each missed start.

| block | split | m | z_A | tailored X_a0/m | tailored X_a1/m | a0 transfer: missed / X/m / steps | a1 transfer: missed / X/m / steps |
|---|---|---:|---:|---:|---:|---|---|
| 9 | fit | 99,505 | 20,988 | 0.872 | 0.332 | 3,159 / 1.099 / 81,427 | 12,084 / 0.292 / 2,705,133 |
| 57 | fit | 109,923 | 25,101 | 0.899 | 0.334 | 3,129 / 0.985 / 146,542 | 16,308 / 0.256 / 1,348,445 |
| 99 | fit | 107,784 | 26,140 | 0.932 | 0.456 | 4,033 / 1.107 / 98,073 | 13,823 / 0.401 / 1,898,700 |
| 143 | fit | 93,872 | 21,431 | 0.873 | 0.390 | 2,624 / 1.104 / 75,617 | 11,193 / 0.357 / 1,673,427 |
| 237 | held | 96,306 | 19,814 | 0.802 | 0.355 | 2,526 / 0.997 / 62,243 | 9,969 / 0.333 / 1,286,620 |
| 280 | held | 148,276 | 35,469 | 0.931 | 0.477 | 3,020 / 1.016 / 90,714 | 17,380 / 0.418 / 1,060,727 |
| 342 | held | 98,396 | 20,821 | 0.864 | 0.333 | 3,206 / 1.100 / 70,469 | 12,009 / 0.289 / 2,177,836 |
| 413 | held | 95,575 | 20,853 | 0.891 | 0.354 | 3,342 / 1.139 / 124,705 | 11,801 / 0.311 / 2,232,371 |
| **total** | | 849,637 | 190,617 | 0.887 | 0.385 | 25,039 / 1.064 / **749,790 (0.882 per Open row)** | 104,567 / 0.337 / **14,383,259 (16.9 per row)** |

### RIF on 12 blocks

Sources: `rif3_fit.jsonl`, `rif3_held.jsonl`. Twins/m is 0.434 (fit) and 0.447 (held). The near-reuse share of all visits is 0.567, and Open's long visits are 0.0645 m, matching block-costs.tsv `long_spells` to within 11 rows per block.

| family | split | removed/m | events/m | removed/event | groups/m | dict KiB/blk | Δlong/m | near share | literal share |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| static4 | fit / held | 0.384 / 0.388 | 0.089 / 0.086 | 4.32 / 4.49 | 0.0187 / 0.0196 | 152.9 / 151.9 | -0.017 / -0.015 | 0.69 / 0.66 | 0.75 / 0.74 |
| static6 | fit / held | **0.300 / 0.302** | 0.048 / 0.045 | 6.26 / 6.71 | 0.0116 / 0.0121 | 84.5 / 84.1 | -0.014 / -0.011 | 0.70 / 0.67 | 0.75 / 0.73 |
| static8 | fit / held | 0.233 / 0.251 | 0.029 / 0.030 | 7.96 / 8.37 | 0.0078 / 0.0082 | 51.9 / 54.4 | -0.010 / -0.009 | 0.69 / 0.68 | 0.74 / 0.73 |
| static12 | fit / held | 0.113 / 0.117 | 0.010 / 0.010 | 11.7 / 12.1 | 0.0031 / 0.0032 | 17.5 / 17.9 | -0.004 / -0.003 | 0.68 / 0.63 | 0.73 / 0.69 |
| static2 | fit / held | 0.562 / 0.582 | 0.272 / 0.300 | 2.06 / 1.94 | 0.061 / 0.056 | 494 / 510 | -0.024 / -0.025 | 0.67 / 0.63 | 0.77 / 0.77 |
| adapt3 | fit / held | 0.240 / 0.213 | 0.052 / 0.045 | 4.64 / 4.79 | 0.0088 / 0.0082 | 108.7 / 100.3 | -0.013 / -0.011 | 0.72 / 0.70 | 0.77 / 0.77 |

Open's own dictionary is about 38.3 KB (37.4 KiB) per block (`rif2_mix8.jsonl` `open_dict`, distinct words by content; DE:104 table: 40.9 KB).

**static6 detail.** Heads are 0.058 m. Each head carries 5.2 removed rows. Events are 6.5 rows wide on average, and 36% of groups are long. Fit and held-out agree to 0.002 on removed/m.

**static6 at x1** (12 blocks x 20.43): removed 8.00M, events 1.23M, selected twin runs 0.83M, heads 1.54M, groups 0.316M (0.115M long), composite long bytes 17.4M, Δlong -0.32M visits.

## Charged budget

### 1. a0 / a1, oracle-free, against R1's constructor budget (57.67 pf / 82.87 direct)

**a0.** The transferred rule retains **1.064 m rows**, more than Open, so it removes no paid visits at all. It must also reach each missed start by psi steps: 749,790 steps = 0.882 per Open row, which is 23.4M at x1.
- At the realised interval-walk price 2.85 ns (P9.3): 66.8 ms. At rank_wavefront_op 5.2 (i9p:5096): 121.8 ms.
- Added to nav 63.2: **≥ 130 ms > 82.87**.

**a1.** 16.9 steps per Open row gives 450M x 2.85 = **1.28 s**. Excluded.

### 2. S_B without bookkeeping (Lemma T)

- Walked sources: ≥ 81.4 + 4.58M x 2.85 = **94.5 ms > 86.56**.
- With per-visit stores: 92.1 ms (R1).
- At stage prices: ≥ 88.6 ms before any gap step.

### 3. Chase-time skip rules (Lemma L2)

Per skipped visit the saving is at most 1.433 and the cost is at least 1.33 (the T[c] L2 load), with ≥ 2.85 under the P9 realisation of a band/piece lookup. The word still needs a composite code. **Net ≤ 0**, and the rule applies only to per-code-rigid bands.

### 4. RIF ledger (x1 ms; `price2.py`, `price2.txt`, `price2.json`)

**Saving**, per removed visit:
- chase_or_walk 1.433 pf (§3 stage table, **stale**);
- spell_settle per-visit weight 0.493 x 60.43 ms / m = 1.121;
- per long visit removed, 0.267 x 60.43 / 1,707,792 = 9.448 (plan.py weights, §3).

Reuse adjustment:
- near-reuse removed visits (link line touched within the previous 4096 visits): 68.3% of removed visits, against 56.7% of all visits, priced at the 10T chase floor 0.933;
- the rest at the residual 2.12.

Floor-consistent saving: 0.933 + 0.830 (R1 spelling floor) per visit, and 9.43 per long visit (release-prices:43).

There is no wiring credit, because removed rows are still wired for the walk.

**Construction at METHOD prices** (10T atlas, §7 method):

| operation | count (static6, x1) | price (ns) | source |
|---|---|---:|---|
| C1 twin scan, per twin piece | m - twins = 14.85M | 0.282 | cmp32_avx2, §5 catalogue |
| C2 + Y range set, per selected twin run | 0.83M | 1.33 | rand_hop_mlp_open_l2, i9p:4961 |
| walked removed row | 8.00M | 0.214 | wire_row, i9p:5075 |
| head rewrite | 1.54M | 0.214 | wire_row |
| inline group | | 5.55 | put_inline_le16 |
| long group | | 13.8 + 0.095/B | put_cold_gt16 + put_byte, i9p:5033-5047 |

C2 is an independent bitmap read-and-set, not a dependent walk step. At 2.85 it would cost +1.25 ms.

**Event price**, swept (P9 applied; never one MLP hop):

| ns/event | basis |
|---:|---|
| 2.85 | P9.3 exact AVX2 floor kernel, L1/L2 tables |
| 3.77 | 2.85 x P9.3's full-kernel factor (34 + 11)/34 |
| 4.45 | rand_hop_mlp_open_l3, i9p:4968; RIF walks links, 4 B x m ≥ 340 KiB/block, beyond the 256 KiB L2 |
| 7.9 | P9 scalar floor2 |
| 10.86 | Open's elimination step, 10T, i9f:162 |

**Conditional allowances** (labelled):
- **A1**: C1 fused into Open's per-band wiring loop at 0.05 ns/row. There is no catalogue row for this. It is a vector compare of consecutive queue entries that are already in registers.
- **A2**: all-floor construction:
  - C1 at 0.02 ns/row;
  - l1 hop 0.67 (i9p:4954);
  - wiring floor 0.215;
  - seal floor 5.92 per group;
  - chunk32 0.017/B (i9p:4989).
- **A3**: the stale stage savings scale with visits, and a 3.2x dictionary causes no spelling slowdown. DE:104 law 4 is the counterexample risk.

**Static6 construction at METHOD, x1 (ms):**

| term | ms |
|---|---:|
| C1 | 4.19 (fused: 1.33) |
| runs | 1.10 |
| rows | 1.71 |
| heads | 0.33 |
| inline groups | 1.12 |
| long groups | 1.58 |
| long bytes | 1.66 |
| **fixed total** | **11.68** |
| events at 3.77 | 4.64 |
| **total** | **16.33** (with A1: 13.47) |

The reuse-adjusted saving is **22.42 ms**. The construction budget that still clears the bar (8.05 pf) is 22.42 - 8.05 = **14.37 ms**.

Net saving, x1 ms pf (reuse-adjusted savings), by event price:

| family | METHOD @2.85 / 3.77 / 4.45 / 7.9 / 10.86 | ev* for bar | METHOD + A1 @ same | ev* for bar (A1) | A2 @2.85 | A2, floor-consistent |
|---|---|---:|---|---:|---:|---:|
| static4 | +6.2 / +4.0 / +2.4 / -5.6 / -12.4 | 2.03 | +9.0 / +6.9 / +5.3 / -2.7 / -9.6 | 3.27 | +14.6 | +7.8 |
| **static6** | **+7.2 / +6.1 / +5.3 / +1.0 / -2.6** | 2.18 | **+10.1 / +9.0 / +8.1 / +3.9 / +0.2** | **4.50** | +13.6 | +8.3 |
| static8 | +6.2 / +5.5 / +5.0 / +2.2 / -0.1 | 0.54 | +9.1 / +8.4 / +7.8 / +5.1 / +2.8 | 4.17 | +11.6 | +7.4 |
| static12 | +1.2 / +1.0 / +0.8 / -0.1 / -0.8 | n/a | +4.1 / +3.8 / +3.7 / +2.8 / +2.0 | n/a | +5.4 | +3.3 |
| static2 | -13.9 / -21.0 / ... | n/a | -11.1 / ... | 0.34 | +3.9 | -6.8 |
| adapt3 | +1.0 / -0.2 / -1.0 / -5.4 / -9.2 | n/a | +3.9 / +2.7 / +1.8 / -2.5 / -6.3 | n/a | +8.6 | +4.9 |

Per-block METHOD nets for static6 @3.77 (x1-equivalent) range from -1.1 to +11.9. Two of the 12 blocks are negative or flat: 57 at +0.3 and 280 at -1.1. Block 380 is at +2.1. With A1, add about 2.9 to each.

**Unpriced risks** (all in the negative direction):
- **Dictionary growth.** Open's dictionary goes from about 37 to about 120 KiB per block. That is inside the 256 KiB L2 but competes with code pages and tiles; DE:104 failed at 295 KiB.
- **Cache warming.** Kept visits lose the cache warming their removed neighbours gave them.
- **Grouping by code.** Grouping by code sequence instead of oracle word equality adds splits only at inline band boundaries. That affects ≤ ~10% of rows and costs ≤ ~1 ms.
- **Wasted work.** RIF construction is wasted on fallback blocks.

## Verdict

**1. Offset rules a0 / a1: STOP (scoped).** The tailored rules presuppose the target block's parse. Keys learned elsewhere lose containment (13.1% / 54.9% of phrase starts missed). Transferred a0 retains more rows than Open (1.064 m), and repairing the misses by psi steps costs ≥ 66.8 ms (a0) or 1.28 s (a1) at the P9.3 realised walk price. Both are excluded against 57.67 / 82.87. This closes R1's UNDECIDED window for a0 and a1.

Scope:
- radius <= 1 (byte, width, offset) keys learned from other blocks;
- repair of misses by psi steps.

Not covered: keys learned from all 116 held-out blocks. The learning curve shows coverage rising only slowly while |R'| passes m.

**2. Bookkeeping-free S_B stepping: IMPOSSIBILITY (scoped).** Lemma T: with no stores, source times need at least one walk event per copy phrase, 13.05 ms > the 5.15 ms floor margin. Per-visit stores give R1's 92.1 ms. This closes the second UNDECIDED window.

Scope: tour/stepping phrase-rank constructors whose copies need source times. Not covered: decoders that never need times, such as RIF's dictionary route below.

**3. Chase-time band-record / offset skip rules: STOP (Lemma L2).** Each skipped visit needs a lookup that costs at least the chase hop it saves. These rules are dominated by a construction-time head rewrite.

**4. RIF (rigid-image fusion), the bookkeeping-free skip rule that realises the changed premise: CONDITIONAL, about one bar.**

What is established:
- **Exact**: Lean law plus 24/24 byte-exact replays.
- **Counts**: static6 removes 30.1% of Open's visits (fit 0.300, held 0.302), with 0.154 walk events per removed row and a +82 KiB/block dictionary.

What the price depends on:
- At METHOD prices (only cited prices) it nets **+6.1 ms** (events at 3.77), below the 8.05 bar. It needs events ≤ 2.18 ns to clear the bar.
- With allowance A1 (twin scan fused into wiring) it nets **+9.0 / +8.1 ms** at 3.77 / 4.45 ns per event, clearing the bar if a realised event costs ≤ 4.50 ns.
- At the P9 scalar realisation (7.9 ns) it nets +1.0 (+3.9 with A1).
- At Open's own elimination-step price it nets -2.6 / +0.2.

Conditions:
- **A1**;
- **SIMD interval-walk events ≤ 4.5 ns on links-sized (L3) tables**; P9.3 measured 2.82-2.88 on L1/L2 tables;
- **A3**: the stale saving side holds with a 3.2x dictionary.

Expected value: **≤ ~1 bar (about 8-9 ms x1 pf)**. Like P9.3's P8-SIMD, this is a constant-factor lever, not a structural one. It is still the only measured route here that removes paid visits (8.0M at x1) without time stores.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits
python3 defs.py mix8 9 57 99 143 237 280 342 413 > defs_mix8.jsonl      # a0/a1/S_B reconstruction + LOO transfer (~20 s)
python3 defs2.py 9 57 99 143 237 280 342 413 > defs2_mix8.jsonl          # transferred-rule repair steps (~8 s)
python3 zb_copies.py 9 57 99 143 237 280 342 413 > zb_copies.jsonl       # B phrases needing a source
python3 rif.py 9 57 99 143 237 280 342 413 > rif_mix8.jsonl              # RIF counts + byte-exact replay Wmin 2/4/8 (~5 s)
python3 rif2.py 9 57 99 143 237 280 342 413 > rif2_mix8.jsonl            # interval-walk events, Open dictionary estimate
python3 rif3.py 9 57 99 143 178 206 > rif3_fit.jsonl                     # families static/adapt, fit
python3 rif3.py 237 280 342 380 413 427 > rif3_held.jsonl                # held-out
python3 price2.py rif3_fit.jsonl rif3_held.jsonl > price2.txt            # ledger, tiers, break-even, code space
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 RifMerge.lean   # clean, no output
```

`price.py` / `price.txt` hold the first-draft ledger. It charged the C2 test per twin pair instead of per selected run, and price2 supersedes it.
