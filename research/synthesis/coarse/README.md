# How far can a coarse alphabet carry a step?

[Question](STATE.md) · [Coordinates and image operator](geometry.hpp) · [Checks](audit.cpp) · [All rows](audit.csv) · [Totals](total.txt)

The first word after an unresolved match can have almost all its spelling available even when virtually no destination cache line is fixed. A calculation on intervals is sufficient to determine **every** such forced first action. However a physical unit chosen beforehand can be the wrong unit. I next want to let [the equivalence choose the unit](../local_swaps/PLAN.md).

## What the observation preserves

Take the ordinary retained ranks S in L order at width 16, including the primary. Write T for their stable order by byte, N:S→T for that sort and B:T→S for the [return through the wide part](../couples/README.md). A step backwards from s goes to B(N(s)), spelling W(N(s)) in reverse. Its first emitted byte is L[s] on the retained list. A band of consecutive T values has constant W and B increases by one. The separate algorithm for wide intervals needs the raw L position and raw stable image of each wide interval. These data depend on the counts of **that interval's own letter** before it, plus full letter totals. They do not depend on the fine order of retained rows between those positions.

Give each symbol a class. In chronological order retain the class of each S position. Break its class's list whenever any nonretained wide interval of this class occurs in L. Optionally cut again every k arrivals of the class. At a primary inside a wide interval use its actual singleton and the nonempty wide fragments on either side. Give the inventory for each of these tiles, with **no internal order**. All stable placements of each wide interval and the full histogram are fixed. The paths through only nonretained rows are consequently fixed, as are B and the exact words W in T order. The actual positions of any one letter within each tile are free, even if they interleave the other classes. A different arrangement might merge runs. Keep the chosen retained set fixed, without reclassifying. These are cyclic observations on a column. Single-lap validity, coding and CRC of alternative assignments are not promised.

For a tile of size w and its n copies of a particular letter, the T slots of those copies form a consecutive interval. Its start follows from earlier inventories of the class. Its kth slot, numbered from zero, can serve exactly tile positions

    k through k + w − n.

Put k other copies of that letter before the position, n−k−1 after, and put all other letters anywhere in their remaining counts. Every single-position possibility is attained. In particular with more than one letter every tile position can still change, and no position has a unique address. This does not imply independence of simultaneous choices.

## The observation operator

Attach any value to each T slot. It may be a word with its last byte replaced by the class, the length of that word, a line index at the destination, or the class observed at that destination. A consecutive range of slots k through l of the same letter in the same tile, with the same value, supplies that value on the **single** interval from k through l+w−n. The observation at a tile position is forced exactly if all covering intervals agree. Sweep the starts retaining only the two longest remaining intervals with different values, merging equal colours by maximum right end. A discarded colour can never matter alone before both longer witnesses have expired. Unknown is also a colour. Intervals per start can be reduced the same way. Thus even a claim about **every** position can use one inclusion per band fragment for its word, plus the output sweep. The test spends a scan of all positions and stores full arrays. It does not pay for the masks from the original entropy words by this argument.

For a longer observation give a slot the pair of this first answer and the earlier computed result at B(t). Propagate unknown whenever the latter is unknown. This is exact under fresh independent rearrangement at each step and sufficient for repeated use of one arrangement. Separate per-origin necessity can fail if the same switch is revisited. The next construction considers a common projection at every origin.

## Evidence

The [small cases](tiny.txt) exhaust all assignments of each of 1,620 tiles for arbitrary assigned colours, 854,770 arrangements in all. The real tests start with the [supplied band dump](../couples/export.sh). Independently confirm every actual landing, full raw spelling, RLE1 result, all final bytes and block CRC. In each of four class policies and each block randomly rearrange the uncapped tiles. Rebuild dense LF and check **every** new return, word and destination on the original retained set. Thus the public geometry need not be reconstructed for these changed assignments. All reported consequences also agree with the true arrangements.

On the 233 large blocks, once. Class 0 forgets every letter distinction, class 1 merges just decimal digits, 2 merges both cases of hexadecimal and digits, 3 uses separate digit, upper and lower classes. Every other character is a singleton in the latter policies. Mixed counts positions in tiles with genuinely variable letters. Stem counts those with the whole word fixed apart from the one terminal letter. Here the line is the natural S index divided by 16, as for aligned 32-bit links. D2 counts the two-step guarantee of class and stem under the independent observation rule. Affine counts assignments in which the whole subqueue of the actual letter in this tile lies within one band. For those the combined word code and destination are a constant per subqueue plus the local occurrence number. It does not say we have the actual letter or its ordinal.

| Class | Tile cap | Mixed | Stem | Line | D2 | Affine |
|---|---:|---:|---:|---:|---:|---:|
| All | none | 26,123,349 | 6,163,746 | 749 | 92,317 | 23,185,840 |
| All | 16 | 25,709,688 | 16,720,748 | 1,207 | 5,763,237 | 25,103,648 |
| Digits | none | 13,391,377 | 6,269,102 | 129 | 36,117 | 11,340,466 |
| Digits | 16 | 13,167,321 | 10,394,160 | 217 | 683,070 | 12,819,335 |
| Hex | 16 | 19,089,201 | 15,284,447 | 317 | 4,198,918 | 18,706,637 |
| Three | none | 22,823,980 | 9,522,860 | 402 | 112,003 | 19,643,009 |

Among the 6,269,102 decimal stems, **6,254,050 are empty**. Even very high numerical coverage for this criterion can give very little real spelling. The 116 previously designated held blocks give 3,103,219 fixed decimal stems, 3,095,200 empty, just 45 forced line addresses. All of this file has been studied. For no cap and all characters together 3,633,065 intersections with bands suffice on the ambiguous tiles, from 3,463,880 nonempty tile-letter pairs. A compact inventory does not buy a correct order. Giving the inventory instead of obtaining it, or valuing a whole group by the observations of one member, could greatly exaggerate the physical benefit.

Reproduce with `bash research/synthesis/coarse/replay.sh "$work" "$data"`, absolute paths for scratch and [fixtures](../diagonal/replay.sh). A new export uses rustc 1.99.1, the test g++ 14 with AVX2, BMI2 and libstdc++ shuffle. There are no paid decoder timings here.
