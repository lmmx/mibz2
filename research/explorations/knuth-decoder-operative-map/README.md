# Knuth's fascicles against the decoder: an operative map, one tested residue, and what is missing

Exploration `explore--knuth-decoder-operative-map` (4 December 2026). Read-only material:
`spin-arb/knuth-fascicles` at `ad101d6546339a97a14dd160574455c075c5b760` (its inventory of
350 concept records, unit records and exercise sidecars). mibz2 at
`1f1083a072e01fb0acadbf7d3b203788c9e55ca4`. Nothing in `src/` changes; exploratory evidence
qualifies no production change.

## Question

Which concepts, formulas and algorithms in the inventory operate on the decoder's stations
(the serial scanner S; the workers' A5 MTF/RLE2, A6 Open construction, A7 emission, A8
non-Open inversion, A9 RLE1/CRC), which of them mibz2 has already realised independently
with recorded evidence, what untested residue remains, and where the inventory is not
operative, exactly what mathematical substance is missing and why it matters. One residue is
tested: Knuth's octabyte CRC by MXOR (pre-fascicle 1a, eq. (182)-(183)) generalised to
CRC-32/BZIP2.

## What the inventory contains, measured

Of 350 concept records, 224 carry `content` rows (187 method, 156 definition, 124 theorem,
88 formula, 47 cost, 36 proof rows); 126 are a label, a summary, locators and facets only.
Concept occurrences concentrate in Volume 4: v4f2 93, pf1a (7.1.3, bitwise tricks) 65, pf1b
(7.1.4, BDDs) 45, pf4a (trees) 40, pf2a 36, pf3b 34, pf6a (SAT) 32, pf5c (dancing links) 26.
Volumes 1-3 have no concept records at all: their units come from the Appendix C index sheet
(item lists with pages), and the surface file records their section coverage as unknown. The
exercise sidecars (`*.exercises.tsv`) hold number, page, rating and answer page, but no
statement and no answer text.

The fully inventoried section that touches decoder kernels is pf1a, 7.1.3. Everything else
that is decoder-shaped lives in Volumes 1-3 or in exercise texts, which are not inventoried.

## The map

Status: **realised** means mibz2 already contains the mechanism (independently arrived at,
with its own evidence); **non-operative** means the inventory's form of it cannot act on the
pinned i9-10900K decoder, with the reason; **residue** means untested here before.

