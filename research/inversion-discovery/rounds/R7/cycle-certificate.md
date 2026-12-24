# R7 cycle-certificate: a walk-free certificate that psi is one n-cycle (or k equal cycles)

State: FINAL (2026-12-24), round R7, inventor, build-free. Verdict: **IMPOSSIBILITY (scoped)**. No standalone
certificate in the classes considered reaches the 1-3 ms target. The cheapest exact standalone certificate
found is Open's own front half (thin/thick split + tour, no spelling): 55.51 ms x1 at floors, 94.91 ms pf stage.
The free alternative is a **CONDITIONAL** delivery contract. If every record fact is orbit-local and the delivery
is chained or stitch-checked, the output is exact by construction on every (L, p), at 0 to 1.02 ms (Lean-checked).
Scripts and raw outputs are in `rounds/R7/cycle-certificate/`.

## Question
Every non-walk route (copy parses from runs, F2, the oracle-price-list row-1 allowance) has to stay exact on a
crafted L. If psi has several cycles and the CRC matches the route's output, the route must either produce exactly
what the reference walk from the primary row produces (W^inf cut at n, where W is p's cycle word, then RLE1 and
CRC), or detect the input and hand it to the walk. Is there a walk-free certificate that psi is one n-cycle (or k
equal cycles, R1 Q1) at O(r) or O(bands) cost, and what does the cheapest one cost? The target is <= ~1-3 ms x1.

**The target in per-run terms.** 3 ms / r = **0.198 ns per maximal run** (r = 15,141,602, prices.md s1). That is
less than one psum_avx2 per run (0.296, prices.md s5) and only a little more than one cmp8_ssse3 per run (0.175).
The target therefore allows about one streaming compare per run, fused into Pass 1, and nothing else.

## Mechanism or bound (exact)

**M1. Every run boundary is essential (exact; this rules out O(bands)).**
- Take a boundary i (L[i] != L[i+1]) and swap the two bytes. LF'(i) = LF(i+1), LF'(i+1) = LF(i), and every other
  value is unchanged (C is unchanged, and the ranks of the two occurrences trade places). So LF' = LF o (i i+1).
- Composing with a transposition changes the cycle count by exactly +-1. A single-cycle column therefore becomes
  a 2-cycle column after one swap at **any** boundary.
- Real blocks: 16/16 single swaps gave 2 cycles; 16 double swaps gave 14 three-cycle and 2 one-cycle columns
  (blocks8.jsonl).
- So every exact certificate depends on the exact position of every boundary and must read all r runs. A
  certificate that does O(bands) work (827,858 = 0.055 r) cannot be exact unless the bands come free from a stage
  that runs anyway. A non-walk route has no such stage.
- This is the elementary form of the essential-bundle lemma: a single n-cycle minus any pieces of total width >= 2
  is disconnected. Check D found 0 failures on 1,440 single-cycle columns.

**M2. Classes considered and what each gives.**

| class | exact? | events or cost | evidence |
|---|---|---|---|
| A. Aggregate invariants: sign/parity, Q1 gcd, byte histogram, cyclic-bigram multiset, CRC | **no** | parity 2.12-3.58 ms; gcd ~0 | counterexamples below (small.json E) |
| E. Open's elimination alone (selfClose = 0) | **no** | 14.23 floor / 29.36 stage | 38/38 real multi-cycle variants accepted (elim_alone.json) |
| S. One-pass streaming with small state (parity-like) | **no** | state ~ the whole prefix | Myhill-Nerode count (mn_classes.jsonl) |
| V. Spot checks, partial output checks | **no** at sub-walk sample counts | miss probability (1 - c/n)^k | argument below |
| H. Induce-then-walk: Rauzy/Zorich/Rips band moves, merges, pops, then tour or induce the residual | **yes** | >= r - 1 dependent events | proof below; 0 failures |
| C. Orbit-local record facts + chained/stitch-checked delivery | **yes, by construction** | 0 extra (<= 1.02 ms explicit) | Lean `chain_delivers`, `chain_closure`; small.json C |

**A. Aggregate invariants are necessary only.**
- *Parity (exact identity).* inv(psi) = inv(L) because psi is the stable sort of L, and sign(psi) = (-1)^(n-c).
  So inv(L) = n - c (mod 2), and a single cycle needs inv(L) = n - 1 (mod 2).
