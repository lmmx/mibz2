# From unidentified move-to-front names to prefix counts and sparse output corrections

Independent synthesis, 12 December. Original Huffman symbols enter this experiment. All 431 checked blocks emerge as final bytes with exact CRC, without a full last column, a global resolved run list or an array of point links in the algorithm. Independent controls use all three where useful. The implementation is deliberately diagnostic. It still pays heavy interval elimination, more than six million local relations and an expensive lookup at each retained site. There is no throughput claim.

## An input chunk is already an operand

Use the [earlier symbolic MTF result](../../composition-probes/mtf-symbolic-chunks/README.md) that rank moves commute with renaming. Here we want the local *stable order*, so a chunk need never supply a list of resolved byte runs.

Split the Huffman tape between fixed groups of symbols, giving a nonzero move ownership of every following run digit. At the beginning only, a leading positive run selects the initial top slot without moving it. Subsequent chunks skip any leading digits owned to their left. Their left neighbors may need to read past their ends. Treat the end marker as a stopper. This pricing counts crossed digits and includes replay of the one chunk containing the primary. The [fixture reader](tape.hpp) assumes a valid Huffman stream and does not claim malformed bitstream behavior.

After d different incoming names have been touched, those d are at the front of the MTF stack, in decreasing order of last use. The rest are in original relative order. A rank r<d reuses the local name there. A rank r≥d introduces a new local name and records r−d as a deletion index in the untouched list. Both branches depend only on the rank instructions. At chunk closure, interpret the successive deletions on the incoming alphabet and prepend the d selected names in the final local order. Thus references to an incoming alphabet are paid per touched name, while a local move still occurs per literal. There is no lossless tiny general summary of arbitrary MTF permutations.

For each name keep its emitted mass, an increasing subset in the thin clock, and the starts of its heavy occurrences. A maximal run of at most 16 is thin. The primary is always thin, splitting a heavier run only at this exception. A heavy piece records raw local L start, width, local name and previous raw mass in that name. After binding, add two translations to get its global L and F starts. Link a whole local thin queue to the name's preceding queue. Its positions stay local. Composition with a third chunk agrees in both groupings because the untouched list, the output lists for each original name, and all three clocks (full, per name, thin) have the same result. The code binds sequentially and accounts for vector moves. It makes no parallel prefix performance claim.

[Receipt](ports.csv) on the 233 large blocks, 24,970,771 Huffman symbols excluding EOB, 15,141,602 maximal runs, 755,021 heavy pieces and 26,567,581 thin occurrences.

| Chunk symbols | Chunks | First touches | Live thin fragments | Boundary digits | Repeated run events at mark | Groups after joining |
|---:|---:|---:|---:|---:|---:|---:|
| 256 | 97,667 | 2,103,565 | 2,029,882 | 91,334 | 22,498 | 2,551,878 |
| 1,024 | 24,498 | 749,041 | 725,263 | 22,779 | 98,632 | 1,400,056 |
| 4,096 | 6,212 | 267,263 | 259,152 | 5,487 | 431,584 | 1,013,783 |

This separates global name selection from local rank moves. At 4,096 the naïve vector rotations shift 130,622,857 local indices and the deletions 14,302,809 incoming entries, before the repeated marking pass. The maximum local thin width is 7,800. The first [flow control](flow.hpp) uses local u16 lists. [Checks](verify.cpp) run all three chunk sizes and exhaust small marked columns with chunk sizes 1,4,17. The algorithm still knows the initial alphabet during binding. There is no assumed histogram at the start of a chunk.

## Arrows with holes

On the physical rank line, retain the thin **L** positions R in increasing order. Contract the heavy translations with all L and F complement intervals as open ports. The [earlier partial exchange](../diagonal/exchange.hpp) accepts this choice of ports. Its 2,668,970 compositions return ordered bands. A band with word W ending in a has consecutive source ranks x in R. Their next retained ranks T(x) are consecutive *ordinals in the incoming queue Q_a*, generally nonconsecutive physical positions in R. W is the heavy path followed by that last thin step. The empty heavy path is legal. Every full word has positive length. Check both total mass and the marked cycle. There is no need to rotate the marked row because it is a retained L position.

Now divide each local thin clock into charts of at most 64 sites. Each name records one target mask per chart it meets, assembled directly by OR of run ranges. A map from one chart to another is a pair (U,V) of equal-popcount masks, matching their selected positions in order. No per-occurrence packet is necessary. Intersect each band with the name's chart masks, also clipping at source chart boundaries. The [network](masks.hpp) uses those maps as the actual interpretation.

For (U,V) followed by (S,T) take A=V AND S. The composite is

    ( deposit(extract(A,V),U), deposit(extract(A,S),T) ).

Projection onto intersection ordinals and embedding into the other chart preserve order, so this is exactly partial function composition. Identity is the pair of full masks. Empty products may be discarded. Attach the concatenated word. Also attach a subset of input lanes whose paths encounter the primary strictly inside them. It is the first such subset restricted to the new domain, union the pullback of the second such subset **and of the primary at the join**. Check this bit on every jump. Closing after the advertised number of steps alone could miss an earlier return.

[Masked receipts](masked.csv) and [tests](masked.cpp) cover 853,776 small map pairs, 500,000 whole-word associativity probes and 144,330 tiny column/mark/power cases. All three powers emit exactly on all pinned blocks, with scalar final RLE1 in this control. Across the 233 large blocks there are 418,166 charts and 5,575,751 input target masks.

