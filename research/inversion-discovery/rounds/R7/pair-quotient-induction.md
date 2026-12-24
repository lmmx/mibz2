# R7 pair-quotient-induction: induction on the pair quotient (Allsup pairing) does not cut elimination steps

Status: FINAL (2026-12-24, R7 inventor "pair-quotient-induction"). Build-free: Python 3 + numpy on the captures,
plus one core-Lean file. Scripts and raw outputs are in `rounds/R7/pair-quotient-induction/`. sa, lcp, T and isa
are not used at all; only L, p and the cost-map counts.

**Verdict: STOP.** It includes two scoped IMPOSSIBILITY sub-results. An exact pair quotient gives Open's trace
step for step. This is Lean-checked for uniform pairing (`pair_quotient_trace`). In general it holds because
elimination only compares nested intervals that share a right end; it is checked under random cycle-invariant
re-weightings on 12/12 blocks. Any exact interval form that keeps the exceptions
refines Open's arena, so it takes at least Open's steps (theorem T2, proved below). On 12/12 blocks the natural
forms take **2.04-2.27x Open's steps**, which is about 6.0M x1 against 2.67M. The junction floor d_SS does not
move. At every price tier the saving is negative: -15.0 to -36.7 ms from the steps alone, and -48 to -80 ms
all-in. Even the most generous reading, an involution that pairs duplicate creators at zero overhead, is capped
at 2.2-5.5 ms, which is below the 8.05 ms bar.

## Question

The stops ledger's item 11 and RS:4779 left one question open: could Allsup's pair quotient shrink the
induction rather than the walk? T118 tested only five micro-controls of `induced_with`, and the best saved at
most 1.55%. The R4 construction-lower-bound check puts the composition floor for Open's sealed bands at d_SS,
about 0.87-0.94M strip-strip compositions x1, against Open's 2,668,970 steps. That leaves a zero-overhead count
lever of about 9.2-9.6 ms at i9 floors.

**Changed premise.** Run the right-end induction, or another one, on the quotient of Open's arena by the
pairing involution. Pair interiors are shared and interrupted pairs are exceptions. The hope is that each step
then composes a pair of pieces at once, so the step count approaches d_SS.

**STOP rule (task).** Stop if steps + exceptions + lift exceed Open's 2.67M-step work at equal unit cost, or if
the saving is below 8.05 ms.

**Overlaps, named.**
- **T118** (`allsup_symmetry/induction/README.md`, section "What a quotient could change"). Scaling every width
  by an exact common divisor preserves the execution. T118 stated this in prose and did not treat Allsup's
  inexact pairing. T1 below formalises it, and T2 and the counts cover the inexact case.
- **Allsup's own paired elimination** (`Partial::eliminate`, `pair_transport/followup/README.md` s2 and s6). It
  is right-end elimination in pair coordinates. It induces onto a different and smaller residual, the sides of
  interrupted pairs, and takes **258,634-263,450 steps against Open's 79,349** on the six admitted columns
  (`reproduction/results.txt` s3), which is 3.3x. It therefore does not test Open's retained set.
- **R4 construction-lower-bound** and its check give the floor; T3 shows the floor is invariant under pairing.
- **R5 two-coordinate-induction** induces on a different object, (G, Q). It shares no mechanism with this round.
- **R1 compressed-permutation-ops T1** (no rigid run-level quotient of a single cycle) and RS:4776 (the
  centraliser of an n-cycle) are the sibling impossibilities for psi/LF. They do not transfer to Open's arena,
  whose permutation has 9-191 cycles per block (T4); T4 replaces them with a per-block certificate.
- **R6 rounds** have no overlap.

## Mechanism or bound (exact)

**Objects.**
- **Arena A.** Open's open-complement arena (map/open-structure s1.3) is an interval exchange g on [0, M), with
  M = m + n.
  - Its top partition holds the domains (I-gaps, D-gaps, strips) and its bottom partition holds the images.
  - Node u has width w_u, top start a_u, bottom start b_u and translation t_u = b_u - a_u.
  - Right-end elimination removes rows until the total width is m (map/open-structure s1.4).
