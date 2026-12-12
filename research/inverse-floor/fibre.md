# Verifying the positions of all count tests before knowing the order

CM26. The [first-return construction](returns.md) produces raw spellings and a permutation. How much more information does a reader require to find the counts in those spellings? On the pin the answer has an exact six-byte sufficient statistic per block. It can be independently checked from columns before constructing any spellings. This is an upper bound on the extra information, specific to this choice of words.

## A change of boundaries

Let L be the last column, F its sorted version, C(b) the number of bytes strictly below b. LF stably sorts L into F and Ψ is the inverse. A row x emits F[x] and moves to Ψx. Assume a single cycle, with one raw pass beginning at primary. W(x) is the nonempty word ending at the next visit to the anchor set A. We eventually need W only in A, but form it by shared suffixes for all rows.

A prefix of rows was sufficient for ordering this entire family by W. The precise local condition for a trie with the end marker always on one chosen side at each final letter is simpler. **For each b, take a head or a tail independently in the row order on {y with L[y]=b}.** Put these subsets together to form A. Require A nonempty.

Suppose u is a strict prefix of v ending with b. After matching u, both continuation rows are in the b fibre, but only the first row has stopped. The shorter word sorts first for a head and last for a tail. This comparison is stable because every matched character transports order. Ties between identical W are broken by arrival rank. Conversely compare just the one-letter words b and all longer words beginning with b. They test the order of every stopped versus continuing pair in this fibre, so this condition is necessary under the specified rule. Empty and full fibres can take either convention.

Equal words occupy intervals. When extending a parent with b, restricting to the continuing b occurrences inside a parent interval leaves an interval **in the b fibre**. Hence its LF image is contiguous. Likewise for the stopped b occurrences at the root. The identity lists may require different handling, since a scattered A no longer has the prefix layout.

A particular family chooses a head ending before min(a,C(b)), with a=ceil(n/40). This means all boundaries are strict descents. No equal raw letters straddle a cut. A quartet could still be waiting for a count. Exclude y at and above the first row in the b fibre immediately following four b's, with an empty exclusion if there are none. A boundary cannot then have an unfinished quartet either. A raw RLE1 parser can start fresh on each complete word, and each of the two parts at primary. Its previous literal dies at a strict descent unless it would be waiting for a count, which has been excluded. A just consumed count leaves the parser empty. The tail version uses strict ascents and places the cut beyond the last such row.

[Enumeration](fibre.cpp) covered 64,822 boundary choices on primitive columns, 63,902 nonempty, plus 16,314 safe profiles. [Pin comparison](fibre.txt) over 431 blocks with a one-byte fallback if the anchor set is empty. The safe head gives 76,891,498 bytes of program, the safe tail 81,423,435. The original head gives 70,280,714 and fails the safety test in a striking way. **Every** one of its 12,030 cyclic quartet candidates occurs at a word boundary, none inside a word.

## A rank formula and a certificate

Return now to A=[0,a). Write D for the rows immediately after four cyclically equal characters, including any wraparound candidates. For any endpoint t let

    f_b(t) = C(b) + #{y<t with L[y]=b}
    R(t)   = Σ_b ( f_b⁴(t) − f_b⁴(0) ).

The fourth power denotes composition. Extending the row interval [0,t) by four b's gives the interval [f_b⁴(0), f_b⁴(t)). Every such extension comes from a distinct member of D below t, and every such member contributes one. This proves R(t)=|D ∩ [0,t)| for **any** column, even with multiple cycles. The subsequent return construction still assumes one cycle. Short cyclic words can wrap more than once.

A proposed cover [0,p) ∪ [l,h) with 0 ≤ p ≤ l ≤ h ≤ a is exact iff

    p+h−l = R(n),   R(p)=p,   R(l)=p,   R(h)=R(n).

Zero-width intervals need no check after all the mass is covered. Find the longest full prefix by the last t with R(t)=t. Find the next interval start by the last t with R(t)=p and test its predicted end. [Exhaustive check](intervalcount.cpp) of 62,289 unrestricted small columns, 676,945 positions and 49,625 expressible sets, including dense direct comparison and inversion.

In the [pin census](countsets.txt), 417 blocks require at most one prefix. Just 14 require the extra interval. Of the 12,029 candidates that are genuine finite counts, 11,993 lie in the first interval and 36 in the second. The only mixed F letter is 10, with 111 counts among 15,730 newline-valued bytes. No actual count exceeds 17. All other control bytes below 32 are counts. This suggests trying l=C(11), h=C(32), p=R(n)−(h−l) and **testing** the guess. It works on 430 blocks. For block 74 with n=1, D=[0,1) is a cyclic artefact and the finite reader consumes no count. For empty D we simply choose three zeroes. In general a failed test demands a different representation or a fallback decoder.

## Acquiring the proof and the answer

Once one application of f_b is known, every later step is in the closed F bucket for b. Record the value of occ_b at bucket entry and the intersections of L=b runs with that same bucket. Each such diagonal piece carries start, end and count at its start. All three further steps follow by predecessor within this list. For R(n) and R(0) even the first step is known from the histogram. Thus the letters with nonempty four-letter intervals can be discovered first. Only for them do other queries need the first step. An increasing sweep of the very low endpoints gets them from the beginning of L.

[Producer](seal.hpp) builds these records during the run-index pass for the return computation. [Checks](seal.cpp) include 739,234 prefix values on small unrestricted inputs, 11,909 accepted covers and exact comparison to an independent direct enumeration. The pin needs 663,939 diagonal pieces covering 3,736,745 cells, at most 9,086 pieces in a block, and just 2,397 extra examinations of runs near the start of L. This last count excludes the two passes during preparation.

