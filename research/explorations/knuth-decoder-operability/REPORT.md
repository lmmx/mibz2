# What the Knuth inventory can and cannot do for the decoder

Investigation `explore--knuth-decoder-operability`, 4 December 2026. mibz2 master
`1f1083a072e0`; read-only inventory `spin-arb/knuth-fascicles` at `ad101d654633` (350 concept
records, 224 with `content` rows; volume 1 to 3 sections are unit records). Log and raw data:
[INVESTIGATION.md](INVESTIGATION.md). No production change.

## Summary

The inventory is operative where Knuth has already written the operation down as a formula:
Section 7.1.3's bitwise tricks (rightmost-bit operations, sideways addition, masks, SWAR,
zero-byte tests, bit extraction) and the MXOR cyclic redundancy check. mibz2 has already absorbed
every one of those that touches a hot loop, independently of the inventory. The one operative
item it had not tried, Knuth's matrix CRC, is now generalised to CRC-32/BZIP2, proved bit-exact
and measured: it is exact and it loses (0.34x the shipped kernel on the i9's instruction set,
0.47x with GFNI), for a structural reason recorded below.

The mathematics the decoder's large costs actually rest on is not in the inventory as
mathematics. Huffman coding, move-to-front lists, distribution counting, permutation cycles,
Euclid's algorithm and continued fractions, polynomial arithmetic over GF(2) and the binary
power method are present only as **locators**: unit records copied from Knuth's index of
algorithms and theorems (`notes`: "Item list from Knuth's 'Index to Algorithms and Theorems'"),
with no statement, method, cost or condition. Nothing in the inventory treats the
Burrows-Wheeler transform, interval exchanges or Lyndon factorisation. For those stations the
precise deficiency is the missing content, and each entry below says what that content is and
which decoder decision it would have informed.

## Station by station

Station names follow [DECODER.md](../../../frontier/DECODER.md) and
[surface.tsv](../../../frontier/surface.tsv). "Absorbed" means mibz2 already does it; the pin is
where.

| station: operation | inventory material | operative? | status in mibz2 |
|---|---|---|---|
| S: canonical prefix-code decoding, multi-symbol tables | `v1:2.3.4.5` (Algorithm 2.3.4.5H, Huffman), locator only | no | Tables, BMI2 `shlx`/`shrx` refill (`src/block.rs:136-176`) and `bzhi` masks were developed without it |
| S: bit-field extraction, masks | `packing-and-unpacking` (x mod 2^n = x & (2^n-1), eq. 24), `bit-extraction-by-delta-shifts` | yes | Absorbed: `bzhi`/`shlx` throughout the scan and `runs::front_avx2` |
| S: block-magic search at any bit offset | `commafree-code` (a cyclic shift of x occurs inside xx) | partly | Checked here (`magic_overlap.py`): the 48-bit block and end magics overlap themselves or each other only by 1-3 bits (shifts 45-47), so two genuine magics can never share more than 3 bits. True but inconsequential: the finder is not the cost |
| M: move-to-front decoding | `v3:6.1` (sequential search, Algorithm 6.1Q/S/T; MTF is a 6.1 exercise topic), locator only | no | AVX2 `STEPS` shuffles (`src/runs.rs:810-826`) |
| M: RUNA/RUNB run lengths (bijective base 2) | none (no bijective numeration record) | n/a | Absorbed in a form the inventory lacks: run + 1 = 2^k + sum b_i 2^i, so `count!` reads the RUNB flags with the next symbol's bit as the leading one and takes `bzhi` (`src/runs.rs:782-796`); the literal walk is Wegner's `w &= w - 1` with `trailing_zeros` (`rightmost-bit-operations`) |
| C: bucketing runs by byte (first pass, `OutQ16`) | `v3:5.2` (Algorithm 5.2D, distribution counting), locator only | no | Engineered directly (L1d batches, OVF guards) |
| C: auxiliary interval-exchange elimination (`src/open/endpoint.rs`) | doubly linked lists: `dancing-links`, `dancing-cells`, `sparse-set` | no | The lists are circular with a sentinel and use `cut`/`insert` without undo. Dancing cells replace links by a permutation and its inverse because a backtracking search undoes deletions in LIFO order; the elimination never undoes anything and inserts in the middle, so the precondition that makes sparse sets cheap is absent |
| C: spiral contraction, `power()` by squaring | `v2:4.5.3` (Euclid, Algorithm 4.5.3L, Theorems E/F/W), `v2:4.6.3` (binary method), locators only | no | The Rauzy census (`docs/journal/2026-11-24-algorithm-level/rauzy-census/`) already measured step counts as sums of partial quotients and closed accelerated orders (`right_zorich` 1.01-1.11x slower) |
| C: rule dictionary, hash-consing | `unique-table`, `memo-cache` (BDD-specific), `v3:6.4` locator | weakly | Hash-consing presumes repeated (left, right) pairs; `gen_cache.pairs` hit 1.06% (surface.tsv `C-A6b`), and spellings are deduplicated instead |
| E: following the LF cycle; lanes from sampled anchors | `v1:1.3.3` (Algorithms 1.3.3I/J, inverse permutations, cycle structure), locator only | no | Forward 4-lane walk (`src/open/lanes.rs`) |
| R: RLE1 runs of four equal bytes | `zero-byte-test`, `swar` | yes | Absorbed in wider form: AVX2 two-load run scanning (dead-ends rows 18, 56) |
| R: CRC-32/BZIP2 | `cyclic-redundancy-check`, `mor-mxor-instructions` (pf1a p.51 eqs. 179-183) | yes, but dominated | E1 below. The shipped kernel's own mathematics (carry-less folding by x^512 and x^576, `src/crc.rs:110-170`) is `v2:4.6.1`/4.6.2 polynomial arithmetic, a locator only |
| rank/select in constructors | `sideways-addition` | yes | Absorbed: `count_ones` tables (`src/bwt.rs:661-672`), popcount rank tables in `research/permutation-constructor-probes/band-bipartite-f1a/` |