- **Pairing T.** An involution on [0, M) whose 2-orbits are adjacent pairs {j, j+1}.
  - Allsup's T (proofs.md; followup README s1) puts its pairs inside pieces, with one phase bit per piece.
  - A T-pair p is **intact** if g(p) is a T-pair and **interrupted** otherwise. A T-fixed row is a **singleton**.
  - The phases come from Allsup's heuristic transplanted to the arena. Each overlay cell c = bot(u) ∩ top(v) of
    width >= 2 imposes phi_u xor phi_v = (b_u xor a_v) & 1. Parity union-find runs in decreasing cell width,
    with ties in position order. The rule `T0` is the global pairing (2k, 2k+1).
- **The pair quotient A/T.** It exists as an interval exchange only if gT = Tg, called T-compatible. It is then
  the same two orders of the same labels. Each width becomes its orbit count, which is half the width when T has
  no fixed rows.

**Quotient inductions, in their only exact forms.**
- **Q0 (T-compatible).** Right-end elimination, or any comparison-based order, on A/T. The lift turns orbit
  counts back into rows, doubling them for uniform pairing.
- **Q1 ("pair interiors shared, interrupted pairs as exceptions").** No half-scale coordinate can hold both
  pairs and singletons, so the exact form is the interval arena A_T.
  - Every node is split, consistently in both orders, into maximal runs of intact pairs and exception runs. A
    run of intact pairs is a pair interior: one node shared by both lanes of every pair in it.
  - A_T is then eliminated.
  - Lift: A_T's final nodes refine Open's final IET, with the same translation and word on every I-row. Cut at
    buckets, they form a band partition the wiring accepts. Alternatively, merging them back gives Open's bands,
    at one merge per extra band.
- **Q1' (only singletons as exceptions).** Nodes are split only at T-fixed rows.
- **Partial Q1 (counted).** Any subset of nodes is split and the rest keep the pairing ignored.
- **Q2 (inexact control).** Widths ceil(w/2), the naive quotient that drops the exceptions.

