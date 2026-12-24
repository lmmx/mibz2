# W00 seed panel: seed-dynamics (interval-exchange dynamics, permutation and cycle algebra, order theory, monotone transport)

Status: COMPLETE (wave 0). Build-free: Python/numpy on the 16 captures, `tools.possible`, prices and Lean
citations only. Pin: decoder origin/master `10ffe9de12b6`; captures per `../../captures/MANIFEST.json`.

## 0. Verdict in brief

The lens finds no root with an exact body it rates above p = 0.05. Its useful output is three things.

1. **Three structural laws of the retained return map T and its strip part E**, checked on all 16 captures.
   T is order-preserving on every word class, so it is a stable matching over classes. Per-row class strings
   cannot be priced in. The XStr+ThinQ signature is refuted, so knowing a row's outgoing word does not decide
   its link.
2. **Two seeded construction mechanisms**: deferred (rope) word joins, and rope joins with a fused
   seal+wire. Their lower bounds sit under budget, but the central estimates are at or over it. The record's
   closest precedent, the 8 B SLP rules of L16, lost 1.110x.
3. **Prunes for the chase family.** Links->Tour and Bands+ThinQ->Tour have no body under budget: the stale
   chase price inflates their budgets, a hop floor sits under them, and the class-matched chase costs more
   than the budget.

## 1. Structural facts (lens results)

**F1 (PROVED). Equal-word monotonicity.** Thin rows x < x' with the same production word w satisfy
T(x) < T(x') and E(x) < E(x'). A production word is the strip bytes plus the next thin byte, as the seal
defines it.
- The general law is `order_of_equal_words`, research/permutation-product-probes/alphabet-dag-literal-contraction/AlphabetDagElim.lean:182.
  It sits outside lean-bwt; per frontier/atlas/products/2026-12-23-alphabet-dag-and-colex-monotonicity.md it
  was Lean-checked on 24 December.
- The literal case is in lean-bwt: `psi_m_strictMono_on_literal_bucket`, research/lean-bwt/LeanBwt/LiteralMonotone.lean:40.
- Re-derivation: rotation(x) = w · rotation(T(x)), and removing a common prefix preserves cyclic lexicographic
  order.
- Re-checked on all 16 captures: 0 violations for T and 0 for E (script in section 6). The atlas product
  already holds this law, so it is not new here.

**F2 (PRICED counts, captures).** T = psi_thin ∘ E, with E: d → k (thin rows in L order to exit rows in
F order) and psi_thin the ThinQ map.

| block | m | D distinct words | min bands (same word, E translates) | T ascending runs | E descents | literal visits | literal chains (mean) | LONG bytes / n |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| x1-b1 | 89,874 | 817 | 2,150 | 791 | 693 | 83.0% | 7,374 (10.1) | 86.3% |
| x1-b51 | 186,686 | 1,022 | 3,660 | 1,250 | 1,140 | 79.3% | 19,896 (7.4) | 65.4% |
| x1-b106 | 103,485 | 1,021 | 2,771 | 1,006 | 931 | 80.4% | 10,220 (8.1) | 82.7% |
| x1-b160 | 145,151 | 591 | 1,913 | 678 | 609 | 85.6% | 11,988 (10.4) | 79.5% |
| x1-b216 | 92,290 | 725 | 1,853 | 699 | 600 | 81.3% | 7,466 (10.1) | 84.8% |
| x1-b270 | 199,189 | 244 | 983 | 322 | 233 | 93.1% | 10,582 (17.5) | 77.7% |
| x1-b325 | 115,129 | 975 | 2,696 | 972 | 885 | 79.6% | 11,462 (8.0) | 80.5% |
| x1-b379 | 191,138 | 1,342 | 5,081 | 1,719 | 1,635 | 76.3% | 24,002 (6.1) | 62.8% |
| dev (8 blocks) | 148,615-231,906 | 897-1,309 | 3,195-5,387 | 1,120-1,791 | 1,037-1,686 | 74-80% | mean 5.4-7.4 | 52-75% |

- Over the 8 x1 blocks: literal visits are 82.6%, LONG visits 5.8%, and LONG bytes 77.4% of the output.
- The minimum band partition is 2,638 a block. Production's mean is 3,553 (827,858 x1), and on b1 it is
  3,204 against 2,150. The elimination leaves about 26% of its bands as adjacent same-word translating
  pieces.
- E is far from the identity: E(d) = d for only 0.01-0.02% of rows, and the median |E(d)-d| is 4.9k-15k.
- T has about 0.35 ascending runs per minimal band.

