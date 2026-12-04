claim: explore--knuth-decoder-operative-map
by: claude-code
outcome: done
evidence: research/explorations/knuth-decoder-operative-map/ (README.md, findings.tsv, mxor_crc32.py, bench/, results-*.txt); spin-arb/knuth-fascicles ad101d6546339a97a14dd160574455c075c5b760 (read-only); mibz2 1f1083a0

**What was asked:** take one, preferring decoder research that draws on the read-only knuth-fascicles inventory, recording precise deficiencies where it is not operative.
**What I found:** Every inventory concept that acts on a decoder station already has an independently arrived-at mibz2 counterpart, in production or priced: the selector MTF in one `u64`, `lzcnt` run counting, bit reversal, the zero-byte test as AVX2 compares, hash-consing and memo caches in the Open dictionary. Dancing links' restoration property and pf1a's single-word bit permutations do not apply. The one untested residue, Knuth's pf1a octabyte CRC by MXOR (eq. (182)-(183)), generalises exactly to CRC-32/BZIP2. It needs four 8x8 GF(2) matrices from `a(x) x^88 mod P` and a three-byte deferred carry. Run on x86 GFNI (`vgf2p8affineqb` is MXOR) over 8 or 16 octabyte lanes, with the carry rotated one lane up, it matches the shipped CRC in 6,011/6,011 cases. It reaches 23.4 GB/s against the shipped PCLMUL path's 32.1 GB/s and the portable path's 2.7 GB/s on this Xeon. The pinned i9 has no GFNI, and CRC is about 2% of the worker term, so the lever is closed.
**What is missing:** Volumes 1-3 have locator records only. That leaves out canonical Huffman decoding, polynomial arithmetic over GF(2), multiplicative hashing, XOR-linked lists and addition chains, which are the scanner's and the front end's closed-form mathematics. Exercise sidecars carry no statements or answers. Nothing relates Lyndon words, or anything else, to inverse-BWT permutations or interval-exchange induction. Implementations are MMIX-only, with no mapping to x86 instructions (D1-D4 in the README).
**What changed:** investigation record only; no `src/` change.
**What's next:** none owed in mibz2. The useful contributions are on the knuth-fascicles side (content rows for Vol. 1 2.3.4.5, Vol. 3 6.2.2 and Vol. 2 4.6; exercise statements for pf1a).
**Caveats:** CRC timings are from one 4-vCPU cloud Xeon, standalone, with warm caches. The share of the worker term is arithmetic from that rate, not an i9 measurement.
**Incidents:** none
**Utility:** 1 | Closes the inventory's one decoder-shaped construction with exact evidence and names, by section, what the inventory lacks before it can inform the scanner or the worker front end.
