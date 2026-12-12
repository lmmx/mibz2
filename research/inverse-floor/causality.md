# An address can stay undecided after its entire string is known

## A result on the pinned file

There is a second legal bzip2 stream for **each of the 233 large
blocks** of the actual file. Substitute any subset independently. The
block headers, CRCs, primary rows, selector lists, Huffman tables, even
the bit interval of every transmitted code and every RUNA/B digit
agree. So do the L run widths, histogram, block and expanded lengths
and all later block and stream boundaries. The original and alternative
inputs pass both libbz2 and the unmodified sequential and parallel
mibz2 readers. One copy throughout.

| Question | Result |
|---|---:|
| Bits in the 233 coded bodies | 93,600,382 |
| Bits changed, across 16,898 changed codes | 34,096 |
| L rows with a different label or LF target | 11,835 |
| Final bytes in these blocks | 209,691,304 |
| Final positions with a different byte | 177,426,234 |
| Sum from each first difference through its block end | 204,902,699 |
| Pieces between changed cuts and the finite break | 12,068 |
| Their bytes at a different offset | 186,263,580 |
| Their bytes requiring a different spelling | 0 |

Widths here refer to the actual parsed trajectory. Other observations
such as alternative bit alignments or actual MTF digits can distinguish
the inputs. A verifier that knows the identity of the file in advance
is outside the model. The SHA-256 pin is for reproducibility.

### Prefix and sparse-query obstruction

Consider an exact decoder given all the common facts above. Grant
it the input before the block and after its body as well. If its
observations in the body are a prefix, the two streams are
indistinguishable **on the actual pinned path** until their first unequal
bit. An irrevocable output write at a differing final address would
be wrong on one stream. A sequential consumer cannot go past the first
unequal byte. Equivalently any adaptive probe certificate for that byte
on the pin must hit the set of differing bits. This conclusion holds for
zero-error decoding with fixed common randomness as well.

| Fraction of each coded body already visible | Blocks still witnessed | First difference within first tenth | Differing final positions |
|---:|---:|---:|---:|
| 0.60 | 233 | 229 | 177,426,234 |
| 0.70 | 232 | 228 | 176,718,886 |
| 0.75 | 200 | 197 | 152,844,116 |
| 0.80 | 81 | 78 | 61,027,964 |
| 0.90 | 3 | 3 | 1,712,072 |

The table gives achieved witnesses. Absence of one says nothing about
uniqueness. The numbers add independent block constraints at their local
cuts. They do **not** describe a simultaneous memory occupancy or a
latency for the stream. In zero-based block 270 the first 830,846 of
863,202 coded bits agree. At most 3,959 initial bytes can be committed
to a prefix consumer. Only 98 bits in ten file-relative 64-byte lines
change. 749,939 final byte values change. No conclusion about a 98-probe
minimum follows. One well-placed probe suffices to distinguish this pair.

There is also a minimax version. On a set S of such positions speculatively
filled before distinction, the two correction counts sum to at least
the Hamming distance restricted to S. At least one correction count
reaches half that distance. The difference may all be paid by the
alternative input. This is not a bound on the expected correction cost
under the natural distribution. It does not apply to changing a view
or a pointer.

### Why the same phenomenon is an opportunity

Let x be the cut before byte d in the forward marked traversal. Its
incoming label is L[x], its right initial letter is F[x]. Take three
consecutive singleton L rows carrying distinct letters and with
the same right initial letter, unequal to all three left letters.
Avoid merging with outside neighbours. Sort the three rows by their
times in the traversal. Send each old label to the next row in this
cyclic order. All occurrences of the same symbol outside the triple
retain their occurrence rank. The old incoming LF target moves with
the label. In forward order every edge arriving at one of those cuts
now arrives at the next cut, **still emitting its old letter**. The
two interposed strings exchange places. In a family of disjoint
triples check that the reconnected path uses every interval once.
This ensures one full cycle.

Use only cuts at least four bytes into the answer whose last four
raw bytes are unequal as a group. No new adjacent equality crosses
a new join. A run of four ending just before a join cannot be awaiting
its count, because any earlier changed cut inside it would also have
unequal adjacent letters. Thus arbitrary such valid reconnections
preserve the decoded spelling of every entire piece, even the lengths
of pieces that contain count bytes. The finite seam stays fixed.
The replay checks the exact row correspondence, raw and expanded
strings at the new addresses, and both exact covers.

For any threshold h ≥ 1 **all thick sources, their displacements
and their words before hitting a thin source are identical**. The
set of thin rows has not changed. Large uncertainty of placement is
therefore consistent with complete foreknowledge of this spelling
geometry. Taking this observation seriously changes the constructive
question. Which early writes can settle their contents before the
choice of physical or logical address? Which can become the final
loan by reordering *references* alone? The 12,068 cuts use knowledge
of the selected alternatives. They are a witness partition. A decoder
with only the common prefix does not get this partition for free.

## Finding and checking the witnesses

A local permutation of three distinct singleton moves leaves all
other MTF entries in their previous relative order. At most two later
moves into the triple can still have a changed rank. Once two distinct
members have been seen again, both MTF states agree. Keep positions
with no code width change, even on those later moves. Stop after 128
runs if the states have not rejoined and the block has not ended.
Choose disjoint repair windows, greedily from the latest payload ranks,
with 20 triples contained in each decoded half. The output spans can
overlap inside a half. For every subset keep only one-path solutions.

For each intact segment of length m, the CRC update from an incoming
register c is multiplication by x^(8m) modulo the generator, plus the
zero-initialized contribution of the segment. All addition is XOR.
Translate each half's changed register by the untouched length to
the end. The full CRC is unchanged exactly when the two changes agree.
Match these lists, check the resulting whole bitstream, and preserve
one list of run indices per block. The alternatives also fix the stream
CRCs. No match ever depends on changing the stored checksum. The large
search time is evidence verification work. A decoder need not do it.

Run from this directory after preparing the pinned file and building
the unchanged release library. The replay needs C++20, Python with NumPy
and bz2, and Rust. The compact lists alone suffice.

```sh
./replay-alt.sh
cmp reordering.tsv ../../target/floor/reordering.tsv
```

The [compact witnesses](alternatives.tsv) use zero-based maximal run
indices. [Independent verification](replay-alt.log) includes both
reader paths. The exact [counts](alternatives-summary.txt) also record
the failures of the stronger early-change criterion. Recreate the
search offline with `./alternatives.sh 3 20 1 alternatives`. Generated
compressed and decoded files are scratch and are excluded from the
record. See [BM and BN](PLAN.md) for the prospective tests.

The independent synthesis [loan-size pair](https://github.com/lmmx/mibz2/tree/56c537ed89ffc2668bc54105495deff6d1b13fa8/research/synthesis/extent)
holds other, stronger bit-action observations fixed in a constructed
family and varies the size. Here the test concerns actual pinned
bodies with **known size**. Neither rules out early provisional work.
