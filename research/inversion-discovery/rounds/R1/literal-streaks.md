# R1 literal-streaks: exact mechanisms that remove literal visits

Status: **FINAL, verdict STOP (cost bound)**. Worker "literal-streaks", R1, 2026-12-24. Build-free: Python 3 +
numpy on the captures, with sa, T and the oracle tour used only to simulate and to check. One core-Lean
lemma file. Scripts and raw outputs are in `rounds/R1/literal-streaks/`.

## Question

81.58% of Open's visits are 1-byte literals: 21,672,913 of m = 26,567,581 (map/census-tour.md:73,86), in
streaks with a mean of 8.81 visits. Is there an exact mechanism that removes literal visits specifically?
The candidates are run-space chains, a different retained set for low-multiplicity repeats, Pass-1 words, or
TwoStepSelection literal elimination under a local, paid rule. Its fully charged construction must beat the
saving it buys. The holes are ThinQ+Bands->Output (Open 107.65 ms x1, budget 99.60 ms pf) and
ThinQ+Strips->Output (Open 155.49, budget 147.44). Both have bar 8.05 ms (map/prices.md s2).

## Structural constraint (derived, then counted)

- **Width-1 runs cannot pay.** Removing the visit of a width-1 thin run (one row) needs a per-row composition,
  the class covered by DE:26 (doubling, 4.9-5.8 ns per row per round) and the alphabet-DAG / bipartite
  post-wire STOP (realisation 1.87-2.32x its ceiling). Width-1 runs hold 10,851,740 rows (40.8% of m) and
  9,573,065 of the literal visits. The K=2 census (`ceiling_all.txt`) gives 4,802,768 removable rows
  against 9,448,831 run events, i.e. 0.51 removed rows per event. That is a loss.
- **Only rows of thin runs with w >= 2 can be removed for amortised work.** In such a run the k rows are k
  occurrences of one context, so their predecessors are k consecutive F-rows and their successors are k
  consecutive occurrences. There are 12,099,848 literal visits of this kind.
- **Family ceilings**, at the applicable saving of 2.554..2.392 ns per removed literal row (see the
  budget section):
  - removing every literal visit at zero cost saves 55.35..51.84 ms. That is below the 69.74 ms x1
    that 10 GB/s needs (map/prices.md s1), so this family cannot reach the destination alone.
  - the run-amortised part (literal visits in w >= 2 runs) is worth only 30.90..28.94 ms.

## Mechanisms (exact)

Conventions follow BRIEF:
- psi[j] is the L-row of F-row j's occurrence, and LF = psi^-1.
- R is Open's retained set (thin runs of width <= 16, plus p).
- W(x) = T[sa x, sa Psi_R x) is the return word.
- D is the row rank in R. I is the F-order rank of LF(R), and Q[I(r)] = D(r) is Open's queue.
- A row x is **literal** iff psi(x) is in R (then W(x) = F[x], one byte).

### A. Exact-width tower contraction (towers.py)

- **Link rule.** R -> R' is an LF-exact link when LF(R) is exactly a maximal L-run of the same width. The
  test: the run starting at f = C[c] + occ_c(s) has width w.
- **Contraction.** Chains R_2 -> ... -> R_l are towers of k strands. Keep the entry R_2 and the top R_l and
  drop the middles. Then rewire entry[t] -> top[t] (a translation), with word = L-bytes of R_3..R_l.
- **Counts** (233 blocks, W0 = 2):

  | quantity | value |
  |---|---:|
  | tested runs | 3,534,847 |
  | exact links | 1,354,886 |
  | towers (219,192 of them without a middle) | 464,371 |
  | removed rows | 4,558,523 (17.16% of m) |
  | entry rows rewired | 1,115,078 |
  | long words | 7,741 towers |

- **Oracle check on S12: PASSED.**
  - 114,257/114,257 entry words are exact.
  - 230,109/230,109 removed rows are literal.
  - p is never removed.
  - Code space fits on 233/233 blocks (worst: 6,117 of 8,192 codes).

### H. Uniform-run removal chains (hchains.py; generalises A)

