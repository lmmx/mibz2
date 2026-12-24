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

## Held-out result (attempt 1)

Medians of 15 paired rounds, arm `tabl` (per-table root, long codes resolved in the loop);
raw tables in `results/heldout-*.txt`. Every output, sparse position and end bit matched.

| input | default | JCC-aligned |
|---|---:|---:|
| cc1 | 0.897 | 0.907 |
| static archives | 0.902 | 0.907 |
| shared libraries | 0.917 | 0.923 |
| rlibs | 0.946 | 0.950 |
| librustc_driver | 0.949 | 0.950 |
| node | 0.979 | 0.982 |
| Perl library | 0.973 | 0.979 |
| documentation | 1.002 | 1.007 |
| Wikidata | 0.996 | 0.998 |
| text | **1.0054** | 1.0046 |
| random | 0.998 | 0.994 |
| records | 1.005 | 1.001 |

**Clause 3 fails**, by 0.0004, on `text` in the default build. No `text` table is wide, so the
cost was the machinery's: a block decided whether any table was wide by scanning its selector
runs. Clause 2 was worded loosely. The median over the six executable and library inputs
passes (0.931 and 0.937), but read file by file node fails it, and librustc_driver sits on the
0.95 line in the JCC build. I report the stricter reading as a miss for node.

## Repair and port (attempt 2)

The header now records whether any table is wide, so a narrow block pays one test. That is the
source in this branch. Same files, 15 paired rounds (`results/port-*.txt`):

| input | default | JCC-aligned |
|---|---:|---:|
| cc1 | 0.890 | 0.906 |
| static archives | 0.898 | 0.905 |
| shared libraries | 0.926 | 0.923 |
| rlibs | 0.957 | 0.958 |
| librustc_driver | 0.955 | 0.951 |
| node | 0.980 | 0.980 |
| Perl library | 0.973 | 0.976 |
| documentation | 0.992 | 1.001 |
| Wikidata | 1.000 | 0.997 |
| text | 0.996 | 0.997 |
| random | 0.999 | 0.995 |
| records | 1.004 | 1.001 |

Three executables first read after the port, 11 rounds: cargo 0.919 / 0.922, clippy-driver
0.945 / 0.941, rustfmt 0.918 / 0.923.

**Damaged input.** 2,800 first blocks of cc1, gdb, ICU and cargo with 1 to 3 flipped bits, a
seventh also cut short, 2,394 of them with a wide table (`harness/bin/dmg.rs`). Every block gave
the base's symbols and end bit, or its error kind and end bit (1,591 decoded, 1,209 failed). In
100 failures the partial symbol buffer handed back for reuse had a different length, because the
staging chunk fills at different lookups. The crate's callers only recycle that buffer.

**Whole decoder, this VM.** Unresolved, as the budget says it should be: 12 paired rounds at 1
and 4 threads on cc1, gdb, libraries and rlibs gave CPU ratios of 0.97 to 1.02 with intervals
of several percent. All outputs matched. Four cores cannot reach the worker count at which the
scanner limits these files.

**Memory.** Each scanner scratch grows by 24 KiB, resident: six root tables of 8 KiB instead
of 4. There is one scratch per scanning thread.

## i9 registration (frozen before any i9 data)

`bench-heavy-tail-huff-i9`: whole decodes of two executables of the pinned Rust toolchain
(cargo repeated 3 times, clippy-driver 6 times: 108 and 98 MB), Wikidata and text, against the
base commit, 16 paired rounds at 1 and 10 threads. `score.py` holds the rule. PASS needs an
executable faster beyond noise at 10 threads and no cell slower beyond noise.

Predictions. The scan is 13.3% of cargo's one-thread decode, so 8 to 9 workers are about where
it starts to limit the wall. At 10 threads I expect the executables at 0.95 to 0.99, less than
the VM's scan gain because of the smaller L1 cache; at 1 thread 0.99 to 1.00; Wikidata and text
level. An executable slower beyond noise would mean the cache cost wins on the i9, and the wide
root should then be dropped or gated on the observed L1 size.

**What a PASS would not settle.** PERFORMANCE-POLICY §2 accepts a speed change on a primary
gain, on Wikidata or text. This change is level there by design and gains on files outside the
benchmark. Adopting it on a PASS is therefore Louis's decision, not the scorer's.

## Reproduce

`harness/` holds the screen's drivers, a one-crate binary depending on this repository by path
(edition 2021, `lto = "fat"`, one codegen unit). Copy `src/{bits,huff,block}.rs` of the base into
`src/base`, apply the arm scripts, and run `ab FILES` (`R` sets the rounds). `heldout.sh`
builds the held-out inputs from the machine's own files, so only the toolchain executables are
byte-reproducible elsewhere.