## E1: Knuth's matrix CRC on CRC-32/BZIP2

Knuth's octabyte method (`cyclic-redundancy-check`, pf1a eqs. (182)-(183)) rests on an identity:
for every byte alpha, alpha(x) x^64 = (alpha A)(x) + (alpha B)(x) x^-8 (mod p). Because MMIX's MXOR
applies one 8x8 matrix to all eight bytes of a word, two MXORs fold a 64-bit state forward by 64
bits, one byte being carried. The record's polynomial is the 16-bit p = x^16 + x^15 + x^2 + 1.

For bzip2's degree-32 polynomial the identity needs four matrices:
alpha(x) x^64 = sum over j = 0..3 of (alpha A_j)(x) x^(-8j) (mod P), where A_j's image of alpha
is byte j of alpha(x) x^88 mod P (x is invertible because P(0) = 1). The fold becomes, on
little-endian 64-bit lanes,
T' = W xor U0 xor (U1 << 8) xor (U2 << 16) xor (U3 << 24) xor C, with
C' = (U1 >> 56) xor (U2 >> 48) xor (U3 >> 40) and U_j = A_j applied to every byte of T.
The register is (t x^32 + c x^8) mod P at the end. [mxor_crc32.py](mxor_crc32.py) checks it
against bitwise CRC-32/BZIP2 on 2,007 inputs (including the catalogue check value 0xFC891918) and
against libbzip2's stored block CRCs on 6/6 streams.

This form has one real merit. The carry-less multiply forces the MSB-first CRC to byte-reverse
every 16-byte load (one `PSHUFB` each, on port 5 beside `PCLMULQDQ` on Intel: the obstruction the
[CRC dissection](../../../docs/journal/2026-11-27-explore/crc32-bzip2-dissection.md) priced). The
matrices act on whole bytes, so the byte order becomes nothing more than the direction of a
64-bit shift, and no reversal is needed.

Measured ([mxor-bench](mxor-bench/src/main.rs), 16 gathered stripes, both arms exact on 8,202
buffers first; 2.1 GHz KVM Xeon with GFNI, warm, one thread, 11 interleaved rounds):

