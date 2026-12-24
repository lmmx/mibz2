# R5 two-coordinate-induction (inventor): induction on the non-self-map pair (G, Q), and rules harvested from Open's paid elimination

Status: IN PROGRESS (items 1-3 counted; pricing and verdict being written). Build-free; Python 3 + numpy on captures; <= 8 blocks per script.
Blocks (all fresh, not in S12/spread/P8 sets): fit 22, 77, 165, 202; held-out 240, 297, 351, 411 (m/n 0.094-0.246).

## Question

psiR = Q o G, with G: D-rank -> I-rank (piecewise affine, ~one piece per band) and Q: I-rank -> D-rank
(thin queue, affine pieces = runs of consecutive D-ranks). census-tour 4.1 bounds any composition over R- or
q-ranks at >= 14.35M pieces per composed step. Seeds left open by R1 sadic-grammar check: (a) induce on the
two-coordinate object (G, Q) that is not a self-map; (b) harvest rules/composed maps from Open's already paid
2,668,970 elimination steps. Test (1) piece counts of G, Q, QoG, GoQ, two-fold and four-fold compositions in
their cheapest coordinates; (2) a Rauzy-type induction alternating G and Q with a cheap stopping set whose
return words cover many visits; (3) what Open's elimination knows at the end and whether a tour can jump with it.

## Plan

1. Read R1 sadic-grammar (+check), compressed-permutation-ops (+check), stops-ledger, prices.
2. Script `pieces.py`: exact transPieces of G, Q, QoG (= psi D->D), GoQ (I->I), (QoG)^2, (QoG)^4 etc. in each
   coordinate pair (D->D, D->I, I->D, I->I), plus mixed-coordinate compositions, on <= 8 blocks (fit + held-out).
3. Derive/measure the two-interval-exchange (alternating) induction: stopping sets, return words, coverage.
4. Inventory of Open's end-of-elimination state (band words, sealed boundaries, node words, tape) and test
   whether any composed map is a by-product; count jumpable visits.
5. Price survivors vs Links->Output 90.61 / Runs->Output 180.85 with map/prices.md rows and P9/P10 realisation.

## Mechanism or bound (exact)

### B1. G is cheap because it is trivial on literal rows; the routing lives in Q (derived, exact)
For a literal row x (return word of 1 byte, i.e. x in R and psi(x) in R, equivalently x in R n LF(R)),
Psi_R(x) = psi(x) and LF(Psi_R x) = x, so **G(x) = I(psi x) = #{z in LF(R) : z < x}**: the rank of x in the set
LF(R), a function of that set alone, carrying no dynamics. G is monotone along D on literal rows, hence few
pieces; Q o G(x) = D(psi x), so on literal rows **Q = D o psi o rank_{LF(R)}^-1**: one BWT step on retained rows,
whose pieces are the runs of L_R (~ thin runs). 81.6% of visits are literal (census-tour 2.1), so the whole
permutation content of the tour sits in Q. Generalisation: for x whose next k returns are all literal,
LF^k(Psi^k x) = x, so in coordinates (D -> I_k) Psi^k is again "rank of x in LF^k(R)": this is exactly why the
cheapest pair for Psi^k is D -> I_k and why its pieces grow with k (all-literal k-step itineraries thin out;
0.023 -> 0.112 -> 0.248 -> 0.520 m for k = 1..4). The conversion back to an iterable coordinate
(D o I_k^-1, k = 1 is Q) has >= 0.546 m pieces and grows with depth (I2 -> D 0.592 m, I8 -> D 0.635 m).

### B2. Factorisation bound (rigorous, any intermediate order)
For maps f: A -> B, g: B -> C between finite totally ordered sets (bijections), a break of g o f at (a, a+1) is
a break of f at a or, if f(a+1) = f(a)+1, a break of g at f(a); the second set injects into the breaks of g.
Hence **pieces(g o f) <= pieces(f) + pieces(g) - 1**, also with output labels (a concatenation of equal words is
equal). For ANY intermediate ordered space Y and any factorisation of the tour map psi_DD = q o g through Y,
pieces(g) + pieces(q) >= P(Q o G) + 1 = 0.549 m + 1 (more generally, any chain f_1..f_s of maps between ordered
spaces composing to psi_DD has sum pieces(f_i) >= P_DD + s - 1). The few pieces of G are paid back with
interest by Q: the two-coordinate object (G, Q) has p_G + p_Q = 0.570 m pieces, MORE than the self-map Q o G
(0.549 m); the cells of the common refinement equal P(Q o G) exactly (cells_I, 0 repairs on 8 blocks).

