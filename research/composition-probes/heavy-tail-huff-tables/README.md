# A wider root for heavy-tailed Huffman tables

Investigation `decoder-composition--heavy-tail-huff-tables`, base `db20935f` (0.5.36 line).

## Question

A 10-bit root table answers codes of up to 10 bits in one lookup. A longer code takes a
mispredicted branch and a second table. On Wikidata 1.4% of lookups do that, and every
earlier width comparison was made on Wikidata, text and synthetic guards. Does a per-table
choice of root width, read from the code lengths alone, help inputs whose tables have more
long codes, at no cost to Wikidata?

## Development census (shipping scanner, this VM)

| input (18 MB prefix) | symbols a lookup | lookups past the root | scan / whole decode, 1 thread |
|---|---:|---:|---:|
| gdb, cmake, ctest | 1.59 | 6.1% | 12.4% |
| docker (Go) | 1.69 | 5.3% | 10.4% |
| pandoc (Haskell) | 1.78 | 4.9% | 8.5% |
| Python bytecode | 1.72 | 5.4% | 10.8% |
| ICU data | 1.35 | 4.5% | 15.7% |
| fonts | 1.37 | 3.3% | 14.5% |
| C headers | 2.27 | 2.6% | 12.8% |
| Python source | 2.16 | 2.7% | 14.1% |
| JavaScript | 1.96 | 2.2% | 15.3% |

**Budget.** The scan is 8 to 16% of a one-thread decode of these files, so a 10% faster scan
is worth 1 to 1.5% there. It is worth more only where the scanner limits the decode, which
for the binaries is from about 8 workers up.

The tables in one block differ: in the gdb/cmake file 24% of lookups fall in tables with
under 1% of their Kraft mass past the root and 68% in tables with 3% or more.

## Mechanism

For each table, `tail = 1024 - (entries covered by codes of at most 10 bits)`, known from
the length counts before the table is filled. With `tail >= 41` (4% of the mass), a block
of at least 1,024 selectors, and at least 256 selectors using the table, the root is built
with 11 bits, otherwise with 10. Entry format, triples, sub-tables and errors are
unchanged. A block with no such table runs a loop with no width test.

## Development screen (fitted, exact on every file)

| arm, scan time against shipping | elf_c | ICU | Wikidata | text |
|---|---:|---:|---:|---:|
| per table, tail >= 31, default / JCC build | 0.881 / 0.885 | 0.889 / 0.896 | 0.996 / 1.006 | 1.001 / 1.008 |
| per table, tail >= 41, default / JCC build | 0.887 / 0.899 | 0.901 / 0.905 | 1.000 / 0.994 | 0.999 / 1.004 |

Rejected on the same screen: choosing the single-symbol loop where pair mass is below a
quarter (1.00 to 1.04), and a cap of two or three wide tables a block (the gain falls in
proportion). A 10-bit root with the long code resolved inline gives 0.96 to 0.99 alone and is
kept inside the loop.

**Known risk.** This VM has a 48 KiB L1 data cache, the i9 32 KiB. In a cachegrind model of
32 KiB, first-level misses on 4 MB of gdb go from 151 to 344 thousand while mispredictions
fall from 237 to 168 thousand. The i9 gain should be smaller than the VM's, and only the i9
can settle it. The threshold is 41, not 31, for this reason.

## Frozen rule (before any held-out file was read)

Constants 10/11 bits, tail 41, 256 selectors. Held-out files: ones not listed above, drawn
by path rule in `heldout.sh`. Scan time, paired, default and JCC-aligned builds:

1. every output, end bit position and error equal to the shipping scanner's;
2. held-out executables and libraries: median ratio at most 0.95 in both builds;
3. Wikidata and text: median at most 1.005 in both builds;
4. no held-out file above 1.02 in either build.

Passing licenses a source port, whole-decoder runs, CI's benchmark and an i9 recipe. It does
not adopt anything.
