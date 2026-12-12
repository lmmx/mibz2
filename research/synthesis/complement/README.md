# The remaining inverse is a pair of lists of names

Independent synthesis · 12 December. [Construction](residue.hpp) · [Reader](program.hpp) · [Previous strict packets](../calls/README.md) · [Earlier incoming words](../../../docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md)

The induction need not choose a set of thin letters and take an entire first return to it. We can stop **inside** the ordered call structure. The unclaimed parts of larger definitions remain in the inverse, with their own common spelling. The exact next problem has two ordered lists with the same multiplicities. Their names match stably. The second list comes from a nesting of landings. There is no need to sort expanded words to discover this order, or to answer continuation queries for the narrow strips. The meaning of a word can be changed without changing the two lists.

## Make only the wider calls

Assume a single full lap at first, with a singleton at the primary. Work in LF order. At cutoff k≥1 build the [forward lists](../calls/forward.hpp) **only** at widths greater than k. Do not make or trace the narrow lists. Every processed head H gives a chain of equal-width strips. Each strip contributes a literal followed by zero or more calls to strictly wider heads. The next strip on the chain, if any, follows those calls. Each call from J into K gives one interval of width w(J) at a known offset in K. We will call that interval paid. The entries of non-head members are entirely paid by the preceding equal link. The primary is always narrow.

Expand the full list of one head as a tree of positions, writing the source first and then all its ordered subcalls. An equal successor can be treated as the last child. Each arc embeds the caller's positions in a disjoint range of the child. This holds even before any narrow calls exist, since the whole construction would partition the incoming ranges. Each position therefore has at most one parent among the paid calls. The common translation property gives a contiguous segment of the LF orbit in preorder for the subtree of a single root position. Each call sees the entire word of its target, including its last translation.

Unclaimed positions are exactly the roots of this forest. They are all the narrow positions, plus the unclaimed slots in the processed heads. The forest partitions the original letters. In particular, if a subtree ends at x, the next position LF(x) has to be another root. All internal positions have their LF predecessor inside the same subtree. This proves the induction even if an individual landing interval crosses many strips. For a head K of width h with total paid mass a, keep just h−a slots in the L list, consecutively at K in original strip order. Each spells the **same** entire word. Give every narrow strip its original positions. A prefix sum including the primary supplies the mark.

## The other order

The root landing of a head is always a full F strip or nested in a wider head's landing. To see this, take the final strip J in its equal chain. If J has no child calls, the landing is exactly F(J). Otherwise it is inside the landing of its final child K, at exactly the offset that J paid into K. Different incoming calls on K occupy disjoint intervals. Following the nesting upwards increases widths strictly. This constructs a second forest. These are intervals of **possible** landings, including positions not kept.

At each K sort the paid intervals by offset. In the gaps output the unclaimed positions of K as repeated names. In a paid interval that was a final child of a chain, recursively output that chain head's landing list. Skip every other paid interval. Indeed a non-final payment leads to another paid child or equal successor in the same expansion. The final one returns to the landing of its enclosing definition. Visit the F strips in order, putting narrow names directly there and invoking the second forest at its full F roots. Other processed F intervals have no remaining position. This gives exactly the F list, including the interleaving of narrow and wide names. No lookup of a narrow arrival or of an unassigned slot is needed.

The two lists now have the same multiplicities. Match a name's occurrences in order. This is already correct for distinct strip names, since all displacements inside a strip are translations. Give the names their forward spellings, reversing LF order. In the forward direction, read the F name at the current rank, emit its forward word and go to the matched L rank. One marked lap spells the original answer before finite RLE1 parsing. **Any equal spellings can share a name.** Every LF step is order-preserving on occurrences of a fixed symbol. A composition is therefore order-preserving on all positions following a given word, including between different original strips. This is why the arbitrary choice of names for equal words is immaterial when matching the two lists stably. The sorted arriving words alone also imply the inverse by the earlier theorem. Here the second list is an acquired operand, independent of a later output walk.