| Station | Inventory concept (pinned record) | mibz2 counterpart | Status |
|---|---|---|---|
| S selectors | `packing-and-unpacking`, `swar` (pf1a) | the six-entry selector MTF list held in one `u64`, moved by masks and shifts (`src/block.rs:186-196`, `mtf_take`) | realised |
| S selectors | `rightmost-bit-operations`, `ruler-function`, `binary-logarithm-function`, `fredman-willard-msb` (pf1a) | a run of repeated-front selectors counted with one `leading_zeros` (`src/block.rs:220`, `:234`); hardware `lzcnt`/`tzcnt` make the broadword msb/ruler constructions (Algorithm B, Algorithm K in answer 110, Fredman-Willard) unnecessary on x86 | realised (by instruction) |
| S Huffman | `bit-reversal`, `endianness` (pf1a) | MSB-first bit reader; code-length bits reversed with `reverse_bits` (`src/block.rs:469`); big-endian loads | realised |
| S Huffman | none: canonical Huffman decoding is Vol. 1 2.3.4.5 / Vol. 3 6.2.2 material, not inventoried | L1d-resident 10-bit multi-symbol LUT (up to three symbols an entry) and `O(1)` 11..20-bit sub-table (`src/huff.rs:1-5`); two-block interleaved scanning is a recorded STOP (`frontier/dead-ends.tsv:81`) | **deficiency D1** |
| A5 RLE2 | none: RUNA/RUNB is bijective base-2 numeration (Vol. 2 4.1 territory), not inventoried | `run += (s + 1) * weight; weight <<= 1` (`src/mtf.rs:75-83`), the identity `N = (2^k - 1) + B` collapsed further in the held `decoder-composition--avx2-rle2-collapsed-huff-mtf-open` | deficiency D1 |
| A5 MTF | `sheep-and-goats-operation`, `bit-permutation-by-delta-swaps`, `perfect-shuffle` (pf1a: bit-level permutations of one word) | MTF of a 256-byte list: first 32 bytes in two registers, a move as three byte shuffles, an or and a blend, no branch on the index (`src/mtf.rs:1-5`, `:110-126`). pf1a's permutations act on the 64 bits of one register; the MTF permutes bytes across 256 positions, so they do not apply | non-operative (granularity) |
| A5 counts | `sideways-addition`, `scattered-accumulator` (pf1a) | byte counts accumulated per run, `counts[c] += run` (`src/mtf.rs:89`), so the store-forwarding chain on runs never forms | realised by a different route |
| A6 Open elimination | `dancing-links` (pf5c, 7.2.2.1) | two doubly linked node lists with `cut`, `pop_tail` and `insert` (`src/open/endpoint.rs:276-297`), links packed two to a word when ids fit in 16 bits (`:31-56`). Knuth's defining property, that a removed node keeps its links so it can be restored on backtracking, is unused: the elimination never undoes | non-operative (no backtracking to serve) |
| A6 Open elimination | `two-adic-integers`, none on addition chains (Vol. 2 4.6.3 not inventoried) | Zorich-accelerated "spirals" `x^q y` built by square-and-multiply `power` (`src/open/endpoint.rs:366-379`, `:386-438`) | deficiency D1 |
| A6 dictionary | `unique-table`, `memo-cache` (pf1b, 7.1.4) | direct-mapped `(rule id, byte)` memo plus a content-hashed spelling table that shares equal words (`src/open/endpoint.rs:510-575`); cross-block structural hash-consing of `join(l, r)` measured: 91.16% of rules shared, `0.9554x` kernel at 1T, flat at 4W (`docs/journal/2026-11-22-neon-teamwork-paradigm.md:34`, `:54`) | realised and priced |
| A6 dictionary | none: multiplicative (Fibonacci) hashing is Vol. 3 6.4, not inventoried | `key.wrapping_mul(0x9e37_79b9) >> 22` (`src/open/endpoint.rs:531`) and the spelling hash (`:586-600`) | deficiency D1 |
| A7 emission | none: XOR-linked lists are Vol. 1 2.2.4 exercise material, not inventoried | rows storing the XOR of their neighbours, read from both ends (`src/open.rs:14-15`) | deficiency D1 |
| A9 RLE1 | `zero-byte-test` (pf1a, eq. (90)ff.) | AVX2 test for four equal bytes at 62 positions at once from two adjacent-byte compares (`src/rle.rs:1-3`); the SIMD compare is the vector form of the broadword zero-byte test | realised |
| A9 CRC | `cyclic-redundancy-check`, `mor-mxor-instructions` (pf1a p.51, eq. (179)-(183), exercise 213) | carry-less multiply folding (`src/crc.rs:1-3`, `:146-147`), dissected in `docs/journal/2026-11-27-explore/crc32-bzip2-dissection.md` | **residue, tested below** |
| S scanner bound | `theorem-7-1-3p`, `theorem-7-1-3r` and primes (Brodnik-Miltersen-Munro lower bounds, pf1a p.25-27) | none | non-operative: bounds on broadword computation without the instructions x86 has (`lzcnt`, `pext`); they bound no decoder station |
| (whole) | the remaining Volume 4 material (BDDs, SAT, exact cover, tree/partition generation, Hamiltonian paths) | none | non-operative: combinatorial search and generation, with no decoder station to act on |

Every inventory concept that operates on the decoder has an independently arrived-at mibz2
counterpart already in production or already priced, except the CRC construction. The
decoder's own mathematics (interval-exchange induction, first-return maps, straight-line
programs) has no counterpart in the inventory.

## The tested residue: Knuth's MXOR CRC, generalised to CRC-32/BZIP2

**Mathematics.** pf1a's CRC-16 method finds 8x8 matrices A, B with
`a(x) x^64 = (aA)(x) + (aB)(x) x^-8 (mod p)` for every byte a, keeps an unreduced octabyte t
and one carried byte c, and reduces only at the end. For CRC-32/BZIP2 (`P = x^32 + 0x04C11DB7`,
MSB first) the same idea needs four matrices. Since `P(0) = 1`, x is invertible mod P, and
for each byte a,

    a(x) x^88 mod P = sum_{j=0..3} beta_j(a) x^(8j)    so    a(x) x^64 = sum_j beta_j(a) x^(8j-24)  (mod P).

With `U_j = t MXOR M_j` (M_j applied to every byte of t), one octabyte step is
`W = U_3 ^ (U_2 >> 8) ^ (U_1 >> 16) ^ (U_0 >> 24)` taken as an 88-bit value: its top 64 bits
enter the next t (with the next data octabyte and the previous carry at bits 40-63) and its low
24 bits are the new carry, three bytes where Knuth has one. The register is
`(t x^32 + c x^8) mod P` at the end. On a machine without MXOR the four per-byte maps are
table lookups, and the method is exactly slicing-by-8 with a deferred-reduction
representation. x86 GFNI's `vgf2p8affineqb` is MXOR: one 8x8 matrix applied to each byte of a
64-bit lane.

**Interleaving.** For throughput, the probe runs 8 (or 16) octabyte lanes at a fold distance of
64 (or 128) bytes, with matrices for `x^(8L+24)`. The bytes a lane pushes below `x^0` belong to
the next lane's top three bytes at the same step, so the carries are rotated one lane up; the
last lane's carry enters lane 0 one step later. This is the GFNI analogue of PCLMUL folding, but
it never needs a 128-bit product or a Barrett step inside the loop.