| bytes | shipped | matrices by two `PSHUFB` (AVX2 only, the i9's set) | matrices by `GF2P8AFFINEQB` |
|---:|---:|---:|---:|
| 65,536 | 18.53 GB/s | 3.86 GB/s (0.21x) | 6.00 GB/s (0.32x) |
| 900,000 | 21.11 GB/s | 7.13 GB/s (0.34x) | 10.01 GB/s (0.47x) |

The frozen rule asked for 1.10x at both sizes; both arms stop. The reason is information density,
not scheduling. A `PCLMULQDQ` consumes 64 data bits against the constant; an 8x8 matrix product
consumes 8 bits a byte lane, and a degree-32 polynomial needs four products for every byte. Per
32 data bytes the GFNI arm issues about 22 vector uops (4 affine, 6 shifts, 7 XORs, a gather)
against about 12 for the shipped fold, roughly the measured ratio. On the i9 each product is two
`PSHUFB` on port 5, 16 per 64 bytes against the shipped kernel's 12, so the arm is dominated
before it is measured. More stripes add parallelism, not fewer uops. The matrix CRC becomes
competitive only where one instruction multiplies a whole word by a matrix: MMIX's MXOR, for
which Knuth designed it.

## Deficiencies, precisely

Each of these is mathematics a decoder decision needed, which the inventory names but does not
state. "Locator" means a unit record with item labels and page numbers only.

1. **Huffman coding (`v1:2.3.4.5`, locator).** Missing: the canonical-code construction,
   Kraft's equality, and expected codeword length against entropy. It mattered because the scan's
   lookups per symbol (0.556 on Wikidata at B = 10, K = 2) are a function of the code-length
   distribution and the table geometry; a stated relation would have priced table geometries per
   block before the scanner experiments did so empirically (dead-ends rows 81, 96).
2. **Self-organising lists (`v3:6.1`, locator).** Missing: Section 6.1's analysis of self-organising files under
   the move-to-front heuristic (expected position under independent requests, the factor-of-two
   bound against the optimal static order). It mattered because the M station's branch layout is
   decided by the distribution of MTF indices (84.83% of literals have index at most 15); the
   theorem would predict that distribution from byte frequencies.
3. **Distribution counting and permutations (`v3:5.2`, `v1:1.3.3`, locators).** Missing:
   Algorithm 5.2D's stable two-pass counting and Algorithms 1.3.3I/J (inverting a permutation in
   place by following its cycles). The inverse BWT is exactly a stable counting sort (the LF map)
   followed by one cycle walk, and both of the worker's largest costs (first pass, walk) are
   engineered variants of these two algorithms. The inventory cannot currently answer even the
   question "which Knuth algorithm is the decoder's C station?".
4. **Euclid's algorithm and continued fractions (`v2:4.5.3`, locator).** Missing: the Fibonacci
   worst case, the Gauss-Kuzmin distribution of partial quotients, and the expected number of
   division steps, about (12 ln 2 / pi^2) ln n, against subtraction steps. The open kernel's elimination is Euclid by
   subtraction on interval widths (its step count is a sum of partial quotients; the
   spiral loop is Euclid by division). These laws predict how much any accelerated order can save
   before one is built; mibz2 measured it instead (rauzy census: the best order cut steps 16.7%, the proved floor
   31.4%, and the thread closed).
5. **Polynomial arithmetic mod 2 (`v2:4.6.1`, 4.6.2, locators) and the binary power method
   (`v2:4.6.3`, locator).** Missing: division of polynomials over GF(2), remainders of x^n,
   powers by squaring and addition chains. They are the mathematics of the shipped CRC folding
   constants, of combining CRCs of pieces (x^(8L) mod P, used by E1's stripes and by any
   lane-parallel CRC), and of `power()` in the elimination. The inventory's CRC record states only
   the MXOR method, so it is operative for MMIX and not for the carry-less multiply that x86
   actually offers.
6. **Words and the BWT (absent).** `prime-string` gives Definition P and Algorithm F (generating
   prime strings) but not the Chen-Fox-Lyndon factorisation, Duval's algorithm, or the
   Gessel-Reutenauer correspondence between multisets of Lyndon words and the cycles of a
   standard permutation. mibz2's own Lyndon line was withdrawn as speculative
   (`docs/journal/2026-11-18-astra-investigation-1.md`); a stated factorisation theorem is the
   piece that would let that link be tested rather than argued.

## What another investigation can use

- An exact operation: CRC-32/BZIP2 as four 8x8 GF(2) matrices per octabyte, with the matrices,
  the Python reference and a Rust kernel for GFNI and AVX2 hosts. It is not a faster CRC on any
  host tested; it is a correct CRC with no byte reversal, the right starting point only on
  hardware with a word-by-matrix instruction.
- A negative result scoped to its cause: the matrix CRC's 8-bit granularity costs four products
  a byte against the carry-less multiply's 64 bits a uop.
- The deficiency list above, which is where enriching the inventory would first bear on this
  decoder (volumes 1 to 3 content for 1.3.3, 2.3.4.5, 4.5.3, 4.6.1-4.6.3, 5.2 and 6.1).
