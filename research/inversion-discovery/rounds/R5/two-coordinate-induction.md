# R5 two-coordinate-induction (inventor): induction on the non-self-map pair (G, Q), and rules harvested from Open's paid elimination

Status: FINAL. Verdict STOP (scoped, cost bound) with IMPOSSIBILITY sub-results; one residual (hybrid tower tours) routed. Build-free; Python 3 + numpy on captures; <= 8 blocks per script.
Blocks (all fresh, not in S12/spread/P8 sets): fit 22, 77, 165, 202; held-out 240, 297, 351, 411 (m/n 0.094-0.246).

## Question

psiR = Q o G, with G: D-rank -> I-rank (piecewise affine, ~one piece per band) and Q: I-rank -> D-rank
(thin queue, affine pieces = runs of consecutive D-ranks). census-tour 4.1 bounds any composition over R- or
q-ranks at >= 14.35M pieces per composed step. Seeds left open by R1 sadic-grammar check: (a) induce on the
two-coordinate object (G, Q) that is not a self-map; (b) harvest rules/composed maps from Open's already paid
2,668,970 elimination steps. Test (1) piece counts of G, Q, QoG, GoQ, two-fold and four-fold compositions in
their cheapest coordinates; (2) a Rauzy-type induction alternating G and Q with a cheap stopping set whose
return words cover many visits; (3) what Open's elimination knows at the end and whether a tour can jump with it.

## Plan (done)

1. Read R1 sadic-grammar (+check), compressed-permutation-ops (+check), stops-ledger, prices, open-structure.
2. `pieces.py`: exact labelled pieces of G, Q, every alternating word and Psi^k in all coordinate pairs over the
   depth family {D, I, I2, I3, I4, I8} (item 1).
3. Two-phase IET Phi: right-end Rauzy in 4 line orders (`twophase.py`, byte-verified), census of 15 stopping-set
   families (`tiles.py`), smaller retained sets (`subsets.py`), rigid-cell/chain structure (`zk.py`, `cells.py`,
   `cells2.py`), exact LP floors over ALL stopping sets (`lpbound*.py`), natural tower-aligned hybrids (`hybrid.py`).
4. Open's end-of-elimination state: theorem B4 + composed maps on top (`byproducts.py`) (item 3).
5. Pricing (`price.py`) with map/prices.md rows and the P9.3/P10.2 realised prices.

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

### B3. Stopping sets of the two-phase IET Phi: tile bounds (rigorous) and the exact LP floor

Phi acts on the 2m points D-space ⊔ I-space (G on D-space emitting the band word, Q on I-space emitting
nothing); Phi^2|D = Q o G = links. For a non-periodic block Phi is one 2m-cycle. A stopping set S is any subset;
the tour of S visits |S| points and emits n bytes. An **itinerary-following construction** builds Phi_S from
rigid pieces P = (w, l): w line-consecutive S-points that move as one block for l Phi-steps (block inside one
Phi-piece at each step, common word) and land on w line-consecutive S-points; its tiles are the l blocks, one
interval-map event each. Tiles partition the 2m points. Pair data (exact): for a line-adjacent pair y,
F[y] = consecutive unbroken pairs y, pi(y), pi^2(y).. (pi = Phi on unbroken pairs), Bk[y] = consecutive unbroken
predecessor pairs. The tile at offset j of a piece of length l has all internal pairs with F >= l - j and
Bk >= j (rigid motion forward to the landing, backward to the start).
- **B3** tiles >= C - |S| + P_S, C = cells_D + cells_I = 1.1005 m: every non-S point lies in an interior tile
  (offset >= 1), and an interior tile lies inside one refinement cell (one Phi-piece and one Phi-image piece).
- **B3'** tiles >= |Z_k| - (2k-1)(|S| - P_S) for every k, Z_k = runs of pairs with F >= k and Bk >= k: a tile at
  offset j with min(j, l-j) >= k lies in one Z_k cell; per piece at most 2k-1 offsets are outside that range.
- **B3''** for every (a, b), width W and space t in {D, I}: sum over pieces with w >= W of
  w * #{j in [b, l-a] : tile j in t} <= points of t in runs (F >= a, Bk >= b) of width >= W; and for every L:
  sum over pieces with l >= L of (w-1) * #{tiles in t} <= unbroken pairs of t with F + Bk >= L. Plus coverage
  (m points per space), balance (S-points in D = landings in D).