From maximal L runs and primary, with no chronological oracle, the producer regenerates the [same program](joinwords.log) plus 2,586 bytes of endpoints. Each block has eight little-endian u32 values giving block index, n, a, number of offsets, spelling size, starting anchor, skip, CRC. Then come a packed u32 edges (low 16 next row, high 16 word index), u32 starts including the end, and the dictionary bytes. The separate file has three u16 endpoints per block. The CRC comes from the header and is verified on emission. The largest word is 998 bytes.

[Single VM acquisition diagnostic](seal.txt), 797.65 ms per copy excluding compressed parsing, availability of runs, file writes and evaluation. Of this, 148.68 ms prepares the index including the diagonal, 0.416 ms certifies the endpoints, 175.35 ms processes shared suffixes, 222.71 ms constructs the residual and 250.49 ms finishes its paths. The tiny endpoint cost depends on earlier work. This constructor remains much too expensive.

## Finite parsing without looking back through the permutation

Visit links starting from the word containing primary. Emit the remaining suffix of that word first when the skip is nonzero and the delayed prefix last. On each actual word start test its rank against the cover. Maintain raw position j and an earliest permitted count position e, initially 4. If marked and j ≥ e, replace the first raw byte v by v copies of the previous decoded byte and set e=j+5. Otherwise take it literally. No tests inside a word.

Indeed at any candidate at or beyond e, the preceding four bytes are literals since the last accepted count and they are equal. They demand a count now, and the preceding emitted byte is the correct value. The next four positions cannot demand a count. This induction includes a zero count, count equal to the literal, overlap, short inputs and resets at primary. At the end check a possible outstanding count by applying the same candidate and eligibility test to the cyclic successor at raw position n. This can only be a word start when the initial skip was zero. Reject if eligible.

[Safe Rust reader](sealroute.rs). The independent raw check reconstructs every position and verifies the entire cyclic mask. The full reader checks every decoded byte on a warm-up round and every CRC, combined CRC, byte count and ordered consumer fold on every round. Tests also include all binary raw inputs through length 12 with singleton words, interior splits where permitted, every count byte, incomplete tails and overlap guards. An early test caught a redundant interchange in the terminal assertion for odd two-lane traversals.

## A supplied object can be more expensive than doing some work on it

[VM service harness](sealtrial.rs), ×4, 933 groups, fixed ordered reader, two reusable loans per worker, retained initialized lengths, real writes and CRC, all startup, thread dispatch and waits within each service call. One serial loan in serial mode. No resize zeroes needed in the last round. The controls share the same mixed headers (312 bytes per block) and groups, even where some fields would be unnecessary in isolation. The host has four virtual CPUs. Seven shuffled rounds after full correctness, with wall, wait, CPU and steal ticks preserved. The following ratios are medians of paired wall times. These small runs support design decisions here only.

The [first trial](sealread.txt) charges 70,283,300 wire bytes per copy plus a 32-byte dictionary guard per block versus the ordered retained island control Dkeep with 75,291,579 table bytes including its guards (plus the relevant per-block metadata). The ordered control has count stops supplied. Direct compact links with exact copies cost 2.848× Dkeep serial and 1.942× with three workers. With 32- and 64-byte overshoots these ratios become 2.621 and 1.943. Prelabeling the edge instead of consulting the three endpoints makes little difference. The 8-byte alternative embeds a raw spelling offset, length and mark plus link. It needs 87,698,550 bytes including guards and block directory, without the word index array. P² takes two extra bytes per block to start the odd lane. But generating the 8-byte records in a reusable buffer from 4-byte edges and intervals **inside** the clock beats the identical supplied records in both schedules, ratio 0.766 in each.

The [second trial](sealstage.txt) uses a common pair-unrolled reader per recurrence. P follows the ordinary permutation. P² follows its square in two independent lanes, emitting the same consecutive words. Touch reads one value every 64 bytes and the last one, with an observed sum. Back starts at the other end. Copy reads the supplied records into reusable scratch. Make starts from the compact wire representation including intervals and computes the records into that same kind of scratch. Each arm pays its whole intervention immediately before each traversal.

| Paired ratio | Serial | Three workers |
|---|---:|---:|
| Touch / supplied P | .658 | .748 |
| Back / supplied P | .662 | .778 |
| Copy / supplied P | .660 | .704 |
| Make / supplied P | .733 | .796 |
| Touch / supplied P² | .805 | .858 |
| Make / supplied P² | .963 | 1.040 |
| P² / P supplied | .752 | .789 |
| P² / P touched | .911 | .919 |
| P² / P made | .980 | 1.093 |

All P touch, backward, copy and make variants beat supplied P in every pair. The same claim fails for P². Generating either format loses to copying it in every pair. Even the fastest of these treatments consistently loses to Dkeep. Touch alone is sufficient for much of the change. This does not identify a particular level of the memory hierarchy. It makes holding delivery conditions fixed essential when measuring the effect of a new recurrence or of deferring an actual computation to the last moment. These tests do not price acquisition of the compact graph. No i9 result follows.

    ./fibre.sh && python3 fibre.py
    ./countsets.sh && python3 countsets.py
    ./intervalcount.sh && python3 intervalcount.py
    ./seal.sh && python3 seal.py
    ./sealread.sh && python3 sealread.py
    ./sealstage.sh && python3 sealstage.py

The stored first trial was built at eafced04f. The second trial factors out the shared harness and puts the wide traversals in common non-inlined functions. Rebuilding the first with this refactoring can change timings.
