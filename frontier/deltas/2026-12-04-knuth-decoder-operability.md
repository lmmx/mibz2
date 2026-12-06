claim: explore--knuth-decoder-operability
by: claude-code
outcome: done
evidence: research/explorations/knuth-decoder-operability/REPORT.md

Mapped every decoder station's mathematics against the read-only spin-arb/knuth-fascicles
inventory (ad101d654633). Its operative material is Section 7.1.3's bitwise formulas, all of
which mibz2 already uses where they matter. The one untried operative item, Knuth's MXOR CRC,
was generalised to CRC-32/BZIP2 (four 8x8 GF(2) matrices an octabyte), proved bit-exact against
bitwise CRC and libbzip2 block CRCs, and measured as AVX2 and GFNI kernels: exact, no byte
reversal, and 0.34x / 0.47x the shipped PCLMULQDQ fold at 900 KB (frozen rule 1.10x; STOP).
Cause: an 8x8 product consumes 8 bits a byte lane against a carry-less multiply's 64.

Recorded the precise deficiencies: Huffman, move-to-front, distribution counting, permutation
cycles, Euclid/continued fractions and GF(2) polynomial arithmetic exist only as index locators
(no statement or analysis), and the BWT, interval exchanges and Lyndon factorisation are absent.
Each entry names the decoder decision the missing content would have informed. No production
change; no hardware run.

Utility: 2 | closes the matrix-CRC route with its cause and names where the inventory must grow.
Sensed: the inventory is operative only where Knuth already wrote a formula; the decoder's big costs rest on volumes 1-3.
Incidents: none.