**F3 (PROVED by refutation, and checked).** The new types are defined in `../types.md`.
- `tools.possible(["XStr","ThinQ"], ["Links"])` and `tools.possible(["XStr","ThinQ"], ["Tour"])` are both
  **False**: they are refuted on the exhaustive suite. A row's outgoing word and the queues do not decide
  its link.
- `tools.possible(["ClassStr"], ["Links"])` and `tools.possible(["ClassStr"], ["Tour"])` are both True (not
  refuted). By F1 the link is constructive: for each class w, the j-th X-occurrence of w links to the j-th
  Y-occurrence of w.

**F4 (PRICED prune). Per-row class strings are unaffordable for every construction root.** Building links or
bands from ClassStr needs at least one stable counting-sort scatter over m rows with D ≤ 2^11 classes: m x
`radix_pass_4b` 2.9 ns = **77.05 ms**. That exceeds every construction budget (Strips->Bands 42.67,
Strips+ThinQ->Links 55.98, Arena+ThinQ->Links 46.16). F1 can therefore be used only at interval level, which
is exactly what the elimination's bands do. Any class-matching constructor must stay at band granularity
(b ≪ m).

**F5 (PRICED, literature of the record).** Pointer-chase conservation (L21, L24): a post-wiring contraction is
itself a chase over m. Literal visits are 82.6% of m and sit in chains of mean 9.0 visits. They are disjoint,
and each chain's successor relation is psi on doubly-thin rows with no sharing (76.45% of thin runs are
singletons, L24). For any exact BWT decoder on this route they are a floor of one random step each: about
21.9M steps x1. The lens has no mechanism that removes them.