## Exactness

(pending)

## Counts

### C1. Pieces of G, Q and every alternating composition (item 1; `pieces.py`, `agg_pieces.py`)

8 blocks, m = 897,851, n = 7,199,934, r = 522,623, thin runs 494,079. Labelled pieces (translation AND equal
k-step output), MathBridges.transPieces convention. Raw: `out/pieces8.jsonl`, summary `out/pieces8.summary.txt`.

| object (letters) | = Psi^k in coordinates | pieces | / m |
|---|---|---:|---:|
| G | Psi, D -> I | 20,789 | 0.0232 |
| Q | identity, I -> D | 490,625 | 0.5464 |
| Q o G (links) | Psi, D -> D | 492,825 | 0.5489 |
| G o Q | Psi, I -> I | 495,123 | 0.5515 |
| Q o G o Q | Psi, I -> D | - | 0.6307 |
| G o Q o G | Psi^2, D -> I | - | 0.5534 |
| (Q o G)^2 / (G o Q)^2 | Psi^2, D -> D / I -> I | - | 0.6316 / 0.6322 |
| (Q o G)^4 / (G o Q)^4 / G(QG)^3 | Psi^4, D->D / I->I / D->I | - | 0.6906 / 0.6908 / 0.6679 |
| two-phase IET Phi (G on D-space, Q on I-space) | 2m points | 511,414 | 0.5696 |
| common refinement cells_I (G-images x Q-pieces) | = P(Q o G) exactly (0 repairs) | 492,825 | 0.5489 |
| common refinement cells_D (G-pieces x Q-images) | P(G o Q) + 178 repairs | 495,301 | 0.5517 |

