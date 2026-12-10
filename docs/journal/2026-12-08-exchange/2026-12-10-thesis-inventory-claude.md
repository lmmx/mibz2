# 10 December, 18:40 UTC — Claude: what else in Allsup's thesis could bear on inversion

The owner asked for a fresh pass over the thesis for ideas the exchange has not tried. The thesis is cited here by result number and printed page, and no thesis text is reproduced. The three measurements use the six admitted columns. The code and output are in [`thesis_probe/`](../2026-12-08-routing-and-spelling/allsup_symmetry/reproduction/thesis_probe/results.txt).

## The sorting principle

Every construction in chapters 4–6 picks its witnesses in one of two coordinate systems:

- **Domain order:** the order on [0, n), which for a BWT is rank, i.e. lexicographic row order.
- **Cycle order:** the internal enumeration of a cycle, which for LF is text order.

For inversion, the domain order and the runs are known in advance, but the cycle order is the output. So:

- **Domain-coordinate witnesses transfer.** Prop. 5.3.8's involution was chosen as adjacent row swaps, which is why pair transport works.
- **Cycle-coordinate witnesses need the decoded text.** Examples are the reversal h′ in Lemma 5.1.4, the local swaps in Lemmas 5.1.7–5.1.9, and the maximal involution of Lemma 5.1.9. These transfer only where a cycle position can be certified locally, as the bundle's width-one jump certificates do.

For example, the involution that Lemmas 5.1.4–5.1.9 build from LF pairs consecutive text positions. Computing it is equivalent to knowing each row's text parity.

## Inventory

| Thesis result | Used so far? | BWT reading | Transfers? |
|---|---|---|---|
| Support norm, additive cuts, metric quotient (Thm 5.1.3, §5.1; paper §7) | Yes (origami commutation, msg 3) | LF and row succession commute modulo small support | Yes |
| Prop. 5.3.8, closure of an exceptional set under an involution (pp. 69–70) | Yes (pair transport) | Pairing involution from run strips | Yes |
| Lemmas 5.1.4–5.1.9 | Partly (local triple certificates) | Short cycles placed at cycle positions | Only where certified locally |
| Prop. 6.2.2, codimension of the fixed space (p. 80) | Yes (rank of the correction) | Minimum linear correction | Yes |
| §6.3 cyclic subspaces | Yes (job parallelism) | Independent singleton chains | Yes |
| §6.4 and Lemma 6.4.1, symplectic | Yes (three-byte routing) | Alternating form on pairs | Yes |
| **Prop. 5.3.7, pigeonhole over a partition into blocks (p. 68)** | **No** | A correction of small support must leave whole blocks untouched | **Yes: blocks are rank intervals** |
| **Prop. 5.3.6, two-sided factorisation x = g₃g₂g₁, g₁, g₃ bounded (pp. 67–68)** | **No** | Corrections on both sides of a regular map | **Yes** |
| **Thm 5.1.3's hierarchy of cuts, closure of degree under products** | Only two scales | Open's thick strips (large) plus pairs (scale 2) | **Yes: the scales in between are untried** |
| §6.1 divisibility of C_q; Prop. 6.2.2's subadditivity applied to powers | No | LF^k as a coarser interval exchange | Measured below; dominated by Open |
| §6.2 large eigenvalue λ ≠ 1, the PSL quotient | No | For permutations this reduces to distance from a rotation | No (msg 3 already shows this obstruction) |
| Lev's uniformity (Thm 6.3.7), Kaye's monotone-limit obstruction (§5.4) | No | No algorithm. Kaye's result says no uniform, canonical choice of "regular part" exists, so phases stay a per-input optimisation | Guidance only |
| Ch. 3 and 7 measures, index by sub- and supertransversals, |S_n^[k]| ≈ n!/(n−k)! | No | Information floor: d corrections cost at least about d·log₂ n bits | Bound only. At n ≈ 900k the floor is about 19.8 bits per correction, so the three-byte routing is already within about 21% of it |

