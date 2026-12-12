# Identical diagonal, arbitrary placement

[Stronger result](SINGLE.md). One count per lane suffices even with fixed visit order and multiset of spacings.

12 December. Finding a sparse edit and placing it are substantially different observations. Here is an explicit reduction from decoding a Lehmer code to *just the increasing list of positions of count edits*. There is no request for the identity of any count. A construction for the [whole order](../ranks/README.md) suggested trying to put the information in durations instead of letters.

## Statement

For any list d of m integers with 0 ≤ d[t] < m−t, let P[t] be the item at rank d[t] among the remaining items 0,…,m−1, then remove it. Build a run column with primary in O(m) word operations and runs on a fixed alphabet of twelve. It has Θ(m²) letters and one orbit. Use word size sufficient for addresses, unit word bit operations and selection in a word. The reduction has these properties for fixed m and packet size b of order log(m+1).

* The histogram, primary, raw and final lengths are fixed. All nontrivial [diagonal comparisons](../diagonal/DIAGONAL.md) are fixed. There are exactly 2m substitutions, deleting the zeros at rows 0 through 2m−1 after quartets of 11. The relevant quartet rows are fixed too.
* Give a decoder of P just m, b and the increasing list of the **amounts already emitted** when a count row is about to be read. It needs O(m) work, with no d, L, correspondence to rows, words or other output. Even the list of occurrences of one letter in plain output suffices.
* Consequently the increasing offset list takes at least m! different values under these fixed observations. Side information supplementing them and determining the list needs log₂(m!) bits in the worst case up to rounding. Supplying another fixed-size quantity such as CRC loses at most its bit width in this counting argument.

This gives a linear reduction to placement from arbitrary rank deletion. **No machine-time lower bound follows.** No claim that edits on Wikidata have this distribution. In particular the output is quadratic and the construction of the runs is already paid for by anyone receiving a compressed column. This is an obstruction to deriving placement from the obvious geometric invariants, and a test for algorithms aiming at order consequences without identifying the permutation. A scalar checksum or a product fused with ordered emission need never expose this list.

## Packet the deletions without interpreting the whole code

[local.hpp](local.hpp) uses packets of b successive deletions, the last possibly short. Inside a packet obtain the rank α of each deletion **on entry to the packet**. If this digit is d' and i earlier items of the packet are gone, then d' ≤ α ≤ d'+i. Divide ranks into bins of b slots. Two candidate bins suffice, beginning at floor(d'/b). Group the 2m bin references by (packet,bin) by two stable counting sorts. At most 2b distinct bins are touched per packet. Keep a b-bit deletion mask per touched bin and a prefix count of holes in earlier bins. Unreferenced bins stay full.

For a digit, its within-bin survivor rank is the residue plus that prefix count. Subtract free slots if it falls in the next bin. Select that bit among live slots. Even a partly filled terminal bin may treat padding on the right as available since a legal digit cannot select it. Update the mask and increment counts after the bin. A word fits Ω(log m / log log m) fields holding counts through b. One word of prefixes among groups of words and one word of prefixes inside a group suffice asymptotically. Add a suffix of ones in the two words, with no carries between fields. Constants can be chosen to fit the small cases. Word selection can also use an O(m) precomputed table of answers for masks of at most half log₂ m bits, handling a bounded number of pieces. Enumerate set bits in bin order, retaining local time for each. Work and storage over **all** packets are linear in m.

## Make a single cycle

[layout.hpp](layout.hpp) numbers packets from q=ceil(m/b) down to 1 in deletion order. Use two cells A[k], B[k] of width w[k]=m−(q−k)b and let w[0]=0. Begin at A[q] slot zero. For each packet, send the positions α from A[k] to the same positions in B[k]. Send the gaps in order to A[k−1]. B[k−1] fills the corresponding gaps in B[k]. B[q] returns to A[q] by adding one modulo m. Thus before the final shift each lane has returned to its original rank, by the exact inverse of the survivor maps. Every lane crosses once, every cell is covered and lanes cross in original rank order along the orbit. This makes P readable if a crossing can report its **time**.

The number of elementary transfers is O(m), held as intervals. Write M=2Σ w[k] and j=floor((k−1)/2), p=(k−1) mod 2. Use ℓ bits to cover all j, and physically sort cells on the key

    K = (side, p, j if side=p else reverse_bits(j,ℓ))

where A has side 0. Write D=ℓ+2. Within the cells sort by slot. Use the following constant-length tag for each destination, with K in binary digits 1 and 3. Let U denote 3.

    K 1 U^r 1 U^(2b−r) f

f is 2 for a crossing and 1 otherwise. r is 0 for continuation in A. In B it is 2u for gap u and 2u+1 for insertion u, numbering from 0. To wrap to A[q] use r=1 for the first m−1 items, r=0 for the last. Stable sorting on these tags implements precisely the transfers. Coincident A tags preserve the order across punctures. Each K receives a fixed mass and each tag spends exactly 2b letters U on its two exponents. The weighted counts of the two flags are fixed as well.

## Realise the sort in LF

[fixed.hpp](fixed.hpp) writes an interval V for each occupied suffix of a tag, including the empty and full suffixes, in lexical order with a proper prefix first. The slots of V are the sources sharing the suffix in original physical order. After the V intervals come W intervals for the nonterminal suffixes in the same order. A nonterminal V emits 4 in L, taking it to W. W emits the preceding digit, taking the slot to V indexed by **prepending** that digit. This follows directly by stable sorting. A full tag emits 0, mapping the leaves to the empty V in lexical order. This takes T=2(D+3+2b)+1 steps per source slot. For now the last flag 2 is sent by a detour, detailed below, whose composition is the identity on the corresponding ranks. The empty V is first. Its primary is the start of A[q].