- **LP floor.** Minimising sum (TILE l + PIECE + V w) over piece-type counts subject to B3'/B3'' is a valid lower
  bound for every S. Coefficients are bilinear in (w, (l - parity)/2) between breakpoints, so the LP over the
  corner columns (each breakpoint c as c-1, c, c+1; w, l <= 2e6 > 2 max block m) equals the LP over all integer
  types. Solved exactly (own dense simplex, relaxing 1e-9 perturbation, zero-forced columns removed).

### B4. What Open's elimination knows at the end (item 3, theorem from Represents)

The arena sigma on [0, m+n) has first return sigma_m = D o LF_R o I^-1 = G^-1 to [0, m) (open-structure 1.3).
`step_represents` (Elimination.lean:935) keeps Represents at every step: on the active prefix [0, M) with
M >= m, eval = first return of sigma to [0, M) and wordAt = return word. A return word to a superset of [0, m)
contains no interior point of [0, m), so it is a factor of ONE first-return word to [0, m). Hence **every node
word, every tape put (1,647,746 puts, 32,908,218 bytes on x1) and every sealed band word is a factor of a single
band word W(x) = T[sa x, sa Psi_R x)**; no rule spans a retained row. End state: live nodes = G^-1 pieces
(816,102), in I order (top) and D order (bot); bands = nodes ∩ byte buckets (827,858) with codes
(literal/inline16/LONG) and the LONG dictionary; bucket bases from counts. The thin queues Q_a are written by
Pass 1 and read only by wiring (open-structure 1.2, 1.6). The composed strip maps the elimination builds are
the first returns of sigma to the shrinking prefixes [0, M): all of them are sub-visit segments ending in the
bands. **No map over two or more visits (Psi^k, k >= 2, or anything through Q) is a by-product**: a tour can only
jump with maps composed afterwards through Q, which C4 counts.

## Exactness

- **Laws.** B2 is elementary (breaks of g o f inject into breaks of f plus breaks of g; labels concatenate).
  B3/B3'/B3'' are proved above from rigid motion; the LP is a relaxation of every itinerary-following tiling, so
  its optimum is a lower bound; corner reduction by bilinearity. B4 follows from Represents/step_represents
  (Elimination.lean:295/935) and `selfClose_orbit` (:1002). Composition = one Rauzy step per refinement cell is
  measured exactly (C2: cells_I = 47,481 = steps on block 22, all 8 blocks equal).
- **Byte exactness.** `twophase.py` expands the residual tour plus the SLP self-copies and reproduces T byte for
  byte after the mark rotation at 96 checkpoints (8 blocks x 4 orders x 3 widths). All piece counts carry output
  labels (transPieces convention, oracle LCP), so no count merges unequal words.
- **Periodic blocks.** Phi is one 2m-cycle iff Psi_R is one m-cycle. On a periodic block the elimination pops
  whole cycles (`selfClose_orbit`) and every stopping-set tour must run per cycle with the R1 periodicity
  contract (detect, route to the fallback); none of the 8 blocks is periodic (single-cycle expansions verified).
- **Primary row.** p is in R; D(p) is the mark. Every stopping set here forces the D-phase of p into S (tiles.py,
  hybrid.py, subsets.py), so the S-tour starts at offset 0; twophase tracks the mark through every step.
- **RLE1 seams and CRC.** Every construction emits the same pre-RLE1 byte stream; Open's fused RLE1+CRC settle
  is unchanged and charged (14.50 ms). Malformed input: no construction is admitted, behaviour unchanged.
- **Oracles.** sa, lcp, T are used only for labels, word equality and the rigidity data F/Bk (counting). Every
  charged construction reads only runs, bands and thin queues.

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

### C5. Smaller retained sets A in R: the pair (G_A, Q_A) (`subsets.py`)

Raw `out/subsets8.jsonl`. Lengthening words by retaining fewer rows destroys G's rigidity (B1: G is cheap only
because literal rows have a dynamics-free G):

