# Closing a checksum before asking for a byte loan

[Two-order observation model](pivot.md) · [Detailed experiment ledger](PLAN.md) CG–CH · [Timing and sizes](proof.txt).

The question from the physical investigation was whether the first visit could finish verifying an output that would only be spelled just before use. The answer in a precise model is yes. It requires no second traversal of the inverse geometry. A single verification register can even supply the material needed to reproduce short, possibly unique words. The current construction remains far too expensive to claim a speedup.

## What is being granted

Here the constructor receives maximal runs of the last column and the primary row. In a second experiment it receives the same information in a projection with 96 unknown binary choices on each large block. This is an expensive grant either way. We maintain all ordinary obligations after this boundary on the tested inputs. Each real stream has a single marked lap. In the projection, deleting the unresolved ports and splitting at the primary must leave only paths. This can hold even if the provisional permutation itself has many cycles. The experiment independently checks each path against fully decoded bytes from the test harness.

RLE1 is treated as a weight. At every raw vertex y normally emit a=F[y] once. If the preceding four raw letters form a fresh quartet, emit a=L[y] with multiplicity m=F[y]. This replaces the count, leaving the four preceding copies intact. To find all candidates without a marked walk, use the intervals of rotations starting aaaa and translate forward four steps. Suppress candidates in the first four positions and link any candidate to its nearest previous candidate at distance at most four along the true marked direction. Reset the greedy test at every chain start. Skip until distance at least five since the last accepted candidate. Include a virtual terminal to reject a missing count. See [weighted.hpp](weighted.hpp) for the marked-cycle implementation, [tests](weighted_test.cpp) and ledger BS for its qualifications. Blind cuts cannot divide any quartet-and-count on this projection. Segmentation, weights and the two possible rewirings are therefore compatible.

The resulting LF strips act by translation on their domains and have constant letters and weights after homogeneous splitting. Reserve the opened sources and the primary as singletons. Run each path from its end, backwards. Upon first demand in a strip wider than the currently active width, align the visit to the base of that strip and follow the entire width together through the successive translations. Remember the original offset. When the image can no longer fit in a single next strip, close the frame and restore the offset. The frame now has a displacement and an associated word. Any later use copies the word and jumps by the displacement. Equal-width entries inside a frame need no new frame. They are visited at offset zero and use the whole width, so every other occurrence is accounted for via the containing frame. This relies on coverage of all rows by the marked lap or the opened paths. See ledger AR, BB, BW and BX and the independent small permutation checks in [address_test.cpp](address_test.cpp). Periodic and malformed inputs need a separate policy.

## Why there need be no first spelling

Let P be the monic bzip2 generator with low part 0x04c11db7. Work over GF(2), q=x⁸. Let Z be the polynomial represented by a word's bytes in big-endian order, with no seed and no augmentation. Denote the amount already promised **on the right** by H. It is measured in expanded bytes in provisional physical concatenation order, starting at zero. Keep a representative S modulo P. Four rules suffice.

1. A fresh weighted symbol (a,m) adds a(1+q+…+q^(m−1))q^H to S. The contribution is zero at m=0. Advance H by m.
2. At the entrance of a first-use frame snapshot H₀ and S₀. At closure the length is H−H₀ and Δ=S xor S₀ equals Z(word)q^H₀. This is a difference of *effects*, independent of how many copies were used internally.
3. At a later request with current H, add Δ q^(H−H₀). The exponent is the distance between the two copy ends. Advance H by the saved length. Equivalently store R=Δ q^(−H₀) mod P and add R q^H. The inverse exists because P has constant coefficient one.
4. The same difference closes an entire path. If it belongs at right offset T in the final word, it contributes R q^T. Starting with the true total, subtract path lengths in the requested order to obtain each T. Verify coverage, the return to primary and the transmitted block check. The stream check is the usual rotate and xor of checked block values. The CG and CH drivers check stream values in the external parser. The block CRC is the bitwise complement of (seed q^N xor x³² Z) mod P with the all-ones seed and N expanded bytes.

Induction on the first-use stack gives the ordinary message polynomial at all four steps. There is no need to read a copied byte. The consumer cannot be given a successful block before step 4. This validates the exact promised bytes under the correctness of the interpreter and memory. A fault occurring later in the output memory lies outside that check.