**Exactness.** `mxor_crc32.py` checks the single-stream algebra: 248/248 equal to a bitwise
CRC-32/BZIP2 reference ([results-python-exact.txt](results-python-exact.txt)).
`bench/src/main.rs` (AVX-512 + GFNI, exploration only) matches `mibz2::crc::crc32` in
6,011/6,011 cases for both the 8-lane and 16-lane forms (lengths 0..1999 three times each,
4 KiB, 64 KiB, 900,000 and 900,001 bytes, all-zero, all-ones and periodic inputs).

**Price** (this session's 4-vCPU Intel Xeon @ 2.30 GHz with GFNI and AVX-512; best of 15
interleaved rounds; [results-run2.txt](results-run2.txt)):

| Arm | ns/byte, 32 KiB | ns/byte, 900 kB | GB/s, 900 kB |
|---|---:|---:|---:|
| shipped `crc32` (PCLMUL folding) | 0.0320 | 0.0311 | 32.1 |
| shipped portable slice-by-16 | 0.3690 | 0.3723 | 2.7 |
| MXOR/GFNI, 8 lanes | 0.0698 | 0.0706 | 14.2 |
| MXOR/GFNI, 16 lanes | 0.0430 | 0.0428 | 23.4 |

**Verdict: realised as mathematics, dominated as a decoder lever.** The generalisation is exact
and 8.7x faster than the portable slice-by-16, but 1.37x slower than the shipped PCLMUL path on
a machine that has both, and the pinned i9-10900K (Comet Lake) has no GFNI, so it cannot run
there at all. The ceiling is not the issue either: at the shipped speed, CRC over the ~839 MB
Wikidata x4 output is about 26 ms of CPU in total, about 3.3 ms a worker at 8 workers against a
146.9 ms worker term (arithmetic from this machine's rate; the i9's rate is not measured
here). An infinitely fast CRC moves the 10 GB/s gap by about 2%. The probe stays a reference
for hardware without carry-less multiply but with GFNI, which no current x86 part is.

## What is missing, precisely

**D1. Volumes 1-3 are locators only, and the decoder's classical mathematics lives there.**
The scanner and the worker front end rest on canonical prefix-code decoding (Vol. 1 2.3.4.5,
Vol. 3 6.2.2), bijective numeration (RUNA/RUNB), polynomial arithmetic over GF(2) and its
fast reduction (Vol. 2 4.6, the CRC and its folding constants), multiplicative hashing
(Vol. 3 6.4), XOR-linked lists (Vol. 1 2.2.4) and addition chains (Vol. 2 4.6.3, the spiral
powers). None of these has a concept record with content: the inventory has their pages, not
their statements, theorems or costs. That matters because these are exactly the parts of the
decoder with a closed-form cost model (code length distribution against LUT width, reduction
constants against fold distance, chain length against rules emitted), where a theorem could
bound a station or suggest a construction. The pf1a CRC record is the one place the inventory
carries a formula that maps onto a station, and it was enough to derive and test a construction
in an afternoon. Without the Vol. 1-3 statements the same is not possible for S or A5.

**D2. Exercise statements and answers are absent.** Knuth places research-level material
(timing analyses, generalisations, the connections between sections) in exercises; pf1a's CRC
running time is exercise 213, and algorithms K, S, N and others appear only in answers. The
sidecars give number, page and rating. A connection carried by an exercise is invisible to a
search of the inventory, so its absence there proves nothing.

**D3. No relation joins combinatorics on words to permutation inversion.** `prime-string`
(Lyndon words, 7.2.1.1) records Algorithm F and de Bruijn cycles but no relation to cyclic
rotations, conjugacy classes or standard permutations, which is where the inverse BWT meets
that material (mibz2's own reading is in `docs/journal/monodromy/`). The decoder's live
mathematics, the interval exchange whose induction gives OpenCells (Rauzy-Veech induction,
Zorich acceleration, first returns), has no counterpart anywhere in the inventory, not even as a
target. A search there for the decoder's actual structure returns nothing because the subject is
outside TAOCP as written, not because the inventory is incomplete.

**D4. Implementations are MMIX-specific.** The CRC record names MXOR without mapping it to
the instructions machines have (`vgf2p8affineqb` on x86 GFNI; a table lookup per byte otherwise),
and the msb/ruler constructions predate `lzcnt`/`tzcnt`. Turning these into decoder evidence
needed the mapping above; the inventory's facets (MSC, ACM CCS, Wikidata) carry none of it.

## Openings

None owed. A useful next contribution would be on the knuth-fascicles side (D1, D2): content
rows for Vol. 1 2.3.4.5 / Vol. 3 6.2.2 (Huffman and canonical codes) and Vol. 2 4.6
(polynomial arithmetic over GF(2)), and statement-level exercise records for pf1a. mibz2 owes
no work on this; the CRC lever is closed by this note.
