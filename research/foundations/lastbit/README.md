# One bit before EOB

A challenge in the [release question](https://github.com/lmmx/mibz2/blob/8c95a3b2fbb16783abea4de752e07e25afa52470/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1359-physical-exposure.md) asks whether a packed scan reduction also guarantees a small gap without the next ordered output. A work bound alone has no such implication. Separate three issues.

* Before seeing the input, including late differences, how much of the private answer is logically forced?
* After a computation has exposed the partial paths, how much work does it take to resolve the remaining order and release a validated private block?
* When may a consumer receive the byte? CRC, ordered joins, failure semantics, worker and slot availability matter even after both earlier questions have answers.

Here is a sharp lower bound for the first question for sequential compressed input. It holds under the promise of an entirely valid one-block stream, with both CRCs supplied in advance. It is not a bound for random access to future compressed bytes.

**There are two valid BZh9 files differing only in the very last bit of the very last Huffman code before EOB for which the first decoded byte differs.** The files are each 902,210 bytes. Exactly 899,976 of their 899,978 plaintext bytes differ. In a second pair also fixing the entire column histogram there is a single bit difference 18 bits before EOB, and every output byte except the first and last differs. That pair gives the sharp possible private prefix length of one byte under this extra information. The examples do not rely on a damaged stream, a CRC waiver, length changes, ambiguity about cycle convention, or randomized bzip2.

### A family with an invariant column prefix

Let the low alphabet be $0,1,2$. Use k high words $H_j$ beginning in distinct, increasing markers $254-k+j$. All remaining letters in them are above the low letters and below the markers. Use one of each high word in a circular text. Each is preceded by one low byte. Let $x_j$ be the predecessor of $H_j$. Sort the word indices by $(x_j,j)$, and call the resulting list t. The rank of $x_j H_j\ldots$ among the low rows is then $t^{-1}(j)$. Specify a permutation r such that the low row **after** $H_j$ has rank $r_j$. Starting at rank p, the order of high words is obtained by repeatedly taking $j=t[p]$ and setting $p=r_j$. Require one cycle, checked below.

For two such arrangements with the *same* r, every rank beginning inside a high word has the same order among the high rows. Compare until either some high letters differ or a low is reached. A low beats all high letters. Simultaneous lows have known relative order by r. The low rows themselves occupy ranks 0 through k−1 in both arrangements and the high word ending before low rank i is the same, by r. Thus the previous letters L are fixed except on the k marker rows at the very **end**, which in order contain x. This also proves primitivity. For example a unique marker occurs just once. The assigned relative order at the low rows did not require distinct lows.

### Last bit, including the first output byte

Take $k=4$, $p=1$, $r=(2,1,3,0)$ in both cases.

x | t | chronological indices
---|---|---
0 2 1 2|0 2 1 3|2 3 0 1
0 2 1 0|0 3 2 1|3 0 2 1

Use $D=299992$, length $D-1$ for $H_0,H_2,H_3$, and just the marker for $H_1$. After their markers use disjoint alphabets 3–84, 85–166 and 167–249 respectively, using all these bytes. Choose bodies with no four equal consecutive bytes, so RLE1 does nothing. The messages are
$$
 1H_2\ 2H_3\ 0H_0\ 2H_1,\qquad
 0H_3\ 0H_0\ 1H_2\ 2H_1.
$$
Consequently every difference claimed above holds. Up through the common column prefix every high letter has moved to the front in MTF, leaving the lows in order at the very back. The last four positive ranks, plus one for bzip2's Huffman symbol numbering, are $(252,254,254,2)$ and $(252,254,254,3)$. No run digit straddles the cut.

### Holding the histogram fixed

Take $k=3$, $p=0$, $r=(1,2,0)$ for x=(0,1,2) and x=(2,0,1). In the second case t=(1,2,0). The messages are $0H_0\ 1H_1\ 2H_2$ and $0H_1\ 2H_0\ 1H_2$. Use $D=449989$, lengths $D-1,D-1,1$ respectively and disjoint body alphabets 3–125 and 126–250. All but the first and last bytes differ. The last low is either 2 or 1. The final positive symbols are $(252,253,254)$ or $(254,253,254)$. These multisets of **plaintext letters** and L counts agree, without requiring the multisets of MTF ranks to agree. A known histogram fixes F[p] and hence the first byte in the ordinary primitive convention. It says remarkably little about what happens next.

### Accommodating the CRC

The CRC difference of equal-length inputs is linear over bits of their xor. In both members modify 32 **shared** bytes at offsets 300 through 331 in one movable word, $H_2$ for the first pair, $H_0$ for the second. Give the successive bytes alternating bases 92,96 and allow flipping the bottom bit of each. These modifications are inside the body alphabets and preserve the column-prefix argument. Use bodies initialized by a walk over their alphabet followed by a deterministic xorshift sequence with adjacent repeats excluded. Also check the exact RLE1 condition after patching. Take the 32 columns of the change in CRC difference at these bits. Both matrices have full rank, verified by explicit binary elimination. Solutions, low bit at offset 300, are 4554bc18 and 27fd7719 in hexadecimal. The resulting common block CRCs are fe943cde and c1bbd092. In particular **nothing in the headers changes**.

All 254 literals are in use. Use two identical complete Huffman tables on 256 codes of length eight, selecting the first every 50 symbols. After MTF and RLE2, append EOB 255. Use the actual one-block combined CRC and final padding. This realizes the asserted single-bit differences in complete files. Code lengths here are chosen to keep the question about *when the needed information is available*. These are valid streams, not claims about the compression ratio of an ordinary compressor. The method gives many possible prefixes. Choosing a valid tail with a huge effect need not require solving an expensive order problem after the late bit. The two answers here can even be selected as permutations of already prepared pieces.

### Checks


The checker sorts cyclic rotations by prefix doubling and requires distinct ranks. It obtains L and p from this independent order and compares every bit of the two files. Each decoded byte is checked with Python's libbz2 binding. I also used [mibz2 0.5.24 at b292a2ad](https://github.com/lmmx/mibz2/tree/b292a2add4cf6718ae054369fb510fead4fc6c84) serially and through its three-thread API. The zero-based differing bit positions from the start of each whole file are 7,217,585 and 7,218,370. The second pair uses 899,980 output bytes and 902,310 compressed. The smaller separate test uses D=1000 in both families.

Python 3 with NumPy. From this directory use `python3 lastbit.py`, optional `--small` or `--save DIRECTORY`. For the extra Rust check use the following from a repository root (Rust 1.90.0). To use the exact old sources, run the first rustc in the old checkout.

```sh
set -e
work=$(mktemp -d)
rustc --edition=2021 --crate-type rlib --crate-name mibz2 src/lib.rs -O -o "$work/libmibz2.rlib"
cd research/foundations/lastbit
rustc --edition=2021 readpair.rs --extern mibz2="$work/libmibz2.rlib" -O -o "$work/readpair"
python3 lastbit.py --small --verify "$work/readpair"
python3 lastbit.py --verify "$work/readpair"
```

Large results, including SHA-256 hashes.

```
first n=899978 differing=899976 origPtr=1 rank=32 solution=4554bc18 crc=fe943cde
size=902210 header_bits=18946 symbols_before_EOB=899830 bit0=7217585 distance_to_EOB=1
tail [252, 254, 254, 2] [252, 254, 254, 3] prefix L 899974
  compressed 0 dbae33b109388a52568bf918843178656e3a933892526b494e1a53d1adc44798 decoded 91672b1e5149b62c7554845dc2c077c3d838c3121b4948abfcaac253d7d95e42
  compressed 1 2cc5b22c82cf9a10e8a7570f075f0b1ca08f6f76f9398b9b0db978e521aa1c2d decoded 6f2e49c68a8537d8db07607c6961587aae0b6970f5bf868ed647debe1fbd10a8
second n=899980 differing=899978 origPtr=0 rank=32 solution=27fd7719 crc=c1bbd092
size=902310 header_bits=18948 symbols_before_EOB=899930 bit0=7218370 distance_to_EOB=18
tail [252, 253, 254] [254, 253, 254] prefix L 899977
  compressed 0 ffed03c38fb76692238d1f847577c75db601ca1f2d5876b958f85ab81cc4c315 decoded 812333085e84a73c66541b55b3707ee05bb8e8279bbb02f5adafdbb1e52ddf1b
  compressed 1 8ab757614b5b5e032235fe1929e88dd2b604dc5abe6530919cb1fb6c85f639e7 decoded b719dfe5a5ead3a23962451228619c23047a74453b21c3bbcbc2c7b107e79554
```