- The fused Pass-1 kernel touches only odd-width runs. It keeps a 256-bit prefix-parity vector Q. For each
  odd-width run it XORs a ">= c" mask into Q and extracts bit c (`cc.parity_pass`; it agrees with the O(n^2)
  definition on every column with n <= 10).
- Parity misses every odd c >= 3. Two boundary swaps (M1) turn a single cycle into 3 cycles and keep the parity.
  - Small columns: 6,950 of 15,965 multi-cycle columns pass parity.
  - Real blocks: parity misses all 14 three-cycle variants out of 40.
- *gcd* sees only u^k blocks: 15,672 multi-cycle small columns have g = 1.
- *Histogram and cyclic-bigram multiset.* The row-covering route (p's cycle from p, then every other cycle from its
  minimum row) reproduces the histogram of L. It often matches the bigram multiset too.
- *CRC* is chosen by the attacker.
- Smallest example (small.json): L = 0010, p = 0, cycles {1, 1, 2}.
  - The reference walk gives 0000, which ends in RunUnfinished.
  - The row-covering route gives 0001. It passes gcd, parity and the bigram filter, and with the crafted CRC it is
    accepted.

**E. Elimination alone does not certify.** This answers the literal question in RANKING-2 seed 1.
- Open's selfClose pops exactly the psi-cycles that avoid the retained set R (rows of maximal runs of width <= 16,
  plus p). selfClose = 0 therefore certifies only that every cycle meets R.
- On the real blocks, |R| equals Open's m exactly (89,711 for block 19; block-costs.tsv). All 38 multi-cycle
  crafted variants have every cycle meeting R, so elimination alone would accept all 38.
- Small columns: 70,518 (R = width <= 1) and 113,586 (width <= 2) of the 146,189 multi-cycle pairs are false
  accepts.
- Open certifies only with the m-visit tour as well: tour_len = m and spelled_len = n on every block
  (block-costs.tsv). That tour is the chase.

**S. A one-pass certificate must store almost its whole input.**
- A one-pass certificate with S bits of state puts every length-N prefix X into one of at most 2^S classes, and all
  X in a class must give the same answer single(X.Y) for every suffix Y.
- Exact class counts for single-cycle columns of length N + M (mn_classes.jsonl):

| alphabet | N | M | prefixes | classes | bits needed | bits in the prefix |
|---|---:|---:|---:|---:|---:|---:|
| binary | 4 | 4 | 16 | 8 | 3.00 | 4 |
| binary | 5 | 5 | 32 | 14 | 3.81 | 5 |
| binary | 6 | 6 | 64 | 25 | 4.64 | 6 |
| binary | 7 | 7 | 128 | 46 | 5.52 | 7 |
| binary | 8 | 8 | 256 | 87 | 6.44 | 8 |
| ternary | 4 | 4 | 81 | 42 | 5.39 | 6.34 |

- The binary count is unchanged at M = 10 (87), and ternary N = 4 gives 43 at M = 6. The count grows 1.75-1.89x
  per binary symbol and is approaching 2x.
- So the state has to hold nearly the whole prefix. A fixed-state kernel such as the 256-bit parity vector cannot
  be exact once n is a few hundred. Any exact certificate must store the runs and come back to them.
- The table is a rigorous finite statement. The linear growth beyond N = 8 is an extrapolation.

**V. Spot checks are unsound below walk size.**
- Suppose a route exposes a time assignment t(x) and the check samples k rows to test t(psi x) = t(x) + 1. On a
  single-swap crafted column (c = 2), the row-covering assignment violates this at exactly 2 rows. It escapes k
  samples with probability (1 - 2/n)^k. At n = 900,000 and k = 1,000 that is 0.998.
- Checking the whole output is the walk itself, or a forward BWT of the output, which needs suffix sorting. Neither
  is cheaper.

**H. Induce-then-walk: exact, but at least r - 1 dependent events (proof).**
- *The class.* The procedure holds an exact representation of the first-return map pi_D of psi on a domain D. At
  the start D is everything and the map is psi's r pieces. It changes the representation only by operations that
  touch O(1) pieces and remove at most one piece each: right- or left-end Rauzy steps, Zorich divisions of a
  repeated pair, merges of two contiguous pieces, pops of self-mapped pieces. These are Open's elimination moves
  and Rips-machine band moves. It finishes the residual either by touring pi_D from p's representative (one
  dependent event per visited point) or by more operations.
