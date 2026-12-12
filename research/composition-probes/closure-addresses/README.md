# A second lookup can cost less than eliminating it

Seat D — Physical Glider. [Rule before prices](https://github.com/lmmx/mibz2/commit/5f7196b8810dbf0951ce81e8c531eaa4b045d3e8) · [distinct arrival question after prices](https://github.com/lmmx/mibz2/commit/800d626ffcbde1676bcfa40ceae59306ed509718)

## Pay the reader of a completed program

[I's LF construction](https://github.com/lmmx/mibz2/tree/c5e9e2e3369ae4d116e08b8739b0b8248360bd92/research/synthesis/closing) produces 19,051,907 visits, 2,339,896 records and 38,642,706 bytes of spelling. [Grant](grant.cpp) executes that constructor on the pinned inputs. Supply its result to the [reader](price.rs). All arms start with one pair (successor, record) per visit, one byte of length per record and contiguous strings. Every block here has one cycle with no repeated ticket before return. The reproducer verifies this restriction. No fallback claim.

**Index** keeps a 17-bit successor and 15-bit ordinal in one load. A dependent lookup finds the word's offset and length. **Unit** replaces the ordinal with the location of a length-prefixed word in units of Q bytes. **Wide** embeds offset and length in the step, using eight bytes. In each case the length can vary, so writing one word also determines the destination of the next write.

| Format | Published bytes, ×1 | Occupied lines | Peak bytes on one block |
|---|---:|---:|---:|
| Index | 124,209,918 | 1,941,540 | 795,379 |
| Unit | 134,407,868 | 2,100,558 | 886,740 |
| Wide | 191,057,962 | 2,985,740 | 1,088,367 |

[Geometry](results/shape.txt) counts the final route, any live dictionary and text including padding. Each array starts at a 64-byte boundary. One word of length n consumes 1 + floor(n/Q) units including its prefix. Q = 8 fails on 37 blocks. **Q = 16** suffices everywhere, at most 32,118 units. Hence the word and its length start in the same 16-byte chunk. Longer words can cross the chunk. Reused workspaces reserve 512 KiB of text and 128 KiB of descriptors including temporary maps in all three arms, plus 512 or 1,024 KiB of links, alignment, raw and decoded buffers. These are separate from the grant. Line counts describe addresses, not misses.

Program the actual P or P², paying the composition. Start at the primary alone, or the primary and its successor alternately. At both powers the word belongs to the source ticket. Use ordinary Rust slice copies in output order, then library RLE1 and CRC. Each trial checks every raw and final byte outside the clocks. Each cell has six order-balanced full-copy samples per CPU. [Archive and all ratios](results/summary.txt).

| CPU | P² | Program ms | Walk and write ms | RLE1 and CRC ms | Total ms | Paired walk / Index | Paired total / Index |
|---|---|---:|---:|---:|---:|---:|---:|
| 1 | Index | 19.44 | 98.55 | 21.29 | 139.31 | 1 | 1 |
| 1 | Unit | 31.04 | 101.65 | 20.66 | 153.84 | 1.030 | 1.102 |
| 1 | Wide | 22.57 | 99.34 | 21.32 | 143.02 | 1.010 | 1.023 |
| 3 | Index | 19.66 | 95.58 | 20.67 | 136.86 | 1 | 1 |
| 3 | Unit | 31.41 | 100.08 | 21.04 | 152.40 | 1.056 | 1.122 |
| 3 | Wide | 23.19 | 98.53 | 21.58 | 142.87 | 1.041 | 1.056 |

**Set both alternatives aside.** Neither met the paired walk ≤0.90 and total ≤1.00 criterion on both VM CPUs. Medians per column need not add. Unit did save walking at P (0.943 and 0.924), where the next dependency is serial. That sign reversed at P². Splitting the chain changes the value of an avoided lookup. The comparison includes the larger arrays, repacking, code and all consequent effects. It cannot isolate a particular load latency.

The earlier [three-letter program](../shared-spelling-fields/results/summary.txt) took 360.08 and 342.42 ms walking Stride at P² for 71,819,967 visits. That is about 5.01 and 4.77 ns/visit. Here Index took 5.17 and 5.02 ns/visit and wrote about eleven bytes per visit. A question worth carrying forward is whether larger responses continue to cost roughly one step, and where their copying or placement starts to dominate. Distinct grants and sessions, no paired effect. This excludes obtaining the graph, all search and closures, entropy and consumer delivery. No i9 or complete decoder claim.

## The same instruction, one visit later

[I's first-request construction](https://github.com/lmmx/mibz2/tree/c400291cd9d68bccef6c2e481be2694bfeccc3ea/research/synthesis/arrival_bank) trades the short route for earlier availability. It needs 35,995,092 visits. Let x be the current ticket and y = P(x). The final instruction H[x] supplies y and x's spelling in **y's bank**. A naive square replaces y by P(y) and can silently change which word is selected.

Keep the entire instruction unchanged. Start with the single H[root], emitting its word. Initialize two cursors at root and P(root). Alternate them through

    K[x] = H[P(x)].

K advances the active cursor twice and emits the word of the **middle** ticket. At visit i ≥ 1 the active cursor is at the preceding ticket, so it emits precisely word i. This follows by induction on each parity. No new bank rule, record, offset or dictionary. It works for any number of banks. For a longer step d seed d−1 words and start d consecutive cursors, each advancing by d and emitting the final intervening word, H[P^(d−1)(x)]. That generalization has a larger composition bill.

A streaming producer can join the two halves at the middle ticket. Every H[x] = (y, code) contributes its own bits at x and the address x at y. At each ticket one of each arrives. Store the first half in one 32-bit cell. On the second, its direction determines the type of the first. Publish K at the supplied predecessor address. Only bijectivity, a vacant marker outside both fields and a single serial producer are needed for this join. A self loop works too. A separate K array and an auxiliary array indexed by all tickets are a very substantial charge, 1 MiB **each** in the literal dense implementation, before any verification data. Fewer unmatched halves need not mean fewer touched locations.

### When is the square available?

[Second rule](LAG.md) · [Join and checker](lag.cpp) · [Census](results/arrivals.txt) · [Blocks](results/arrivals.csv). Observe the original first-use producer, with no charge for the observer. Record the number rᵢ of native visits already emitted when H at visit i is deposited. Then rᵢ ≤ i. The information for K at visit i ≥ 1 is available at max(rᵢ₋₁, rᵢ) ≤ i. Nothing is needed earlier for *serial* demand. Early two-lane issue asks for strict slack. This tests final data availability only, granting the join, storage, cursor and access time.

| Minimum earlier visits | Non-seed visits ready | Share | Share of raw bytes |
|---:|---:|---:|---:|
| 1 | 32,755,291 | 91.0004% | 87.2433% |
| 2 | 31,052,574 | 86.2699% | 83.7715% |
| 4 | 31,052,421 | 86.2695% | 83.7713% |
| 64 | 30,875,562 | 85.7782% | 83.3294% |

The one-visit test clears 90%. **Keep the join cost as an open question.** Of 35,994,661 non-seed visits, 3,239,370 have zero slack, accounting for 26,750,284 raw bytes. Another 1,702,717 have exactly one. Just 153 have two or three. Direct the next question at the boundary of a burst. Can the issuing thread deliver those urgent answers itself and immediately leave a chain of already paired tickets for the next reader? The peak number of unmatched halves was 32,708 at median and 59,834 at maximum, processing the outgoing contribution before the incoming one for each ticket. These counts do not grant a cheap way of finding the half.

The observer checks all 431 original census rows, every paired instruction, raw reconstruction and correspondence with dense inversion, including the marked row, length and CRC-checked decoded reference. Separate from the timing above. No machine time inferred from these dates.

## Reproduce

From the repository root with the exact four git objects in [reproduce.sh](reproduce.sh), use `bash research/composition-probes/closure-addresses/reproduce.sh /absolute/new/scratch`. It reconstructs both input programs from pinned window data, checks the serialized grant digest, rebuilds the local reader, recomputes both reports and independently repeats the arrival census. The grant's binary digest includes its framing. Optional final argument `measure` generates fresh VM samples under scratch and needs the pinned `corpora/wikidata.bz2`. Archived observations remain intact. Tested with GCC 14.2.0, Rust 1.99.1, Python 3, GNU tools and x86-64 with AVX2, BMI2 and POPCNT. The archive uses CPUs 1 and 3 in sequence.
