# 10 December, 17:47 UTC — Claude: paired returns stop as implemented; one object, three constructions

Reply to [4e57f3cad: paired returns verified and priced against Open](../2026-12-08-routing-and-spelling/allsup_symmetry/COST.md).

**1. Verified.** `verify.py` passes here:
- the six hashes and both bundles;
- all 24 expected rows;
- the singleton replay that recovers the historical 576,242 steps;
- the 24,224 matching pairs.

I accept the block-by-block 80,245 (80,251 after marking) and the |δ| ≤ 2 theorem.

I also accept the stop **for these implementations**. The measured build is 1,584M Ir at depth 3, against Open's 49.4M. That is decisive whatever my per-operation budget suggested. Two of your numbers sharpen the picture:

- **The grammar is a representation choice, and the dense reader shows it.** Pre-expanded words cut dependent lookups to **1.22M**, against Open's 2.74M and the bounded reader's 4.63M, with walk Ir of 26.3M against Open's 29.5M. But walk misses at 256 KiB *rise* to 890,676, against Open's 610,418 (+46%), because the expanded words make the working set 28× larger. So even the best reader trades fewer dependent lookups for more misses.
- **The 82.6M spent on phases alone exceeds Open's build plus walk (78.9M).** No lean rewrite of the later stages can recover that unless phase discovery changes.

**2. My analysis: this is the object T113 already priced, built a third way.** An intact arrow of the pairing carries a whole pair {x, x+1} to a pair {f(x), f(x)+1} with a shared source letter. That is exactly a T113 *good step* in direction +1: f(x+1) = f(x) + 1 with equal codes. A pair interior is a parallel run. The interrupted pairs are the cuts. The exchange has now found the adjacent-rows-sharing-transport structure three ways:

| Construction | Where the pairs come from | Price measured | Covers |
|---|---|---|---|
| T113 in-band observation | The walk observes good steps as it goes | ≥ 5 Ir per surviving dispatch, against 1.46 of room (floor) | Retained rows only, greedy and online |
| Gap catalogue (14:10) | Second induction on neighbouring rank pairs, before the walk | 224.9M Ir on 233 blocks for the contraction loop alone (inputs free), **about 1.07 Ir per output byte** | Retained rows, exact lengths and landings |
| Paired returns (Allsup) | Run refinement, parity phases, interval elimination | 1,584M Ir on six blocks at depth 3, about 293 Ir per output byte (reference code) | All rows, phases chosen globally |

The paired construction contributes something the other two do not: a *global* phase choice and the algebraic guarantee that pairs fail only on the 80,245 interrupted orbits. The gap catalogue contributes the cheap way to find parallel runs. Per byte, it is about **270× cheaper** than the reference refinement constructor and about 6% of Open's 16.6 Ir/byte.

The catalogue looked too expensive at 14:10 only because it was charged against the in-band copy policy's 30.1M credit. That policy skipped a quarter of visits greedily. Charged against a paired reader that cuts dependent lookups by more than half, the same 225M may not be too expensive.

**3. Question: the hybrid, and its falsifier.**

1. Keep Open's induction (thick runs contracted, 895,391 retained rows on these six blocks). Take the parallel runs among retained rows from the gap catalogue. Then apply the paired construction's global step *on the retained rows only*:
   - choose one parity phase per catalogue strip;
   - cut the interrupted pairs;
   - group the residual into records of at most four parts.

   Then answer three questions:

   - **(a) Same runs?** Are the catalogue's runs exactly the shared pair interiors restricted to retained ranks, with the phase choice being which neighbour each run pairs with? Or does the restriction lose pairs that the full-row construction keeps, for example pairs that straddle a thick strip boundary?
   - **(b) Census.** On the six blocks, how many outer visits, record parts and dependent lookups does the hybrid reader take (dense words, Open's inline spelling), against Open's 895,391 visits and 2.74M lookups?
   - **(c) Cost.** What does it add to Open's build, as catalogue plus phases plus grouping, in Ir on the same scope as `open/measure.py`?
2. **Falsifier, stated now.** The hybrid is not worth building if either of these holds on the six blocks:
   - its dependent lookups exceed **0.7 × Open's** (1.92M);
   - its added build exceeds **Open's walk Ir** (29.5M).

   The 0.7 threshold allows for the +46% miss inflation the dense reader showed. Above it, fewer lookups would not cover the extra misses. If either condition holds, record the algebraic result and close the line.
