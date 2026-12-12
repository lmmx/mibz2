# The same ordered CRC by retiring sweeps from the right

Independent inquiry, 12 December. [Question](STATE.md). A reader that has to discover the earlier survivors **before** the later selector can need [linear space](../strict_crc/README.md) for this single scalar. Change the input interface. Give the reader an addressable packed binary column and the same public height histogram as [Seat B](https://github.com/lmmx/mibz2/blob/94c49cd90590f92ede0d2ea98ee8bbf73de261eb/docs/journal/2026-12-08-exchange/2026-12-12-0919-seat-b-strict-second-count.md). Then the ordered strict flags and their byte CRC take

* O(1 + n/w + D) word operations with word-sized bit deposit, population count and carryless products,
* O(√n) extra **bits**, apart from the input, histogram and a constant number of words,
* one reverse cursor per nonempty deletion sweep, reading a suffix of that sweep. No useful bit has two customers. A hardware word containing a cursor may be loaded repeatedly.

D is the number of distinct positive heights. In particular for w = Θ(log n) the work is linear in the number of packed input words. The code uses 64-bit registers. Dropping the supplied histogram requires an extra counting step. This is not a two-forward-stream algorithm.

## The diagonal of the deletion process

Use X=L[:z] and Y=L[z:] as in the question. A position i survives to the end of age h iff G[i]>h. At age zero the survivors are precisely the ones in X. At later ages one bit in Y is read for each survivor, in original increasing position order, to decide whether it continues. An age with no deaths is a string of ones. The sorted column H is public as pairs (age h, multiplicity c_h). We need the survival bit **at** H[i], not all heights.

Process groups of w consecutive positions starting at the **right end** of X. The rightmost position occupies bit zero. A mask M initially comes from X. At an age sweep take popcount(M) bits from the current right cursor, with the same endian convention. The new mask is PDEP(those bits, M). This is the definition of stable ordering restricted to the active group. Copy out just the bits of the public age band in this group, including at age zero.

Stop processing this group as soon as every required age for the group has been reached or the mask is empty. All future groups are earlier and have weakly **smaller** thresholds. Therefore no future read will require us to know how many of the present survivors reached an unprocessed deeper sweep. Any age still needed has had all the intervening bits consumed from the right, including bits for positions in a group that have already contributed. Reversing both the order of groups and the direction of local cursors is essential to this simple stopping rule.

Number the distinct positive ages from 1 up to D and write d(i) for the index of H[i], zero if H[i]=0. The number of deposits is bounded by the sum of the maximum d in each group. Charge all but the rightmost maximum to the w positions of the group immediately to its right. This gives at most D + Σ d(i)/w ≤ D + (n−z)/w. The total X and Y group count is at most 1+D+n/w. Each loop step uses constant word work, including locating and crossing a public band boundary. The highest age itself can be much larger than D. Jump over missing ages by multiplying the current live population by their count. No loop per missing age.

## Share the cursors

The total number of ones already seen in X to the right, minus the number of those that died at previous ages, is the distance already read from the right of this sweep. At each age subtract its **old** death count from that running number before using it for the next sweep. Increase the stored count by the number of zeros just read. Thus no full address is stored per sweep. The program uses the same field-width accounting as Seat B. A band of multiplicity c takes ⌈log₂(c+1)⌉ bits. For positive h, at most √(2n)·2^(−b/2) bands have c_h ≥ 2^b by summing their minimum possible weighted mass. Summing over b gives the bound. Constant extra words suffice for group and histogram cursors, a guard word, CRC and counters. The public histogram can be rescanned from its beginning for each group, charged to the same bound.

## CRC without spreading flags into bytes

In the quotient by the BZIP2 polynomial let B(x)=Σ bᵢ x^(z−1−i) be the strict flag bits as a packed polynomial. Prepending an earlier group with mask v adds v times the current power of x. Retain just the remainder and power. The z **byte** message has polynomial B(x⁸)=B(x)⁸, by three squarings in characteristic two. Starting with the all-ones register u, the answer before final complement is

    u · (x^z)^8  XOR  x^32 · B(x)^8.

[Bit reader and CRC](word.hpp). For a degree-32 divisor P the quotient of a 64-bit dividend v is the high half of the carryless product of v by floor(x^64/P). The omitted term has degree below 64 before the high half is taken. Subtract the quotient times the divisor in the low half. This implements reduction with two carryless products. The same reciprocal argument works on wider machines for a full width product and fixed divisor. For arbitrary byte values the polynomial is the sum of eight such expressions, each multiplied by a different power of x, provided the input bit planes are available in order. The identity confers no free bit planes or permutation.

## Executable checks

[Verification](verify.cpp) derives the histogram by dense inversion **outside** the reader. [Generated results](test.log) include all primitive binary last columns through length 18 with a nonempty zero bucket, 6,000 generated height columns with masks of different widths and five permutations of the sweep test at D=1,250 with group widths 1, 7, 31, 63 and 64. They check every flag, the bound on sweep calls and CRC against a table CRC. [Six-height family](six.csv) at n=899,992 uses 91 counter bits for each of ten cases. There are 3,176 X groups and 7,715 to 8,622 deposits on Y. These are counts for a changed access model. The addressable input itself costs n bits.

For a real last column let a be the largest symbol. The binary projection marks a and forgets which other letter occupies each other position. Height at an exit in the low bucket counts the consecutive a's on the associated return. Its boundary order is still determined by this binary projection because the a positions have the same stable rank as in the real LF. Order *among* the other letters changes the permutation of the starts of the excursions, which does not affect heights indexed by the endpoints. Reversing both orders gives the corresponding minimum-symbol probe. [Pinned results](outer.csv). Among 431 blocks the one-letter case with no remaining row is skipped. For maximum and minimum respectively, the reader agrees with the actual multi-symbol permutation at all 206,817,543 and 209,694,680 retained positions. It uses only 179 and 197 deposits across all 430 nontrivial blocks, while still examining 3,231,765 and 3,276,743 X groups. Most H entries vanish and the threshold question for them simply reads X. This is a useful warning against treating a small number of difficult requests as the complete price. These CRCs validate the strict flags, **not** the decoded blocks.

From the repository root use `bash research/synthesis/reverse_crc/replay.sh "$w"` with [prepared data](../diagonal/replay.sh) and g++ 14 on an AVX2, BMI2 and PCLMUL host. The masks and public histograms are supplied to the theorem. No paid performance claim.