While doing this, send the normalized fresh letters in chronological order, rare multiplicities, and for each subsequent request a literal end, a previously used right coordinate and a length. The references point exclusively to the already issued suffix. This is an acyclic emission program. Its interpreter writes the bytes only once, when it has a loan. It does no inverse permutation walk or name lookup. No dense last column, expanded buffer or path phase array is an input to the verifier. The oracle generation, alternatives, reference and test instruments do use dense data.

## The same register can do the spelling

For up to four bytes Z has degree less than 32. R is **exactly the word**. Its little-endian bytes are the required reverse issue order. Length distinguishes all cases with zero bytes. We may inline them as fresh bytes and drop the copy entirely. Inline presentation merely records a consequence whose validation has been charged. This works for singletons and nonrepeated content as well.

A wider variant requires no new reduction polynomial in the implementation. Take k in {1,2,4}. Every polynomial has a unique decomposition

    A(x) = sum_{j=0}^{k−1} x^j A_j(x)^k.

This follows by sorting monomials by their degrees modulo k and using the Frobenius map. In particular P^k divides A iff P divides every A_j. A byte shift multiplies every channel by x^(8/k). Operate on k ordinary residues and interleave the bits only when a short word is requested. A normalized value recovers *every* string through 4k bytes. To finish the ordinary check, compute the sum of the k channel residues raised to power k with the indicated small shifts, all modulo P. This uses no irreducibility assumption.

The pure degree guarantee is sharp for this question on unrestricted bytes. At length 4k+1, zero and P^k (padded as necessary) have identical lifted effect and different spelling. This does not rule out recovery with further information, a restricted alphabet or a different set of words.

In [lift.hpp](lift.hpp) the fixed-position state is an unreduced 128-bit representative per channel. Split a byte offset below 2²⁰ into two ten-bit parts. Each contributes a 32-bit reduced power. Their carryless product fits in 63 bits. Its product with a single channel coefficient or a weighted character fits in one register. To normalize the arbitrary difference of two states, use separate products for its two 64-bit halves. Include a further factor x⁻³² to compensate for the augmentation in the final reduction kernel. See [position.hpp](position.hpp) for the earlier unnormalized formulation which never needs inverse shifts for ordinary repetitions.

## Costs and falsification

One copy, 431 blocks, 209,700,196 decoded bytes. In the open case each of 233 large blocks has 193 paths. A single construction is valid for both [actual transmitted orders](pivot.md). The routine never receives the choice before compilation. Every path is checked, and then every reusable interval, every output byte and the consumer are independently checked after allocation. Both streams include the same checks and differ in 183,717,548 positions. The full marked lap, ascending provisional placement and descending provisional placement require the same 20,562,021 primitive actions. The stack depth and physical donor coordinates differ.

| Earlier check, ascending physical order | Register width | Extra active registers at peak | Fresh bytes | References | Late bytes |
|---|---:|---:|---:|---:|---:|
| Position differences, all wide frames, 64-bit references | 128 | 833,496 | 15,148,124 | 5,413,897 | 59,020,504 |
| Normalize, strict frames, remove only empty copies | 32 | 996 | 15,148,124 | 5,413,896 | 39,011,736 |
| Recover through 3 | 32 | 996 | 18,867,411 | 2,763,979 | 32,562,995 |
| Recover through 4 | 32 | 996 | 19,901,363 | 2,505,491 | 32,827,947 |
| Recover through 8 | 64 | 148,168 | 23,070,561 | 1,962,331 | 33,953,273 |
| Recover through 16 | 128 | 296,336 | 29,265,624 | 1,481,555 | 38,257,396 |

The 32-bit register goes in a field needed only at singleton openings, already present in the wide record. These extra active byte figures include stack snapshots, local path residues and extra wide receipts. They exclude the original geometry, e.g. the earlier verifier retained up to 8.72 MB for the geometry alone. Shared tables are another 67,584 to 70,656 bytes for the normalized versions. The first row deliberately combines a different stack policy and a different late record size. The second row isolates the baseline with both changes in force. The later rows use a 20-bit source, g-bit fresh gap and (12−g)-bit excess length or an escape to additional words, with g fixed over all blocks (4 or 6). Charges include mixed-width escapes, multiplicity markers, size, path placements and 96 choice bits per open block. Vector headers and common file metadata are separate. The earlier pilot's reserved history can reach 789,364 bytes even if its *logical* successor is small.