A periodic control takes d equal to the gcd of the L run widths. If the repeated rows have this multiplicity, the quotient divides widths by d and floors the primary by d. The original map preserves residues modulo d and follows the quotient on each residue. If the quotient is one full lap, repeat its spelling d times **without resetting** the finite RLE1 state. The tests exclude quotients with several remaining orbits.

## Evidence

[Audit](trial.cpp) · [Totals](report.txt) · [2,155 block and cutoff rows](actual.csv). Each comparison independently marks the covered slots on the original L, induces by the dense LF, and checks the two orders, the complete sequence of strip identities and the primary. The experiment starts with parsed runs and pays for both orders, the width layers, searches and receipt sorting. It is not a measurement of compressed input scanning.

| k | Wider strips | Heads | Paid proper calls | Narrow visits | Unclaimed wider visits | Residual visits | F fragments of wide names |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 4,291,207 | 1,969,841 | 2,585,353 | 10,856,914 | 4,798,388 | 15,655,302 | 2,066,268 |
| 2 | 2,688,640 | 1,088,194 | 1,800,750 | 14,062,048 | 4,604,300 | 18,666,348 | 1,213,532 |
| 4 | 1,814,401 | 737,803 | 1,251,275 | 17,067,418 | 5,301,424 | 22,368,842 | 859,010 |
| 8 | 1,285,970 | 519,468 | 897,608 | 20,398,894 | 6,152,975 | 26,551,869 | 618,345 |
| 16 | 755,025 | 339,800 | 547,448 | 26,576,381 | 8,183,843 | 34,760,224 | 431,134 |

At k=1 the unclaimed positions account exactly for the remaining 4,798,388 proper calls of the previous all-width grammar. This removes those lookups and the construction and traversal of unit chains from the compiler, at the price of extra residual visits compared with going all the way down to the original units. The wider calls still cost 13,165,979 interior comparisons. The landing forest has 1,069,319 roots and 900,522 nestings. Its maximum depth is 15. One head occupies up to 209 separate F fragments.

[Independent consumer](read.cpp) · [Counts](read.txt) · [4,310 block rows](read.csv). The reader gets only the two lists, dictionary and local mark. It builds a queue per name by prefix sums and stable counting and binds the second list through these queues. It emits on the forward orbit, checks the lap, parses RLE1, and compares all 209,700,196 bytes and each CRC. With sharing, the name and destination fit a single u32 on every block at all five cutoffs. Without sharing, one k=1 block uses the wider fallback. The link check also verifies every individual match against the geometric construction. [Synthetic](tiny.cpp) · [UBSan checks](tiny.txt). 99,480 programs, 13,543 full and 4,409 repeated-period cases, 1,890 unfinished RLE1 streams among these inputs.

| k | F runs before sharing | F runs after | L runs after | Active dictionary bytes before | After | Distinct names in use including bytes, after |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 2,627,758 | 1,076,830 | 12,395,012 | 62,888,252 | 39,652,853 | 445,877 |
| 2 | 1,361,256 | 686,679 | 13,254,152 | 35,861,624 | 23,824,552 | 286,148 |
| 4 | 941,551 | 517,195 | 13,872,600 | 21,112,107 | 14,953,495 | 223,184 |
| 8 | 672,868 | 384,268 | 14,236,059 | 12,661,749 | 9,363,111 | 170,509 |
| 16 | 469,371 | 283,738 | 14,645,660 | 6,355,839 | 4,809,389 | 129,487 |

Dictionary bytes here omit the 256 single-byte names, lengths, addresses, alignment, allocations, queue and code traffic. Even on the k=1 unshared compiler all head spellings total 68,341,879 bytes, so the active copy alone is not its cost. Sharing uses ordered maps on expanded words. It makes a physical claim especially unsafe. The field `increment` counts the sum after subtracting the shared forward prefix in every landing child. No prefix-sharing consumer is assumed. The reader and literal compiler are proof implementations. A better target may be the **choice of which calls to buy at all**, allowing different widths in different places in a single program.

Run `bash research/synthesis/complement/replay.sh "$w"` with an absolute path prepared by [fixture recovery](../diagonal/replay.sh).