- **Removal rule.** Remove a thin run R (2 <= w <= 16, not p's run) when all three hold:
  - (a) LF(R) lies in one thin run R-;
  - (b) R lies in one F-bucket and every row of psi(R) is retained (a uniform literal);
  - (c) R- is not removed, unless LF(R) = R- exactly.
- **Rewiring.** The kept predecessor rows LF(R_first) get code(word) | dest(top row), where
  word = [L(R_first) .. L(R_top), F(R_top)].
- **Counts** (233 blocks):

  | quantity | value |
  |---|---:|
  | removed runs | 1,511,946 |
  | removed rows | 6,929,157 (26.08% of m) |
  | chains | 554,752 |
  | rewired rows | 2,264,425 |
  | exact links | 1,212,630 |
  | words > 16 B | 9,344 chains (56,357 rows) |

- **Oracle check on S12: PASSED.** All 124,113 rewired rows have the exact word and the exact destination.

### S. Skip-wiring K = 2 (the best of the family; skipwire.py, skipwire2.py, skipwire3.py, skipwire4.py)

R, Q, the bands and the strips are all unchanged. Only the link values of literal rows change.

- **Skippable row.** A row y is *skippable* iff all four hold:
  - y is literal;
  - y's maximal L-run has width W0..16;
  - y != p;
  - y is not one of the 96 lane anchors.
- **Jump link.** Every literal x whose successor y = psi(x) is skippable gets the jump link
  **J(x) = code(F(x), F(y)) | D(psi y)**, with the 2-byte word [F(x), F(y)] = [L(y), F(y)]. Every other
  row keeps Open's link.
- **No eliminated set is decided.** The chase runs the J-orbit from p (and from each anchor) unchanged. A
  visited row whose successor is skippable absorbs that successor, and the row after it is visited
  whatever its own flag. The dead set emerges from the walk's parity.

**Realisation used for pricing (sequential pre-pass, skipwire3/4, "x literal").** It has three steps.

1. **Law.** For a literal y, I(psi y) = rank of y in LF(R) = y - TI(y), where TI(y) counts the
   strip-image F-rows before y. This index is **monotone in y**.
2. **Pre-pass.** After Pass 1, one row-order sweep runs over the candidate runs (W0 <= w <= 16), merged
   with the strip images in F order. It gives each row's literal flag and TI(y), and it reads
   Q[y - TI(y)] = D(psi y) as a forward sweep. It then writes J_side[I(y)] = code(L(y), F(y)) | D(psi y)
   into per-byte streams aligned with Q, plus one validity bit.
   - I(y) = I(R.start) + offset within the run. Pass 1 already knows the queue base.
3. **Wiring.** Wiring reads J_side in lockstep with Q at tau(x) = I(psi x), which is also monotone. A
   literal x whose J_side[tau(x)] is valid gets that link.

The composition happens **pre-wire, in run and bucket space, with sequential streams and no random
gather**, which is the lesson of #21.

**Changed premise relative to BRIEF section 4.**
- In #24 (1-hop digram contracted return maps, STOP 1.169-1.179x) and #21, a contracted map was built over
  all rows by gathers or post-wire.
- Here composition is restricted to literal->literal pairs whose middle row lies in a w >= 2 thin run. It
  is computed through the monotone index y - TI(y), and no new retained set is chosen.

## Exactness

- **Law.**
  - Open's R contains p, so `subsetTour_bwt` (research/lean-bwt/LeanBwt/TwoStepSelection.lean:117) gives
    an exact tour of first-return words.
  - J(x) is psi_R(x) or psi_R^2(x), so the J-orbit from p is a monotone walk along the single psi_R cycle
    that advances one or two positions.
  - p and the anchors are never skippable, so the walk lands on p and on every anchor, never jumps them,
    and never reaches an absorbed row.
  - So on the visited set V (which contains p), J restricted to V is the first return onto V.
    `firstReturn_subset_two` (skipping one row concatenates the two words) and `subsetTour_bwt` on V give
    the exact output.
- **Mechanised.** `rounds/R1/literal-streaks/lean/SkipWalk.lean` is core Lean with no sorry, checked with
  `lean +leanprover/lean4:v4.37.1` (exit 0, SkipWalk.check.txt). It proves the walk at list level:
  - `walk_cat`: the J-walk spells the concatenation of the original words;
  - `walk_length`: visits + absorbed = original visits;
  - `walk_head`: the head row (p) is visited and its word starts the output;
  - `walk_pairwise`: each output word is one original word or two consecutive ones.
- **Non-locality.** `oracleAltElim_not_local_LF` does not bind. J is a local function of x and y (literal,
  run width, not p, not an anchor). The eliminated set is never computed; it is the walk's parity.
  - The `SkipWalk` examples are a witness: with the same flags, the first list absorbs rows 1 and 3, while
    the list starting at 1 absorbs only row 2.
  - The dead set is the `oracleAltElim` greedy set restricted to the stronger predicate (isLit and
    skippable), so `IsTwoStepLitElim` carries over.
- **Simulation replays.** Every replay tiles T exactly, in the oracle check that each word starts where
  the previous one ended and the last ends at n:
  - skipwire2 K=2 at W0 = 2: S12, 12/12 blocks;
  - skipwire3 at W0 = 2, 3, 4, 6: 233/233 blocks;
  - skipwire4 K=2 and K=3 at W0 = 2: 233/233 blocks.
- **Primary row.** p is never skippable, and the J-walk starts at p, so the output starts with p's word.
- **Acceptance and periodic blocks.** Open accepts when taken == m and the followers form one 96-cycle.
  With J the visit count is m - dead, which is not known in advance. So the test becomes: spelled length
  == n and the followers form one 96-cycle.
  - Every J and psi_R step is a concatenation of psi steps, so spelled length == n exactly when psi is a
    single cycle. Then the output equals the reference chase.
  - Periodic T = u^k (k > 1) spells n/k bytes, or splits the anchors across cycles, so it fails the test
    and falls back as today.
- **RLE1 seams and CRC.** The byte stream is identical, so RLE1 and CRC downstream are unchanged. The
  composite words stay inside one lane's region, so no new seam appears.
- **Malformed input.** Validation and the fallback are unchanged, and the construction reads only runs, C
  and p.
- **Code-space guard.** If base codes + composites exceed 2^(31-bits), skip-wiring is disabled for the
  block. At K=2 no block of 233 overflows (worst 68.1%).
- **Counterexample.** K = 3 overflows code space on 43/233 blocks, with the worst at 160% of the cap.

## Counts

**Block sets**
- S12 = 47,120,194,85,5,41,359,367,305,321,399,387.
- H12 = 218,221,223,225,227,229,231,233,235,237,239,240 (the first 12 of B.split() held-out).
- all = the 233 blocks.

**Literal visits** (`ceiling_all.txt`)
- 21,672,913 in total: 9,573,065 in w=1 runs and 12,099,848 in thin runs with w >= 2.
- K=2 removed rows per run event, by width: w2 1,347,432/1,313,357; w4 637,966/300,716; w16
  237,092/24,449.

**Skip-wiring census** (all 233 blocks unless stated)

| variant | removed rows | / m | J rows | pre-pass runs / rows | composites | worst code use |
|---|---:|---:|---:|---:|---:|---:|
| unrestricted K=2, W0=2 (skipwire.py, S12) | - | 29.0% | - | - | - | - |
| unrestricted K=3 / K=4 (S12) | - | 37.5% / 41.2% | - | - | - | - |
| skipwire2 K=2 W0=2 (run-event gathers) | 6,959,446 | 26.20% | 11,635,837 | 2,768,358 run events | 375,549 | 76.5% |
| skipwire2 W0=4 / W0=6 | 4,646,144 / 3,650,927 | 17.49% / 13.74% | 7,897,283 / 6,097,056 | 1,074,685 / 650,327 | 252,848 / 192,083 | 67.1% / 63.2% |
| **sequential K=2 W0=2 (skipwire3/4)** | **5,980,130** | **22.51%** | 9,986,118 | 2,823,618 / 12,099,848 | 293,014 written | 68.1% |
| sequential W0=3 / 4 / 6 | 4,391,492 / 3,784,962 / 2,902,712 | 16.53 / 14.25 / 10.93% | 7.52M / 6.51M / 4.93M | 1.49M / 1.11M / 0.67M runs | - | 61-57% |
| sequential K=3 W0=2 (2 rounds) | 7,674,226 | 28.89% | 9,986,118 + J2 7,216,164 | 2 x (2,823,612 / 12,089,670) | 293,014 + 1,099,594 3-byte | **160% (43 blocks overflow)** |

**S12 W0 sweep for skipwire2** (dead fraction): W0=2 26.09%, 3 19.64%, 4 17.22%, 5 14.71%, 6 13.11%,
8 10.63%.

**Reuse distance of the link line** (64 B = 16 links) of dead visits against all visits (`reuse.py`;
`reuse_W2_S12.txt`, `reuse_W2_H12.txt`):
- dead visits fall more often within 256 visits (S12 33.3% vs 24.9%; H12 38.5% vs 27.7%);
- weighted by L1/L2/L3 MLP prices this gives a chase-reuse factor of 0.910 (S12) and 0.887 (H12)
  (`reuse_factor.txt`).

This confirms the retained-graph lesson that skipped visits are the cheaper ones.

## Charged budget

All prices are pf, 10T, in ms x1 (count x ns / 1e6) for 233 blocks; the full itemisation is in
`price_out.txt`. The sources are map/prices.md:

| price | value | source |
|---|---|---|
| chase | 1.433 ns per visit | s3 chase_or_walk, stale; s7 copies() |
| spell_settle | 60.43 ms = 0.24 out_bytes + 0.267 long + 0.493 m | s3 count weights |
| wire_row | 0.214 | s4 i9p:5075 H |
| rand_hop_mlp_open L1/L2/L3 | 0.67 / 1.33 / 4.45 | s4 i9p:4954-4968 H |
| psum_avx2 | 0.296 per run | s5 |
| segscan_ref | 0.644 x 1.0846 = 0.70 | s5; i9p:5244 clock factor |
| pass1_thin_run | 0.86 | s4 i9p:5167-5174 |
| put_inline_le16 / put_byte | 5.55 / 0.095 | s4 i9p:5033-5047 |
| seq_read_l1l2_byte | 0.006 per B | s4 i9p:4874 |
| seq_write_dram_byte 10T wall | 0.062 per B, used as 0.06 per B | s4 i9p:4889 |
| long visit | 9.43 | release-prices:43 |
| rand_hop_l2_128k (dependent) | 3.91 | s4 i9p:4912 |

**Applicable saving per removed literal row: 2.554 (optimistic) .. 2.392 (pessimistic) ns.**
- The removed row's byte is still spelled, inside the composite word, so only the per-row spell share is
  saved: 0.493 x 60.43 / m = **1.121 ns**.
- holes.py's "spelled row avoided" 1.729 = (0.493 + 0.267) x 60.43 / m also carries the long-spell share
  of 0.607 ns, which literal rows never incur. **It is not applicable.** Checkpoint 2 and the first
  skip-wiring pricing used 1.729 as the optimistic end; that is corrected here, and it lowered every net
  by 0.61 ns per removed row.
- Chase share: 1.433 x F, with F = 1 (optimistic) or 0.887 (reuse factor, pessimistic).

**Best realisation: sequential K=2, W0=2, itemised**

| operation | count | ns | ms |
|---|---:|---|---|
| Pass-1 candidate record (psum 0.296 .. pass1_thin_run 0.86) | 3,534,847 | 0.30..0.86 | 1.05..3.04 |
| merge candidate runs + strip images in F order (segscan 0.70) | 4,289,868 | 0.70 | 3.00 |
| pre-pass per run: stream setup (psum .. pass1_thin_run) + code[F][L] (L1 .. L2) | 2,823,618 | 0.97..2.19 | 2.73..6.18 |
| pre-pass per row: Q forward read 2 B + J_side write 4 B (0.006..0.06 per B) | 12,099,848 | 0.036..0.36 | 0.44..4.36 |
| wiring per literal row: validity bit .. 4 B J_side read | 21,672,913 | 0.02..0.24 | 0.43..5.20 |
| wiring per J row: select + write (wire_row/2 .. wire_row) | 9,986,118 | 0.107..0.214 | 1.07..2.14 |
| composite code allocation (put_inline_le16), every written entry | 293,014 | 5.55 | 1.63 |
| validity bitmap: set per pre-row (0.006/8 .. put_byte 0.095) + clear m bits | 12.1M + 3.32 MB | - | 0.03..1.35 |
| **added cost** | | | **10.36..26.89** |
| **saving** (5,980,130 removed rows x 2.554..2.392) | | | **15.27..14.30** |
| **NET** | | | **+4.91 (best) .. -12.58 (worst)**; bar 8.05: **fails at best** |
| ThinQ+Bands->Output body = 107.65 + cost - saving | | | **102.74..120.23 vs budget 99.60** |
| ThinQ+Strips->Output body = 155.49 + cost - saving | | | 150.58..168.07 vs budget 147.44 |

To clear the bar, the construction may cost at most 7.22 ms (6.25 at the pessimistic saving), that is 1.21
ns per removed row. At cited optimistic prices it costs 10.36 ms, or 1.73 ns per removed row.

**All variants**

| variant | cost (ms) | saving (ms) | net best | net worst |
|---|---|---|---:|---:|
| A towers W0=2 | 16.65..19.61 | 11.64..10.90 | -5.00 | -8.70 |
| H chains W0=2 | 27.19..27.23 | 17.70..16.58 | -9.50 | -10.65 |
| skipwire2 W0=2 (per run event: Q line L2..L3, code L1..L2; second read wire_row) | 14.36..26.82 | 17.77..16.65 | +3.42 | -10.17 |
| skipwire2 W0=4 | 7.41..12.28 | 11.87..11.11 | +4.46 | -1.17 |
| skipwire2 W0=6 | 5.29..8.25 | 9.32..8.73 | +4.03 | +0.48 |
| **sequential W0=2** | **10.36..26.89** | **15.27..14.30** | **+4.91** | **-12.58** |
| sequential W0=3 | 6.62..19.23 | 11.22..10.50 | +4.60 | -8.73 |
| sequential W0=4 | 5.42..16.70 | 9.67..9.05 | +4.25 | -7.64 |
| sequential W0=6 (cannot clear even at zero cost) | 3.98..13.47 | 7.41..6.94 | +3.43 | -6.53 |
| sequential K=3, W0=2 (2 rounds, 1,099,594 3-byte codes, 43 blocks overflow) | 20.98..51.73 | 19.60..18.36 | -1.38 | -33.37 |

No variant reaches the 8.05 bar even at its optimistic end. The best is +4.91 ms, which leaves a gap of
3.14 ms.

**Conditional allowances (labelled)**
- **CA1, stale prices.** The chase and spell prices are stale (pins a736fc31 / 3271d52f), and "a stale
  price ranks ideas, it does not size a saving". The verdict rejects at the optimistic end. Faster shipped
  kernels would shrink the saving, so staleness can only strengthen the rejection.
- **CA2, reuse factor.** The factor 0.887-0.910 is an analysis model: L1/L2/L3 prices weighted by
  reuse-distance shares. It scales only the chase share, and only in the pessimistic saving.
- **CA3, stream prices.** Sequential streams are priced at 0.006 (seq_read_l1l2) .. 0.06 (10T fresh-write
  wall) ns per B. Per-run stream switching is priced from psum_avx2 to pass1_thin_run + L2.
- **CA4, not claimed.** At the cheapest catalogue primitives assigned to these operations, cost would be
  about 4.0 ms and net about +10.3..+11.3, which clears the bar. That assignment means:
  - the merge at cmp8_ssse3 0.175 per element;
  - per-run work at psum 0.296 with no code lookup;
  - a 2-byte composite allocator at 1.5 ns;
  - no Pass-1 record.

  None of these is a measured price for these operations, and pass1_thin_run 0.86 is the measured price
  for the same per-run stream-append pattern. CA4 shows only that the bar is not excluded at the
  mechanism level; under cited prices it is excluded.

## Verdict

**STOP (cost bound) for both holes.**
- Every exact mechanism in the family fails the 8.05 ms bar at its optimistic end under cited prices.
- The best realisation is K=2 skip-wiring with a sequential I-order pre-pass, W0 = 2. It removes 5.98M
  visits (22.5% of m) and nets +4.91 .. -12.58 ms (ThinQ+Bands->Output body 102.74 against 99.60).
- K=3 loses: its 3-byte codes cost 6.10 ms and overflow code space on 43 blocks.
- The w=1 rows (10.85M, 40.8% of m; 9.57M literal visits) yield 0.51 removed rows per run event.
- The family ceiling, 51.8-55.4 ms, is below the 69.74 ms that 10 GB/s needs.

**Transferable results:**
- (i) The sequential composition law: on literal rows, I(psi y) = y - TI(y) is monotone. One psi-step
  composition therefore costs a forward Q sweep plus a per-byte stream append, not a random gather.
- (ii) Skip-wiring removes visits without deciding an eliminated set, which sidesteps
  `oracleAltElim_not_local_LF`. Lean: SkipWalk.lean.
- (iii) The applicable per-row saving for any mechanism that keeps the removed row's byte is 2.39-2.55 ns,
  not 3.16.

**Single most informative next step.** Do not build. Hand law (i) and the corrected saving (iii) to the
Pass-1-word and bands families, which need one-step composition anyway. Reopen literal skip-wiring only if
one of two measurements on the i9 passes: a J_side pre-pass of at most 7.2 ms x1 over 233 blocks, or a
fresh shipped-kernel marginal saving of at least 3.08 ns per removed literal visit, which is
(8.05 + 10.36) / 5.98M.

## Replay

Run from `/home/user/mibz2/research/inversion-discovery/rounds/R1/literal-streaks/`, with
S12=47,120,194,85,5,41,359,367,305,321,399,387 and H12=218,221,223,225,227,229,231,233,235,237,239,240.
Each command needs about 1-35 s on one core.

```
S12=47,120,194,85,5,41,359,367,305,321,399,387; H12=218,221,223,225,227,229,231,233,235,237,239,240
python3 towers.py 2 all > towers_W2_all.jsonl                 # mechanism A census
python3 towers.py 2 $S12 --check > towers_W2_S12_check.jsonl  # A oracle check
python3 hchains.py 2 all > hchains_W2_all.jsonl               # mechanism H census
python3 hchains.py 2 $S12 --check > hchains_W2_S12_check.jsonl
python3 skipwire.py 2 2 $S12 ; python3 skipwire.py 2 3 $S12 ; python3 skipwire.py 2 4 $S12   # unrestricted K
for W in 2 3 4 5 6 8; do python3 skipwire2.py $W $S12 --replay > skipwire2_W${W}_S12.txt; done
for W in 2 4 6; do python3 skipwire2.py $W all > skipwire2_W${W}_all.jsonl; done
for W in 2 3 4 6; do python3 skipwire3.py $W all --replay > skipwire3_W${W}_all.jsonl; done
python3 skipwire4.py 2 2 all --replay > skipwire4_K2_W2_all.jsonl
python3 skipwire4.py 3 2 all --replay > skipwire4_K3_W2_all.jsonl
python3 ceiling.py all > ceiling_all.txt
python3 reuse.py 2 $S12 > reuse_W2_S12.txt ; python3 reuse.py 2 $H12 > reuse_W2_H12.txt
python3 reuse_factor.py reuse_W2_S12.txt reuse_W2_H12.txt > reuse_factor.txt
python3 price.py > price_out.txt                              # all budgets; also writes price_out.json
cd lean && export PATH=$HOME/.elan/bin:$PATH && lean +leanprover/lean4:v4.37.1 SkipWalk.lean   # exit 0
```

The loader is `tools/blocks.py`. The code-cap check reads `research/cost-map/results/block-costs.tsv`
(bands_short, bands_long).