This is a verification and storage result. Geometry construction, scattered register access, discovering predecessors, MTF, scan and actual service remain critical. Even the single four-byte variant in [proof.txt](proof.txt) took about 1.11 seconds serial on the guest per copy for the traversal alone with the weighted geometry **already prepared**. Binding the late order and block checks took about 0.94 ms there. Neither is an i9 result. These are separate observations from an instrumented run. No wall time follows from adding them. The smallest packed variants have been parsed and checked against the complete history. Scalar replay times in that ledger use wide records.

## Reproduction

Prepare the pinned file and [the alternative](pivot.md). Run the following on an x86-64 machine with AVX2, BMI2 and PCLMUL. Each test uses trusted research boundaries and assertions.

```sh
./position.sh
./unwritten.sh
python3 unwritten.py
./lift.sh
./proof.sh
python3 proof.py
```

The first analysis also checks every visit count against [the earlier traversal](borrow.tsv). The second checks both the per-threshold scripts and separate four-byte build. [Initial audits](position_test.log) · [lifted audits](lift_test.log) · [verifier](unwritten.txt) · [normalized results](proof.txt).

## An eight-byte register without lifting

[CI results](joined.txt) · [code](joined.hpp) · [disassembly](badge.s). There is a cheaper way to obtain the eight-byte horizon if actual short repetitions are to go into the chronological literal stream. Every use of at most eight expanded bytes is issued as literals. On closure of a word of at most eight bytes, **the word is already a suffix of that stream**. A retained longer copy cannot be inside because each nested action is wholly contained. This inductive argument applies to any threshold. It requires real weighted insertion and that every already consumed short word had this policy. Arbitrary cuts through a longer copy break the argument.

Take a 64-bit register. For a word of up to eight bytes put those suffix bytes directly into the register. For a longer word suppose the ordinary normalizer is at its final 64-bit polynomial D. Choose a desired 32-bit field M. The last step need only compute

    Q = quotient of (D xor M x^32) by P
    Y = D xor Q P.

The quotient uses only the high half of the dividend. By the degree bound on the remainder, Y has high half M and is congruent to D. Keeping the monic bit in the final product matters. This is a way to make the [representative suggested by independent synthesis](https://github.com/lmmx/mibz2/tree/59b1cc7d2fbfb690ba9904e3743dac9bbf1d8328/research/synthesis/representatives) in the ordinary reduction. The terminal kernel in the checked build has one extra XOR and the same two carryless multiplies. The full normalizers each have nine. One million independent long divisions and position tests pass.

At closure choose M for the already determined donor offset and provisional length code. A short register or a long one can now use the very same multiplication by the two-factor power product at the destination. A long copy emits the upper 32-bit command with its eventual fresh gap inserted or escaped. The register requires no later recovery of a dictionary identity, location or normalized polynomial operand. In the 32-bit case at CH the new evidence was itself a spelling. Here the growing spelling supplies evidence for short words, and a single representation simultaneously supplies a future operation and the evidence for long words.

On all layouts 1,405,979 short definitions bypass the normalization altogether. 563,859 longer ones need the chosen quotient. Every verification register, address, spelling and packed command agrees with the independent two-channel control after materialising the literal multiplicities. Open ascending holds **33,941,355 bytes** of logical decisions including choices. The 23,073,335 bytes of seed include 3,448 bytes of guards. 186,630,309 expanded bytes remain unmaterialised. The changed construction made almost no stable difference in the VM paired with a separate address field. Building through prepared weighted strips remains over a second for one copy in this diagnostic. The result establishes compatibility of the two operations. It does not establish cheap acquisition.

Replay with `./badge.sh`, `./joined.sh` then `python3 joined.py`. The standalone payload written locally by the second script is for the primary-only delivery test. It is excluded from version control.
