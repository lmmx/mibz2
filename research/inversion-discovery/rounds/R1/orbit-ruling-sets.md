# R1 orbit-ruling-sets: work-efficient orbit decomposition with structural rulers and segment dedup

Status: FINAL (checkpoint 4, 2026-12-24). Verdict STOP for structural rulers (count + price), family-level
ceiling below the 10 GB/s requirement; one non-structural sub-variant CONDITIONAL with a small prize.
Owner: orbit-ruling-sets inventor (build-free). Scripts and raw outputs: rounds/R1/orbit-ruling-sets/.

## Question
Can a ruling-set decomposition of the single psi tour, with rulers at rows computable WITHOUT the chase
(structural rows), REMOVE visits by emitting each canonical ruler-to-ruler segment once and copying the
repeats, with offsets from one pass over segment lengths in ruler-cycle order? Changed premise vs
multi-lane chasing / anchor-first lanes (DE:242, latency only) and #4024's rulers: the target is fewer
visits via segment dedup, or a count showing structural rulers cannot deliver it.

## Mechanism (exact) -- the strongest member of the family
Setting: Open's construction up to wiring (links per retained row: target row + word code), m retained
rows R, R-order = row order on R, psiR = first-return map on R, W(a) = return word of a.
Twin law (local, chase-free): pair (a, a+1) of R-order-adjacent rows is a TWIN iff W(a) = W(a+1) and
psiR(a+1) = psiR(a) + 1. From the wired links this is a local test (same code, target+1); no time,
no sa. Twins chain: (a, a+1) -> (psiR a, psiR a + 1). A STRAND = maximal chain; its START is a twin
pair whose predecessor pair is not a twin. Start detection needs NO inverse links: a walker that moves
z -> a knows it is the left member of a strand start iff twin[a] && !twin[z], and a walker moving z -> x
knows x is the right member of a strand start iff twinR[x] && !twinR[z] (twinR[x] = twin[x-1]); both bits
are set at wiring, so the predicate is evaluated from the walker's own consecutive links.
Ruler set S (structural): any predicate on rows evaluated from runs / links (families measured below),
always including the primary p. Segment(s) = the tour from ruler s to the next ruler.
Dedup that the decoder can DISCOVER without the chase = translation: if (x-1, x) is a twin then
W(x) = W(x-1) and psiR(x) = psiR(x-1) + 1, so x needs no visit once x-1 is visited AND x's segment
is anchored (a ruler on x's strand at or before x). Decoder (skip form):
 1. walk phase: walks start at rulers; a walk at row y reads link[y]; if (y, y+1) is a twin and y+1 is
    (or follows) a ruler, y+1's path is carried along (copy, no visit) until the twin breaks, then a
    continuation walk for y+1's path is queued at psiR^k(y)+1; walks end at rulers. Nested twin groups
    (width >= 3) are carried the same way (the carrier tracks gw paths). Bytes go to a scratch arena;
    each ruler records (successor ruler, piece references, segment bytes).
 2. offset pass: list-rank the ruler cycle from the primary's ruler (|S| hops over a ruler array).
 3. emission: copy each segment's pieces (shared strand piece + continuation piece) to its offset;
    RLE1 + CRC over the output in text order (settle).
Non-structural sub-variant (lazy claims): no static strand rulers; a walker that has carried L
consecutive twin steps sets a dynamic ruler bit in the link of its partner's current row (row +1 or -1,
the cache line it loads anyway) and records a claim (copy piece from step L to the break, continuation at
the break). The partner stops on that bit; an orphan claim (partner already past) is unreachable in the
offset pass and dropped. No rank log, no visited marks, no atomics (changed premise vs DE:283).
Content-only dedup (equal segment bytes, successors NOT given) is measured as the generous ceiling:
it does not supply successors, so it removes no visit without an oracle for ruler successors
(that oracle is the chase's output: BRIEF s4 central obstruction).

## Exactness
- Twin law: twin (a, a+1) means equal return words and adjacent first returns, hence x = a+1 spells
  W(a) and lands at psiR(a)+1; by induction along the strand the right path spells the left path's
  bytes for lambda steps and lands at psiR^lambda(a)+1. Every R-row is walked exactly once or skipped
  exactly once: the predecessor of a skipped right-path row at step i >= 1 is the right-path row at step
  i-1, itself skipped or the anchoring ruler, so no walk ever arrives at a skipped row (single cycle:
  every row has one predecessor).
- Bound (any ruler set S, d = 1 translation): visits removed U(S) = sum over strands (lambda_s - i_s(S))+,
  i_s = first step whose right-path row is a ruler; distinct exploited strands need distinct rulers, so
  net units U(S) - |S| <= sum_s (lambda_s - 1) = (m - P_1) - #strands. Strand-start rulers attain it.
- Shifts d > 1: translation by d does NOT force the rows in between to co-travel (their return lengths
  can differ), so the d = 1 bound is extended by count: rows x, y can derive one another only if
  W(x) = W(y) and psiR(x) - x = psiR(y) - y; every such class needs one walked row, so removable <=
  m - #classes = 0.4635 m against twins 0.4628 m (13 blocks): shifts d > 1 add 0.07% of m.
- Checks run:
  * reference decoder (check_decoder.py): walks from rulers, skipped rows never read (content = left
    neighbour's word, successor = left neighbour's target + 1, i.e. what the carrier emits), offset pass
    from the primary's ruler; output == T byte-exact and the ruler cycle closes, walked == m - U exactly,
    for F_top1, strand_starts, ell>=17 strand starts, stride_8, L_top1 on blocks 1, 240, 268 (15/15);
    nested twin groups are exercised (a+2 derived from a+1's derived path).
  * validation vs census-tour: block 1 twins 42,330, strands 6,964, maximal bands 2,150 exact; all 233
    blocks: twins 12,214,218 = m - P_1 (0.4597 m), strands 2,147,706 (0.0808 m), mean 5.69, 70.8% of twin
    steps in strands >= 8 (all233_strands.txt).
  * content hash (two 64-bit polynomial hashes on T||T): 0 mismatches against direct comparison on
    3000 random segments (300 x 300 pairs); block 1 all_R classes 817 = census distinct words.
- Counterexamples: (i) dedup key (start ruler, length) or ruler sequence: in a single n-cycle each ruler
  starts exactly one segment, so the key never repeats (0 repeats for every family, by construction).
  (ii) content repeat => removable visit: false; equal-content segments end at different successor
  rulers (single cycle), so content gives bytes, not ranks (DE:283 LZ77 point: needs ranks at phrase ends).
  (iii) lazy claim without orphan handling: if the partner passed the claimed row first, a continuation
  from the break duplicates the partner's walk; the offset pass drops it (unreachable from the primary),
  so output stays exact but the work is wasted (rare: needs near-simultaneous entry into the strand).
- Periodic blocks: run inside the periodicity-cyclic wrapper (gcd of maximal run widths; reduced
  block; closure check); primary p is always a ruler; RLE1 and CRC run in text order after emission
  (seams cross segment cuts, handled because settle sees the assembled output).

## Counts
13 blocks: 1 (validation) + fit 61 120 194 101 35 40 + held-out 240 367 305 321 399 268 (spread over m/n);
n 11,699,782, m 1,498,974. `python3 ors.py <ids> > r12.jsonl; python3 agg.py r12.jsonl > r12_agg.txt`.
- Twins 0.463 m (all 233: 0.4597 m); strands 0.0814 m (all 233: 0.0808 m); mean strand 5.69 R-steps.
  Strand mass is heavy-tailed: strands >= 8 steps are 9.9% of strands and hold 70.6% of twin steps;
  >= 32 steps: 4.8% of strands, 58.0% of twin steps. Skipped visits are 70.5% literal, 9.3% long.
  twinsQ (qrank / band coordinates) 0.460 m: no better than R-order.
- (start ruler, length) never repeats (single cycle).
- Content repeats (generous ceiling; successors NOT available), fraction of segments / visits / bytes:
  F_top1 (retained rows starting with the top byte): S 0.104 m, 74.0% repeats, 0.357 m, 0.657 n;
  F_top4 0.262 m, 75.2%, 0.508 m, 0.792 n; L_top1 0.062 m, 35.4%, 0.173 m, 0.150 n;
  stride 4/8/16: 46.6/19.5/6.1% repeats; band starts 9.0% (0.003 m); strand starts 16.4% (0.115 m).
- Translation-discoverable skip model, U(S)/m and net (U - |S|)/m:
  all_R 0.463 / -0.537; F_top1 0.354 / 0.250; F_top4 0.393 / 0.131; L_top1 0.209 / 0.147;
  stride_8 0.305 / 0.180; stride_16 0.251 / 0.188; run_heads 0.454 / -0.084; band_starts 0 / -0.024;
  strand_starts 0.463 / 0.381 (= the bound); ORACLE time-aligned k=8: 0.333 / 0.208.
  Chase-free selection of strand starts by the start word length ell: ell>=2 rulers 0.037 m, U 0.341 m
  (U/S 9.2); ell>=17: 0.0196 m, 0.215 m (11.0); ell>=32: 0.014 m, 0.182 m (13.1). Band width and twin-group
  width select worse; the ORACLE lcp (lcp>=256: 0.0086 m, 0.243 m, U/S 28.4) bounds any start feature;
  the per-strand ORACLE (knows lambda) at c_r 25.9 ns picks 0.0095 m strands for U 0.333 m (U/S 35).
  Lazy claim after L strand steps (dynamic rulers, NOT structural): L=4 0.0143 m claims, U 0.305 m;
  L=8 0.0074 m, 0.262 m (U/claim 35.6); L=16 0.0050 m, 0.213 m; L=32 0.0038 m, 0.144 m.
- Any-shift translation classes: removable <= 0.4635 m, 0.667 of long visits (translation_ceiling.out).
  Full tables: orbit-ruling-sets/r12_agg.txt, oracle_bound.out, translation_ceiling.out.

## Charged budget
Hole: Links -> Output (the decoder replaces Open's chase + spell + settle from the wired links). Bar budget
90.61 ms x1 pf (replaced 98.66), 10 GB/s cap 28.92, i.e. >= 69.74 ms x1 net saving (map/prices.md:16,48);
direct replaced 170.47, budget 159.89. Script price.py -> price.out / price.json via map/prices/price_body.py
verdict(("Links",),("Output",), ops, custom_ms). Counts scaled from the 13-block fractions to x1
(m 26,567,581, n 209,697,662, long visits 1,707,792).
Prices (10T; atlas primitives in cost-map results/i9-prices.json; stage splits map/prices.md s3):
- walked visit: chase 1.433 ns (chase stage 38.07 ms / m) + per-visit spell 0.493 x 60.427 / m = 1.121 ns
  (spell_settle pf weights, plan.py:264-334); walked long visit + 0.267 x 60.427 / 1,707,792 = 9.45 ns;
  settle 0.24 x 60.427 = 14.50 ms (RLE1 + CRC inside); residual 0.16. Self-check S = U = 0 reproduces 98.66
  pf exactly (direct 170.57 vs sheet 170.47).
- skipped visit: 0 in the walk phase [FAVOURABLE: carrying cost goes to c_t].
- ruler, favourable c_r 25.86 ns: rand_hop_l2_128k 3.91 (i9p:4912, offset hop) + 4 x rand_hop_mlp_open_l3
  4.45 (i9p:4968: record write, record read, two phase-3 piece gathers) + branch_miss 3.65 (i9p:5146) +
  0.5 ns queue [ESTIMATE]. Honest static 30.01 ns (+ branch_miss for left-member detection, + 0.5 pop).
  Honest lazy claim 37.57 ns (2 offset nodes: claim + continuation; 3 branch misses: claim, stop, break;
  1.0 ns push/pop [ESTIMATE]).
- bytes: every output byte passes scratch -> output once: word_copy_chunk32_byte 0.017 ns/B (i9p:4989) x n
  = 3.56 ms [FAVOURABLE hot-cache price]; honest: the 210 MB scratch streams from DRAM at seq_memcpy_dram_byte
  0.0307 ns/B 10T wall (i9p:4897) = 6.44 ms.
- strand-start / twin / twinR / ell>=k bits: set during wiring [CONDITIONAL ALLOWANCE: they fit the
  existing link word, so the wire_row 0.214 ns (i9p:5075) price is unchanged]; inverse links not needed
  (they would cost one wiring-like pass, 0.338 ns/m = 8.99 ms).
- per walked step probe c_t: 0 in the table [FAVOURABLE]; the break-even c_t is reported.
| case (ms x1) | S/m | U/m | pf body | pf margin | GB/s | direct margin | break-even c_t pf |
|---|---|---|---|---|---|---|---|
| Open self-check | 0 | 0 | 98.66 | -8.05 | 7.83 | -10.68 | - |
| static F_top1 | 0.1039 | 0.354 | 139.80 | -49.19 | 6.79 | -41.60 | <0 |
| static L_top1 | 0.0617 | 0.209 | 126.80 | -36.19 | 7.09 | -32.81 | <0 |
| static stride_8 | 0.1250 | 0.305 | 162.73 | -72.12 | 6.32 | -65.95 | <0 |
| static all strand starts | 0.0814 | 0.463 | 115.95 | -25.34 | 7.35 | -14.61 | <0 |
| static strand starts ell>=2 | 0.0370 | 0.341 | 94.77 | -4.16 | 7.92 | +3.06 | <0 |
| static strand starts ell>=17 | 0.0196 | 0.215 | 92.49 | -1.88 | 7.98 | +1.69 | <0 |
| static strand starts ell>=32 | 0.0140 | 0.182 | 92.67 | -2.06 | 7.98 | +0.57 | <0 |
| HONEST static ell>=17 | 0.0196 | 0.215 | 97.53 | -6.92 | - | -3.35 | <0 |
| lazy L=8, favourable | 0.0074 | 0.262 | 82.91 | +7.70 | 8.23 | +12.63 | 0.393 |
| HONEST lazy L=8, hot scratch | 0.0074 | 0.262 | 85.20 | +5.41 | - | +10.34 | 0.276 |
| HONEST lazy L=8, DRAM scratch | 0.0074 | 0.262 | 88.07 | +2.54 | - | +7.47 | 0.130 |
| HONEST lazy L=16 | 0.0050 | 0.213 | 90.29 | +0.32 | - | +3.84 | 0.015 |
(direct margins are against the slower direct route; the decision route is par_fused.)
- Ceilings: ORACLE ruler choice per strand (knows lambda, c_r 25.86): saving <= 21.20 ms pf before probes.
  Any translation dedup, any shift, detection and removal free: <= 0.4635 m x 2.554 ns + 0.667 x 1,707,792 x
  9.45 ns = 42.22 ms x1 pf (ceiling.out) < 69.74 needed for 10 GB/s on this hole.

## Verdict
STOP (structural rulers, by count and price); family ceiling below the 10 GB/s requirement.
1. Dedup keys (start ruler, length) / ruler sequences never repeat in one cycle; content repeats are real
   (F_top1 0.357 m visits, 0.657 n bytes) but supply no successors.
2. The only chase-free successor law is translation. Every structural ruler family pays more per ruler than
   it skips (F_top1, L_top1, stride, run heads, band starts), and strand-start rulers chosen by a chase-free
   start feature save at most 6.2 ms gross at favourable prices (best ell>=17: margin -1.88 ms pf) and lose
   at honest prices (-6.9 ms). Start features cannot find the long strands (U/S 9-13 vs the oracle's 35).
3. Lazy claims (dynamic, NOT structural; DE:283's dynamic premise changed to phase separation with no rank
   log, marks or atomics): +5.41 ms pf margin (hot scratch) / +2.54 (DRAM scratch) at c_t = 0, i.e. at most
   13.5 ms gross at honest prices (15.75 favourable: 8.23 GB/s vs Open's 7.83). CONDITIONAL on c_t <= 0.28 ns (hot) / 0.13 ns (DRAM) per walked step for
   two twin-run counters + dynamic ruler-bit test + claim branch inside the 12-lane chase; the only
   neighbouring measurement (DE:283 probe screen, 3.213x the chase, ~3.2 ns per visit) is 11x over.
4. Any translation dedup is capped at 42.2 ms x1 pf on Links -> Output, against 69.74 ms needed: this family
   cannot reach 10 GB/s alone; it can only complement a mechanism that removes per-visit cost for the 54% of
   visits without a translate partner.
Single most informative next step: a narrow-lane microbenchmark of Open's 12-lane chase loop with the two
twin-run counters, the dynamic ruler-bit test and the claim branch added (no copies), measuring c_t against
the 0.28 ns per walked step break-even; worth running only if a <= 13.5 ms (about 5% of route) gain is wanted.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets
IDS="1 61 120 194 101 35 40 240 367 305 321 399 268"
python3 ors.py $IDS > r12.jsonl 2> r12.err                  # ~1.5 min; block 1 alone ~4-7 s
python3 agg.py r12.jsonl > r12_agg.txt                      # fit / held / all tables
python3 oracle_bound.py $IDS > oracle_bound.out             # per-strand oracle optimum
python3 translation_ceiling.py $IDS > translation_ceiling.out   # any-shift translation classes
python3 check_decoder.py 1 240 268 > check_decoder.out      # end-to-end exactness, 15/15 exact
python3 all233_strands.py > all233_strands.txt              # whole-corpus twins/strands (census-tour)
python3 ceiling.py > ceiling.out                            # free-everything saving ceilings
python3 price.py > price.out                                # charged budget via price_body; price.json
```
Inputs: captures via tools/blocks.py (B.load(id)); map/census-tour/out/all233.jsonl; map/prices/price_body.py.
