# R2 lex-phrase-starts: global (non-tour, non-walk) identification of lex-parse phrase starts

State: FINAL (2026-12-24 ~17:30Z). Build-free (Python 3 + numpy on the captures; no builds, no git writes).
Scripts and raw outputs: `rounds/R2/lex-phrase-starts/` only. sa, lcp, T, isa used as ANALYSIS ORACLES only.

## Question
R1 visit-lower-bound left one copy window: a phrase-start-rank constructor that is neither a tour of a locally
chosen retained set nor a walk, at <= 9.6 ns per phrase-start rank pf (<= 13.8 direct), i.e. a constructor
budget of 57.67 ms pf / 82.87 ms direct (R1 C2, from the holes.py LZ77-oracle formula). Changed premise examined
here: characterise lex-parse phrase starts GLOBALLY in rank/run space (fixed points of a run-level map from
per-run quantities: widths, LF bases, irreducible-LCP order relations, Phi-stretch lengths) so they can be
computed without text positions, then derive ranks and copy schedule; or prove that every such
characterisation needs SA samples at Omega(v) run heads (the r-index toehold, #119), which closes the window.

Short answer. (1) The SET of lex phrase starts IS a p-free rank-space object: up to a short p-transient it is
the cycle of the lex map through the F-bucket-start rows (L4, L5). (2) Using it is not position-free: the copy
schedule contains SA samples at 4.43M run heads and 4.41M run tails (0.77 v each), and the only exact
rank-space formula for the phrase lengths (L3) consumes Phi-stretch lengths, i.e. head SA samples, at
15,140,823 of the 15,141,602 heads. Phi-stretch lengths plus the head order ARE the head SA samples (Lemma P).
So the window reduces to the toehold. (3) Priced: no non-tour, non-walk acquisition fits (>= 112.1 ms); the
best constructor found, a tour of all run boundaries (outside the window and outside R1's exclusion, which
covered only R ⊇ S_A), costs 63.40 ms at floors: excluded on pf, CONDITIONAL on direct.

## Mechanism (exact)
Conventions (tools/blocks.py): rows = sorted rotations; sa, isa; psi = LF^-1; lcp[x] = LCP(rot(x-1), rot(x)),
cyclic, lcp[0] = 0; PLCP[i] = lcp[isa[i]]; head = row 0 or L[x-1] != L[x]; tail = row x-1 of a head x; p = isa[0].
Lex parse (census-text): at i copy l = min(PLCP[i], n-i) bytes from Phi(i) = sa[isa[i]-1], literal if 0; next
phrase at i + max(1, l). Phi-stretch: maximal text interval [h, h+d) with isa[h] a head and no head row inside
(r stretches, sum d = n). Z = {rows with lcp 0} = row 0 and the F-bucket starts C[c].

Laws (all proved below and checked exhaustively; L1, L3 are KMP 2009 / census-text L2 restated):
- **L1** PLCP[i] >= PLCP[i-1] - 1, with equality whenever isa[i] is not a head (a head may also attain it).
- **L2 (reach)** E(i) = i + PLCP[i] is non-decreasing and constant on each stretch; so the row map
  rho(x) = psi^lcp[x](x) is constant on stretches, and the parse is the orbit of the stretch-level map
  Psi(h) = head of the stretch containing E(h) (with i -> i+1 at literals).
- **L3 (irreducible decomposition)** head k at position h, stretch length d(k), successor head k1 = isa[h+d]:
  lcp[k] = d(k) - 1 + [k1 is not the first L-occurrence of its byte] * (1 + lam(k1)),
  lam(j) = min lcp over (pc(j), j], pc(j) = previous L-row with byte L[j] (a run tail; (pc(j), j) is whole runs).
- **L4 (synchronisation)** every position with PLCP = 0 is a phrase start.
- **L5 (p-free attractor)** let A = the cyclic lex chain through the Z-positions (rows); A depends on L only.
  For every primary row p: S(p) = transient(p) ∪ {x in A : sa_p[x] >= i1(p)}, i1 = first Z-position from 0.
- **L6 (sources)** Phi(s) = Phi(h) + (s - h) inside the stretch of h; for a head start x the source row x-1 is a
  run tail, so its source position is a tail SA sample.
- **L7** runs, LF, lcp, stretches (as row sets), rho, A are identical for all p.
- **L8 (fixed point)** lcp is the least fixed point of the rank-space operator
  G(l)[x] = 0 if x in Z, else min(n, 1 + min_{y in (psi(x-1), psi(x)]} l[y]); Jacobi from 0 takes max lcp + 1 rounds.

Global characterisation (the changed premise, answered positively): **the lex phrase-start rows are
transient(p) plus the p-free invariant cycle A of the run-level map Psi through the F-bucket starts.** No SA
sample is needed to DEFINE A.

What evaluating it needs (the reduction):
- **Lemma P (Phi-stretch lengths = head samples).** (pi_H, d) — next head in text order and stretch lengths — and
  {sa[k] : k head} up to one rotation are inter-derivable (prefix sums of d along the pi_H cycle; conversely sort
  heads by sa). p fixes the rotation. So any run-level map built from Phi-stretch lengths presupposes the head
  SA samples.
- **Lemma Q (output content).** The copy schedule (s_k, l_k, sigma_k) a text-space copy decoder consumes gives, by
  prefix sums, SA at all v start rows: 4,428,642 of them are heads (76.96% of v); its sources for head starts are
  SA samples at 4,409,596 distinct run tails (L6; 29.1% of all tails); l_k at head starts are irreducible lcps.
- **Lemma C (length certification).** Lengths come from L3 (or from pair walks / the L8 fixed point, both >= n
  row-steps). Evaluating lam(k1) = m exactly needs an argmin value and a certificate lcp >= m for every other row
  of the range. Free certificates in run space: lcp[y] >= d(y) - 1 + [pc(k1) exists](1 + [no Z-row in the range])
  at heads (uses d: positional), lcp >= 1 off Z. Iterated to a fixed point from the needed heads (heads of
  stretches that hold a start), the obligations are: lower bounds at 15,140,823 heads (all but 779), own-lam
  refinement at 10,027,896 heads (0.662 r), interior lower bounds at 3,532,198 runs of width >= 2 (one range-min
  over the run's LF-image each). Dependencies strictly decrease lam (well-founded; depth <= 14, mean 2.25).
- **Route II (psi-powers).** rho needs psi^l: along the orbit the exponents tile the text (sum l_k = n moves),
  from stretch heads 243.5M = 1.161 n: a walk.

Best constructor found (route I; outside the window and not covered by R1's local-R exclusion): (1) tour of
R = H ∪ Tails ∪ {p} (all run boundaries; per-run local), recording each visited row's time in rank-indexed
arrays (gives pi_H, d and Phi at heads = the toehold samples); (2) L3 with certification (one range-min gather
per refinement and per interior obligation; 16-bit head lcps (max lcp 17,637): 130 KB for the mean block, up to
360 KB at r = 179,972, so the L2 price is an allowance); (3) the lex orbit
as a sequential merge over the text-ordered heads (E monotone, L2); (4) non-head starts and all sources by
arithmetic: s = h + j, l = lcp[h] - j, sigma = Phi(h) + j (L1, L6) - no moves, no ranks needed by a text-space
decoder. Its cost is in Charged budget.

## Exactness
Proofs. L1 (Kasai/KMP): if PLCP[i-1] = l >= 1, rot(Phi(i-1)) < rot(i-1) share l bytes, so rot(Phi(i-1)+1) <
rot(i) share l-1 and the rank predecessor of rot(i) lies between them: PLCP[i] >= l-1. For non-head
x = isa[i], LF(x-1) = LF(x) - 1 and rot(LF(x)-1) = L[x] rot(x-1), so PLCP[i-1] = 1 + PLCP[i] (cap n). L2:
E(i) - E(i-1) = 1 + PLCP[i] - PLCP[i-1] >= 0, = 0 off heads. L3: the last row of the stretch is y = LF(k1);
if k1 is the first c = L[k1] in L, LF(k1) = C[c] and lcp[y] = 0; else LF(k1) - 1 = LF(pc(k1)) and
lcp[y] = 1 + lcp(rot pc(k1), rot k1) = 1 + lam(k1); then add d - 1 by L1. pc(k1) + 1 is a head because k1 is.
L4: if PLCP[j] = 0 lay strictly inside a phrase [s, s+l), then by L1 PLCP[j] >= PLCP[s] - (j - s) >= l - (j - s)
> 0 (same with the cap n - s). L5: by the L4 argument the cyclic chain cannot jump a Z-position, so the chain
from any Z-position visits all of them and closes; the linear parse from 0 lands on i1 (L4) and from there
coincides with the chain up to the cap at n, which only truncates the last phrase. L7 makes A p-free. L6: inside
a stretch the rank-predecessor relation shifts with i (L1 equality case). L8: G is monotone; by induction on
the value, the least fixed point equals lcp (pair (x-1, x) under psi until the first F-bucket split), and the
k-th Jacobi iterate is min(lcp, k), so max lcp + 1 rounds. Lemma P, Q: direct from definitions and L6. Lemma C:
the obligations are measured (`certify.py`), the strict decrease is lcp[am] >= lam_end(g) + 1 + (d(g)-1-off).

Exhaustive reference (`exhaustive.py`, pure Python): every T over alphabets {2: n <= 14, 3: n <= 9, 4: n <= 7},
every rotation as primary row: 9,335 primitive classes, 83,564 (T, p) pairs, 126 periodic classes. L1-L8, a BMS
decode of the lex parse reproducing T_p, and the periodic wrapper all pass; non-vacuity: 52,372 L3 heads
(25,998 with lam), 30,485 nontrivial L5 cases all detected by the negative control, 277,597 L6 sources
(224,167 head starts), 9,335 L8 cases. Captured blocks (`census.py`, all 233): L3 exact on 15,141,602 heads;
L4 (20,533 Z-rows all starts), L5 tail agreement, L6 and "head-start source is a tail" hold on 233/233.
Counterexample recorded: lam is NOT a run-level RMQ over head lcps: on 485,483 heads (3.21%) the range minimum
is attained only at a non-head row, so an exact L3 needs interior lower bounds (Lemma C).

Periodic blocks: R1 contract (reduce L by g = gcd of maximal run widths, p'' = p div g, run on the primitive
root, replicate W^g); exhaustive.py checks g = n/q and that the lex BMS on periodic T decodes T (126 classes).
Primary row: enters only through the transient (orbit from position 0 until i1; 52,461 phrases = 0.91% of v,
0-10.8% per block, median 0.59%) and as the tour's time origin (p in R); the transient differs from A's own
segment in 158 rows over 61 blocks. RLE1 seams and CRC: the parse is over the pre-RLE1 text; RLE1 and CRC run
downstream over the decoded output unchanged (cuts split 310 of 308,093 RLE1 patterns on 12 blocks,
census-text). Malformed input: the boundary tour, like Open, checks the return to p after n (or n/g) rows.
Not covered: the decode ORDER of the bidirectional BMS (35-46% of bytes point forward, literature 2.5) is not
built or priced here (charged 0, in the route's favour).

## Counts
Blocks: whole corpus, 233 (117 fit / 116 held), every script vectorised (census 108.6 s, routeI 96.1 s,
certify 27.3 s summed over blocks; 4 chunks of 58-59 blocks, nice 10; whole-233 because the verdict margin is a
few ms and v must match census-text exactly);
12-block runs (map list 47 120 194 85 5 41 / 359 367 305 321 399 387) for development. Raw outputs below.

| quantity (233 blocks, x1) | value | fit / held |
|---|---:|---|
| n / r / v | 209,697,662 / 15,141,602 / 5,754,608 (= census-text) | v/r 0.3776 / 0.3825 |
| starts that are run heads | 4,428,642 = 76.96% of v (per block 63.6-88.7%) | 77.23% / 76.68% |
| non-head starts; sum of stretch offsets | 1,325,966; 33,835,470 = 0.161 n | |
| distinct start stretches; stretch d = 1 | 5,754,226 (0.99993 v); 68.15% | |
| copies; head-start copies = distinct tail samples | 5,734,075; 4,409,596 (0.2912 r) | 0.2904 / 0.2921 r |
| sources that are starts / are heads | 34.65% / 61.82%; mean source offset in its stretch 79.6 B | |
| sum lcp at start-stretch heads (route II exponents) | 243,513,189 = 1.161 n | 1.164 / 1.159 n |
| lam attained at a head row | 96.79% (485,483 interior-only) | 96.75 / 96.83% |
| L3 range size | 65.2 n rows; 73.1 whole runs per range | |
| certification: demanded heads / refinements / interior runs | 15,140,823 / 10,027,896 (0.662 r) / 3,532,198 | 0.6665 / 0.6580 r |
| tour R = H (+p): V, k, bands P_rl_unl | 15,141,611; 4,289,911; 4,696,348 | |
| tour R = H ∪ Tails (+p): V, k, bands | 19,431,471; 2,688,435; 2,622,542 | |
| B2 floors: S, S', S∪S', H, H∪S', H∪Tails, H∪Tails∪S | 20.87, 20.82, 22.45, 32.16, 35.35, 33.86, 36.49 ms | |
| min psi/LF moves to non-head starts from boundary positions | 10,596,687 (not needed by a text-space decoder) | |

Commands and raw outputs (`rounds/R2/lex-phrase-starts/`): `exhaustive.py` -> `exhaustive.out`; `census.py` ->
`census12.jsonl`, `all233.{0..3}.jsonl`, aggregated by `aggregate.py` -> `aggregate233.out`; `routeI.py` (R1
`tourstats.stats` for the tours; L3 dependency depth) -> `routeI12.jsonl`, `routeI233.{0..3}.jsonl`,
`aggregate_routeI.py` -> `aggregate_routeI.out`; `certify.py` -> `certify233.jsonl`, `aggregate_certify.py` ->
`aggregate_certify.out`; `price.py` -> `price.out`.

## Charged budget
Prices: i9-floors.json headroom floors as R1 (chase 0.9326 + wiring 0.2151 ns/visit, seal 5.9209 ns/band, strip
7.7853, elimination kernel floor 4.91 ns/step i9f:162); rand_hop_mlp_open_l2 1.33 ns (10T, i9p:4961);
rand_hop_mlp_open_l3 4.45 (i9p:4968); seq_read_l1l2_byte 0.006 ns/B (i9p:4874); word_copy_chunk32_byte 0.017 ns/B
(i9p:4989); stage prices pf chase 1.433 (i9f:56-58), wire 8.99 ms/m, seal 9.673 ms/827,858; direct as R1 PAIRS.
Budget: 57.67 pf / 82.87 direct (R1 C2). Rescaled to v = 5.75M phrases with the holes oracle slope (2.45 / 2.62
ns per phrase between z = 4.93M and 6.00M): 58.27 / 83.51, before the uncharged bidirectional schedule.

Route I (x1 ms, floors):

| operation | count | price | ms |
|---|---:|---|---:|
| boundary tour, navigation | V 19,431,471; bands 2,622,542 | (0.9326+0.2151) /visit + 5.9209 /band (R1 nav formula) | 37.83 |
| time bookkeeping (rank-indexed d, Phi) | 19,431,471 stores | wiring floor 0.2151 | 4.18 |
| L3 refinements (own lam) | 10,027,896 | 1 L2 gather, 1.33 | 13.34 |
| L3 interior lower bounds | 3,532,198 | 1.33 | 4.70 |
| lex orbit merge (text order) | r x 8 B | 0.006 /B | 0.73 |
| schedule write | v x 12 B | 0.017 /B | 1.17 |
| run-level prep (pc links, flags, Z prefix counts) | 2 r x 8 B | 0.006 /B | 1.45 |
| **total** | | **11.02 ns/phrase** | **63.40** |

Results: pf **excluded** by 5.73 (5.13 against the v-rescaled 58.27); in the lower-bound form (tour replaced
by R1's B2 gap-filling bound for any R ⊇ H ∪ S', 35.35, bookkeeping over |H ∪ S'|) 60.47, still excluded by 2.80.
Direct: **fits at floors** by 19.47; excluded at direct stage prices (tour alone 124.15; B2(H ∪ Tails) at direct
prices 83.10 > 82.87) and under the Open arena law (+20.93 strips -> 84.33, by 1.46 / 0.82 rescaled). Tour at pf
stage prices alone 65.06. Lam at the L3 gather price instead: +42.31. Tour of H alone is dearer (45.18 + 3.26).
Per boundary sample: the tour costs 2.162 ns; pf room is 1.867 ns (H ∪ Tails) / 2.093 (H ∪ S'); direct 3.164.

Inside the window (no tour, no walk), the same positions (Lemmas P, C) must come from:

| acquisition | charged | result |
|---|---:|---|
| IET induction, proved floor order 1.2203 r steps (stops-ledger A) x 4.91 ns, + route I rest 21.39 | 112.11 (right end 1.812 r: 134.71 + rest) | > 82.87, > 57.67: IMPOSSIBLE (under A-IND) |
| Kempa SODA'19 Thm 5.1 sampling, 22.8 n ops (literature 2.4) | >= 4,781 | IMPOSSIBLE |
| walk / route II psi-powers: n moves x chase floor | 195.56 (plain-walk price 73.39 + 451 n-row table) | IMPOSSIBLE (and a walk) |
| pair walks for the needed lengths: 243.5M moves | 227.1 | IMPOSSIBLE |
| L8 fixed point: >= n row values x 1.33 (Jacobi: max lcp + 1 = 17,638 rounds) | 278.9 | IMPOSSIBLE |

Conditional allowances (all in the routes' favour): floors, not stage prices; R1 tour model (seal per band, no
arena law) for the tour; every lam query an L2-resident gather; the bidirectional BMS decode order uncharged;
interior recursion beyond one range-min per run uncharged; budget not reduced for the lex parse's forward
sources. **A-IND** (assumption, not proved): obtaining (pi_H, d) by induction costs at least the full
r-run induction at the floor order (break-even for the window: <= 0.488 r steps = 36.28 ms).

## Verdict
**IMPOSSIBILITY (scoped).** Model RS: a constructor receives the runs, p, n; rank-space data (Z, heads, tails,
pc links, first-occurrence flags) are free; positional information (any sa value, sa difference or text order of
two rows) enters only through walks, tours of a retained set (R1 tour model), IET induction (A-IND), Kempa-type
sampling, or pair walks; lengths enter only through L3, pair walks or the L8 fixed point; each value-dependent
access at an unrelated rank costs >= 1 L2 gather. In RS: (i) lex starts have an exact p-free global
characterisation (L5) - the premise holds for the SET; (ii) the copy schedule itself carries SA samples at 0.77 v
heads and 0.77 v tails (Lemma Q) and its lengths consume head SA samples at all but 779 of the r heads (Lemmas
C, P): the window reduces to the r-index toehold (#119, DE:134), now with an explicit price; (iii) no non-tour,
non-walk acquisition fits (>= 112.1 ms > 82.87); (iv) the best tour-class constructor (route I, all run
boundaries + L3 + orbit merge) costs 63.40 ms at floors: excluded on pf (by 5.1-5.7 ms; 60.47 lower-bound
form), CONDITIONAL on direct (fits at floors by 19.5 ms, excluded at direct stage prices and under the arena
law). Correction to R1: its exclusion of local-R tours covered only R ⊇ S_A; route I is the local-R tour it missed,
and it does not fit pf. Plausible pf saving: 0.

Reopen conditions: a non-tour, non-walk source of run-boundary SA samples at <= 1.87 ns per sample over
H ∪ Tails all-in (pf), or A-IND failing.

Single most informative next step: test A-IND build-free - run right-end/Zorich induction on the r-run exchange
of 2-4 captured blocks while tracking head orbits, and record the step count at which (pi_H, d) is determined;
above 0.488 r steps the window closes unconditionally in RS, below it that partial induction is the one surviving
constructor to price. (For direct only: route I needs its boundary tour at <= 1.46x its 42.01 ms floor; stage
prices give 2.95x.)

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/lex-phrase-starts
python3 exhaustive.py > exhaustive.out                      # pure Python reference
python3 census.py 47 120 194 85 5 41 359 367 305 321 399 387 > census12.jsonl
python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; ids=B.ids(); [open(f'ids{c}.txt','w').write(' '.join(map(str,ids[c::4]))) for c in range(4)]"
for c in 0 1 2 3; do python3 census.py $(cat ids$c.txt) > all233.$c.jsonl; done; python3 aggregate.py > aggregate233.out
for c in 0 1 2 3; do python3 routeI.py $(cat ids$c.txt) > routeI233.$c.jsonl; done; python3 aggregate_routeI.py > aggregate_routeI.out
python3 certify.py $(cat ids0.txt) $(cat ids1.txt) $(cat ids2.txt) $(cat ids3.txt) > certify233.jsonl; python3 aggregate_certify.py > aggregate_certify.out
python3 price.py > price.out
```
(`aggregate_routeI.out` predates `price.py`: its route-I line still charges non-head moves and the argmin-only
closure; `price.out` is the final pricing.)