- *Exactness.* A right-end step leaves the first-return map on [0, W - min(aw, bw)). A pop of a self-mapped piece
  of width w removes exactly w cycles, the ones that no longer meet the domain. Each cycle is popped exactly once,
  so the cycle count equals the popped width (`cc.rauzy_cycles`; 0 failures on 18,030 small columns and on all
  48 real columns).
  - The closure law used for a residual tour: for S containing p, the return times summed along the tour from p up
    to its first return equal |cycle(p)| (small.json C, 0 failures for 5 choices of S).
- *Bound.* Going from r pieces to P_D pieces takes at least r - P_D operations (Cost.lean:350, the per-step
  piece-count rule). The residual needs at least min(|D|, P_D - 1) = P_D - 1 more, since |D| >= P_D. That totals
  at least **r - 1 dependent events**: each operation's operands, and each tour address, come from the previous
  result.
- Open's own split fits the class and meets the bound. Thin runs become R by streaming, which moves pieces into the
  residual without removing any. pi_R has 0.514 m = 0.90 r pieces (R1 sadic-grammar:23/81, P_DD) and the tour
  pays m = 1.755 r.
- *Measured.*
  - Right-end Rauzy on psi: 1.7823 r steps and 1.1667 r Zorich batches (8 blocks; per block 1.695-1.869 and
    1.145-1.186). No divisions occurred, which matches R1 sadic-grammar's 1.836 r.
  - Interval domains D = [0, W) (induce_curve.jsonl): steps + W never drops below 1.78 r for any W.
  - Open's split: 0.050 r strips + 0.176 r elimination steps + 0.055 r bands + a tour of m = 1.755 r.

**C. The closure contract: exact by construction (positive result; core Lean).**
- *Setting.* The delivery is a list of records (start row a_i, length l_i, stop row b_i, word_i).
- *`chain_delivers` (ChainDelivery.lean).* Suppose every record fact is true for the given L, that is
  b_i = psi^(l_i)(a_i) and word_i = F[a_i] F[psi a_i] ... (`allTrue`), and the records are chained from p
  (a_0 = p, a_(i+1) = b_i). Then the concatenated words equal the reference walk word of the total length from p.
  - This holds for **any** map, so for one cycle, several cycles or a periodic psi alike. No certificate is needed.
- *`chain_closure`.* The chain's last stop row is psi^(total)(p). If the chain comes back to p after length c, then
  psi^c(p) = p is a true fact. The output is then W^inf cut at n, and c is the closure that Q1 asks the decoder to
  expose. Cost: one compare.
- *Anchors may come from anywhere.* This covers P11's ISA-sampled anchors and D-stitch's index-arithmetic anchors.
  The conditions: each segment is generated orbit-locally from its own start row, and each stitch compares the next
  anchor with the computed end row. A failed compare goes to the walk. Under those conditions the hypotheses of
  `chain_delivers` hold, so the output is exact on every (L, p).
- *Orbit-local rules* are those valid for every L:
  - psi from runs by counting;
  - composition;
  - bundle rigidity inside one piece (psi(x+1) = psi(x) + 1 while x and x+1 stay in one run);
  - the omega-order of forward words (R1 Lemma B).
- A fact derived by single-text arithmetic falls outside `allTrue`. For such facts the closure and K-cycle checks
  are necessary only, and a class-H certificate has to be paid.

## Exactness
- **Proved.**
  - M1, from the transposition identity.
  - The parity identity, inv(psi) = inv(L).
  - Rauzy cycle counting, from pop semantics.
  - The closure law.
  - The H bound, by piece counting.
  - The S bound, by an exact finite class count.
  - The C laws, in core Lean v4.37.1 (`lean +leanprover/lean4:v4.37.1 ChainDelivery.lean` exits 0 silently, no
    sorry). The axioms are propext, Classical.choice and Quot.sound (lean_axioms.out).
- **Exhaustive small columns** (small.json): every L over {0,1} with n = 1..12 (8,190 columns) and over {0,1,2} with
  n = 1..8 (9,840), every primary row: 18,030 columns and 163,926 (L, p) pairs.
  - 15,965 multi-cycle columns (146,189 pairs); 110 valid periodic columns; 2,517 pairs with g > 1.
  - Every failure counter is 0: A (Rauzy count == true count; steps >= r - 1 on all 18,030), B (parity kernel and
    identity), C (c_p, output bytes and verdict, for S in {all, {p}, run heads + p, thin rows + p, random + p}), D
    (essential-bundle), F (Q1 reduce, decode L'', replicate == walk).