**T0 (T acts trivially on pieces).** Allsup's pairs lie inside translation strips, so T fixes every piece
setwise. No step of a quotient induction composes "a pair of pieces at once" because of T. Composing two pieces
per event is batching (Zorich batches, T118's strict same-winner rotations). Batching does not change the number
of binary compositions: T118's strict rotations saved 0.59% Ir, and DE:192's Zorich batching ran 1.27x slower.

**T1 (exact quotient = identical trace; Lean, `PairQuotient.lean`).** The step is the verbatim
`WordIETMirror.WordIET.step`. For k > 0:
- `step_scale`: (st.scale k).step = st.step.scale k;
- `elimLoop_scale`: elimLoop (k*t) f (st.scale k) = (elimLoop t f st).scale k;
- `trace_scale`: the case sequence is the same;
- `pair_quotient_trace` and `pair_quotient_words`: an exactly paired arena (st = q.scale 2) has its quotient's
  trace, final orders and words.

So Q0 saves exactly 0 steps. The argument extends verbatim to any order whose decisions depend only on node
orders, labels and homogeneous width comparisons. Core Lean 4.37.1; the axioms are propext, Classical.choice and
Quot.sound; there is no sorry.

**T1, general form (paper proof plus a 12-block check).** Let T be any involution that commutes with the arena
permutation g and whose orbits lie inside nodes. It may mix pairs and fixed rows, and need not be uniform. Its
orbit count is a positive weighting of rows that is constant on g-cycles: weight 1/2 per paired row, 1 per fixed
row. For any such weighting:
1. Every node has equal top and bottom weight, so the weighted arena is an interval exchange.
2. Each decision of right-end elimination compares the top-last [R-aw, R) with the bottom-last [R-bw, R). These
   are nested intervals with a common right end, whose lengths differ by a nonempty union of rows, so every
   positive measure orders them the same way.
3. Each update is additive: width(y) -= aw.
4. A created boundary g_R^-1(R') lies at the same row, and the preimage keeps its weight because the weight is
   g-invariant.

By induction on steps, the trace, the final node sequence and the words are those of Open; only the final widths
are re-measured. Exact quotients of every kind therefore save 0 steps. That includes the "fully intact"
sub-quotient (T restricted to g-cycles all of whose pairs are intact) and the periodic double.

The numerical check is `weight_check.py` on all 12 blocks. With weights in {1, 2} drawn per arena cycle, it gives
the identical trace, identical final nodes, and final widths equal to the weight sums of Open's final nodes.
Q2's non-invariant halving is the control and diverges.

**T2 (refinement monotonicity: marked points only add right-end steps).** Let C and F represent the same map on
[0, M), and suppose every top and bottom boundary of C is also one of F ("F refines C"). Then right-end
elimination of F visits every right-end position that C visits, still refines C there, and so steps(F) >=
steps(C).

*Proof.*
1. **What a step does.** A step moves the right end from M to M' = max(alpha, beta), where alpha and beta are
   the left ends of the top-last and bottom-last nodes. Since widths are >= 1, every step moves it strictly, so
   the step count equals the number of positions visited.
   - botWins (alpha > beta) creates exactly one boundary, the top boundary z0 = g_M^-1(M'), inside the domain of
     the bottom-last node y. Domains are disjoint, so z0 <= M' - (M - M') < M'.
   - topWins creates exactly the bottom boundary g_M(M') < M'.
   - equal and selfClose create none.
   - No boundary below M' is ever removed (Open's four cases, map/open-structure s1.4).
2. **F reaches M'.** At a common position M, C's next position M' is a boundary of C, hence of F, and it
   persists in F. F's next position is always the largest boundary below its current one, so F cannot jump past
   M' and visits it.
3. **F still refines C at M'.**
   - Boundaries of C below M' persist in F.
   - If C created z0 = g^-1(M'), F's last step before M' (from M'' > M') was botWins or equal. M' is a top
     boundary of F, and F's top-last left end is >= M'.
   - If it was botWins, F creates g_{M''}^-1(M'), which equals z0: z0 < M' and g(z0) = M' < M'', so the first
     return to [0, M'') maps z0 to M' directly.
   - If it was equal, the F node whose image starts at M' has domain left end z0, which is already a top
     boundary below M'.
   - topWins is symmetric.
   - Both states represent the first return to [0, M') (Elimination.step_represents).
4. **Conclusion.** Both reach the target m, so steps(F) >= steps(C), with equality only if F's extra boundaries
   never become new positions. QED.

Every exact interval realisation built from a pairing refines A. Its nodes are A's nodes cut at pair-run and
exception boundaries; T fixes pieces setwise (T0), so nothing is merged. That holds for any T, any phases and any
subset of exceptions represented. By T1's general form, measuring in orbits rather than rows changes nothing. Under right-end elimination such a realisation therefore never
takes fewer steps than Open. Numerically, positions_superset holds for:
- 24 full refinements: 12 blocks, Q1 and Q1';
- 16 partial refinements;
- 600 random single-node splits.

None of these 640 refinements takes fewer steps than Open (600/600 single splits: 586 more, 14 equal, 0 fewer).

**T3 (the floor is invariant).** Pairing changes neither the atoms nor the band words. d_2, d_SS and the junction
lemma (R4 `program_bound`) are therefore the same for every quotient form. On 12/12 blocks, A_T creates exactly
Open's distinct junctions: d_SS strip-strip plus the same gap junctions. All of its extra steps are duplicate
creations. On the fresh 8, Open's duplicates are 29,232 and A_T's are 149,974.

**T4 (exceptions are necessary in Allsup's family; per-block certificate).**

*What does not transfer.* An earlier draft of this note claimed that the arena permutation is one (m+n)-cycle,
and it is not. map/open-structure s1.3 gives sigma(r) = m + LF(I^-1 r) and sigma(m+j) = D(j) for retained j. This
re-indexing through [0, m) splits sigma into **9-191 cycles per block** (`t4cert-*.jsonl`). The centraliser
argument therefore applies to LF (RS:4776; R1 compressed-permutation-ops T1) but not to the arena.

*What holds instead, a certificate for the family the task names* (one phase bit per node, pairs inside nodes):
- Each cell of width >= 2 imposes a parity constraint between two nodes. Process them in decreasing width with
  parity union-find.
- A violated constraint of width w closes an odd cycle of constraints, all of width >= w. No phase assignment
  satisfies every constraint on that cycle.
- A violated cell of width >= 3 always interrupts a pair: any 3 consecutive rows of a node contain one whole pair
  of it, and under mismatched parity that pair's image straddles the target node's pairs.
- So any violated constraint of width >= 3 proves that every phase assignment interrupts some pair.
- **12/12 blocks have such certificates: 429-2,158 violated constraints of width >= 3 per block**, of widths up
  to 1,851-4,803 (`t4cert-fresh8.jsonl`, `t4cert-edge4.jsonl`).

The parity data agree:
- 49.95% of initial nodes have an odd translation, which T0 cannot carry (48.4% of its pairs are interrupted);
- even the best phases leave 6.86% of pairs interrupted (fresh 8).

So no exact Allsup-family quotient exists on any tested block. By T1 (general form), the existence question does
not affect the verdict: any exact quotient that does exist saves 0.
- **The only natural exact case** is a periodic double T = u^2. There L(u^2) doubles every row of L(u), so the
  arena at LIMIT 16 is 2x the root arena at LIMIT 8, up to the primary row's split.
- T1 then says the quotient saves nothing even there. The R1 Q1 gcd contract already reduces such blocks to
  their root.

**T5 (generous reading: pairing pieces).** Suppose the "pair of pieces" is an involution on duplicate creators:
two nodes that create the same junction share one composition, at zero overhead. Then at most floor(k/2)
compositions are saved for a junction created k times.
- Pooled, that is **0.5915 of Open's duplicates** on the fresh 8, and 0.5787 on the edge 4.
- Only 14% of duplicates come from junctions created exactly twice. Multiplicity reaches 366 (block 128).
- Gap junctions (33.2% of Open's steps) are distinct junctions, not duplicates, and no pairing removes them.

## Exactness

- **Lean.** T1's uniform form is in `PairQuotient.lean` and checks silently (`lean-check.txt`). The general form
  of T1 and T2 are the paper proofs above. Their invariants are checked numerically: the re-weighted trace and
  positions_superset.
- **Replay identities, 12/12 blocks** (`fresh8.jsonl`, `edge4.jsonl`):
  - Open's replay equals block-costs.tsv on steps, bot_wins, top_wins, equal, final_nodes and bands
    (costmap_ok);
  - the replay's d_SS and d_2 equal the R4 check's independent row-space counter `dss.py` (blocks 7, 13, 287:
    4,243/8,548, 4,547/8,934, 3,352/7,255; `dss-crosscheck.txt`);
  - the x2-scaled arena has an identical trace and doubled final widths (T1 numerically);
  - random positive weights constant on arena cycles give the identical trace, the identical final nodes, and
    final widths equal to the weight sums (T1 general form; `weight-*.jsonl`);
  - the arena map built from L and p is a permutation of [0, M), with 9-191 cycles (`t4cert-*.jsonl`);
  - the final IETs of Q1 and Q1' equal Open's on every I-row. Both translation and a 61-bit polynomial hash of
    the atom word match (`refined_map_equal_open`, `map_equal_open`);
  - final words run from a D-gap atom to an I-gap atom, the same shape as Open's;
  - Q2 diverges from Open's trace at steps 1-38 on 12/12 blocks, so dropping the exceptions is not exact.
- **Primary row.** p is a singleton R-block, and a thick run containing p is split as in Open. Edge blocks 54 and
  216 (p inside a thick run) pass every identity.
- **Periodic blocks.** None of the 233 is periodic. The R1 Q1 contract reduces T = u^k to its root first. The
  u^2 case is discussed under T4: it is exact and saves 0.
- **Multi-cycle crafted L.** Elimination is defined for any column. selfClose pops whole cycles
  (Elimination.selfClose_orbit), and step_represents holds for any WordIET.
  - Q0 (T1) and Q1/Q1' (refinement preserves Represents; T2) represent the same first-return map and the same
    words as Open.
  - The chase's `trace_cycle` check, the fallback to the generic walk from p, and the CRC comparison therefore
    give the same bytes or the same routing as today.
  - One behavioural difference: A_T has 2.27x Open's nodes. Open's workspace (sized on strips s,
    `max(m, 4s + (stride+4)(3s+3))`, T118) and its 512 KiB tape can overflow on more blocks, which returns `None`
    and takes the fallback. The output is still exact but charged as fallback, so the workspace would have to be
    sized on node count.
- **RLE1, CRC and malformed input.** These are unchanged downstream: the same bands, tour and bytes, so seams are
  unaffected. bad origPtr, CRC mismatch and RLE1 overrun are detected exactly where they are today.

## Counts

Blocks: fresh 8 chosen for this round (fit 13, 63, 128, 186; held-out 231, 287, 341, 393) and edge 4 from R4
(270 highest ratio, 153 lowest, 54 and 216 with p inside a thick run). Commands are under Replay; raw outputs are
in `rounds/R7/pair-quotient-induction/`.

| block | split | m | init nodes | Open steps | d_SS | gap new | SS dup | gap dup | steps/d_SS | x2 trace | T0 interrupted | Allsup-phase interrupted | singletons | violated cells | refined nodes | refined steps | ratio | sgl-only steps | ratio | refined bands / Open | exact | positions superset |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|
| 13 | fit | 105,524 | 8,796 | 13,083 | 4,547 | 4,387 | 3,679 | 470 | 2.877 | same | 0.459 | 0.0657 | 9,310 | 2,066/12,761 | 20,553 | 29,299 | 2.239 | 26,686 | 2.040 | 9,028 / 3,915 | yes | yes |
| 63 | fit | 90,620 | 9,093 | 13,109 | 5,440 | 3,789 | 3,616 | 264 | 2.410 | same | 0.516 | 0.0658 | 9,194 | 1,902/12,413 | 20,138 | 29,597 | 2.258 | 27,020 | 2.061 | 7,787 / 3,340 | yes | yes |
| 128 | fit | 94,192 | 8,552 | 12,325 | 4,344 | 4,123 | 3,474 | 384 | 2.837 | same | 0.494 | 0.0734 | 8,830 | 1,904/12,192 | 19,586 | 27,589 | 2.238 | 24,872 | 2.018 | 8,624 / 3,698 | yes | yes |
| 186 | fit | 99,508 | 7,431 | 10,583 | 3,675 | 3,682 | 2,850 | 376 | 2.880 | same | 0.523 | 0.0683 | 7,536 | 1,720/10,582 | 16,763 | 23,532 | 2.224 | 21,430 | 2.025 | 7,653 / 3,301 | yes | yes |
| 231 | held-out | 85,771 | 8,403 | 11,740 | 4,589 | 3,757 | 3,067 | 327 | 2.558 | same | 0.448 | 0.0657 | 8,357 | 1,827/11,896 | 18,764 | 26,448 | 2.253 | 23,711 | 2.020 | 7,974 / 3,372 | yes | yes |
| 287 | held-out | 108,722 | 7,199 | 10,450 | 3,352 | 3,903 | 2,772 | 423 | 3.118 | same | 0.453 | 0.0650 | 7,420 | 1,890/10,881 | 16,926 | 23,761 | 2.274 | 21,743 | 2.081 | 8,253 / 3,492 | yes | yes |
| 341 | held-out | 93,491 | 8,480 | 12,030 | 4,479 | 4,026 | 3,172 | 353 | 2.686 | same | 0.453 | 0.0674 | 8,377 | 2,040/12,224 | 19,085 | 27,018 | 2.246 | 24,604 | 2.045 | 8,455 / 3,604 | yes | yes |
| 393 | held-out | 118,087 | 9,180 | 13,362 | 4,884 | 4,473 | 3,504 | 501 | 2.736 | same | 0.523 | 0.0770 | 8,969 | 2,271/13,644 | 20,735 | 30,180 | 2.259 | 27,521 | 2.060 | 9,479 / 4,011 | yes | yes |
| 270 | held-out (edge) | 199,189 | 1,426 | 3,557 | 753 | 950 | 1,613 | 241 | 4.724 | same | 0.503 | 0.0879 | 1,383 | 458/2,186 | 3,321 | 7,272 | 2.044 | 6,684 | 1.879 | 2,100 / 1,072 | yes | yes |
| 153 | fit (edge) | 143,719 | 3,893 | 5,459 | 1,555 | 2,545 | 1,077 | 282 | 3.511 | same | 0.521 | 0.0691 | 3,801 | 1,156/6,129 | 9,153 | 11,894 | 2.179 | 11,129 | 2.039 | 5,267 / 2,226 | yes | yes |
| 54 | fit (edge) | 136,479 | 9,938 | 16,005 | 5,596 | 4,951 | 4,845 | 613 | 2.860 | same | 0.611 | 0.0827 | 10,213 | 2,448/14,100 | 22,392 | 34,328 | 2.145 | 31,615 | 1.975 | 9,494 / 4,338 | yes | yes |
| 216 | fit (edge) | 92,290 | 6,916 | 9,774 | 3,875 | 3,075 | 2,512 | 312 | 2.522 | same | 0.515 | 0.0690 | 6,682 | 1,496/9,794 | 15,207 | 21,613 | 2.211 | 19,868 | 2.033 | 6,446 / 2,733 | yes | yes |

### Fresh-8 totals (`fresh8-agg.txt`)

**Open's steps, split by what they create.** 96,682 = d_SS 35,310 (36.5%) + gap-new 32,140 (33.2%) + SS-dup
26,134 + gap-dup 3,098. The duplicates total 29,232 (30.2%).
- steps/d_SS = 2.738 and steps/d_2 = 1.433. Scaled to x1, this sample's d_SS is about 0.975M, against the R4
  check's 0.87-0.94M from its own sample. No conclusion here depends on which figure is used.
- 4,098 duplicates come from junctions created twice. 3,446 junctions are created three or more times, and they
  account for 25,134 duplicates. The pairable count, sum of floor(k/2) c_k, is 17,292, or 0.5915 of the
  duplicates.

**Parity and phases.**
- 49.95% of nodes have an odd translation and 48.7% an odd width.
- T0 interrupts 1,917,807 of 3,964,228 pairs (48.4%).
- Allsup phases interrupt 271,736 of 3,963,906 (6.86%), leave 67,993 singletons, and violate 15,620 of 96,593
  constraints (1.44 constraints per Open node).

**Q1 (A_T).**
- 152,550 nodes (2.272x): 68,526 pair runs and 84,024 exception runs.
- 217,424 steps (**2.249x**), with distinct junctions identical to Open's.
- 67,253 bands (2.341x).
- Steps per node: 1.425 for A_T against 1.440 for Open, so steps track pieces.

**Q1'.** 129,756 nodes (1.933x), 197,587 steps (**2.044x**), 55,896 bands (1.945x).

**Steps + exceptions + lift for Q1** = 217,424 + 84,024 exception runs + 38,520 band merges = 339,968 =
**3.52x** Open's 96,682 at equal unit cost.

**Q2 (inexact).** 212,634 steps, wrong trace.

**Edge 4.** Q1 2.159x, Q1' 1.992x; pairable 0.5787.

### T4 certificate and T1 general-form check (`t4cert-*.jsonl`, `weight-*.jsonl`)

| block | M = m+n | arena cycles | longest cycle | cell constraints | violated | violated, width >= 3 (certificates) | max violated width | weighted trace = Open |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| 13 | 1,005,524 | 164 | 458,345 | 12,761 | 2,066 | 1,869 | 3,133 | yes |
| 63 | 990,620 | 9 | 983,570 | 12,413 | 1,902 | 1,697 | 2,809 | yes |
| 128 | 994,192 | 37 | 863,488 | 12,192 | 1,904 | 1,728 | 3,296 | yes |
| 186 | 999,508 | 95 | 352,531 | 10,582 | 1,720 | 1,536 | 3,008 | yes |
| 231 | 985,771 | 45 | 498,742 | 11,896 | 1,827 | 1,646 | 3,231 | yes |
| 287 | 1,008,722 | 191 | 908,468 | 10,881 | 1,890 | 1,750 | 1,881 | yes |
| 341 | 993,381 | 44 | 269,464 | 12,224 | 2,040 | 1,881 | 3,197 | yes |
| 393 | 1,018,087 | 56 | 633,730 | 13,644 | 2,271 | 2,070 | 2,959 | yes |
| 270 | 1,099,189 | 35 | 641,892 | 2,186 | 458 | 429 | 4,803 | yes |
| 153 | 1,043,719 | 186 | 985,643 | 6,129 | 1,156 | 1,132 | 2,770 | yes |
| 54 | 1,036,479 | 81 | 664,720 | 14,100 | 2,448 | 2,158 | 1,851 | yes |
| 216 | 992,290 | 48 | 531,961 | 9,794 | 1,496 | 1,381 | 2,236 | yes |

### Partial refinement (`partial.jsonl`; blocks 13, 287)

Splitting a random fraction f of the nodes that Q1 splits:

| f | 0 | 0.01 | 0.05 | 0.10 | 0.25 | 0.50 | 0.75 | 1.00 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| block 13 steps/Open | 1.000 | 1.028 | 1.112 | 1.218 | 1.525 | 1.833 | 2.050 | 2.240 |
| block 287 steps/Open | 1.000 | 1.030 | 1.174 | 1.336 | 1.614 | 1.891 | 2.100 | 2.274 |

The ratio rises monotonically. Of 600 random single-node splits, 0 reduced steps, 14 left them unchanged and
586 increased them. positions_superset held in 616/616 cases.

**x1 (pooled ratio x Open's exact x1 counts, prices.md s1; `price.txt`).**
- Q1 takes 6,002,132 steps, 3,333,162 more than Open. It adds 2,293,962 nodes and 1,109,842 bands, and needs
  2,594,135 phase constraints.
- Q1' takes 5,454,519 steps.

## Charged budget

**Hole and prices.** The hole is Strips->Bands, par_fused (prices.md s2).
- Replaced work is 47.84 ms x1: arena 8.82 + elimination 29.35 + seal 9.67. The bar budget is 39.79 and the bar
  is 8.05.
- Prices:
  - elimination 11.00 ns/step pf (s3), floor 5.33 (s3, i9f:162), elim_step_l2_v6 4.50 (s4, i9p:5019);
  - seal 11.68 / 5.92 (s3);
  - arena per node: 8.82 ms spread over 1.80M nodes = 4.89 ns (pf), or 7.79 ns/strip floor = 3.26 ns/node.
    This is an allocation of the elim_construct stage over its nodes, an assumption rather than a measured
    per-node price. No sign depends on it;
  - wiring band term 3.76 (pf, provisional) or wire_band 8.65 (10T, i9p:5082);
  - phase selection: one radix pass at 2.9 ns (radix_pass_4b 10T, i9p:5111) plus one union-find hop per
    constraint.
- **P9/P10 realisation applied.** The union-find hop is a dependent interval-walk-type event. It is priced at
  P9.3's realised exact-AVX2 2.85 ns/event, not at the 1.33 ns MLP hop, which P9 rejects. This phase term is a
  **CONDITIONAL lower figure**: Allsup's own retained-row hybrid spent 50.38M Ir on image merge, priorities, parity
  and phase recovery for 116,038 constraints, about 434 Ir per constraint (`rounds/hybrid/README.md`).
- The step prices are Open's own measured stage and kernel prices, not hop allowances, so no realisation factor
  is needed for them.

| construction | tier | extra steps | extra nodes | extra bands (seal+wire) | phases [CONDITIONAL lower] | **saving** | saving, steps only |
|---|---|---:|---:|---:|---:|---:|---:|
| Q1 A_T | stage pf | +36.66 | +11.22 | +17.14 | +14.92 | **-79.94 ms** | -36.66 |
| Q1 A_T | i9 floors 10T | +17.77 | +7.48 | +16.17 | +14.92 | **-56.34** | -17.77 |
| Q1 A_T | v6 step | +15.00 | +7.48 | +10.74 | +14.92 | **-48.14** | -15.00 |
| Q1' singletons only (phases free, generous) | stage pf / floors / v6 | +30.64 / +14.85 / +12.53 | +8.23 / +5.49 / +5.49 | +12.08 / +11.40 / +7.58 | 0 | **-50.95 / -31.74 / -25.60** | -30.64 / -14.85 / -12.53 |
| Q0 exact quotient (T1) | any | 0 (identical trace) | 0 | 0 | compatibility test >= 0 | **<= 0**; no Allsup-family Q0 exists on 12/12 blocks (T4) | 0 |
| T5 piece pairing, zero overhead | v6 / floor / stage | -495,567 steps x1 | - | - | free | **<= +2.23 / +2.64 / +5.45 ms** < 8.05 bar | - |

- Lift by merging back to Open's bands instead of passing 2.34x bands to the wiring takes 1.11M merges. No price
  row exists for them; they are >= 0 and do not change any sign.
- The R4 check's zero-overhead lever toward d_SS (about 9.2-9.6 ms at floors) needs free gap tags (33.2% of
  steps) and deduplication by order (30.2%). Pairing provides neither:
  - Q0 leaves both untouched (T1);
  - Q1 adds only duplicates (T3);
  - T5 reaches at most 59% of the duplicates and none of the gap tags.

## Verdict

**STOP** (scoped), with two IMPOSSIBILITY sub-results.

**Scope.** Inductions on Open's arena and retained set (LIMIT 16, p split), using any adjacent-pair involution T
(the global pairing or Allsup's phases), with pair interiors shared and every exception represented exactly.

**1. IMPOSSIBILITY, exact pair quotients (T1).** Lean covers uniform pairing; the general form covers any
commuting involution, by paper proof plus the 12-block re-weighting check. For every comparison-based order, the
trace, the final orders and the words equal Open's, and zero steps are saved. No Allsup-family exact quotient
exists on the 12 blocks (T4 certificates). The periodic double u^2, and any exact sub-quotient, save 0 as well.

**2. IMPOSSIBILITY, inexact quotients under right-end elimination (T2).** Every exact interval realisation refines
Open's arena, so steps >= Open's.

**Counts behind it (12/12 blocks).**
- Q1 takes 2.04-2.27x Open's steps, and all 640 refinements took at least Open's steps.
- Steps + exceptions + lift = 3.52x Open at equal unit cost.
- The saving is -15.0 to -36.7 ms from steps alone and -48 to -80 ms all-in.
- Both STOP conditions of the task hold.

**3. Pairing does not move the floor (T3).** d_SS and d_2 are invariant. Open's excess over d_SS (gap tags 33.2%,
duplicates 30.2% of steps) is untouched by the quotient.

**4. The generous piece-pairing reading (T5)** is capped at 0.59 of the duplicates: <= 2.2-5.5 ms x1, below the
bar, before any selection overhead.

**Answer to RS:4779.** No: the pair quotient cannot shrink the induction. Interval induction already works on the
quotient by co-travel, one node per interval of rows that share transport, and the pair relation is a
sub-relation of that. The quotient is invisible to the induction when it is exact (a cycle-invariant
re-weighting, T1), and it costs steps when it is not (a refinement, T2). It shrinks the walk only because the walk's unit is the row.

**What remains open** (not pairing; unchanged from the R4 check):
- a gap tag priced below a step;
- a deduplicating order with < 4.9 ns/step overhead (the census's reopen criterion).

Together these are worth <= 9.2-9.6 ms at floors with zero overhead.

**Reopen** only with a mechanism that coarsens Open's arena while staying exact. Pairing cannot do that, because
distinct translations stay distinct under any exact quotient.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R7/pair-quotient-induction
python3 pq.py 13 63 128 186 231 287 341 393 > fresh8.jsonl     # ~3 s; L and p only
python3 pq.py 270 153 54 216 > edge4.jsonl                     # ~2 s
python3 agg.py fresh8.jsonl > fresh8-agg.txt; python3 agg.py edge4.jsonl > edge4-agg.txt
python3 partial.py 13 287 > partial.jsonl                      # ~25 s (16 partial + 600 single splits)
python3 table.py fresh8.jsonl edge4.jsonl > tables.md
python3 price.py > price.txt
python3 t4cert.py 13 63 128 186 231 287 341 393 > t4cert-fresh8.jsonl; python3 t4cert.py 270 153 54 216 > t4cert-edge4.jsonl
python3 weight_check.py 13 63 128 186 231 287 341 393 > weight-fresh8.jsonl; python3 weight_check.py 270 153 54 216 > weight-edge4.jsonl
python3 ../../R4/checks/construction-lower-bound/dss.py 7 13 287   # independent d_SS / d_2 (dss-crosscheck.txt)
L=~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean
$L PairQuotient.lean                                           # silent = checked (lean-check.txt)
{ cat PairQuotient.lean; printf '\n#print axioms PairQuotient.pair_quotient_trace\n'; } | $L --stdin
```

Inputs:
- captures via `tools/blocks.py` (L, p only);
- `research/cost-map/results/block-costs.tsv`;
- the arena and elimination mirror of `rounds/R4/construction-lower-bound/clb.py` (= dsl.py / map/open-structure
  verify.py);
- the step from `research/lean-bwt/LeanBwt/WordIETMirror.lean`;
- prices from map/prices.md s1-s4 and principal P9.3.
