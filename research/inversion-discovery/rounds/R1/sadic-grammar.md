# R1 sadic-grammar: S-adic Rauzy-Zorich grammar of the retained map with output self-copy expansion

State: COMPLETE. Verdict **STOP** (cost-bound; no build). Worker: R1 inventor "sadic-grammar", 2026-12-24.
Pins: master 9792490c (map pins), prices CostPlanner 0.5.35 via map/prices/price_body.py (holes.json
e99e340b), captures as in MANIFEST.md. Everything below is replayable in ~1 minute (Replay).

## Question

Changed premise vs #104 (iterated Open) and the rauzy-census (alternative orders on Open's auxiliary
IET): run general right-end Rauzy-Veech induction WITH Zorich batching on the first-return map pi_R
itself, down to a residual width K; keep words as SLP rules (pointer pairs, never concatenated);
expand the final short tour by LZ-style self-copies from the output (first occurrence of a rule opened
recursively, later occurrences one memcpy from its first output position). Also the same on the full
r-piece exchange (right-end 1.812r; census/T15 monodromy order 1.279r). Does the charged body beat
Links->Output (90.61 ms pf), ThinQ+Bands->Output (99.60) or Runs->Output (180.85)?

## Mechanism (exact)

1. **The induced object must be a self-map.** Rauzy-Veech induction acts on an IET of ONE interval
   (top = domain order, bottom = image order of the same pieces). The few-piece form of pi_R in the map
   (tau = Psi_R as D -> I, ~2.5K pieces/block, map/open-structure.md s2) is not a self-map: inducing it
   as a self-map of [0,m) computes first returns of tau o tau, not of pi_R. The self-maps are
   links = Q o tau (D -> D, P_DD = 0.514 m pieces) and I o Psi_R o I^-1 (0.517 m). Labelled pieces
   (constant translation AND constant edge word) = 640,417 on the 12 blocks (map P_DD 640,408 + 9
   word breaks). Mean piece width m/P0 = 1.95. For the r-piece variant the self-map is psi on [0,n)
   (pieces = F-intervals LF(run), exactly r of them, 1-byte words F[x]).
