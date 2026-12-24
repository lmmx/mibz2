# R5 check: two-coordinate-induction (adversarial)

Status: FINAL. Verdict: STOP (10 GB/s-scoped) UPHELD; item-2 "IMPOSSIBILITY" DOWNGRADED to a price-conditional
bound; C8 "natural selections save <= 1.45 ms" and the residual cap "<= 27.41 ms" are price-fragile (corrected below).
Scripts/raw: rounds/R5/checks/two-coordinate-induction/ (recount.py, reprice.py, breakeven_pure.py,
hybrid_reprice.py, *.out). Inventor files read only; their LP modules imported read-only, nothing written there.

## Question
Are the decisive counts right, are B2/B3/B4 rigorous in scope, is the LP model broad enough for "IMPOSSIBILITY
for any stopping set", and is there an obvious changed premise that escapes it?

## 1. Rigour (by hand)
- B2 (pieces(g o f) <= pieces(f) + pieces(g) - 1, labels concatenate): correct; breaks of g o f inject into
  breaks of f plus breaks of g at f(a) (f bijective). Held on all 7 recounted blocks.
- B3 (tiles >= C - |S| + P_S): correct. Tiles partition the 2m points; an offset->=1 tile is in one Phi-piece
  and (being the rigid image of the previous tile) in one Phi-image piece, hence in one refinement cell; cells
  without S-points (>= C - |S|) need an interior tile each; plus P_S offset-0 tiles.
- LP corner reduction: reduced cost of a column is bilinear in (w, (l - parity)/2) on each breakpoint rectangle,
  so its minimum is at a corner: the corner-column LP equals the all-integer-column LP. Correct. B3'/B3''
  right-hand sides are oracle censuses of the 8 blocks (valid as data for those blocks, not theorems).
- B4 (every elimination word is a factor of one band word; nothing spans a retained row): correct; a return to
  [0, M) ⊇ [0, m) has no interior point of [0, m). Item 3 ceiling 0.0336 m x 26.57M x 3.38 ns = 3.02 ms: checked.
- Rauzy alternation: 0.549 m steps to reach links; even at 1 ns/step that is 14.6 ms vs Open's whole wiring
  8.99 ms with nothing gained. STOP robust to price.

## 2. Independent recount (recount.py, own code, 6 fresh blocks + block 22 cross-check)
Block 22 reproduces the inventor exactly (p_G 2,162, p_Q 47,253, P(QoG) 47,481 = cells_I, cells_D 47,722).
Fresh fit 15, 110, 184 / held-out 274, 350, 409 (m = 659,704): C/m per block 0.925-1.295, pooled **1.0976**
(inventor 1.1005); P(QoG)/m 0.461-0.647; p_G/m 0.017-0.026; cells_I = P(QoG) on all; B2 holds on all.
Literal share 0.79-0.84. Counts are right and representative (0.3% from the inventor's pool).

## 3. The changed premise: tiles realised as per-point links hops, not interval lookups
The pure LP prices every tile at TILE 2.84 (P9.3: AVX2 gather over the balanced piece table = an interval
search). But the hole ThinQ+Bands->Output already contains Open's wiring (0.338 ns/row), which materialises
links = Q o G per point. With links, a block of w D-rows advances TWO tiles (G then Q) by ONE indexed load of
its start (Open's realised chase 1.433, s3), not an interval search; rigidity of the block is one probe of a
break bitmap (one more hop, 1.33 i9p:4961) or a rigid-extent field fused into the links entry. P9.3/P10 reject
"one MLP hop per interval-walk event"; they do not price a per-point array hop, whose realised price is Open's.
Evidence that the 2.84 model is not a floor: it prices Open's own tour (S = D) at 189.7 ms vs Open's realised
107.65 ms for the same S.

Repricing with the inventor's own LP constraints (imported unchanged):

| tile realisation (per tile = per hop / 2) | TILE ns | pure LP floor | hybrid LP floor (saving) |
|---|---:|---:|---:|
| inventor: interval lookup (P9.3) | 2.84 | 105.07 | 80.24 (27.41) |
| **break-even of the pure IMPOSSIBILITY** (PIECE 15, V 2.451 / PIECE 5.92, V 1.19) | 2.653 / 2.804 | 99.60 | - |
| links hop + wire + spell + bitmap probe ((1.433+0.338+1.729+1.33)/2) | 2.415 | **92.6** | 77.82 (29.8) |
| links hop + wire + spell, extent fused | 1.75 | 72.85 | 73.89 (33.76) |
| (word_copy instead of spell: price arbitrage vs Open's own visit, not admissible) | 1.146 | 54.2 | 55.0 |

So the pure "IMPOSSIBILITY at realised prices" holds only for TILE >= 2.65 ns (7% below P9.3's VM figure;
1.3% for the seal-floor variant, whose margin was -1.10 ms). It is a CONDITIONAL bound on interval-lookup
realisations, not an impossibility for itinerary-built tours. (These are LP floors: S and towers given free.)

Natural tower-aligned sets (inventor's hybrid8.jsonl, cost affine in TILE/PIECE, hybrid_reprice.py):

| set | TILE 2.84/P15 (inventor) | 2.415/P15 | 1.75/P15 | 1.75/P5.92 |
|---|---:|---:|---:|---:|
| T_4 | 113.9 | 107.9 | 98.4 | 94.4 |
| T_8 | 110.0 | 104.9 | **96.9** | 94.5 |
| T_32 | 106.2 | 102.9 | 97.7 | 96.9 |

At a fused-extent links tile, natural T_c sets reach 94.4-98.4 ms (gross saving 9-13 ms, 1.1-1.6 bars) BEFORE
two uncharged costs: building the rigid-extent field (a streaming pass over m rows, of order Open's wiring
0.338 ns/row = ~9 ms x1) and identifying T_c membership (needs backward co-travel Bk >= c, a c-step lookback or
per-row coverage marks, each a random access per row). Either alone plausibly consumes the gross saving. With a
separate bitmap probe (2.415) no natural set passes (102.1-107.9). Net: <= ~1 bar, unproven; it belongs to the
retained-set/copy class the inventor already routes to (R3 adaptive-retained-set, R4 feasibility-envelope F2).

## 4. Verdict
- Items 1 and 3, Rauzy alternation, depth coordinates: sound, STOP stands (counts reproduced on fresh blocks).
- Item 2 pure-LP "IMPOSSIBILITY": downgrade to CONDITIONAL (TILE >= 2.65 ns, interval-lookup tiles). A links-hop
  realisation from shipped Open prices gives floors 72.9-92.6 ms < 99.60.
- Residual cap: hybrid itinerary saving ceiling rises from 27.41 to 29.8-33.8 ms at links-hop tiles; still below
  the 69.74 ms 10 GB/s requirement, so the 10 GB/s-scoped STOP survives (it would need tiles at ~0.72 ns, i.e.
  chase alone with no word emission, to approach 66.6 ms, which is price arbitrage).
- C8 claim "natural selections <= 1.45 ms" holds only at TILE 2.84; at a fused-extent links tile it is
  <= 9-13 ms gross before extent build and identification (both uncharged), i.e. at most ~1 bar CONDITIONAL.