Here is why the large trie does not cost one insertion per digit of every tag.

1. For suffixes U^h f the next letter depends on whether 2b−r is h or greater. In each source cell and for each f the exponents are monotone, including the single reversed wrap case. A table of amounts and their suffix sums gives at most two runs per h. Cost O(qb+m). The portion between the two delimiters is forced once the first exponent is known. It has O(b²) nodes altogether.
2. For each r and f maintain a dense tree of suffixes of K, bottom up, with O(2^D) nodes. Partition physical sources into their four side/parity classes, separating the wrap cell by splitting its class into at most three pieces. For fixed r, f, each non-wrap class uses one of A to A, A to B or B to B. It flips the ordering sense and changes j by a fixed δ in {−1,0,1}. Given a fixed suffix of the target key, the next bit therefore changes at most once over relevant source slots of a class. Natural order sees the next high bit of j+δ after the higher bits are fixed. Reversed order sees the next low bit after the lower bits are fixed, with known carry or borrow. The side and parity bits themselves are constant. The isolated wrap also has constant target key. Thus total mass and first source index per class in each child suffice to print the entire digit sequence. Missing jobs and gaps in the classes do not affect monotonicity. The six class records per node cost O(b 2^D)=O(m).
3. Pack the suffix texts into O(1) words using two bits per digit and trailing zeroes. Lexical sorting now takes O(1) passes of counting sort on O(log m)-bit pieces with O(m) bins. Print V then W in that order. The fixture uses 128-bit keys and checks its tag length. The tags cost O(m) runs and work for Θ(m²) actual symbols when b is of order log m.

## Put time in a distance, then forget the endpoints

Number the m crossing jobs in physical A order. Their reordered time indices t' number packets in **the same physical order**, but within the packet by deletion time. The change between t' and true time t depends only on m and b. The sort and its inverse each have a length-m rank code available by popcount within each packet. This uses only the local solutions already computed.

Replace 2 emitted by W by 5. Add a first family X of m decreasing stages of widths m,…,1 and a pad, then a second such family Y and pad. For X the first stage has F=5, the other stages F=7, the pad F=6. Put in each stage in L just one 8, at the rank required to pull the next crossing in time-index order, filling the rest with 7. A 7 goes via the pad's 6 to the next stage. The 8s arrive in order at Y's first stage. From crossing ordinal p the LF detour starts as

    5 (7 6)^t' 8 (10 9)^p 2

where Y uses the inverse sort, the same construction with 10 and 9, and exits in source order on 2. The pads are after the stages in physical order. These detours add 2m² symbols, O(m) runs. The unpadded variant [trie.hpp](trie.hpp) omits the complementary exponent and simply observes these two markers.

To turn this into fixed diagonal edits, move Y's first stage to immediately after the first X stage. The new combined bucket is entered in X then Y order, since all W precede X. This move exchanges no two occurrences of a letter emitted in L, as Y's first stage emits only 10 and 2 and the intervening X stages and pad emit neither. Replace both 5 and 8 by a single new transfer spelling

    0 11 11 11 11 6

in LF order. In F give the new 0 the first 2m slots, old 0,…,4 the labels 1,…,5, combined X and Y entry label 6, old 6 and 7 labels 7 and 8, then 9 and 10 unchanged. Put four layers of 2m slots each at the end for 11. In L the new 0 bucket emits 11, as do the first three layers. The fourth emits 6. Prepending the 0 bucket increments primary by 2m. This is still exactly the intended permutation on returns. All letter masses are fixed. Raw length is TM+2m²+10m.

In text order the only adjacent equal letters are in 6 11 11 11 11 0. The mark never splits a token. LF starting at primary meets the X and Y transfers consecutively among such markers for each successive lane. Reading plain output reverses lane and pair order. After deletion of the two zeros the difference Δ between consecutive offsets in the same pair is 5+2t'. This determines t' and therefore t. Set P[t]=m−1−i at pair i in increasing offset order. [from_offsets](fixed.hpp) uses no input-specific observation beyond the list.

## Checks

Run `bash research/synthesis/markers/replay.sh DIR` with an existing scratch directory, g++ 14 on x86 with AVX2 and BMI2, assertions enabled and bzip2 1.0.8. The dense permutation, scalar RLE1, output scans and input rank interpretation belong only to the checks. The generators themselves do not use these oracles.

* [Local tests](local.log) cover 4,590,001 packet digits, including 373,388 reaching the second bin and 337,343 beyond the first packed word. [Unpadded checks](markers.log) compare 41,319 layouts to the slower digit method and compare 40,569 also to dense returns.
* [Fixed tests](fixed.log) compare 41,439 full marked laps, including every permutation up to seven at every packet width through m. The code obtains offsets twice, from the positions of 6 in decoded output and by summing lengths along the actual lap. It checks every projected row, count value, decoded length and the rank result, and equality of mark, histogram and length within each group.
* The [two fixed examples](fixed-real.csv) use 328 lanes, b=10, 894,816 raw slots and 894,160 delivered bytes each. They have the same primary 3184 and delete rows 0 through 655. They have 4,913 and 4,900 L runs and distinct CRCs. The [earlier variant](real.csv) uses 420 lanes. Each goes through bzip2 -9, exact comparison of the resulting L runs, primary and CRC, then bzip2 -dc and exact bytes. These are synthetic controls with no timing claim.

The three default tests also passed at `-O1 -g -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all`. The code is bounded fixture machinery for valid generated inputs. It does not handle arbitrary hostile lengths or untrusted command line arguments.