2. **Right-end step, forward convention** (derived here; mirrors WordIET.step, Elimination.lean:162):
   x = last top piece (domain [W-aw, W)), y = last bottom piece (image [W-bw, W)).
   botWins aw<bw: the tail aw of dom(y) returns via dom(x): x moves right after y in top,
   width(y) -= aw; topWins bw<aw: dom(y) returns via the tail of dom(x): y moves right after x in
   bottom, width(x) -= bw; equal: dom(y) -> img(x) merged (x takes y's top slot, y leaves bottom),
   pieces -1; selfClose x=y pops a closed cycle. Every non-self step creates ONE SLP rule
   N = (word(y), word(x)) (pointer pair + length, 12 B), assigned to the moved/merged piece.
   Domain/image starts are maintained in O(1) per step (moving x after y leaves later starts unchanged).
3. **Zorich batching** = maximal same-winner strict runs (Cost.zorichBatches): one width division per
   batch, but still one rule per loser.
4. **Mark (primary row), exact, O(1) per step:** state (z*, off) = the residual point whose excursion
   reaches p after off bytes; initially (D(p), 0). If z* lies in the removed domain [W-mu, W):
   z* <- ds(y) + (z* - is(y)) = f_y^-1(z*), off += |word(y)|.
5. **Residual tour + self-copy expansion:** at width W <= K walk the residual map from z* (W hops),
   emitting one symbol per visit; DFS-expand: terminal (Open's band word) = dictionary copy; rule
   seen before = memcpy(out + first[N], len N); rule first seen: first[N] = cursor, expand left, right.
   Output = buf[off:] ++ buf[:off] (one rotation; in a streaming decoder: start the DFS at the mark's
   offset), then settle (RLE1 + CRC) over the written bytes exactly as Open's settle.

## Exactness

- **Law.** Each step preserves "the IET represents the first return of the input map to [0,W) with
  return words" (Elimination.step_represents :935 for WordIET; the two-row skip law
  FirstReturn.firstReturn_subset_two :180 gives the concatenation returnWord(y)++returnWord(x) in the
  forward direction). Base case: every labelled piece's word is its points' one-step word by
  construction (the input links/codes or the F byte). The residual tour from z* spells the rotation of
  T starting at the time of z*; off rotates it to start at p (TwoStepSelection.subsetTour_bwt :117 for
  retained-set tours from origPtr). SLP self-copy is exact because the SLP is acyclic and DFS order
  completes a rule's first expansion before any later occurrence starts.
- **Checked:** all 264 checkpoint expansions (12 blocks x 3 coordinates x 7-8 K) reproduce T byte-for-byte
  (spread-agg.txt "all bytes verified: True"), including mark offsets up to 289,569.
- **Cost-floor law (Lean, existing):** Cost.lean:350 `elimToWidth_piece_count` (selfClose + equal =
  P0 - P_final) with :306 `elimToWidth_steps_eq_sum_cases` gives **steps >= P0 - P_K**; measured
  equal = P0 - P_K exactly at every checkpoint. Also measured exactly: opens = rules = non-self steps,
  leaves = rules + W.
- **Periodic T = u^k:** psi has k cycles; selfClose pops whole cycles (Elimination.selfClose_orbit
  :1002) and the residual tour returns to z* before W visits; route to the existing generic fallback as
  Open does (out_tail_tour.rs:24-35). 0 of the 233 blocks are periodic (single cycle at extraction),
  charge 0 here. **RLE1 seams / CRC / malformed input:** the body writes pre-RLE1 T in order and
  settles it like Open (seams across leaves/memcpys are inside the settle's byte stream); bad origPtr
  is rejected upstream (block.rs:578, lib.rs:608), RLE1 overrun and CRC mismatch by the settle, and a
  short residual cycle on a corrupt column falls back, so errors match the generic path.
- **Counterexamples to the cost premises (not to exactness):** (a) "pi_R has few pieces" is false in
  both self-coordinates a decoder has (D: 0.514 m, I: 0.517 m; time order has 1 piece but is the output); (b) Zorich batching does not batch: 1.084-1.117 steps per
  batch (pir), 1.50-1.61 (psi); (c) the SLP is nearly a tree: repeats are only 4.3% of m at K=1
  (34.5% of bytes), so self-copy saves few leaves.

## Counts

12-block spread (fit 1,34,69,110,148,184; held-out 218,255,291,332,369,399 = the map's spread):
n 10,799,783, m 1,245,663, r 682,107. Commands in Replay; raw rows sadic-grammar/spread-{pir,pii,psi}.jsonl,
aggregate spread-agg.txt / spread-agg.json. **Every one of the 264 checkpoint expansions reproduces T
byte-for-byte after the tracked mark rotation** (all bytes verified: True for all three modes).

pir = pi_R as a D->D self-IET (Links->Output input); P0 = 640,417 labelled pieces = 0.514 m (map P_DD
640,408 + 9 word breaks). Totals over the 12 blocks:

| target W/m | steps | steps/m | steps/(m-W) | equal | Zorich batches | rules = opens | depth | term leaves (long) | repeat memcpys | repeat bytes /n |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1/2 | 348,359 | 0.280 | 0.559 | 282,614 | 327,450 | 348,359 | 12 | 859,922 (63,859) | 111,240 | 0.222 |
| 1/4 | 563,459 | 0.452 | 0.603 | 456,804 | 527,452 | 563,459 | 15 | 789,102 (61,070) | 85,751 | 0.267 |
| 1/8 | 689,909 | 0.554 | 0.633 | 562,505 | 642,869 | 689,909 | 17 | 773,422 (59,099) | 72,189 | 0.289 |
| 1/16 | 743,380 | 0.597 | 0.637 | 591,950 | 681,564 | 743,380 | 74 | 757,600 (52,373) | 63,626 | 0.340 |
| 1/32 (~bands) | 779,775 | 0.626 | 0.646 | 617,779 | 710,784 | 779,775 | 79 | 757,270 (52,115) | 61,424 | 0.345 |
| 1/64 | 794,488 | 0.638 | 0.648 | 628,780 | 723,378 | 794,488 | 80 | 756,710 (52,100) | 57,234 | 0.345 |
| 1 point/block | 810,047 | 0.650 | 0.650 | 640,405 | 736,911 | 810,047 | 105 | 756,403 (52,053) | 53,656 | 0.345 |

pii (I->I self-IET, P0 643,634 = 0.517 m): within 1% of pir at every K (full: 815,052 steps = 0.654 m).
psi = the full forward r-piece exchange on [0,n) (P0 = r exactly; 1-byte terminals):

| target W | steps | steps/r | equal | Zorich | rules = opens | term leaves (1 B) | repeats | repeat bytes /n |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| n/2 | 129,273 | 0.190 | 64,868 | 81,450 | 129,273 | 4,058,146 | 1,456,682 | 0.624 |
| m | 918,467 | 1.347 | 587,925 | 682,623 | 918,467 | 849,673 | 1,311,257 | 0.921 |
| m/4 | 1,069,897 | 1.569 | 610,401 | 716,238 | 1,069,897 | 849,673 | 530,855 | 0.921 |
| m/32 | 1,225,707 | 1.797 | 663,913 | 781,534 | 1,225,707 | 849,670 | 414,955 | 0.921 |
| 1 point/block | 1,252,596 | 1.836 | 682,095 | 803,189 | 1,252,596 | 849,663 | 402,945 | 0.921 |

(Open's arena reaches the m retained rows in 138,872 steps on these blocks; plain right-end psi needs
918,467 to reach W = m. psi full 1.836 r agrees with the census's corpus 1.812 r.)

Structural facts (exact identities checked on every checkpoint):
- equal steps = P0 - P_final exactly (pir full: 640,405 = 640,417 - 12): **steps >= P0 - P_K**.
- opens = rules = non-self steps (every rule stays reachable: each step's rule references both old
  words, and the single-cycle residual tour visits every residual piece); leaves = rules + W.
- Zorich batching buys nothing: steps per batch 1.10 (pir) / 1.56 (psi); 91% (pir) of batches are
  single steps. Pieces have mean width m/P0 = 1.95, so there are no wide winners to divide by.
- Mean piece width 1.95 means Rauzy here is near point deletion: 1.54 removed rows per step (pir).
## Charged budget

Pricer: rounds/R1/sadic-grammar/price.py -> price.txt / price.json, through map/prices/price_body.py
(`body_ms`, plan.py atlas primitives at ns_10t, i9-prices.json; budgets holes.json; direct adds the
41.34 ms first-touch floor). Counts scaled to x1 by m (pir, pii: x21.33) or r (psi: x22.20).
Operations charged per checkpoint (both price sets cited):

| operation | count (x1) | LB price (optimistic) | REAL price (working set) |
|---|---|---|---|
| Rauzy step incl. mark compare | steps | elim_step_l2_v6 4.50 ns (i9p:5019, L2 arena) | elim_step_l3_v4d 18.0 ns (i9p:5026: 24 B/node 1.56 MiB arena; ours 1.28-1.36 MB/block) |
| rule record (12 B) | rules | 12 x word_copy_chunk32_byte 0.017 ns/B | word_copy_le16 0.52 ns |
| rule open (DFS) | opens = rules | rand_hop_mlp_open_l2 1.33 ns (i9p:4961) | rand_hop_mlp_open_l3 4.45 ns (i9p:4968; table 0.35-1.25 MB/block) |
| terminal leaf <= 16 B / > 16 B | term leaves | word_copy_le16 0.52 / long visit 9.43 ns (release-prices.json:43) | same |
| repeat memcpy from out | by length class | le16 0.52, le32 0.72, le64 1.02, + 0.017 ns/B over 64 B | + L2 hit 1.33 (32-256 KiB back), L3 4.45 (> 256 KiB back) |
| residual chase + map arrays | W | chase_or_walk 1.433 ns pf / 1.605 direct + 8 B/point | same |
| IET acquisition, pir | m links, P0 pieces | 4 B/row seq read 0.006 ns/B + 24 B record + image-order scatter at L2 1.33 | scatter at L3 4.45 |
| IET acquisition, psi | r runs | pass1_thin_run 0.86 ns (i9p:5167) | pass1 stage 33.41 ms pf |
| settle RLE1+CRC | n | 14.50 ms pf (0.24 x 60.427); direct 3.628 + 12.752 | same |

Decisive results (pf = par_fused, the primary route; full table in price.txt):

| variant / hole | best K | LB body | budget | LB margin | LB break-even step | REAL body |
|---|---|---:|---:|---:|---:|---:|
| pir Links->Output | m/2 | 128.0 | 90.61 | -37.4 | **< 0** (non-step 94.6 alone > budget) | 300.1 |
| pir Links->Output | 1 point | 163.1 | 90.61 | -72.4 | 0.31 ns | 499.8 |
| pir ThinQ+Bands->Output | m/2 | 128.0 | 99.60 | -28.4 | 0.68 ns (max over K 0.87) | 300.1 |
| pii Links->Output | m/2 | 128.6 | 90.61 | -38.0 | < 0 | 302.8 |
| psi Runs->Output (r-piece, right-end) | m/4 | 199.5 | 180.85 | -18.7 | 3.71 ns | 654.2 |
| psi Runs->Output | 1 point | 212.1 | 180.85 | -31.2 | 3.38 ns | 725.6 |

Direct (secondary): pir Links->Output LB margin -13.6 (break-even 2.67 ns), ThinQ+Bands -0.3 (4.46 ns);
psi LB clears the direct bar (+17.1 at K = m/4, break-even 5.22 ns) ONLY at the L2 step price on a
1.36 MB arena; REAL direct 699.7 vs 260.99. Direct's bar is relative to a route 84 ms slower than pf,
so this is not a cheaper route.

Where the pir money goes (LB, K = m/2, x1 ms): steps 33.4; acquisition 24.4 (image-order scatter 18.2);
residual chase 19.0; settle 14.5; long terminal leaves 12.8; opens 9.9; short leaves 9.8; records 3.3.
**Marginal law:** each removed visit costs >= 0.559 steps + 0.559 opens + 0.559 rules (LB 3.37 ns)
and saves one hop (1.433) plus 0.44 spells (~0.2-0.8) on [m/2, m); the LB margin falls monotonically over
the measured K (-37.4, -53.2, -63.7, -66.6, -69.9, -71.1, -72.4), so the best K is "no induction"
(= Open's chase+spell plus the acquisition).
**Prebuilt-grammar framing (pir, K = 1, LB):** the expansion alone (opens 23.0 + leaves 19.1 + copies
0.8 + settle 14.5 = 57.4 ms) would save 33.2 ms on Links->Output, so its constructor (17.3 M rules and
13.7 M acquired pieces) must cost < 33.2 ms = **< 1.92 ns per rule all-inclusive** vs the cheapest
measured step 4.50 ns (L2) and the applicable 18.0 ns (L3). psi: expansion 68.2 ms; constructor
allowance 112.7 ms = 4.05 ns/rule incl. acquisition (steps < 3.38 ns).
**Order allowance (labelled estimate, psi):** with the census monodromy order (1.279 r = 19.37 M steps)
and opens/leaves proportional to rules, the pf break-even is ~5.7 ns/step: above the L2 kernel but
3.1x under the applicable L3 kernel (18.0) and >= 28x under the cheapest measured online free-first
order (159.6 ns/step, rauzy-census). Not available.
**Stability:** pir full steps/m 0.584-0.739 per block (median 0.648); psi full steps/r 1.765-1.902
(median 1.829). The most favourable pir block still gives LB steps 69.8 + opens 20.6 + settle 14.5
= 104.9 ms > 90.61 at K = 1 (stability.txt).
Conditional allowances (all favour the mechanism; labelled): LB uses L2-resident prices for 1.28-1.36 MB
arenas and 0.35-1.25 MB rule tables; periodic blocks charged 0 (none in the 233); mark tracking folded
into the step price; pir/pii take links + dictionary as free hole inputs (sa/T/lcp used only to build
those inputs and to verify bytes).

## Verdict

**STOP** (cost-bound; nothing to build). On par_fused every variant fails even at the optimistic
L2-resident prices: pi_R (Links->Output, ThinQ+Bands->Output) needs a Rauzy step <= 0.87 ns at any K -
cheaper than one L2 MLP hop (1.33 ns) - and its non-step work alone (85-95 ms) is about the whole
90.61 ms budget; the r-piece exchange (Runs->Output) needs <= 3.71 ns/step vs 4.50 (L2) / 18.0 (L3,
applicable) measured. Why: in every self-coordinate pi_R has 0.514 m pieces of mean width 1.95, steps
>= P0 - P_K (Cost.lean:350), so Rauzy is near point deletion (1.54 rows/step), Zorich batches are
1.1 steps long, and the self-copy expansion opens one rule per step (opens = rules), replacing each
chase hop by a step + an open + a rule. The changed premise (pointer-pair words, self-copies) removes
only the tape word work, which was never the binding term at m/P0 = 1.95. By-products: the right-end
order needs 1.347 r steps to reach W = m vs Open's arena 0.204 r on the same blocks (thin-run
aggregation is worth 6.6x in steps); the full Rauzy SLP self-copy parse is 0.59 r memcpys + 1.25 r
literal bytes (worse than LZ77's 0.385 r phrases). Closes ledger UNTESTED item 4 (S-adic /
Rauzy-Veech-Zorich as an executable decoder) for right-end Rauzy-Zorich SLPs on pi_R and on the
r-piece exchange. Reopen only with: a step kernel <= 1.9 ns all-inclusive per rule on a >= 1.3 MB
arena (pir), or an order <= 1.3 r at <= 5.7 ns/step on a 1.4 MB arena with L2-priced rule opens (psi).

**Single most informative next step:** none inside this family. For the campaign: any induction-based
grammar constructor is bounded below by (pieces of its self-coordinate) - (residual pieces) steps; the
only coordinate with few pieces is two-sided (D -> I), which is not a self-map. A new premise must
either induce on a two-coordinate object whose piece count is the band count (~0.03 m) without paying
the Q composition per thin run, or obtain rules as a by-product of work already paid (Open's 2.67 M
steps). Recorded as a seed for wave 2, not built.

## Replay

```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/sadic-grammar
for mode in pir psi pii; do python3 sadic.py $mode 1 34 69 110 148 184 218 255 291 332 369 399 > spread-$mode.jsonl; done   # ~20 s each
python3 agg.py pir pii psi > spread-agg.txt      # totals, ratios, byte verification flag
python3 price.py > price.txt                     # charged bodies, LB/REAL, break-even step prices
python3 sadic.py pir 1; python3 sadic.py psi 1   # single-block smoke tests (test-*-1.jsonl)
```
Files: sadic.py (induction + SLP + mark + self-copy expansion + byte verification), agg.py, price.py,
spread-{pir,pii,psi}.jsonl, spread-agg.{txt,json}, price.{txt,json}, split.txt, stability.txt.