Depth coordinates I_j (order of R by LF^j; I_0 = D, I_1 = I) give the cheapest pair for each power, always
D -> I_k: **Psi 0.0232 m, Psi^2 0.1121 m, Psi^3 0.2476 m, Psi^4 0.5199 m, Psi^8 0.7134 m**. Cheapest
SELF-coordinate (domain order = image order, the only iterable form) over {D, I, I2, I3, I4, I8}: k=1 0.511 m
(I3->I3), k=2 0.592 m, k=3 0.637 m, k=4 0.671 m, k=8 0.736 m. Depth conversions (identity I_j -> I_j') >= 0.426 m.
Full 6x6 matrices per k in `out/pieces8.summary.txt`.

### C2. Right-end Rauzy induction of the two-phase IET Phi (item 2a; `twophase.py`, R1 `sadic.Induction` reused)

Exact: residual tour + SLP self-copy expansion reproduce T byte-for-byte after the mark rotation at every
verified checkpoint (W = m, m/4, 1; 8 blocks x 4 orders = 96 expansions, all `ok`). P0 = P_Phi = 0.5696 m.
Pooled over the 8 blocks (counts / m; rules = non-self steps = opens):

| line order | W = 3m/2 steps (pieces) | W = m steps (pieces) | W = m/2 | W = m/4 | W = m/16 | W = 1 |
|---|---:|---:|---:|---:|---:|---:|
| DI [D, I] (eats Q first) | 0.261 (0.558) | **0.5489 (0.5489)** | 0.856 (0.301) | 1.037 (0.155) | 1.187 (0.041) | 1.242 |
| ID [I, D] (eats G first) | 0.262 (0.561) | **0.5517 (0.5517)** | 0.861 (0.314) | 1.041 (0.171) | 1.190 (0.046) | 1.247 |
| CH4 interleaved | 0.202 (0.498) | 0.562 (0.344) | 0.897 (0.206) | 1.070 (0.155) | 1.221 (0.041) | 1.275 |
| CH64 interleaved | 0.202 (0.499) | 0.556 (0.345) | 0.882 (0.207) | 1.064 (0.130) | 1.214 (0.031) | 1.263 |

- DI reaches the self-map Q o G (= Open's links as an IET) in **exactly P(Q o G) = cells_I = 0.5489 m steps**
  (block 22: 47,481 = 47,481; every step removes one refinement cell: 95% botWins of width ~1.8); ID reaches
  G o Q in exactly cells_D. From there the induction IS R1's pir/pii (R1 12-block spread: 0.280 m steps from
  W = m to m/2; here 0.307 m). So alternating G and Q = (composition at one Rauzy step per cell) + pir.
- Mixed stopping sets (CH4/CH64) lower the residual piece count at equal W (0.344 m vs 0.549 m at W = m) but
  never the step count (0.556-0.562 m to reach W = m; 0.88-0.90 m to reach W = m/2). Zorich batching:
  1.84-1.93 steps per batch.

### C3. Every stopping set of Phi (item 2b; `tiles.py`, `agg_tiles.py`; oracle census, exact)

C = cells_D + cells_I = 988,126 = **1.1005 m**. tiles = sum over induced pieces of their excursion length
(interval-map applications to build Phi_S by following itineraries). Raw `out/tiles8.jsonl`, summary
`out/tiles8.summary.txt`. The census reproduces the Rauzy residuals exactly (S = D<m/2 = DI at W = m/2:
0.3014 m pieces in both; S = CH2 = CH4 at W = m: 0.3438 m vs 0.3439 m).

| stopping set S (A = rows in D-phase, B = rows in I-phase) | abs(S)/m | P_S/m | width | tiles/m | tiles+abs(S) | C+P_S | bound |
|---|---:|---:|---:|---:|---:|---:|---|
| D (Open's tour; Phi_S = Q o G) | 1.000 | 0.549 | 1.82 | 1.098 | 2.098 | 1.649 | ok |
| I (G o Q) | 1.000 | 0.552 | 1.81 | 1.103 | 2.103 | 1.652 | ok |
| D<m/2 u I<m/2 (incl. 0.278 m empty trivial returns) | 1.000 | 0.344 | 2.91 | 0.954 | 1.954 | 1.444 | ok |
| D<m/2 / D<m/4 | 0.500 / 0.250 | 0.301 / 0.155 | 1.66 / 1.62 | 1.244 / 1.346 | 1.744 / 1.596 | 1.402 / 1.255 | ok |
| I<m/2 | 0.500 | 0.314 | 1.59 | 1.283 | 1.783 | 1.415 | ok |
| non-literal rows (word > 1 B), D | 0.189 | 0.084 | 2.26 | 1.360 | **1.549** | 1.184 | ok |
| long rows (> 16 B), D | 0.068 | 0.043 | 1.58 | 1.576 | 1.643 | 1.143 | ok |
| non-literal rows, I | 0.189 | 0.099 | 1.92 | 1.424 | 1.613 | 1.199 | ok |
| run heads / G-piece starts, D | 0.550 / 0.023 | 0.549 / 0.023 | 1.00 / 1.00 | 1.992 / 2.000 | 2.542 / 2.023 | 1.649 / 1.123 | ok |
| random 1/2, 1/4, 1/16, D | 0.50/0.25/0.06 | 0.454/0.243/0.062 | 1.10/1.03/1.00 | 1.88/1.97/2.00 | 2.38/2.22/2.06 | 1.55/1.34/1.16 | ok |

Mean induced-piece width never exceeds 2.26 rows for any S with abs(S) < m: excursions through Q are narrow,
so every tour shortening is paid by >= 1.24 m tiles (abs(S) = m/2) and >= 1.36 m tiles (abs(S) = 0.19 m),
i.e. more interval applications than Open has visits.

### C4. Composed maps available on top of Open's paid elimination (item 3; `byproducts.py`)

Most favourable granularity (maximal bands, 20,789 = 0.0232 m; 71% of rows lie in bands of width >= 64).
Raw `out/byproducts8.jsonl`, summary `out/byproducts8.summary.txt`.

| quantity | rows | / m |
|---|---:|---:|
| rows in Q-rigid bands (Q o G one translation on the band; link = x + delta_B) | 33,572 | 0.0374 |
| rows in composed bands (Q-rigid AND landing in ONE band: a Psi^2 strip map) | 30,152 | **0.0336** |
| rows in successor-deterministic bands (all rows enter one band, any order) | 87,456 | 0.0974 |
| rows on composed chains of >= 2 / >= 4 / >= 8 steps | 3,339 / 59 / 0 | 0.0037 / 0.0001 / 0 |

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