```
blocks [22, 77, 165, 202, 240, 297, 351, 411]  m = 897,851
retained set A         |A|/m  p(G_A)/|A|  p(Q_A)/|A|  P(Psi_A)/|A|  p(G_A)/m  long/|A|
R (Open)              1.0000      0.0232      0.5464        0.5489    0.0232    0.0677
non-literal rows      0.1891      0.2744      0.4050        0.4433    0.0519    0.4432
long rows (>16 B)     0.0678      0.4640      0.5490        0.6315    0.0314    1.0000
run heads             0.5503      0.3085      0.9930        0.9968    0.1698    0.0848
random 1/2            0.4993      0.8159      0.6127        0.9072    0.4073    0.1211
```

### C6. Rigid structure of Phi (`zk.py`, `cells.py`, `cells2.py`; exact, oracle)

|Z_k| (two-sided rigid cells, 2m points): 1.1005 m (k=1) .. 1.4852 m (k=8) .. 1.9337 m (k=128); raw
`out/zk8.summary.txt`. Uncapped chains (`out/cells2_8.summary.txt`): max F = max Bk = 4,197 pairs (long
repeats); unbroken pairs on chains >= 64 / 1024 / 4096 pairs: 0.517 / 0.053 / 0.005 m. I-space Phi-pieces are
Q-pieces: points in I-space runs (F >= 1) of width >= 16 / 24 / 64: 0.044 / 0.003 / 0.0001 m; D-space G-pieces
are wide (0.138 m points in pieces of width >= 1024), but every run with F >= 2 (a pair that survives the next Q
step) has width <= 48 in both spaces.

### C7. Exact LP floor over every stopping set (`lpbound.py`, `lpbound2.py`, `lpbound3.py`)

Space-tracked pure tours (`out/lpbound2.txt`; 394 rows x 1,742 corner columns):

```
REALISED: TILE 2.84 (P9.3), PIECE 15 (P10.2 low end), V = L2 MLP 1.33 + spell base 1.121
  LP min body = 105.07 ms x1 (budget 99.6; margin -5.47); optimum |S| 0.0802 m, P_S 0.0053 m, tiles 1.1034 m  [394 rows x 1742 cols, 223 pivots]
  min body at fixed |S|/m: 0.02:111.69  0.05:106.3  0.1:105.72  0.2:112.12  0.3:119.71  0.5:135.72  0.7:153.92  1.0:189.69  1.5:291.62
REALISED tile/piece, V = L1 MLP 0.67 + spell base 1.121
  LP min body = 103.63 ms x1 (budget 99.6; margin -4.03); optimum |S| 0.0892 m, P_S 0.0058 m, tiles 1.0942 m  [394 rows x 1742 cols, 191 pivots]
  min body at fixed |S|/m: 0.02:111.34  0.05:105.42  0.1:103.97  0.2:108.61  0.3:114.45  0.5:126.95  0.7:141.65  1.0:172.15  1.5:265.32
TILE 2.84, PIECE seal floor 5.92, V = L1 MLP 0.67 + word_copy_le16 0.52
  LP min body = 100.70 ms x1 (budget 99.6; margin -1.10); optimum |S| 0.0923 m, P_S 0.0061 m, tiles 1.0911 m  [394 rows x 1742 cols, 245 pivots]
  min body at fixed |S|/m: 0.02:110.62  0.05:103.78  0.1:100.9  0.2:103.82  0.3:107.26  0.5:114.35  0.7:122.0  1.0:135.64  1.5:169.24
ALLOWANCE: TILE = one L2 MLP hop 1.33, PIECE 5.92, V 1.19 (P9.3/P10.2 reject)
  LP min body = 56.85 ms x1 (budget 99.6; margin +42.75); optimum |S| 0.0802 m, P_S 0.0053 m, tiles 1.1034 m  [394 rows x 1742 cols, 230 pivots]
  min body at fixed |S|/m: 0.02:59.99  0.05:57.44  0.1:57.15  0.2:60.24  0.3:63.82  0.5:71.27  0.7:79.55  1.0:95.16  1.5:137.19
```