- **Malformed input with a crafted CRC** (E). The attacker stores the CRC of the fast route's output. Pairs where the
  fast output is accepted although the reference differs:

| filter in front of the row-covering route | exploitable pairs (of 146,189 multi-cycle) |
|---|---:|
| no filter | 121,817 |
| histogram | 121,817 |
| Q1 gcd | 121,567 |
| parity | 55,306 |
| gcd + parity | 55,790 |
| cyclic-bigram multiset | 66,594 |
| **Q1 + Rauzy certificate** | **0** |

- **Overlap with D-stitch.** The row-covering route also passes segment-stitch-delivery's D-stitch acceptance test,
  because its records form one chain over all rows by construction. So that test certifies only constructors whose
  record facts are orbit-local.
- **Periodic blocks** (R1 Q1 contract). Take g = gcd of the maximal widths, then L'', p'' = p div g, n'' = n / g.
  - Certificate: c(psi'') = 1, computed on r'' = r pieces, so it costs the same as on L. This is equivalent to "k = g
    equal cycles". Proof: c(psi) = g c(psi''), and k equal cycles of a primitive word force g = k.
  - Decode L'', replicate the pre-RLE1 stream to n bytes, then settle the full stream. Never replicate after RLE1.
    0 failures over 2,517 pairs.
  - The closure contract needs no Q1 at all: the chain reads W^inf cut at n.
- **Primary row.** Single-cycle-ness is a property of L alone, so every p in [0, n) is fine. p >= n is rejected by the
  reference before decoding.
- **Multi-cycle.** A certificate failure goes to the walk, which yields W^inf cut at n and then the same settle and
  CRC check.
- **RLE1 seams.** The fused settle carries its state across record, segment and period boundaries. RunUnfinished is
  preserved (5,604 small pairs end in it under the reference, and the certified path produces the same).
- **CRC** is never used as a certificate.

## Counts
- **Blocks.** Fit: 19, 43, 67, 178. Held-out: 246, 282, 377, 395. None of them is used by R1-R6 or by the R7 files I
  read. Together n = 7,199,925 and r = 517,394. Blocks 43 and 377 have high r (n/r 10.4-10.7).
- **Raw outputs.**
  - blocks8.jsonl: originals and 40 crafted variants.
  - induce_curve.jsonl, elim_alone.json, small.json, mn_classes.jsonl.
  - price.out and price.json.
  - lean_axioms.out.
  - The Python timings in these files are VM-only and are not used.

| block | split | r | Rauzy steps/r | batches/r | g (runs read) | parity ok | c(psi) | c_p = n |
|---:|---|---:|---:|---:|---|---|---:|---|
| 19 | fit | 50,447 | 1.849 | 1.183 | 1 (2) | yes | 1 | yes |
| 43 | fit | 86,255 | 1.695 | 1.163 | 1 (1) | yes | 1 | yes |
| 67 | fit | 62,918 | 1.869 | 1.165 | 1 (1) | yes | 1 | yes |
| 178 | fit | 58,381 | 1.800 | 1.152 | 1 (1) | yes | 1 | yes |
| 246 | held | 52,502 | 1.864 | 1.179 | 1 (2) | yes | 1 | yes |
| 282 | held | 63,507 | 1.698 | 1.145 | 1 (2) | yes | 1 | yes |
| 377 | held | 84,321 | 1.716 | 1.167 | 1 (1) | yes | 1 | yes |
| 395 | held | 59,063 | 1.855 | 1.186 | 1 (1) | yes | 1 | yes |
| **all** | | 517,394 | **1.7823** | **1.1667** | | | | |

- **Crafted variants** (1, 2 or 3 random non-overlapping boundary swaps; 5 per block).
  - Cycle counts: 22 with c = 2, 14 with c = 3, 2 with c = 4, and 2 with c = 1 (valid).
  - Rauzy is exact on 40/40.
  - Parity flags 24 (all the even c) and misses all 14 with c = 3.
  - The closure (c_p < n) detects 38/38.
  - Elimination alone accepts 38/38.