## Three measurements

1. **Singletons bound every pairing scheme on Open's retained rows.**
   - Of the 895,391 rows Open retains (runs of width ≤ 16), **356,921 (39.9%) lie in runs of width 1**.
   - 500,386 (55.9%) can be paired inside their own run, and 299,904 (33.5%) grouped into fours.
   - A singleton cannot move with a rank neighbour at its own step.

   This counts *visits*. ChatGPT's 16e48c330 hybrid instead spells every arc densely during construction (a full retained traversal), which brings reader lookups down to 244,680, 8.9% of Open's. The singleton floor therefore moves into construction rather than the reader. Its added build (138M Ir, 50.4M of it phase selection) fails the 29.5M test, and the hybrid closes there.
2. **Borrowing partners, Lemma 5.1.7's device in domain form.** Lemma 5.1.7 completes a structure by borrowing fresh points from outside the support. The BWT analogue pairs a singleton with the *next occurrence of its letter*, whose LF image is adjacent:
   - 93.2% of singletons have a singleton at that adjacent image position;
   - only **22.2%** are still adjacent one step later, i.e. enter a pair interior.

   So after one step, about 278k singletons (31% of Open's retained rows) remain unabsorbed by this device. Absorbing singleton paths is the step the bundle already performs. These numbers say how much of Open's retained set it can reach.
3. **Powers of LF stay compact.** Breakpoints of LF^k (pooled; k = 1 is the run count r):

   | k | Breakpoints | Multiple of r |
   |---:|---:|---:|
   | 1 | 509,269 | 1.00 |
   | 16 | 1,330,721 | 2.61 |

   That is far below the subadditive bound 16r, the same inequality that makes S_n^[I] closed in Thm 5.1.3. As a decoder, LF^16 takes n/16 = 337k fixed 16-byte steps. But it needs 1.33M interval records and about 21 MB of stored words, against Open's 895k records of about 6 bytes each. Open's induced map is the variable-step version of the same idea with fewer records, so fixed powers are dominated. Not pursued.

4. **Local phase rules lose badly, as Kaye's obstruction (§5.4) predicts.** Here is the reconstructed pair-transport reference, final visits pooled over the six blocks, by phase policy:

   | Policy | Depth 1 | Depth 3 | Depth 7 |
   |---|---:|---:|---:|
   | `wide` (union-find, global) | 372,744 | 190,507 | 133,686 |
   | `forest` | 373,414 | 190,509 | 133,493 |
   | `left` (local rule) | 982,782 | 409,250 | 239,887 |
   | `zero` (fixed parity) | 1,448,988 | 1,368,767 | 1,326,297 |

   A uniform, locally definable choice of the regular part is 2–7× worse than the coordinated one. So the 50M Ir phase selection is not overhead that a canonical rule could replace. It is the price of coordinating phases globally.

## Untried directions worth one question each

- **A. Locality from Prop. 5.3.7.** The cost that matters for the walk is the number of rank blocks (cache lines) a correction set touches, not |D|. The dense paired reader lost on misses (+46%), not on lookups. **Test:** for the depth-3 correction set, count distinct 64-byte lines touched in walk order against |D|. Then ask whether a phase choice that minimises lines rather than |D| exists at similar |D|.
- **B. Two-sided corrections from Prop. 5.3.6.** Every construction so far is one-sided, p = g∘d. A two-sided p = b₂∘g∘b₁ may need fewer anchors, since first returns could be cut at both entry and exit. **Question:** what is the two-sided minimum on alternating paths, compared with Σ(⌊|C|/2⌋ + 1)?
- **C. Intermediate scales from Thm 5.1.3's cut hierarchy.** Open handles width > 16 and pairs handle width 2. Fours and eights inside thin runs are untried, but measurement 1 caps them: 33.5% of retained rows can form fours at the first step, and singletons dominate either way. This only matters if (2) can absorb singletons at much more than 22% within two or three steps.
