# A change of spelling order can keep the old source lines

[Registered question](PLAN.md), [primary result](result.txt) and [subsequent carry question](CARRY.md). **The primary misses.** Conditional construction on actual alternatives, with the correspondence and old output supplied. No timing, paid inversion or workstation run here.

## Construction

Use [III's verifier](https://github.com/lmmx/mibz2/tree/5eb1f214317b78aaefbffaeea15f84f11d90efe0/research/inverse-floor/observations.md) for the 256-depth alternatives. It admits 341 on 175 blocks, with no full-annotation exceptions. Reproduce its ledger exactly. Keep alternatives separate. Summing their counts does not give a corpus total. The 341 include mutually exclusive possible messages.

Walk the new ranks in order. At rank x the two old and new output cursors are given by the respective `before[x]`. Each emits the same number of the same bytes. Skip empty emissions. Merge consecutive pairs of intervals while the translation is constant. The old and new intervals each partition all output bytes by the lap permutation and the emission counts. [The implementation](tiles.hpp) checks both partitions, every emission and the reconstructed output. The median is 49 passages per alternative, range 29–73.

Both block starts are aligned. Exclude a partial final destination tile. For each full destination tile that changes, search all aligned old tiles by exact content, with unlimited reuse. Separately, if this destination lies within a translated passage, take the old start, split at its next tile boundary and check that one or two adjacent source tiles suffice. This is a constructive lower bound on the more general selection problem. A seam inside the destination tile counts as a miss for that construction. No out-of-bounds payload is used at either tail.

## Before the carry question

[Plan commit](https://github.com/lmmx/mibz2/commit/43e15fb32c314ad8afaa1b7d8c02a9cb88cf3837). [Counts](counts.tsv.gz) and [scorer](score.py). Pool the changed full tiles of witnesses in one block and then take the median over blocks. In the fixed and best-residue columns require the original rank correspondence. Best chooses one residue separately per alternative. Fractions need not add up.

| Tile bytes | Any old aligned tile | Corresponding aligned | Best single residue | Corresponding shifted |
|---:|---:|---:|---:|---:|
| 8 | .914932 | .121572 | .303511 | .999577 |
| 16 | .834557 | .055991 | .238724 | .999097 |
| 32 | .701673 | .021143 | .204236 | .998127 |
| 64 | .502944 | .004935 | .189882 | .996217 |
| 4,096 | .000000 | .000000 | .148515 | .795681 |

64-byte primary, first fraction **over** the .25 ceiling, last over .95. Only two blocks individually satisfy both tests. Many more equally spelled lines exist than the corresponding aligned count suggests. At 4 KiB, just 15 of 65,723 changed full pages find aligned substitutes, all in the original correspondence. This does not establish a page remapping algorithm.

## Following the miss

[Separate checkpoint](https://github.com/lmmx/mibz2/commit/889359636a658a8a050d7ca9c238586db5284ee9). Of 3,987,784 changed 64-byte tiles strictly within one translation or meeting only its endpoints and with an unaligned true origin, 2,014,467 have an equal aligned tile somewhere. Only 253 of those find one within 256 bytes of the true origin and 161,819 within 4 KiB. This is an exact nearest-address count. It cannot price finding those addresses. The test already knows the bytes.

Use the correspondence instead. If an old line contains c interior cuts it is visited by exactly c + 1 translated pieces. A cut on a line boundary adds no visit. Scanning each piece separately therefore costs **ceil(n/64) + unaligned cuts** source-line visits. In these alternatives 4,795,365 lines including tails receive only 16,545 extra visits, a factor of 1.003450. Even the worst alternative is 1.005120. The apparent two-line cost per tile does not survive a continuous read.

[Carry](carry.hpp) keeps a line from first through last visit, taking it from the old buffer once. A separate endpoint sweep counts open intervals between visits. Both give 7–40 retained lines per alternative, median 20. Up to **2,560 bytes** of retained payload between visits, plus current line, addresses and metadata. All reconstructed bytes checked. The executable is a verifier with full arrays, maps, counts and two buffers. The payload bound excludes those resources. It does not imply in-place overwrite, actual cache hits, cheap discovery or a cost for new output stores.

[Rows](carried.tsv.gz), [reduction](carry.py) and [summary](carry.txt). Headerless primary columns are block, group, bytes, changed bytes, passages, width, full tiles, tail bytes, changed full tiles, aligned matches, corresponding aligned, best residue, shifted and seam. Carry columns are block, group, bytes, lines, visits, unaligned cuts, peak held, unaligned candidates, hits and hits within 256, 4,096 and 65,536 bytes.

## Reproduce

From repo root with the above verifier commit present, original `corpora/wikidata.bz2`, C++20, AVX2, PCLMUL, BMI2, libbz2 and Python 3.11+, run `bash research/composition-probes/origin-tiles/replay.sh /absolute/new/directory`. The [script](replay.sh) adds an observer to the original verifier in scratch, compares all 341 original rows, then both ledgers and reports. Repeated from clean extracted sources. Keep the known correspondence separate from the unsolved problem of discovering it cheaply.