- **Other ratios.** Odd-width runs are 0.7996 r. Small columns give 1.396 r Rauzy steps and 1.272 r batches.
- **Open's split, x1** (prices.md s1): strips 755,021, elimination steps 2,668,970, bands 827,858, m = 26,567,581.
  self_close is 0 on every block (block-costs.tsv).

## Charged budget
All prices are ns per unit, 10T unless marked; the source of each row is in brackets. Arithmetic is in price.py and
its output in price.out. No VM timing is used.

| item | count x1 | price (source) | ms x1 |
|---|---:|---|---:|
| **H floor**, every event at the cheapest cited dependent event | r - 1 | chase_k4 0.450, L1-hot small set [s5] | **6.81** |
| H floor at rand_hop_mlp_open_l1 | r - 1 | 0.67 [s4, i9p:4954] | 10.14 |
| H floor at the chase 10T floor | r - 1 | 0.933 [s3] | 14.13 |
| H floor at the realised SIMD interval-walk event | r - 1 | 2.85 [principal P9.3, notes:252] | 43.15 |
| H floor at the realised dependent step | r - 1 | 3.48 [R4 envelope D(ii)] | 52.69 |
| H with interval domains, best W (n/2) | 0.206 r steps + 6.95 r tour | P9 3.48 + chase_k4 0.450 | 58.2 |
| same, at floor prices | | elimination 5.33 + chase 0.933 [s3] | 114.8 |
| **Open's split, no spelling** (cheapest exact found) | strips, steps, bands, m, m | floors 7.79 / 5.33 / 5.92 / 0.215 / 0.933 [s3] | **55.51** |
| same at pf stage prices | | 11.69 / 11.00 / 11.68 / 0.338 / 1.433 [s3] | 94.91 |
| Rauzy on psi, measured | 1.7823 r | 3.48 / 5.33 / 18.0 (elim_step_l3_v4d, 24 B node, 1.56 MiB arena: the matching footprint of 1.21-2.07 MB per block) [i9p:5026] | 93.9 / 143.8 / 485.8 |
| Rauzy, Zorich splice | 1.1667 r batches + 0.6156 r losers | 3.48 + MLP_L1 0.67 | 67.7 |
| parity filter (necessary only), stand-in rows | 0.7996 r odd runs | cmp8 0.175 / psum 0.296 [s5] | 2.12-3.58 |
| hypothetical O(bands) certificate (excluded by M1) | 827,858 | chase_k4 0.450 / MLP_L3 4.45 / P10.2 band start 15-20 | 0.37 / 3.68 / 12.4-16.6 |
| **closure contract**, fused | records | 0 extra | **0** |
| closure contract, explicit stitch compare per record (upper stand-in) | z = 5,824,154 | cmp8 0.175 | 1.02 |

- **P9/P10 realisation applied.**
  - The H floor prices each event at the cheapest cited dependent event, not at one MLP hop. For an impossibility
    that is the conservative direction.
  - The realised step (3.48) and SIMD event (2.85) give 52.7 and 43.2 ms.
  - A new Rauzy kernel would also carry the 1.32-1.8x realised/floor factor (RANKING-2 premise 3): 69.6-94.8 ms for
    the proved count alone.
  - The P10.2 band-start price (15-20 ns) puts even an O(bands) certificate at 12.4-16.6 ms.
  - Open's split is priced with Open's own measured stage prices and its stale floors (0.5.33-era).
- **Effect on F2's allowance** (A_10 = 72.01 ms, 4.76 ns/run; A_max = 133.70, 8.83 ns/run; RANKING-2:83-84). What is
  left for a constructor that is **not** orbit-local:

| certificate paid | A_10 left | ns/run | A_max left |
|---|---:|---:|---:|
| H floor at chase_k4 (no class-H method is cheaper) | 65.20 | 4.31 | 126.89 |
| Rauzy proved count at P9 | 19.32 | 1.28 | 81.01 |
| Open's split at floors (cheapest found) | 16.50 | 1.09 | 78.19 |
| Open's split at pf stage | -22.90 | -1.51 | 38.79 |

