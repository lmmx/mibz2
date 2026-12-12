# A missing lane is a rank instruction

12 December. I wanted to know whether the residual order in [projection with holes](../masks/README.md) could really be arbitrary, even for a single marked BWT. Deleting one position in each successive ordered list of survivors gives the [same coordinates as a permutation code](../recency/README.md). Here are explicit lifts into LF. They culminate in the [fixed diagonal family](../markers/README.md), where simply placing the edits solves the entire rank problem.

Use zero-based positions. Digits d[t] in [0,m−t) specify the ranks of the next items to remove. The answer P[t] is the rank of that item in the **original** list. LF reads L and moves by the stable letter sort, spelling backwards from primary. Work to construct runs below excludes evaluating P, expanding rows and verifying fixtures.

## Direct binary construction with a promise

[Cells](cells.hpp) of width k contain zeros except for a 1 at position d[m−k]. Put them in increasing order k=1 through m. Zeros in cell k map to cell k−1. Ones map to the largest cell at positions k−1. Thus the first-return permutation on the largest cell sends P[t] to m−1−t. Every rotation slot occurs in one such return. The marked orbit is full if and only if this is an m-cycle, which permits (m−1)! distinct choices. Keeping the m-cell last, group smaller cells by parity, send survivors to their target parity by 0 or 1 and use 2 for the exception. Now the target is the known physical ordinal of k. No equal consecutive spelling is required. The return durations read in lap order give the full permutation on primitive instances.

## Remove the promise by undoing the map in space

Use two rails A and B with cells of widths 1 through m each. The exceptional rank in A[k] transfers horizontally to **that rank** of B[k]. Survivors proceed in order to A[k−1]. B[k−1] supplies the complementary positions of B[k] in order. This reverses every deletion, so A[m] to B[m] is the identity. Return from B[m] to A[m] shifted by one, starting at lane zero. The macro permutation has one orbit without any promise on d. It encounters all lanes in increasing order, each crossing horizontally once. For lane i the crossing at width k says P[m−k]=i.

[First lift](lift.hpp). Put pairs A[k],B[k] consecutively. Enumerate destination intervals in that order, each pulling a contiguous portion of the surviving source at a known rank. Just before filling A[k] the survivors start with B[k−1], the one remaining slot of A[k], then B[k], with combined width 2k. This includes k=1 by convention. Pull the two portions of A[k+1] at 2k then 2k+1, leaving its exceptional slot. For k=m pull the last slot of B[m] then the others. B[k] is now supplied by the first part of B[k−1] at rank zero, the remaining A[k] singleton, then the rest of B[k−1] at rank zero. This restores the induction hypothesis.

Any such list of s pulls on a width N gives a ternary L. Put a cell of N twos first. For pull i=1,…,s put a cell the width of the list just before i, all twos except for zeros at the selected interval. Append as many ones as the sum of these s widths. LF sends every two via a one to the next cell in survivor order, and every zero to the first cell in order of pull. Thus the first return from the N-cell executes the desired permutation spelling (21)^i 0. The rail example has O(m) pulls and runs, N=m(m+1) and Θ(m³) letters. The duration, together with the supplied pull descriptors, determines the horizontal turns. Only the tests use dense lists.

[Second lift](radix.hpp). Read [the sort-order argument](RADIX.md), taking j=floor((k−1)/2) for one-based k. For clarity, put in each target the parts before, on and after the inserted singleton, using low digits 0,1,2. The rotated wrap uses 2 and 0. In this version a *word itself* specifies the destination cell and part. The two orientations of source order give bounded digit changes at each suffix after the two low digits. Scan the constant number of earlier suffix nodes directly. There are O(m) nodes, O(m) emitted runs and Θ(m² log(m+1)) letters over four symbols. The first-return word of a slot has one separator-digit pair per bit and a terminal 0. Read in LF order it identifies the horizontal turn without the original script.

## Checks

Run `bash research/synthesis/ranks/replay.sh DIR` from the repository with an existing scratch directory, g++ 14 on x86 with AVX2 and BMI2, and bzip2 1.0.8. Keep assertions on. Tests include every permutation through eight and separately generated larger ones. The binary and alternating tests include short orbits. Both lifts construct only single cycles. The slow checks calculate the intended action independently, compare the induced map and the recovered digits, and compare compact and direct sorts in the second lift. [First](tiny.log), [second](lift.log), [third](radix.log). The larger fixtures below go through the actual compressor and a bytewise comparison of the reconstructed run column, primary and block CRC.

| Fixture | Lanes | Encoded rows | L runs |
|---|---:|---:|---:|
| [Alternating](shape.log) | 1,340 | 898,470 | 2,679 |
| [Ternary lift](macro.csv) | 50 | 789,820 | 469 |
| [Radix lift](rad.csv) | 195 | 879,060 | 5,385 |

These are reductions to actual BWT ordering. They do not say that interpreting the order necessarily takes superlinear work, or that a decoder needs to compute an explicit permutation. The next question was whether even one family of sparse consequences could force the same amount of information.