Space-agnostic relaxation (`out/lpbound.txt`, no space/balance rows): 96.16 ms at realised prices, i.e. the
space tracking (tiles alternate D/I, I-space blocks are Q-bounded) is what closes the bound. Unclaimed margin:
long-visit extras (9.43 ns per > 16 B word, release-prices:43) and byte stores beyond 16 B per visit
(>= 0.017 ns/B x (n - 16 abs(S)), prices s0 "stores") are not charged; the latter alone adds >= 2.9 ms at the
LP optimum (abs(S) ~ 0.09 m, mean word ~ 90 B).
Hybrid tours (Open visits kept at Open's price, only replacing pieces built by itinerary; `out/lpbound3.txt`):

```
REALISED: TILE 2.84 (P9.3), PIECE 15 (P10.2), Vn = Open chase+spell 3.162
  LP min body = 80.24 ms x1 (budget 99.6; margin +19.36; saving vs Open 27.41); Open-visit share 0.4899, |S| 0.5258 m, pieces 0.4926 m [244 pivots]
TILE 2.84, PIECE seal floor 5.92, Vn 3.162
  LP min body = 79.53 ms x1 (budget 99.6; margin +20.07; saving vs Open 28.12); Open-visit share 0.4704, |S| 0.5161 m, pieces 0.4737 m [234 pivots]
TILE 2.84, PIECE 5.92, Vn = L1 MLP 0.67 + word_copy_le16 0.52
  LP min body = 76.03 ms x1 (budget 99.6; margin +23.57; saving vs Open 31.62); Open-visit share 0.4359, |S| 0.5161 m, pieces 0.4411 m [213 pivots]
ALLOWANCE: TILE 1.33 = one L2 MLP hop (P9.3 rejects), PIECE 5.92, Vn 3.162
  LP min body = 60.11 ms x1 (budget 99.6; margin +39.49; saving vs Open 47.54); Open-visit share 0.0, |S| 0.0456 m, pieces 0.0033 m [221 pivots]
ALLOWANCE: TILE 1.33, PIECE 5 (P10.2 record-only), Vn 1.19
  LP min body = 56.88 ms x1 (budget 99.6; margin +42.72; saving vs Open 50.77); Open-visit share 0.0, |S| 0.0802 m, pieces 0.0053 m [237 pivots]
break-even TILE (hybrid LP body = 99.6) at PIECE 15.0, Vn 3.162: 11.69 ns per piece-step
break-even TILE (hybrid LP body = 99.6) at PIECE 20.0, Vn 3.162: 11.59 ns per piece-step
break-even TILE (hybrid LP body = 99.6) at PIECE 5.92, Vn 3.162: 11.93 ns per piece-step
break-even TILE (hybrid LP body = 99.6) at PIECE 5.92, Vn 1.19: 13.52 ns per piece-step
```

The hybrid optimum covers ~51% of points with rigid towers (start in I-space, widths 2-15, lengths 17-2047
Phi-steps): w occurrences of one long word travelling together, i.e. repeats copied instead of walked.

### C8. Natural tower-aligned stopping sets priced as hybrids (`hybrid.py`)

S_c skips rows that arrived co-travelling (both pairs Bk < c kept); T_c keeps group starts and the block before
each break. Prices [TILE, PIECE, Vn]; raw `out/hybrid8.jsonl`:

```
blocks [22, 77, 165, 202, 240, 297, 351, 411]  m = 897,851; all-Open hybrid body = 107.65 ms
  S_2   |S| 0.4111 P 0.4041 width 1.017 tiles 1.9355 open-visit S-points 0.3162 m | body [2.84,15.0,3.162]  187.8  [2.84,5.92,3.162]  165.6  [1.33,5.92,3.162]  112.9
  T_2   |S| 0.5190 P 0.4658 width 1.114 tiles 1.5058 open-visit S-points 0.4761 m | body [2.84,15.0,3.162]  119.9  [2.84,5.92,3.162]  113.7  [1.33,5.92,3.162]   88.6
  S_4   |S| 0.5171 P 0.4567 width 1.132 tiles 1.8412 open-visit S-points 0.4736 m | body [2.84,15.0,3.162]  155.4  [2.84,5.92,3.162]  145.3  [1.33,5.92,3.162]  104.7
  T_4   |S| 0.5634 P 0.4781 width 1.178 tiles 1.4583 open-visit S-points 0.5338 m | body [2.84,15.0,3.162]  113.9  [2.84,5.92,3.162]  109.9  [1.33,5.92,3.162]   88.4
  S_8   |S| 0.5926 P 0.4769 width 1.243 tiles 1.7421 open-visit S-points 0.5697 m | body [2.84,15.0,3.162]  141.2  [2.84,5.92,3.162]  135.9  [1.33,5.92,3.162]  102.5
  T_8   |S| 0.6164 P 0.4884 width 1.262 tiles 1.4107 open-visit S-points 0.5984 m | body [2.84,15.0,3.162]  110.0  [2.84,5.92,3.162]  107.6  [1.33,5.92,3.162]   89.4
  S_32  |S| 0.7247 P 0.5045 width 1.437 tiles 1.5428 open-visit S-points 0.7181 m | body [2.84,15.0,3.162]  125.7  [2.84,5.92,3.162]  124.2  [1.33,5.92,3.162]  102.3
  T_32  |S| 0.7315 P 0.5078 width 1.441 tiles 1.3048 open-visit S-points 0.7252 m | body [2.84,15.0,3.162]  106.2  [2.84,5.92,3.162]  105.4  [1.33,5.92,3.162]   93.6
```

Natural selections keep induced pieces at width 1.0-1.44: towers do not land as blocks; best realised body
106.2 ms (T_32) saves 1.45 ms against Open's 107.65, below the 8.05 bar.

## Charged budget

Scale m_x1 = 26,567,581, n_x1 = 209,697,662 (prices s1). Hole: the two-coordinate object is exactly Open's
ThinQ+Bands (bands G with words + thin queues Q), so every construction is priced against **ThinQ+Bands ->
Output, budget 99.60 ms pf** (replaced 107.65 = wiring 8.99 + chase 38.07 + spell_settle 60.43 + rle1/crc 0.16).
Equivalently Links->Output 90.61 + Open's wiring 8.99 (a construction that replaces the wiring), and Runs->Output
180.85 = 99.60 + 81.25 (Open's pass1 33.41 + arena 8.82 + elimination 29.35 + seal 9.67, unchanged).

Prices: STEP 4.50 elim_step_l2_v6 (i9p:5019; realised elimination stage 11.00, prices s3); rule open 1.33
rand_hop_mlp_open_l2 (i9p:4961); 12-B rule record 0.204 (word_copy_chunk32_byte 0.017, i9p:4989); long leaf 9.43
(release-prices:43); copy 0.52 word_copy_le16 (i9p:4975); chase 1.433, wiring 0.338, spell 1.729 per visit
(stage table s3; spell = spell_settle 2.275 - settle share; spell base 1.121 from the s3 count weights); settle
14.50 (s0); wire_band 8.65 (i9p:5082); pass1_thin_run 0.86 (i9p:5167); radix_pass_8b 4.1 (i9p:5118);
interval_isect 7.4 (i9p:5089); L1 MLP 0.67 (i9p:4954); Open marginal visit 3.38 (s0).
**P9/P10 realisation applied:** an interval-walk event (Rauzy step, tile) is priced at the realised exact AVX2
2.84 ns/lookup (principal P9.3) and a piece/band record at the realised per-band control 15 ns (P10.2 low end of
15-20, plus ~5 ns of records not charged). CONDITIONAL allowances, labelled where used: TILE = one L2 MLP hop
1.33 (i9p:4961) and PIECE = seal floor 5.92 (s3 floors) or 5 ns record-only (P10.2): both are rejected by
P9.3/P10.2 for interval-walk events and band records.

Full pricer output `out/price.txt`:

```
== A. Two-phase Rauzy induction (alternating G and Q), ThinQ+Bands -> Output, x1 ms pf ==
LB = steps x 4.50 + rules x 0.204 + opens x 1.33 + long leaves x 9.43 + repeats x 0.52 + residual chase W x 1.433 + settle;
     short/empty leaves charged 0 (favourable). REAL uses 11.00 ns per step (Open's own elimination stage).
  DI   W=m    steps 0.5489 m: steps   65.6 | LB body  152.7 vs 99.6 -> margin   -53.1 | REAL  247.4 | +Open constr  233.9 vs Runs->Output 180.85
  DI   W=m/4  steps 1.0368 m: steps  124.0 | LB body  198.7 vs 99.6 -> margin   -99.1 | REAL  377.8 | +Open constr  280.0 vs Runs->Output 180.85
  DI   W=1    steps 1.2419 m: steps  148.5 | LB body  221.4 vs 99.6 -> margin  -121.8 | REAL  435.9 | +Open constr  302.7 vs Runs->Output 180.85
  ID   W=m    steps 0.5517 m: steps   66.0 | LB body  156.8 vs 99.6 -> margin   -57.2 | REAL  252.1 | +Open constr  238.0 vs Runs->Output 180.85
  ID   W=m/4  steps 1.0408 m: steps  124.4 | LB body  203.1 vs 99.6 -> margin  -103.5 | REAL  382.8 | +Open constr  284.3 vs Runs->Output 180.85
  ID   W=1    steps 1.2468 m: steps  149.1 | LB body  226.0 vs 99.6 -> margin  -126.4 | REAL  441.3 | +Open constr  307.2 vs Runs->Output 180.85
  CH4  W=m    steps 0.5624 m: steps   67.2 | LB body  154.3 vs 99.6 -> margin   -54.7 | REAL  251.4 | +Open constr  235.5 vs Runs->Output 180.85
  CH4  W=m/4  steps 1.0702 m: steps  128.0 | LB body  204.4 vs 99.6 -> margin  -104.8 | REAL  389.2 | +Open constr  285.6 vs Runs->Output 180.85
  CH4  W=1    steps 1.2753 m: steps  152.5 | LB body  227.1 vs 99.6 -> margin  -127.5 | REAL  447.3 | +Open constr  308.4 vs Runs->Output 180.85
  CH64 W=m    steps 0.5555 m: steps   66.4 | LB body  153.3 vs 99.6 -> margin   -53.7 | REAL  249.3 | +Open constr  234.6 vs Runs->Output 180.85
  CH64 W=m/4  steps 1.0636 m: steps  127.2 | LB body  204.5 vs 99.6 -> margin  -104.9 | REAL  388.1 | +Open constr  285.7 vs Runs->Output 180.85
  CH64 W=1    steps 1.2631 m: steps  151.0 | LB body  226.1 vs 99.6 -> margin  -126.5 | REAL  444.2 | +Open constr  307.4 vs Runs->Output 180.85
  best LB body 152.7 ms (DI at W=m): every checkpoint fails ThinQ+Bands->Output 99.60.
  Composition alone (DI to W = m, = Open's links as an IET): 0.5489 m steps = 65.6 ms at 4.50 ns vs Open's wiring 8.99 ms (x7.3).
  Marginal law below W = m: (steps(m/4) - steps(m)) / (0.75 m) = 0.651 steps per removed visit (DI); at LB step+open+rule
  3.93 ns per removed visit vs <= 3.38 saved (Open's marginal visit): every further visit removed loses money.

== B. Any stopping set S built by following itineraries (tiles), ThinQ+Bands -> Output, x1 ms pf ==
body = tiles x TILE + P_S x PIECE + |S| x (chase 1.433 + one word copy 0.52) + flat word bytes x 0.017 + settle 14.50
  D (Open tour, Q o G)           |S| 1.000 m tiles 1.098 m P_S 0.549 m: LB  193.0  REAL  405.9  (budget 99.6; margin LB  -93.4)
  I (G o Q)                      |S| 1.000 m tiles 1.103 m P_S 0.551 m: LB  194.2  REAL  408.1  (budget 99.6; margin LB  -94.6)
  D<m/2 u I<m/2 (CH2)            |S| 1.000 m tiles 0.954 m P_S 0.344 m: LB  155.2  REAL  299.3  (budget 99.6; margin LB  -55.6)
  D<m/2 (DI residual m/2)        |S| 0.500 m tiles 1.244 m P_S 0.301 m: LB  133.5  REAL  276.2  (budget 99.6; margin LB  -33.9)
  D<m/4                          |S| 0.250 m tiles 1.346 m P_S 0.155 m: LB  101.4  REAL  202.9  (budget 99.6; margin LB   -1.8)
  I<m/2 (ID residual m/2)        |S| 0.500 m tiles 1.283 m P_S 0.314 m: LB  137.6  REAL  285.7  (budget 99.6; margin LB  -38.0)
  non-literal rows, D            |S| 0.189 m tiles 1.360 m P_S 0.084 m: LB   87.3  REAL  167.7  (budget 99.6; margin LB  +12.3)
  long rows (>16 B), D           |S| 0.068 m tiles 1.576 m P_S 0.043 m: LB   82.7  REAL  159.1  (budget 99.6; margin LB  +16.9)
  run heads, D                   |S| 0.550 m tiles 1.992 m P_S 0.549 m: LB  203.3  REAL  451.9  (budget 99.6; margin LB -103.7)
  G-piece starts, D              |S| 0.023 m tiles 2.000 m P_S 0.023 m: LB   93.5  REAL  180.7  (budget 99.6; margin LB   +6.1)
  random 1/2, D                  |S| 0.500 m tiles 1.883 m P_S 0.454 m: LB  181.6  REAL  396.8  (budget 99.6; margin LB  -82.0)
  random 1/4, D                  |S| 0.250 m tiles 1.974 m P_S 0.243 m: LB  139.0  REAL  293.1  (budget 99.6; margin LB  -39.4)
  random 1/16, D                 |S| 0.062 m tiles 1.999 m P_S 0.062 m: LB  101.7  REAL  201.0  (budget 99.6; margin LB   -2.1)
  non-literal D u literal I      |S| 1.000 m tiles 1.088 m P_S 0.522 m: LB  188.1  REAL  392.4  (budget 99.6; margin LB  -88.5)
  non-literal I                  |S| 0.189 m tiles 1.424 m P_S 0.099 m: LB   92.5  REAL  179.9  (budget 99.6; margin LB   +7.1)
  best LB with |S| < m: 82.7 ms (long rows (>16 B), D) > 99.6.
  Rigorous floor for |S| < m from B3 (tiles >= C - |S| + P_S, P_S >= 1): body >= TILE x (C - |S|) + 1.953 x |S| + settle;
    at TILE = 1.33: min over |S| in [0, m] = 53.4 ms (P_S, words and long leaves uncharged)
    at TILE = 2.84: min over |S| in [0, m] = 74.0 ms (P_S, words and long leaves uncharged)
  i.e. the pure bound needs the measured P_S / widths to close at TILE_LB; at the realised TILE it closes alone only
  together with Open's visit content: see the verdict for the scoped statement.

== C. Composed maps harvested on top of Open's paid elimination (item 3) ==
  composed (Psi^2 strip-map) rows 0.0336 m -> saving ceiling with FREE composition and FREE words = 3.02 ms < bar 8.05
  even all successor-deterministic rows (0.0974 m, not translations) = 8.75 ms ceiling (needs per-row composition anyway)

== D. Depth coordinates: doubled tour links2 = C_2 o G_2, G_2 = Psi^2 D -> I_2 = G' o G (0.1121 m pieces) ==
  saving ceiling: m/2 visits x (chase 1.433 + spell 1.73) = 42.0 ms (links2 replaces links: wiring itself nets 0)
  costs >= C_2 = I_2 order 16.2 (0.4777 m I->I2 conversion pieces x pass1_thin_run 0.86, i9p:5167, + m x 0.2) .. 108.9 (radix_pass_8b 4.1, i9p:5118)
        + G' = band map of LF(R) (Psi in I -> I2, 0.1026 m pieces) records at seal floor 5.92: 16.1 (its elimination uncharged)
        + G_2 records 0.1121 m x 5.92 = 17.6 (realised per-band control 15 ns, P10.2: 44.7)
        + extra wire_band 8.65 (i9p:5082) on the (0.1121 - 0.0232) m additional bands: 20.4
  = >= 70.4 ms vs ceiling 42.0: net <= -28.4 ms (G_2 records alone at the realised price 44.7 > ceiling).
```

| construction (item) | charged body ms x1 | vs 99.60 | allowance status |
|---|---:|---:|---|
| Rauzy alternation, best order/width (DI, W = m), LB prices | 152.7 | -53.1 | fails even at LB |
| Rauzy, marginal visit removal below W = m | 3.93 ns per removed visit | vs <= 3.38 saved | loses money |
| any stopping set, itinerary-built pure tour (exact LP) | >= 105.07 (realised); >= 100.70 (PIECE 5.92, V 1.19) | -5.47 / -1.10 | IMPOSSIBILITY at TILE 2.84 |
| same, ALLOWANCE TILE 1.33 | >= 56.85 | +42.75 | rejected by P9.3 |
| best measured family (long rows), realised | 159.1 | -59.5 | tiles alone 118.9 |
| hybrid (Open visits + itinerary pieces), LP ceiling | >= 80.24 (towers given free) | +19.36 | break-even TILE 11.69 ns |
| hybrid, best natural tower-aligned set (T_32) | 106.2 | -6.6 | saves 1.45 < bar |
| harvest of composed strip maps (item 3), free composition | saving <= 3.02 | < bar 8.05 | identification 6.1 ms (7.4 x bands) |
| doubled tour in mixed depth coordinates (D -> I_2) | net <= -28.4 | - | G_2 records alone 44.7 > 42.0 ceiling |

## Verdict

**STOP (scoped, cost bound), with IMPOSSIBILITY sub-results.** Changed premise against census-tour 4.1 /
stops-ledger B (DE:25/26/135/145: compositions over R- or q-ranks, doubling): here the non-self-map pair (G, Q),
the two-phase IET it defines, the depth coordinates I_1..I_8, and Open's elimination by-products.
1. **Item 1 (rigorous + exact counts).** The pair has p_G + p_Q = 0.570 m pieces, more than links (0.549 m). For
   Psi^k (k = 1, 2, 3, 4, 8) the cheapest pair is always D -> I_k (0.023, 0.112, 0.248, 0.520, 0.713 m) and it
   is not iterable; every self-coordinate form has >= 0.511 m pieces and grows with k; by B2 any factorisation
   through any intermediate order pays >= P_DD + 1. Compositions only add pieces.
2. **Item 2.** Alternating G and Q by Rauzy induction = composition at one step per refinement cell (0.549 m
   steps to reach links) followed by R1's pir: >= 152.7 ms vs 99.60, STOP. For ANY stopping set S of Phi, an
   itinerary-built tour costs >= 105.07 ms at realised prices (exact LP, 8 blocks; >= 100.70 even with seal-floor
   records and L1 visits): **IMPOSSIBILITY** for that class. Natural stopping sets have induced-piece widths
   <= 2.91 (15 families, Rauzy residuals) and cost >= 159 ms.
3. **Item 3.** No rule or composed map from the paid elimination spans a visit (B4); maps composed afterwards
   through Q cover 0.0336 m rows: <= 3.02 ms with free composition, below the bar and below their own
   identification cost: STOP.
4. **Residual, routed (not a two-coordinate mechanism):** hybrid tours that keep Open's visits and replace only
   rigid towers (repeats walked in parallel) have an LP ceiling of 27.41 ms saving at realised prices IF the
   towers are given (break-even 11.69 ns per tower-step); natural tower selections realise <= 1.45 ms. This is
   the retained-set / copy class (R3 adaptive-retained-set M1/M2 STOP; R4 feasibility-envelope F2 open with no
   constructor). For itinerary-built towers the LP caps that class inside ThinQ+Bands->Output at <= 27.41 ms,
   below the 69.74 ms 10 GB/s requirement (composition reuse could lower the per-step price; not bounded here).
Scope covered: coordinates D, I_1, I_2, I_3, I_4, I_8 (all pairs, k = 0-4, 8); every stopping set of Phi for
itinerary-built tours (pure: closed; hybrid: ceiling); right-end Rauzy in DI/ID/CH4/CH64; retained subsets A in R
(5 families); the elimination's end state (theorem). Not covered: composition-DAG constructions other than
right-end Rauzy in those 4 orders (reuse can beat tile counts), coordinates outside the LF^j family, and blocks
outside the 8 (the pure-LP margin is 1.1-5.5 ms, thinner than the bar, so sampling matters).

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction
IDS="$(cat out/blocks.ids)"     # 22 77 165 202 240 297 351 411
python3 pieces.py out/pieces8.jsonl $IDS && python3 agg_pieces.py out/pieces8.jsonl > out/pieces8.summary.txt
for o in DI ID CH4 CH64; do python3 twophase.py $o out/twophase-$o.jsonl "m,m/4,1" $IDS; done
python3 tiles.py out/tiles8.jsonl $IDS && python3 agg_tiles.py out/tiles8.jsonl > out/tiles8.summary.txt
python3 byproducts.py out/byproducts8.jsonl $IDS > out/byproducts8.summary.txt
python3 subsets.py out/subsets8.jsonl $IDS > out/subsets8.summary.txt
python3 zk.py out/zk8.jsonl $IDS > out/zk8.summary.txt
python3 cells.py out/cells8.jsonl $IDS > out/cells8.summary.txt
python3 cells2.py out/cells2_8.jsonl $IDS > out/cells2_8.summary.txt
python3 lpbound.py; python3 lpbound2.py; python3 lpbound3.py      # out/lpbound{,2,3}.txt
python3 hybrid.py out/hybrid8.jsonl $IDS > out/hybrid8.summary.txt
python3 price.py                                                  # out/price.txt
```
Each script runs in < 30 s on this VM (lpbound3 break-even search ~30 s); numpy only.