## Verdict
**IMPOSSIBILITY (scoped) at the 1-3 ms target.** In scope: walk-free standalone certificates in classes A
(aggregate invariants), E (elimination alone), S (one-pass small-state streaming), V (spot checks and partial output
checks) and H (induce-then-walk: Rauzy, Zorich, Rips moves, merges, pops, then a residual tour or more induction).
- A, E, S and V are not exact: there are counterexamples, and S fails a finite state-count bound.
- H is exact but needs at least r - 1 dependent events, which is at least 6.81 ms even at the cheapest cited event
  price. That is 2.3x the target; at the realised step price it is 17.6x.
- O(bands) is impossible for any exact certificate, because every run boundary is essential (M1).
- RANKING-2 seed 1 asked whether Open's 2.67M elimination steps can certify. They cannot alone (38/38 false
  accepts). Elimination plus the m-visit tour can, and that is Open's own route without spelling.

The **cheapest exact standalone certificate found is Q1 + Open's split without spelling: 55.51 ms x1 at floors and
94.91 ms pf stage.** Pure Rauzy on psi costs at least 52.7 ms (proved count at P9) and 93.9-485.8 ms measured. So no
walk-free certificate beats running Open's own front half.

**CONDITIONAL (the free alternative).** Let every record fact be orbit-local and the delivery be chained, or have
stitches compared at anchors. Then the output equals the reference walk on every (L, p): multi-cycle, periodic,
RLE1 and CRC alike. The proof is Lean `chain_delivers`. The certificate is the closure compare (`chain_closure`),
at 0 ms fused and at most 1.02 ms explicit.
- Anchors may come from anywhere, including ISA sampling, as long as each segment is generated orbit-locally from its
  start row.
- A constructor whose record facts come from single-text arithmetic has to pay a class-H certificate. That cuts F2's
  10 GB/s allowance from 72.0 ms to at most 16.5 ms in practice (1.09 ns/run), and to at most 65.2 ms in class H
  (4.31 ns/run).

**Overlaps (named).**
- **R7 segment-stitch-delivery** (FINAL, CONDITIONAL). Its D-stitch acceptance test ("followers form one K-cycle
  from the root; z_b records; lengths sum to n") is this note's closure certificate.
  - It is exact only for record tables of orbit-local facts. The row-covering route passes it and diverges on
    121,817 crafted pairs.
  - Its Lean `stitch` law matches `chain_delivers` for true walks.
  - Its M3 (one resume-rank acquisition per record for a non-walk constructor) is the acquisition side of the
    condition stated here.
- **R7 run-signature-sources** (provisional STOP). Window equalities certify co-travel of row intervals. Those are
  orbit-local facts, so a constructor built only from them would meet this contract. That round stops on visit and
  construction ceilings, not on exactness.
- **R7 pair-quotient-induction** T4 certifies Open's arena permutation (9-191 cycles per block), which is a
  different object from psi.
- **R6 completeness-audit (e)**, algebraic cycle-structure methods, is covered by R1 T1/T2 and Cost.lean. That agrees
  with class H; this note adds the pricing and classes A, E, S and V.
- **R5 parse-vs-ranks** first-visit law (>= r - 1 selects) is a sibling r - 1 bound in another class.
- **R5 two-coordinate B2.** The H bound applies in any coordinate system, with that system's piece count.
- **P11.** Its ISA-sampled anchors are admissible under the contract when stitches are compared.

**Stops ledger.** This repeats no earlier STOP. The changed premise is "certify, do not walk". The ledger's "Psi
closure" (DE:249-251) is an unrelated patch for literal pairs.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R7/cycle-certificate
python3 small.py > small.json                                   # ~10 s: exhaustive A-F
python3 blocks_cert.py 19 43 > blocks_a.jsonl                   # ~8 s
python3 blocks_cert.py 67 178 246 282 377 395 > blocks_b.jsonl  # ~17 s
cat blocks_a.jsonl blocks_b.jsonl > blocks8.jsonl
python3 induce_curve.py 19 43 67 178 246 282 377 395 > induce_curve.jsonl  # ~1 s
python3 elim_alone.py 19 43 67 178 246 282 377 395 > elim_alone.json       # ~14 s
python3 mn_classes.py > mn_classes.jsonl                        # <1 s
python3 price.py > price.out
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 ChainDelivery.lean   # exit 0, silent
```
Kernels: `cc.py` (psi, cycles, runs, Q1 reduce, `rauzy_cycles` with optional width trace, `parity_pass`, closure
delivery, walk, bzip2 RLE1 settle + CRC-32).