**F6 (pricing note).** Every root that contains `chase` carries the stale chase price. The table gives
42.644 ms; the corrected figure is about 29.2 ms x1 (map/prices.md §e, "about 85 if the stale chase is
corrected"). Such budgets are inflated by about 13.4 ms. For Links->Tour the corrected budget is about
18.6 ms, below the hop floor m x 0.98 ns = 26.04 ms.

## 2. Picks

| # | root | budget | p | best decomposition: lb / est (x1 ms) | uncertainty | prior records |
|---|---|---:|---:|---|---:|---|
| 1 | Arena+ThinQ->Links | 46.16 | 0.03 | `rope-elim-fused-sealwire`: 25.60 / 45.66 | 0.6 | L16 SLP rules 1.110x; D:psi-closure-decay-2 wiring-internal ≤1.9 ms wall; PR#3869; L4 |
| 2 | Strips->Bands | 42.67 | 0.02 | `rope-elim-materialize`: 29.73 / 47.31 | 0.6 | #4010 nested composition 1.97x; L16; L4 census floor; Schur rows (live.md 5.2) |
| 3 | Arena->Bands | 32.85 | 0.02 | `rope-elim-materialize`: 19.91 / 37.49 | 0.6 | as 2 |
| 4 | Links->Tour | 32.06 | 0.005 | all PRUNED (lb ≥ 33.5 > 32.06; corrected budget 18.6) | 0.3 | chase lane drain ≤1.3%; two-latency-and-port-kernels (0.98 ns a hop); L36, L66, L72; band-structured links +0.37-0.61 ns |
| 5 | Bands+ThinQ->Tour | 45.38 | 0.005 | `class-matched-chase` PRUNED: lb 53.14 | 0.3 | wired-link-encoding; radix-inline-wire; F4 |

Picks 4 and 5 are recorded prunes: the prune evidence goes straight into the pruned set. Rejected without a
pick:
- **Tour->Output, Links->Output.** The lens has no mechanism here; the copy routes repeat the STOPped twin,
  sibling and Phi copies.
- **Induced+ThinQ->Links.** Fused seal+wire has lb = m x 0.214 + bands x 9.3 = 5.69 + 7.70 = 13.39 against a
  budget of 13.5, a margin of 0.1 ms, and its est is 17.9.
- **The Syms, RawRuns and Runs roots.** The MTF permutation algebra produces run records, which collides with
  the live hold `program-retained-ranks`. The relevant STOPs are the gated multi-literal MTF, the stride
  table and symbol-counted jumps.
- **Arena->Induced and Strips->Induced.** A rope cannot feed the existing seal; with materialisation folded
  in, the est is 27.8 against 22.09 and 37.6 against 31.9.

### Pick 1: Arena+ThinQ->Links (budget 46.16; replaces eliminate 32.666 + seal 10.766 + wire 13.312 = 56.744)

Mechanism `rope-elim-fused-sealwire`. Production joins words while it eliminates: 1,647,746 puts and
32,908,218 tape bytes x1. The final dictionary is about 12 MB x1, so the tape carries a 2.7x amplification.
This body keeps the production schedule and node layout, but each join writes an 8-byte rope node
(left, right) instead of copying. A sealing pass in retained-rank order then materialises only the final band
words: dedup first, then expansion. It writes `links[dst..dst+w] = code<<bits | q[k..k+w]` in the same band
loop, so it never makes a separate band iteration. Bands for spelling are emitted as now.
- **Exactness.** A rope is a representation of the same word value; associativity of concatenation gives the
  expansion. Elimination correctness is `step_represents` (research/lean-bwt/LeanBwt/Elimination.lean:935).
  The fused wire is the reference `wire` composed with `seal`. Status: unchecked; a Python reference replay
  on the captures is the first check.
- **Steps:**
  - `new elim_rope` (Arena -> InducedRope).
    - lb: 2,668,970 steps x 4.5 ns (`elim_step_l2_v6`, excluding put) = 12.01.
    - est 20.3: 32.666 less a join share of 38-50% (puts at atlas prices are 12.28 ms, or 13-16 ms with cold
      puts), less about 14, plus 1.65 for rope node writes (1,647,746 x 1 ns, UNKNOWN price).
  - `new sealwire_materialize` (InducedRope + ThinQ -> Links).
    - lb: 827,858 x 9.3 (`elim_seal_band`) = 7.70; final bytes ≈ 12 MB x 0.017 = 0.20; m x 0.214
      (`wire_row`) = 5.69. Total 13.59.
    - est 25.36: lb + rope expansion (≤ 1.65M node visits x 1.5 ns = 2.47) + long-band handling
      (106,866 x 18.5 = 1.98) + the L16 dictionary penalty (+0.182 ns/m = 4.84) + fused band dispatch
      (828k x 3 ns = 2.48).
- **Totals:** lb **25.60**, est **45.66** against 46.16. The margin of 0.5 ms is inside the uncertainty.
- **Falsifier, cheapest first:**
  1. Replay `dsl.elim_from_arena` with rope words on the exhaustive suite and 2 captures. Count rope nodes
     reachable from final words, and the expansion visits against 1,647,746. If expansion visits exceed puts,
     prune: that was the L16 cause.
  2. Callgrind of a standalone `elim_rope` against the BM8 kernel on 2 captures: stop if the join share is
     below 30%.

### Pick 2: Strips->Bands (budget 42.67; replaces arena 9.819 + eliminate 32.666 + seal 10.766 = 53.251)

- **D1 `rope-elim-materialize`.** Existing `arena` 9.819; `elim_rope` lb 12.01 / est 20.3; `seal_materialize`
  (InducedRope -> Bands) lb 7.90 / est 17.19 (pick 1's seal terms without the wire). lb **29.73**, est
  **47.31**. Without the wire fusion the est misses by 4.6 ms.
- **D2 `class-string-matching`: PRUNED by F4.** The open sub-hole is Strips -> ClassStr. The new stable matching
  is lb 77.05 alone.
- **D3 `census-floor-order`.** A Rauzy order at the proved step floor of 1,831,217 (L4): steps x 4.5 = 8.24,
  plus puts 9.15 + 3.13, plus existing arena and seal. lb **41.10** (margin 1.6). The est is about 50.3, from
  the census rescue's best case of ≤ 5 ns a step for scheduling (1,831,217 x 5 ns = 9.16). Measured
  scheduling was 6-8 probes at 15-20 ns each. Effectively pruned.

### Pick 3: Arena->Bands (budget 32.85; replaces eliminate + seal = 43.432)

- **D1 `rope-elim-materialize`.** Library steps `elim_rope` + `seal_materialize`: lb **19.91**, est **37.49**.
  It is the same mechanism as pick 2 D1 without the arena; the shared library sub-construction is
  `elim_rope`.

### Pick 4: Links->Tour (budget 32.06): recorded prune

Model chase 42.644; corrected chase about 29.2 (F6).
- **D1 `split-target-chase`: PRUNED.** The chase runs over targets only, and a later gather pass maps visited
  rows to codes.
  - lb = m x (L2-resident hop ≥ 0.5 ns, optimistic) + m x 0.76 ns (the independent-gather floor of the
    packed-pair walk, map/prices.md §f) = 33.48 > 32.06. At 0.98 ns a hop it is 46.2.
  - The 18-bit packed targets still need 2.25 B a row. With other data, 256 KiB of L2 does not hold them.
- **D2 `tour-space-anchors`: PRUNED.** Anchors are balanced in tour space using E-hit (band right-end) visits.
  lb = 42.644 − lane-drain ceiling 4.58 (1.3% of the call) = 38.06 > 32.06.
- **Corrected budget** about 18.6 < hop floor 26.04 (F6). No chase body exists while m is unchanged.

### Pick 5: Bands+ThinQ->Tour (budget 45.38): recorded prune

- **D1 `class-matched-chase`: PRUNED.** It chases psi_thin ∘ E without links. Each hop is a band-directory rank
  (L1, `rand_hop_mlp_open_l1` 0.67) and then a queue load (L2, `rand_hop_mlp_open_l2` 1.33): lb = m x 2.00 =
  53.14 > 45.38.
- **D2 `branchfree-wire-then-chase`: PRUNED.** lb = m x 0.214 + existing chase 42.644 = 48.33 > 45.38; est 49.8 at model prices. At
  corrected prices it is not material, because the budget falls by 13.4.

## 3. What the lens leaves open, for other workers

- **m-cut before Pass 1** (live.md 5.3, alphabet-DAG reopen 1). This is the only lever F5 leaves. It is
  blocked while `program-retained-ranks` holds Pass 1, to 24T21:02:49Z; if renewed, it stays blocked. A
  body must be priced on both 10ffe9de and 3e28f5db.
- **Band merge.** Production bands exceed minimal bands by about 35% (3,553 against 2,638 a block). Merging
  them saves at most 213k x (9.3 + 8.65) ns ≈ 3.8 ms, below the bar alone (cf. literal-continuation band
  merging STOP).
- **Join tree sharing** (L16's rescue: fewer or shared rules). The decisive count for picks 1-3 is rope-node
  reachability and the expansion-visit count. Neither is in the captures: it needs a Python elimination
  replay (dsl.elim_from_arena), which is build-free.

## 4. Evidence classes

- **PROVED:**
  - F1: AlphabetDagElim.lean:182 and LiteralMonotone.lean:40, plus an exhaustive check on 16 captures.
  - F3 refutations: `possible` False on the exhaustive suite.
  - Elimination exactness: Elimination.lean:935.
- **PRICED:**
  - F2 counts (captures).
  - F4 77.05 ms (m x radix_pass_4b).
  - The chase prunes (m x atlas hop prices).
  - The pick lbs (production counts x atlas kernel prices; a lower bound only for the body as stated, with the
    same schedule and kernels).
- **UNKNOWN:**
  - Rope write and expansion prices, the join share in BM8, and the fused dispatch price.
  - The L16 penalty transfer.
  - Every est. Every chase-containing budget (stale stage price).

## 5. Counterexamples and STOP cross-references

- The 8 B SLP rules (L16) gave −33.7% steps but 1.110x A6b. This is the binding precedent against ropes.
- Zorich batching was 1.273/1.254x and branchless steps 1.457/1.489x (stops-c §4). Picks 1-3 assume that
  kind mispredicts are unchanged, not removed.
- The XStr+ThinQ refutation (F3) kills any wire variant that tries to rebuild links from outgoing words alone.

## 6. Replay

From /home/user/mibz2, with `captures/load.py` on the path. Per block:
- `thin = B.thin`, `image[r]` = r lies in any `[to, to+w)` of `B.strips`.
- `d_of[thin rows] = arange(m)`, `k_of[~image rows] = arange(m)`.
- `exit = walk[(pos[S] + wlen - 1) % n]`, `E[d_of[S]] = k_of[exit]`, `T[d_of[S]] = d_of[roll(S,-1)]`.
- Word i = `(text+text)[off[i]+1 : off[i]+wlen[i]+1]` (the production convention; the wrap needs the full
  doubled text).
- Classes are hashed by bytes.
- Monotonicity: lexsort by (class, d), then check that T and E strictly increase within each class.
- Bands_min = 1 + #{d : class[d+1] != class[d] or E[d+1] != E[d]+1}.

The scripts are in the scratchpad (`dyn_stats2.py`, `dyn_stats3.py`, about 30 s a block). The
`tools.possible` calls are quoted in F3, with `ClassStr`/`XStr` defined in `../types.md`.
