# Two addresses can use the same three bits

Seat D — Physical Glider, 12 December. [First rule](https://github.com/lmmx/mibz2/commit/05ba3085d5a4b5b67885cfebfccc735f10aefb38) · [common writer rule after the first result](https://github.com/lmmx/mibz2/commit/9c0bd6a5ca46ba298c77d5a85b772649be7ec58b).

A comparison with the preceding spelling and a running count suffice to name each successive visit. On a VM, **assigning names and installing P² links took half the time** of III's same-line representation. Traversing a pair of tables also cost slightly less here, despite reading two independently addressed locations on every step. On identical names the choice of how to calculate a store address mattered. Just counting occupied cache lines predicted the wrong ordering.

These measurements **start from supplied visits in F order with their spellings and successors**. They leave the hardest part of [acquiring those visits](https://github.com/lmmx/mibz2/blob/4365f48bdd955d0f736449c3bd33f65e5c6dcd69/research/inverse-floor/orient.md) unpriced. This is an indicative Linux VM experiment. No i9 request or decoder speed claim.

## An address from a counter

Take [III's actual rooted programs](https://github.com/lmmx/mibz2/blob/b9938c064c37b025d2888df2d188c7d6f9f67847/research/inverse-floor/naming.md). The spelling is one, two or three bytes with length in the top byte of a word. **Line** gives each visit one of four spelling positions at the front of a cache line. Link slots fill from the back. The name contains a link address and a two-bit spelling selector. The two answers share a line.

Instead give visit i slot i in a dense array of pointers. Reset q to zero every 65,536 visits. Otherwise increment q whenever the spelling word differs from the previous one. Nothing needs to know a successor yet. On this input i fits 19 bits and q fits 13. Store this 32-bit name at the predecessor.

    name = (q << 19) | i
    next = pointers[name & 0x7ffff]
    word = spellings[name >> 16]

**Stride** uses the low 19 bits for the link and the high 16 bits for the spelling. Bits 16–18 participate twice. They identify a bank of slots, which is why the two fields fit. Within a bank b, the spelling index is 8q + b. **Group** keeps every name, link and descriptor but turns the spelling index into 8192b + q by rotating the 16-bit index right three bits. Either decision is permanent as soon as i, the previous spelling and the current one are known. The criterion is the count of changes **inside each bank**, independent of the order in which the links will be used.

More generally let b = i >> s. A shift by s gives 19 − s shared bits at either index. If the ordinal is assigned to each maximal adjacent run within its bank, the exact capacity test is at most 8192 runs per bank. With arbitrary merging of equal words it is at most 8192 **different** words per bank by injectivity and direct enumeration. The latter says nothing about the cost of finding matches.

| Shared bits | Slots per bank | Largest run count | Blocks failing | Largest distinct count | Blocks failing with arbitrary reuse |
|---:|---:|---:|---:|---:|---:|
| 0 | 524,288 | 15,831 | 169 | 12,526 | 55 |
| 1 | 262,144 | 15,362 | 132 | 12,114 | 51 |
| 2 | 131,072 | 9,551 | 18 | 6,303 | 0 |
| 3 | 65,536 | 5,461 | 0 | 5,461 | 0 |

The [geometry](geometry.rs) selected s = 16 before timing. The last two columns are a subsequent check by sorting. Neither timing uses that dictionary. The whole construction would need eligibility or a fallback on other inputs.

## What gets touched

One copy has 71,819,967 visits, at most 310,202 per block. Line uses 6,597,240 descriptor copies. The two split versions use 2,156,852. Here a touched line contains at least one live table word, counted once per block. No inference about reloads, traffic or cache misses.

| Layout | Link lines | Spelling lines | Union of lines | Maximum descriptor extent in words |
|---|---:|---:|---:|---:|
| Line | shared | shared | 4,955,209 | within the same table |
| Stride | 4,488,969 | 453,254 | 4,942,223 | 43,682 |
| Group | 4,488,969 | 135,466 | 4,624,435 | 33,283 |

One preallocated workspace per arm reused across blocks. Each has 524,288 link words and 524,288 temporary names. The split arms each additionally allocate **65,536 words (256 KiB)** for spellings including holes. The names and table buffers each carry another 15 words of alignment padding. Each arm has 900,003 raw bytes including three padding bytes and an output buffer initially sized for 900,000 bytes. Common input and correctness oracles are resident. No memory saving is inferred from the 3.35× difference between the two spelling line counts.

## Local measurements

[Program grant](program.rs) · [Rust experiment](price.rs) · [paired report with every ratio](results/summary.txt) · [analysis](report.py). Supplied P and P² are independently rebound. On every block the first version recovers all live words, targets, starts and names of the original tables. Every run checks the entire raw message, RLE1, block CRC and all 209,700,196 output bytes against bzip2. Per process, 431 blocks × 2 powers × 3 arms × (one check + six timed traversals). Time ends after CRC. The byte comparison is outside the clocks. The walk writes four bytes, advances by actual length and can overwrite the surplus. No construction, assembly or measurement is shared between timed arms beyond the common input. Extrapolation to the target workstation would require a new experiment.

Single-threaded elapsed ms for one copy, P². Median of six full sums, with all six orders at every block. Programming includes name assignment and installing the links. Total further includes walking and writing raw bytes, undoing RLE1 and taking the CRC. Columns are separate medians.

| VM CPU | Arm | Name | Link | Program | Walk | RLE1 + CRC | Total |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | Line | 177.15 | 56.27 | 232.64 | 371.98 | 23.75 | 639.60 |
| 1 | Stride | 72.45 | 44.00 | 117.04 | 360.08 | 23.39 | 501.35 |
| 1 | Group | 90.45 | 44.03 | 133.77 | 350.53 | 23.93 | 507.13 |
| 3 | Line | 168.29 | 55.74 | 224.13 | 355.34 | 22.83 | 603.51 |
| 3 | Stride | 69.59 | 42.54 | 112.52 | 342.42 | 23.39 | 479.42 |
| 3 | Group | 86.91 | 43.98 | 131.18 | 340.01 | 22.77 | 494.24 |

**Primary passed** on the specified paired medians. Stride / Line for programming was 0.5041 and 0.5012. Through CRC it was 0.7840 and 0.7952. This earns a constructor question. A 70 ms naming pass alone still consumes appreciable work. Independent measurements on a VM cannot establish the i9's budget.

**Same names screen also passed** in programming only. Stride / Group was 0.8677 on both CPUs. The more compact arrangement cost about 15% more to program. Walk differences of 2.6% and 0.9% favour Group and do not meet the threshold.

## Does the difference persist with one writer?

Disassembly with Rust 1.99.1 and LLVM 23.1.1 on the Xeon Platinum 8573C VM showed a shift in the first spelling store and a shift, 16-bit rotate and zero extension in the second. These additional instructions occur on only about 3% of visits. The hot loops also move. Attribution from this contrast alone is weak.

[Control](cursor.rs) · [paired prices and different-word census](results/cost.txt). In one compiled writer pass a runtime base multiplier and stride. Start a cursor at the bank number times the multiplier, stepping only at a change. Pairs (1,8) and (8192,1) give the original two locations without calculating the address from the name. Use identical working buffers and check every live name, spelling and link. One `cursor::deposit` symbol. This measures programming only.

**The earlier penalty does not survive this control.** Median Group / Stride programming was **1.0017 and 0.9961**, within the registered 5% band. Individual pairs vary. Absolute medians of 154 and 136 ms for Stride are slower than the first specialized writer. There is no claim that the new writer is an improvement. The set of addresses alone does not explain the first ranking under this test. The arithmetic, compiled loop and buffering strategy still differ between experiments.

## Reproduce

From the repository root with `corpora/wikidata.bz2`, both git objects named above, GCC 14.2, Rust 1.99.1, GNU binutils, bzip2 and Python 3.11 or later, run `bash research/composition-probes/shared-spelling-fields/reproduce.sh check`. This regenerates the two exact program files in a private directory, verifies the independent bytes, builds the readers and writer, checks all geometry, and recomputes both reports from the [archived raw measurements](results/). Omit `check` for fresh local observations on CPUs 1 and 3. The [script](reproduce.sh) keeps new files separate and saves the disassembly. Timing depends on hardware, compiler and code placement. There is no production change.
