# INV1 bands: inventor for band construction (Strips->Bands 42.67, Arena->Bands 32.85)

Inventor worker of `explore--paid-inversion-climb`, cell **bands**. Build-free: Python 3 + numpy on the
shared captures only; no compile, no corpus rebuild. Pins: decoder origin/master `10ffe9de12b6`
(`/home/user/scratch/pic/base/src`), captures per `../../captures/MANIFEST.json`.
Status: **complete for this wave** (2 candidates, 3 pruned directions, 1 correction to a seed). Search effort,
charged decoder CPU (x1 ms) and wall time are kept apart: every ms below is charged decoder CPU x1; no body
here has a wall time.

## 0. Cell, budgets, holds

- `Strips -> Bands`: budget 42.67 x1 ms; replaces arena 9.819 + eliminate 32.666 (incl. assign_bottom) +
  seal 10.766 = 53.251, so a body must save >= 10.58.
- `Arena -> Bands`: budget 32.85; replaces eliminate + seal = 43.432. Both bodies below change the arena,
  so they are `Strips -> Bands` bodies; neither fits the `Arena -> Bands` hole.
- Holds (map/live.md): no live hold covers arena/eliminate/seal on the Wikidata x4 direct route. #3940
  (program-retained-ranks, head 3e28f5db) holds Pass 1, the run records and `ret_start`. Neither body reads a
  new Pass 1 output or builds a second producer: `ret_start` is still filled inside the domain-order part of
  the walk exactly as on master (out_scratch_flat.rs:562-604), and the retained-rank direct node build
  (`retained.rs:24`) is not on this route (rank = None), so the bodies price identically on master and on
  3e28f5db. The unheld open card `hot-loop-chain-induction-setup` (#3922) owns strip setup, gap nodes, bands
  and bottoms in out_scratch_flat.rs; a production handoff must say so.

## 1. STOPs that bind this cell (read first)

Binding costs in brackets (map/stops-a/-b/-c, dead-ends.tsv):
- Elimination order and schedule (L4, #3996) [per-step MISP; orders do not cut steps]; Zorich run batching,
  branchless and unchecked kernels (L192) [wrong-sign batching, 1.246 measured vs 0.616 predicted]; cmov
  (L224); speculative stores (L225); register hoisting (L237) [kernel already at V6/BM8].
- Arena-free producer (L246, <= 0.9%); Schur terminal pairs (L247); suffix-cut union (L270, <= 2.84 ms);
  **nested strip composition (L282, #4010: 1.97x, binding mispredicts; 1,052,020 compositions + 446,349 hops
  against 2,668,970 steps)** - this is the "image inside one domain" composition and is not reopened here.
- One-sided promises (L136); higher-end descriptors (L168); cell-return trace (L102, 12.07M first-exit
  actions); two-strand band composition (#3913).
- Literal bands: coalescing adjacent literal bands at the seal (dead-ends.tsv:251) [wire kernel 3.5-4.0 ns
  per removed band, not 17]; rank-gap-streams literal intervals (dead-ends.tsv:240) [<= 0.97 ms].
- Untested idea, not a STOP: implicit-gap elimination (docs/journal/2026-12-17-carbon-moonshots.md #5),
  killed in its own text by dynamic coordinate offsets. C1 below needs no dynamic offsets (static, decided
  once in node build), which is why it is not that idea.
- W00 seeds this cell must not repeat: rope elimination (`InducedRope`), class-string matching, census-floor
  order, band merge (<= 3.8 ms), two-block interleaved elimination (pruned, L2 footprint),
  `chainfold-nodebuild` (`FoldedStrips`, seed-words pick 1/2), `rankcut-level-composition`,
  `aa-interval-fused-sealwire`. C2 composes with `FoldedStrips` and says so.

## 2. Reference: what the shipped stages do and cost (16 captures)

`bands_census.py` re-implements node build (:487-640), the right-end elimination (BM8 semantics,
`LeanBwt/Elimination.lean:162-189`), assign_bottom (:1444) and the seal split (:706-870). It reproduces
production **steps, puts, put bytes, bands and init nodes exactly on 8/8 x1 blocks** (block-costs.tsv) and the
tour **per row (k, d, word) on 16/16 blocks**.

| count (sum of 8 blocks) | x1 captures | dev (held-out) |
|---|---:|---:|
| strips | 21,957 | 24,469 |
| init nodes (strips + gap nodes) | 53,584 (31,627 gaps) | 65,321 (40,852) |
| steps (eq / bw / tw) | 84,488 (26,766 / 22,053 / 35,669) | 110,758 (24,480 / 34,244 / 52,034) |
| puts (cold > 16 B) / put bytes | 50,676 (11,520) / 948,218 | 59,636 (11,641) / 905,840 |
| final nodes | 26,818 | 40,841 |
| sealed bands (literal / short / long) | 27,235 (13,939 / 9,609 / 3,687) | 41,440 (18,085 / 18,695 / 4,660) |
| minimal bands (literal / short / long) | 21,107 (8,288 / 9,214 / 3,605) | 35,427 |
| literal rows (J n S) | 928,108 = 82.6% of m | |

x1 scale factors (233 blocks / 8 captures): steps x31.59, puts x32.52, init nodes x33.65, strips x34.39,
bands x30.40; every saving below applies the capture fraction to the x1 total.

Prices (vocab/prices.md, map/prices.md; ns at 10t): elim_step_l2_prod 6.19 (step excl. put; realistic) and the
stage's non-put share 7.93 (= (32.666 - 1,647,746 x 6.99 ns) / 2,668,970; optimistic); put_inline_le16 5.55,
put_cold_gt16 13.8 (weighted 6.99); node build split by the per-unit instruction counts (strip 115, gap node
65 instructions; docs/journal/2026-12-18-instruction-count-ideation-round3.md:45) = 7.29 ns a strip node,
4.12 ns a gap node; elim_seal_band 9.3 (optimistic for a literal piece; 5 realistic, no code is built);
literal-band wire saving 3.5-4.0 (dead-ends.tsv:251, measured); branch_miss 3.65; assign_bottom about
1.8 ns a final node (two interleaved dependent L2 chains, :1444).

Structural facts used below (PROVED by argument, checked per row on 16/16 captures):
- J = rows outside every strip image = LF(S), so J n S (literal rows) are thin rows whose text successor is
  thin; they lie in no strip domain and no strip image. A maximal run of literal rows in row order is
  contiguous in k (J rank) and in d (S rank).
- Breakpoint orbits (pruned P1): the forward orbits of the 38,587 strip-domain boundaries visit 178,697
  points with 140,110 hops (1.66x the elimination's steps; dev 1.30x); 26,758 of them end on an image edge,
  exactly eq - 1 per block, and only 11,829 end inside J.

## 3. Candidates

### C1 `bands-ppl` - pre-paired literal nodes (marginal, composition only)

- **Signature.** `Strips -> Bands` (root_sig `Strips->Bands`; reads Strips (+ n), writes the new type
  `PairedArena`, then Induced, Bands). Replaces node build (arena) and part of eliminate; seal, wire,
  assign_bottom unchanged.
- **Mechanism.** Node build makes every maximal run of literal rows (thin rows outside every strip image) ONE
  node that sits only in the two terminal lists: top terminal = J rows in row order (k axis), bottom terminal
  = S rows in row order (d axis). The interior (domain order, image order) holds the strips plus the maximal
  runs of thin rows inside images (S \ J, "dgap pieces") and of J rows inside domains (J \ S, "igap pieces").
  The unchanged right-end elimination runs on interior width n - |lit|; the unchanged seal walks the top
  terminal list (literal nodes are already in k order there) and assign_bottom walks the bottom terminal list
  (full d, literal widths included). No coordinate map, no second band stream, no merge of bands.
- **Novel fact.** Each literal run costs the shipped elimination exactly ONE step and nothing else: steps
  removed = literal runs = 13,534 (x1 captures) and 17,488 (dev), exactly; the final nodes and the sealed
  bands are IDENTICAL to production (26,818 / 27,235 x1; 40,841 / 41,440 dev), so nothing downstream changes.
  The reason: a literal row z is visited as top terminal k -> interior row z -> bottom terminal d; the
  first-return map to the terminal region is unchanged when that two-hop passage is replaced by the direct
  node k -> d, and the shipped gap-gap step that splits it off creates the same final node.
- **Exactness.** PROVED by the first-return argument above (literal rows meet no strip domain or image), and
  by the per-row check (k, d, word) on **16/16 captures** (`exact=True`). Step semantics:
  `research/lean-bwt/LeanBwt/Elimination.lean:162-189`; the first-return lemma itself is not in Lean (UNKNOWN
  there). `T.possible` adds nothing here: PairedArena is a lossless function of Strips.
- **Counts.** x1: active nodes 37,643 (dgap pieces 6,379, igap pieces 9,307, strips 21,957) + 13,534 literal
  nodes = 51,177 against 53,584; gap-type nodes 29,220 against 31,627 (-7.6%); steps 70,954 (-16.02%),
  puts unchanged. Dev: gap-type 42,542 against 40,852 (+4.1%), steps 93,270 (-15.79%).
- **Charged cost and bookkeeping (x1 ms; realistic / floor).** The exactness state is the class of every
  interior piece (literal / dgap piece / igap piece); producing it needs the domain partition and the image
  partition in one row-order pass. Charged on the whole set:
  - K1 merged two-order walk over all 1,510,042 strip items (each strip once by `from`, once by `to`; 63% of
    adjacent items switch order): 1.5 ns an item branch-free = **2.27** / 0.5 ns = 0.76.
  - K2 piece-class decision per emitted piece, 968k pieces at an argued 0.3 mispredicts (three classes,
    63% switches) = **1.06** / 0 (branch-free list select).
  - Literal-node emission and terminal linking: inside the net node count (S2).
- **Savings (x1 ms; realistic / ceiling).** S1 427.5k put-less steps x 6.19 = **2.65** / x 7.93 = 3.39;
  S2 79.7k fewer gap-type nodes x 4.12 x 0.6 (emission share; the walk stays) = 0.20 / 0.33.
- **Totals.** x1: realistic **-0.48**, ceiling **2.96**. Dev: realistic -0.96, ceiling 2.40 (more pieces
  than gaps). Bookkeeping 3.33 (realistic) against 2.85 saved: the twin-copy shape of #4010 (identification
  on the whole set, saving on a subset) - below the bar alone, kept because C2 pays K1 anyway.
- **Witness.** `cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 bands_ppl.py`
  (2.8 s; inputs: the 16 captures, MANIFEST.json; pin 10ffe9de12b6). Key output: `TOTAL x1 exact=8
  ppl_active=37643 ppl_lit_nodes=13534 full_steps=84488 ppl_steps=70954 ppl_final=26818 ppl_bands=27235`;
  `TOTAL dev exact=8 ppl_lit_nodes=17488 full_steps=110758 ppl_steps=93270 ppl_bands=41440`.
  `python3 bands_walk.py` gives K1/K2 counts (items 43,914, switches 27,751, ppl_pieces 29,220).
- **Next action.** None alone. It is worth measuring only as C2's increment.
- **Verdict.** marginal (ceiling 2.96 < 10.58), kept for composition.

### C2 `bands-ppl-cf` - pre-paired literals on the exact-chain fold, one shared walk (recombination)

- **Signature.** `Strips -> Bands` (root_sig `Strips->Bands`); Strips -> FoldedStrips (seed-words) ->
  PairedArena -> Induced -> Bands. Replaces arena + eliminate (+ assign_bottom) + seal share; downstream the
  wire dispatches fewer bands. **Recombination** of C1 (new representation) with the seed-words
  `FoldedStrips` fold (strip x absorbed into y when to_y == from_x and w_y == w_x).
- **Mechanism.** One merged row-order walk over the strips by `from` and by `to` does both identifications:
  exact links (an image start equal to a domain start of equal width) and the piece classes of C1. Chains are
  resolved (W00 ChainResolve), absorbed strips' rows (in a domain and an image, never in J or S) leave the
  row space, and the folded strips plus pieces and literal nodes are emitted as in C1. k and d are unchanged
  by both deletions, so the seal and assign_bottom run as shipped.
- **Novel facts.** (1) C1's identity survives the fold: PPL removes exactly the fold's literal runs (8,557
  x1, 12,488 dev) in steps. (2) **Correction to seed-words:** the fold DOES change the band count
  (27,235 -> 22,291 x1, -18.2%; 41,440 -> 36,460 dev, -12.0%), against "the band count cannot change"
  (W00/seed-seed-words.md, unknown wire mechanism). All removed bands are literal pieces (literal 13,939 ->
  8,995; short and long unchanged), so the seed's wire share is literal-band coalescing, worth 3.5-4.0 ns a
  removed band (dead-ends.tsv:251): 0.56-0.60 ms x1, not the seed's 2.04 mid.
- **Exactness.** PROVED as C1 plus `lf_const_run_translate` (`research/lean-bwt/LeanBwt/BWT.lean:140`) for the
  fold; per-row check **16/16 captures** (`cf_exact=8` x1 and dev); closed exact cycles kept raw.
- **Counts.** x1: strips 14,924 (7,033 absorbed in 3,119 chains, longest 41); nodes 30,556 active + 8,557
  literal = 39,113 (-27.0%); steps 61,045 (-27.75%); puts 40,662 (-19.76%; removed puts 98.5% inline: cold
  11,520 -> 11,374); put bytes 920,855; final nodes 21,841 (-18.6%). Dev: strips 18,709; steps 84,822
  (-23.42%); puts 50,940 (-14.58%); final 35,841; bands 36,460.
- **Charged cost and bookkeeping (x1 ms; realistic / floor).** K1 merged walk 2.27 / 0.76 (the fold needs the
  same walk; W00 priced its compare at 0.4-0.9, which counts one compare a strip, not a merge item);
  K2 piece classes 801.5k x 0.3 x 3.65 = 0.88 / 0; K3 chain resolution 1.2 / 0.4 (W00 ChainResolve: 242k
  absorbed L1/L2 hops and chain-end mispredicts); K4 chain words to the tape, 107.3k inline puts x 5.55 =
  0.60 / 0.11. **Bookkeeping 4.95 / 1.27.**
- **Savings (x1 ms; realistic / ceiling).** S1 740.6k steps x 6.19 = 4.58 / x 7.93 = 5.87; S2 325.6k puts x
  5.67 = 1.85 / 1.85; S3 node build: 241.8k strip nodes x 7.29 + 246.5k gap-type nodes x 4.12 = 2.78
  ceiling, x 0.6 emission share = 1.67; S4 assign_bottom -18.6% = 0.30 / 0.45; S5 seal 150.3k literal pieces x
  5 = 0.75 / x 9.3 = 1.40; S6 wire 150.3k bands x 3.75 = 0.56 / x 4.0 = 0.60. **Gross 9.71 / 12.95.**
- **Totals.** x1: realistic **4.76**, ceiling **11.68**. Dev (held-out regime): gross 7.32 / 9.63,
  bookkeeping 4.59 / 1.11, realistic **2.73**, ceiling **8.52**. Increment of C1 over the fold alone (same
  pricing: fold alone 4.22 / 9.96): +0.54 realistic, +1.72 ceiling; C1 is what lifts the x1 ceiling over the
  bar.
- **Uncertainty.** The step price of the removed steps (gap-gap, put-less: 6.19 assumed; they may be cheaper
  than average, and removing them can move the remaining steps' mispredict rate either way); K1's per-item
  price (0.5-1.5 ns) dominates the gap between realistic and ceiling; the record's all-block fold rate (36.1%
  of strips, steps -20.4%, puts -22.0%) is above the captures' (32.0%, -17.6%, -19.8%), so x1 may be slightly
  better than shown.
- **Witness.** `cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 bands_ppl.py
  --compose` (6.5 s) and `python3 bands_walk.py` (2.7 s); inputs the 16 captures, pin 10ffe9de12b6. Key
  output: `TOTAL x1 cf_exact=8 cf_ns=14924 cf_active=30556 cf_lit_nodes=8557 cf_steps=61045 cf_puts=40662
  cf_bands=22291 cf_chains=3119`; walk `items=43914 switches=27751 exact=7033 cf_pieces=24189 cf_final=21841
  cf_lit=8995 cf_short=9609 cf_long=3687 cf_cold=11374`; dev `cf_steps=84822 cf_puts=50940 cf_bands=36460`.
  The four deletion variants (none / literal map / fold / both) are cross-checked per row by
  `python3 bands_fold.py` (11 s, `*_ok=8` x1 and dev).
- **Next action.** The binding unknown is K1 (merged two-order walk, 1.51M items x1). Cheapest raise-or-kill
  step: a Callgrind screen (ratio only) of the shipped node build's two walks against a merged walk on the
  captured strips, inside the shared replay harness, before any timing; if K1 + K2 > 2.4 ms x1 the body
  cannot clear even at its ceiling on the held-out regime and stays a composition piece. Pair it with a
  per-step-cost survivor from the induction cell if one appears.
- **Verdict.** candidate (x1 ceiling 11.68 >= 10.58; realistic 4.76 below the bar; held-out ceiling 8.52 below
  the bar), plausibility of clearing alone about 0.08.

### Pruned directions (minimum evidence)

- **P1 breakpoint-orbit tracing (sort-based band derivation).** 140,110 orbit hops x1 against 84,488 steps
  (1.66x; dev 1.30x), each hop a search plus a dependent access; 69% of orbits end on image edges where the
  elimination shares two boundaries in one equal step. Dominated. (`bands_census.py`, B*/orbit_steps.)
- **P2 literal rows deleted from k and d (coordinate-map variant of C1).** Exact (16/16, `bands_reduce.py`),
  same steps as C1 and minimal literal bands (8,288 x1), but it needs a k-interleave of two band streams (656k
  bands x1, 11.5k+ alternations per 21.6k on the captures) and a d map, about 1.6-3.6 ms more than C1. C1
  makes both unnecessary.
- **P3 per-row or per-gap search identification.** Per J row: 26.6M tests; per igap by binary search:
  524k x about 12 probes. Both exceed every saving; the merged walk (K1) is the cheapest identification.

## 4. Cell conclusion

- No body of this cell found here clears the bar realistically. The best composed body (C2) is realistic
  4.76 x1 / 2.73 held-out, ceiling 11.68 / 8.52 ms; C1 alone is a composition piece (ceiling 2.96).
- Why the ceiling is short: every inert structure the elimination handles cheaply (literal runs: one step
  each; exact chains) must be identified by relating the domain partition to the image partition, which costs
  a merge over all 1.51M strip items x1, while the savings land on 16-28% of the steps. This is the #4010
  twin-copy shape and the map's currency law at the level of node build; the elimination itself is already
  near the boundary-event count (2.19 steps a domain boundary), so step-count bodies are capped.
- Composition value: C2's realistic 4.76 is not additive with L282-type composition (same strips) but is
  additive with per-step kernel changes and with Bands -> Links bodies that do not depend on the literal band
  count. The correction to seed-words (the fold removes literal bands only) caps the seed's wire share at
  0.6 ms x1.
- New types: `PairedArena` (types.md).
