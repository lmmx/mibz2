# One polynomial representative, two operations

12 December 2026 · [Derivation and question](PLAN.md) · [Implementation](packet.rs) · [Expendable fields](loan.rs)

A spelling instruction can already be the value added by the verifier. It can contain a dictionary address, two lengths and eight arbitrary literal bytes. The check uses the **entire register**, including the address. It never consults the dictionary at a call. The writer reads the true literals in that same register. It never has to regenerate them. The instruction need not be retained after the check. This gives an alternative to the reverse differences of [III](https://github.com/lmmx/mibz2/commit/9748d197d). The [chronological rejection](../chronological/README.md) is why I am looking at replacing the elementary *obligation*, instead of pairing up edges in another order.

## A choice of representative

For the physical setting we have the [ordered, edited codes](../diagonal/SEAMS.md) of a segmented walk. The words are final byte strings, including empty, since count sites have already been settled. This is a **supplied input** to the price trial below. A discovery implementation could process separate segments and compose effects later. That requires access to edited labels upon reaching them, and must check coverage and ordering. There is no use of primary text to design the records.

Polynomials are over the binary field. Write X = x⁸ and P = x³² + 0x04c11db7. Let f(w) be the polynomial of the bytes of w in big-endian order, reduced modulo P with no final augmentation. For a dictionary call w with index i choose a 32-bit metadata value M. The high limb of a 16-byte record is

    h = M x³² + ( f(w) + (M x³² mod P) ).

Parentheses are the low 32 bits, addition is XOR. Thus h = f(w) modulo P. This is a bijection between the 32 free bits and the 64-bit representatives of one specified residue. The metadata can encode any field values within that size. I use 12 bits for i, four for a following literal count r, sixteen for word length. The test limits lengths to under 16,384. Word 0 as a call means no donor. Actual literal 0 is in the payload. Precompute h at r=0 for each donor. Changing r to any of 0..8 is a single XOR of one of nine fixed zero residues. The low limb carries r literal bytes u with zeros to their right. The full 128-bit value Y reduces to f(wu) X^(8−r).

This padding would normally require a variable correction. Change the origin of the checksum instead. If V is the true uncomplemented BZIP2 state and r the latest literal length, keep A = X^(4−r) V in the quotient. X has an inverse because the constant term of P is one. For the next packet with word length l and literal count s use

    A' = X^(l+r) A + Y'.

Indeed the old term is X^(4−s) X^(l+s) V and the new term is X^(4−s) x³² f(w'u'). The multiplier distance uses the **previous** r. Seed once with r=4 and V equal to all ones. Restore the coordinate at the end, then complement. No per-instruction polynomial division. Multiply the two 64-bit limbs by the precomputed residues at distances l+r and l+r+8, respectively, and XOR the two carryless products into the unchanged register. Reduce at the end. The [four-accumulator version](https://github.com/lmmx/mibz2/commit/b030ff7c4) of the physical-range calculation inspires a second test using four and eight spaced accumulators on the same sequence. Here they have the same final answer as one accumulator, with no improvement in the measured median. The common test table has 131,137 pairs of powers, 2,098,192 bytes. One lane needs only 16,392 pairs under this bound. Table generation is outside the timed loop.

The quotient determines the check. The literal and metadata projection determines the spelling. The checksum is still only the specified 32-bit check. Corruption of the instruction or an incorrect decoder cannot be ruled out by this observation. We verify the independent byte projection against libbzip2 in tests.

## What still has to be discovered

At a position, take one nonliteral code if present, then up to eight consecutive literal IDs. Treat an entirely literal packet as a call to the empty donor. The scalar [reference](packet.rs) and [bounded vector scan](loan.rs) agree on every 128-bit register. The latter takes the next eight 16-bit identifiers after the optional donor, compares against 255, counts the low bits up to the first exception, packs the low bytes and masks unused ones. The 12-bit ID bound makes signed comparisons safe. Each observed count determines the starting address of the next question. After checking, keep just the top 16 bits and the r true literal bytes. The receiver uses the dictionary's original length (zero for the no-call tag). It may issue a speculative 16-byte copy for a short word and an eight-byte copy for the tail with guards. Truncate at the promised exact size. This receiver sees neither ordered IDs nor verification corrections.

[Checks](verified.txt), [test](test.rs), [dimensions](width.txt). For 16,000 synthetic lists, arbitrary seeds, all nine tail widths, boundary lengths through 16,383 and 159,981 prefix checks, verify the identity after every prefix. For the 233 large pinned blocks recompute all checks on the instructions before spelling. One, four and eight accumulators agree. Every output byte agrees by both writers. Verify 198 small blocks separately, every original combined stream CRC and all 209,700,196 output bytes. No malformed-input claim or admission policy for a production decoder.

| Item, one copy of the large blocks | Count |
|---|---:|
| Edited visits | 26,567,581 |
| Calls | 4,899,510 |
| Literal bytes in packets | 21,668,071 |
| Registers issued | 6,568,581 |
| Register storage if retained | 105,097,296 B |
| Distinct header slots at 8 bytes | 2,065,160 B |
| Post-check tags, true literals and guards | 34,807,097 B |
| Ordinary spelling dictionary | 16,030,548 B |
| Projected complete loan | 50,837,645 B |
| Measured sum of projected vector capacities with dictionary | 60,393,017 B |

Largest donor length 8,693. Largest dictionary 2,119 entries. The projection uses 24.24% of final output bytes by logical size, 39.45% at worst. Excludes allocation headers, transmitter state, all earlier costs and small jobs. The original ID stream and dictionary are 69,165,710 bytes. There is no assertion that this ratio will reduce physical stalls or live pages in a pool.

## The economic test

[Driver](price.rs) · [Raw](price.csv) · [Paired results](prices.txt) · [Accounting](charge.txt). On the local Xeon VM, Skylake code generation, rustc 1.99.1, single pinned available CPU, one warmup and thirteen shuffled repetitions. Only the 233 large blocks ×1. Each arm gets the stated supply, with other supplies allocated at rest. The full consumer tests include an ordered sum over written bytes. No entropy decoding, MTF, induction, seam compilation, walk or pool scheduling is in these times. This is a test of a proposed consumer with and without its **own** conversion. The fully paid target remains 83.88 ms on the i9 ×4.

| Operation | Median ms |
|---|---:|
| Check on supplied contiguous bytes | 29.827 |
| Check on supplied registers | 18.717 |
| Prepare all headers once | 9.852 |
| Make and check registers from IDs with headers in hand, retain none | 69.070 |
| Same, save registers | 69.495 |
| Same, save tags and literal bytes | 68.872 |
| Only write from supplied IDs | 63.779 |
| Only write from supplied registers | 43.763 |
| Only write from supplied tags and literals | 50.131 |

The full consumer medians are 77.102 ms for ordinary IDs, spelling, CRC and fold. Supplied registers give 62.558 ms, paired .8124, 12/13 ahead. Providing both registers and their projection gives 73.274 ms. **Charge the conversion and header acquisition** and the complete consumer takes 120.810 ms retaining registers or 131.871 ms retaining only the short form, paired 1.5634 and 1.6916, 0/13 ahead for either. The byte-only CRC reads a separately supplied working set. Ordinary check after spelling will find different residency. Subtracting the isolated readings would misrepresent the crossing.

This supplies two useful operations yet fails the elementary test on the chronological parser. Neither a shorter live program nor a substantial saving on both isolated consumers suffices. What if the locations of all the instructions in a tile could be decided at once while the original identifiers emerge?

Run `bash research/synthesis/representatives/replay.sh "$scratch" "$data"` after [fixture recovery](../diagonal/replay.sh), with the original stream's libbzip2 output in `"$data/gold"`. Optional third argument is an existing [validation build](../validation/build.sh). For new timings run `taskset -c "$cpu" "$scratch/price" "$data/wiki.bz2" 13 >"$scratch/new.csv"` on one available CPU. Pass that CSV to price.py.