| Power | Maps | Singleton maps | Positions in maps of width ≥4 | Intersection tests to extend | Linear lookup probes during delivery |
|---:|---:|---:|---:|---:|---:|
| 1 | 6,221,659 | 1,592,529 | 20,070,822 | 0 | 211,920,832 |
| 2 | 13,925,217 | 9,731,572 | 10,914,552 | 66,419,321 | 228,840,235 |
| 3 | 16,342,218 | 12,887,190 | 8,890,860 | 126,143,655 | 178,255,538 |

Even ignoring the 64-bit masks' indexing overhead, a materialized square with two masks per map already uses over 222 MB per x1 in aggregate. Comparable raw 32-bit Open point links would use about 106 MB. The simple mask powers break up too quickly. This is a representation-specific result, and helped choose a different operation.

## Ask about a prefix without pairing the rows

The positive result uses the two **marginals** of a class of words. [Seat B](https://github.com/lmmx/mibz2/commit/08102209e) prompted the [value and address separation](../primitive/README.md). [Independent foundations](https://github.com/lmmx/mibz2/commit/0fcbf6c3d) has since sharpened the one-forward-stream address obstruction to a four-letter threshold. The following observation has random rank access to the local masks. It needs neither the point correspondence of R nor a rank/select index for the original column.

Let the sorted retained rotations be X_i. For a finite pattern u, let L(u) be the number of rotations strictly before its prefix interval. Each X_i is W_i followed by X_{T(i)}. Group by W. If w differs from u before either ends, all members contribute or none do. If u is a prefix of w they contribute none. If w is a proper prefix of u, write u=wv. Only the **number** of T destinations in this class below L(v) is needed. Call the count function for a class B_w. This is a terminating recurrence on shorter tests. It also works on equal rotations with the ordinary stable interpretation.

For u=a^k c put L_k(c)=L(u). L_0 is the histogram prefix of first letters. For k≥1 the fixed part comprises words whose first letter is below a, words starting with a shorter positive a-run and then a byte below a, and words longer than k with the first k letters a and next letter below c. The remaining sum is

    Σ_{d=1..k} B_{a^d}( L_{k−d}(c) ).

The only ambiguous words are pure powers. B_{a^d}(z) is one rank of Q_a at z, then a rank over the union of ordinal intervals where the entire band word is a^d. [Implementation](marginal.hpp) charges prefix counts, segment lists and binary searches in chunk headers, masks and these ordinal unions. It builds no point permutation. This is a generalization of backward extension with one-letter words.

Compose word lengths, initial run, first different byte, terminal run and all completely covered five-byte tests once per heavy production. A five-byte test becomes internal at the first join spanning its entire window. The cross tests at a binary join use at most four suffix lengths. Append the thin terminal as another join. The remaining candidates have a first seam after s of the four repeated letters, including s=4 if only the count is across that seam. Set k=4−s. In Q_a take the rank interval of continuations starting with a^k. For k>0 its endpoints are the ranks at L_{k−1}(a) and L_{k−1}(a+1). For k=0 take the whole queue. Intersect with suffix-qualified bands and binary search the colour using ranks at L_k(c). This reports only (source,offset,repeated byte,count value) for each hit.

Check the primary and possible conflicts by going **backwards** up to four encoded sites. A candidate that can follow another at distance 1 through 4 begins with that earlier candidate's count byte. This is a necessary condition since the earlier count lies among the follower's four letters. Use it to restrict checks after clipping at the primary. A backward crossing of a word boundary searches for the incoming letter with a rank increase at that row, then inverts its ordinal in the band. This is explicitly priced. Resolve the nearest conflict and greedily consume five positions in each path. Refuse missing components, unfinished tokens or incomplete coverage. Only after discovery form the one-step masks for delivery, reusing the same paid heavy grammar.

At each selected start emit a^b in place of its one letter. The subsequent ordinary letters complete a^(b+3)b. Translate a single correction at relative offset b+3 to the output and replace that last byte by a. This works for b=0 and for arbitrary word cuts. The final byte is checked by the same CRC as all other bytes. There is no RLE1 state at a word boundary and no need for the count address in the original ranks.

[All 431 blocks](marginal.csv) had 7,184 wholly internal five-letter windows. Crossing hits for s=1,2,3,4 were 3,780, 50, 15, 1,000. All 12,029 selected edits were delivered, including 10,752 zero counts and 4,845 corrections outside the start word. There were 494,303 nontrivial queue rank requests, 1,869,368 fragment probes, 1,853,655 mask probes, 868,551 union probes, 876,734 band checks, 709 backward word-boundary queries and 30,749 candidate-letter tests on those queries. The [auditor](marginal.cpp) uses independent dense ranks, per-event checks and the independent libbzip2 block bytes. The actual emitter uses 212,004,348 mask lookup probes and an unpriced explicit expansion of its word grammar. This is a constructive observation with a delivery control. It cannot be treated as a fast decoder. [Synthetic ledger](marginal.log) includes 532,615 conflict arcs and 28,734 zero corrections on finished cases.

From the repository root run `bash research/synthesis/diagonal/replay.sh /tmp/synthesis-replay` then `bash research/synthesis/anonymous/replay.sh /tmp/synthesis-replay`. The latter needs BMI2 and POPCNT. The probes construct the objects from the original coded fixtures. Synthetic tests alone regenerate an artificial MTF tape.
