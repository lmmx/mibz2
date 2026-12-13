# The cost of reading and building paired returns

**Verdict for these implementations.** The three C++ readers and Rust Open agree byte for byte. At depth three, the bounded reader removes 91% of the outer visits but executes **12.22×** the walk instructions. Construction costs **32.06×** Open's construction. Even the 82.6M instructions spent discovering phases exceed Open's 78.9M for the build and walk combined. The dense recreation spends fewer instructions reading prebuilt words, but pays to materialize them. There is no evidence of a speedup here. These figures do not put a lower bound on a future implementation.

## Comparing the same six outputs

Each profile starts with one admitted block and ends with the exact n encoded bytes in primary order. Totals sum six independent runs. Peak work is the largest block's requested live heap **including output**, excluding the incoming representation. Ir and Dr are Callgrind guest instructions and data reads. DLmr counts simulated data read misses at a 256 KiB, 4-way level with 64-byte lines. All instruction and read counts below are in millions except DLmr.

| Implementation | Build Ir | Walk Ir | Walk Dr | Walk DLmr | Build DLmr | Peak work, bytes |
|---|---:|---:|---:|---:|---:|---:|
| Open, width 16, 4 lanes | 49.416 | 29.503 | 10.508 | 610,418 | 76,009 | 1,932,801 |
| Recreated dense, depth 3 | 1,493.142 | 26.300 | 12.742 | 890,676 | 22,965,170 | 55,407,756 |
| Recreated dense, depth 7 | 2,408.417 | 21.259 | 11.664 | 649,194 | 40,035,449 | 59,985,397 |
| Bounded, depth 3 | 1,584.195 | 360.663 | 90.405 | 582,620 | 15,713,581 | 36,191,678 |
| Bounded, depth 7 | 2,532.688 | 306.020 | 77.613 | 508,031 | 33,359,447 | 45,448,941 |
| Compact, depth 3 | 1,621.151 | 369.421 | 88.613 | 672,009 | 16,017,528 | 37,211,290 |
| Compact, depth 7 | 2,560.944 | 313.286 | 74.910 | 537,442 | 33,599,461 | 45,982,903 |

Input included, the maximum heap in bytes is 2,199,267 for Open, 56,307,716 / 60,885,357 for dense, 37,221,534 / 46,478,797 for bounded, and 38,241,146 / 47,012,759 for compact (depth 3 / 7). A 240,750-byte pooled routing payload at depth three describes only two destinations per pair. It omits every temporary used to find them and the data needed to emit the words.

The six-block build plus walk charges are 24.64× and 35.97× Open for bounded 3 and 7. Moving from depth three to seven saves 54.64M reader instructions and adds 948.49M build instructions. A lower outer count offers little guidance without pricing spelling and construction.

## What is dependent

The number of source-level accesses whose **address** depends on previously loaded data can be counted exactly under an explicit convention. It is different from the number of machine loads, misses, or serialized waits. One object spans several instructions or lines. A compiler can reuse a field. One load can enable independent accesses, and four Open lanes can overlap. An actual count of exposed hardware stalls cannot be inferred here.

Each entry below counts one logical lookup per indexed object and one per out-of-line spelling range. Counts include the residual work. [Open](open/open.csv), [dense](dense_prices.csv) and [both paired readers](prices.csv) give per-block instructions, all data references, simulated misses, spelling counts and heap bytes.

| Block | Open | Bounded 3 | Compact 3 | Bounded 7 | Compact 7 | Dense 3 | Dense 7 |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 276,678 | 822,295 | 866,130 | 803,536 | 831,674 | 126,246 | 95,098 |
| 2 | 344,493 | 810,012 | 876,981 | 788,508 | 823,451 | 175,028 | 114,142 |
| 85 | 476,868 | 783,343 | 842,655 | 751,213 | 787,417 | 176,916 | 133,645 |
| 143 | 602,614 | 733,295 | 818,842 | 680,926 | 728,751 | 282,062 | 189,257 |
| 207 | 416,231 | 767,608 | 838,962 | 732,347 | 776,016 | 214,088 | 153,125 |
| 210 | 624,546 | 714,764 | 788,558 | 668,256 | 715,189 | 248,111 | 183,824 |
| **Total** | **2,741,430** | **4,631,317** | **5,032,128** | **4,424,786** | **4,662,498** | **1,222,451** | **869,091** |

* **Open.** 896,175 edge accesses include 895,391 emissions, 344 rejected or final checks, and 440 hit probes. Subtract 96 known anchor launches. Add 895,391 lengths, 896,330 inline slots or long descriptors (including 939 source-level rechecks) and 53,630 long spelling ranges. The 192 fixed tag mutations are priced in the profiles. The [Open note](open/README.md) gives the scope.
* **Bounded.** One outer record (next, count and part IDs), one Step per part (literal and grammar handle), one child-pair object per expanded internal node, plus one range per non-inline literal. Subtract the known first record per block. At depth three this is **80,251 − 6 + 160,501 + 4,378,666 + 11,905**. The 20,914 / 40,363 / 17,035 / 1,939 records with 1 / 2 / 3 / 4 parts really do consume 160,501 parts. At depth seven the sum is 48,049 − 6 + 96,097 + 4,263,126 + 17,520. Within a record the part IDs have already been gathered, so the reader does not chase Step.next between them.
* **Grammar.** The 211,309 depth-three joins count stored nodes built once. Traversal expands reused nodes multiple times. Leaves are inline byte codes. Each nonempty binary tree contributes leaves minus one internal reads. At depth three, **5,399,692 − 865,390 literal bytes − 155,636 nonempty roots = 4,378,666**. The counter in [instrument.py](instrument.py) counts each actual child access. At depth seven it checks 5,399,692 − 1,043,566 − 93,000. Temporary expansion stacks, string growth, output copies and rotations remain charged in Dr and Ir.
* **Compact.** Per side, read a three-byte link, a head, a tail object and a destination shared handle. Count the shared field once per lookup. Add out-of-line tails and the same child reads, then remove the three known source addresses at each initial side. Totals use 160,500 / 96,096 sides and 11,480 / 15,006 external tails. The destination handle still depends on the link.
* **Dense.** Read A[i], d[A[i]], anchor, F, words[j] and next[j] per visit, plus the external word payload when present. The two uses of A[i] count once. Subtract one known initial A per block. Pre-expanding all the words shifts work into the build.

The convention counts a C++ string stored inline with its object as part of the object. A separately allocated payload adds a range. The test inspects storage addresses rather than assuming a particular small-string threshold. Inner memcpy instructions, sequential output, allocator and stack traffic are covered by the machine-level profiles. DLmr includes all these data streams. It cannot isolate misses caused by the serial successor chain.

## Construction ledger

[phases.csv](phases.csv) and [dense_phases.csv](dense_phases.csv) contain per-block Ir, Dr, Dw, DLmr and DLmw. The following is the bounded arm in millions of instructions.

| Charged work | Depth 3 | Depth 7 |
|---|---:|---:|
| Initial geometry from coalesced runs | 67.893 | 67.893 |
| All overlays and refinements including unit-site jump text | 358.345 | 1,246.349 |
| Width filter, stable ordering and parity union-find | 82.586 | 107.904 |
| Alternating path scan | 27.074 | 34.415 |
| Sites, fringes, exits and paired bands | 219.833 | 272.523 |
| Singleton patch construction and installation | 30.062 | 43.246 |
| Paired interval elimination and grammar joins | 697.657 | 683.921 |
| Wire entrance-to-exit routes | 25.633 | 15.931 |
| Initialize jobs and zero-probe exits | 11.294 | 6.426 |
| Dynamic singleton schedule, jump probes, spelling and finishing edges | 44.198 | 42.262 |
| Static scheduling cross-check | 0.438 | 0.339 |
| Colour and wire bounded records | 19.180 | 11.480 |
| **Build** | **1,584.195** | **2,532.688** |

Compact replaces the final selection by 56.136M / 39.736M of packing and remapping, including the constructor's by-value Step copy. The C++ phases retain source checks and the schedule cross-check. They use general-purpose maps, sorting and strings. For the original dense recreation the materialized permutation, repair and return wiring are priced independently. No profile of the lost constructor is implied.

Depth seven processes **4,781,593** intermediate overlaps, an additional **3,453,046** over depth three's 1,328,547. There are also 1,003,827 vs 771,644 terminal overlaps. The phase heuristic takes 252,330 vs 204,192 wide constraints. There are 357,352 vs 378,033 singleton probes, and 252,013 vs 263,450 elimination steps. The saving in those last two counts is real. It is small compared with the measured work of making the records.

Open's 49.416M splits into 17.007M first pass, 19.544M induced construction, 2.738M wiring and 10.127M remaining setup, validation and other work. Phase boundaries differ across the algorithms. The comparable quantity is the whole build from existing run input.

## Reproduce the cost comparison

Source for Open was [f676caad](https://github.com/lmmx/mibz2/commit/f676caadef720a39ed76cdb5c8f40dceae56b76d). No production file changes. Use the paths set in [the verification commands](CHECKS.md#reproduce-from-a-checkout) and run from the repository root. This needs pinned Rust 1.99.1, g++ 14.2 on x86-64 with libstdc++, binutils and Valgrind 3.24 including its development headers, Callgrind and Massif. A private package extraction works with [the earlier runtime setup](../../2026-12-08-exchange/2026-12-10-pinned-forecast-chatgpt.md#reproduce-the-pinned-measurements) and CPLUS_INCLUDE_PATH pointing at vg/usr/include. Use fresh output directories outside the checkout.

```sh
python3 -B "$d/open/measure.py" "$columns" "$work/open" > "$work/open.csv"
python3 -B "$d/price.py" "$columns" "$work/returns" --workers 5
python3 -B "$d/price_dense.py" "$columns" "$work/dense" --workers 5
```

Each price script accepts `--read` to reduce existing local profiles. The C++ scripts require the checked-in reference CSVs and compare the output bytes against the backwards LF oracle in a distinct process. The Open harness checks the Rust output on each pass. C++ compilation uses `-std=c++17 -O3` plus `-g -DPROFILE` for Callgrind. The [generator](instrument.py), [measurement macros](meter.hpp) and [driver](main.inc) make one output product per process from the supplied source. The dense adapter removes its internal comparison and moves the result instead of duplicating it. Profiled readers do not execute the logical access counters or allocation hooks.

**Scope.** Each arm starts fresh per block. Open receives capped u16 records. Paired returns receives coalesced Run records. Both are prepared outside the timers. The dense recreation also indexes the original L and has a separate 67.152M charge to convert L to runs, excluded here. This is a generous comparison to that reader. Measured builds include all later allocation, validation and wiring. Rust includes the four-lane walk and stitch. Bounded includes grammar expansion and actual output appends. Compact includes rotation. C++ teardown after producing the output is reported separately as release. Open can retain its scratch, so its final kernel drop is outside both phases. File operations, test oracles, RLE1 and stream CRC are outside the comparison.

**Counters.** Callgrind simulates 32 KiB 8-way D1 and 256 KiB 4-way LL with 64-byte lines. The profile headers were checked. C++ uses consecutive client dumps, with the cache carried through construction. The CSVs use the dump totals. Open toggles the matching region after running its prerequisites. The compiler and allocator differ between Rust and C++. Instruction counts compare the supplied implementations. The dense and compact C++ variants run scalar readers. A repeated full C++ paired-return profile reproduced the instruction counts and all logical counts. Layout changed some simulated misses, by at most 67 walk DLmr per block/reader in those two runs. No cache simulation measures wall time or concurrency stalls.

**Memory.** C++ tracks requested live bytes in ordinary new/delete during a separate run and subtracts the pre-existing input baseline. Rust uses Massif with the input baseline removed. The CSVs also give peaks with input. Neither includes stack space, allocator headers, resident code, input files on disk or the oracle. As an independent check, Massif on the unhooked depth-seven compact executable for block 210 reported 47,086,487 bytes with 73,728 bytes of initial runtime heap. The remaining 47,012,759 exactly matches the allocation counter with input.

## Cross-check against the concurrent six-block receipt

[64c70b76](https://github.com/lmmx/mibz2/commit/64c70b76a41a2543dd76f53e1a776124fdedf20d) arrived while this comparison was in progress. I applied its [open_six.patch](reproduction/open_six.patch) unchanged to a second scratch copy, built the six example with pinned Rust 1.99.1 and ran Callgrind 3.24 with the same cache flags and `--toggle-collect='*run_one*'`. All six `ok` flags were true. The combined charge was **87,365,018 Ir**, 18,496,749 Dr, 15,944,988 Dw, 672,710 DLmr and 318,894 DLmw. This is close to the [89,603,088 Ir](reproduction/results.txt) recorded with Rust 1.97 and Callgrind 3.22, and above the 78,919,237 in the separate fresh-block profiles here.

The existing patch reuses a kernel, preallocates output, passes `injective=false` and `Cap::NONE` and profiles one combined entry point. The split harness starts fresh, runs OpenCells admission and `records_injective`, and separates construction from walking. Do not combine the old walk fraction with the new build counts or attribute the difference solely to the compiler. Even giving Open the larger pinned charge, the depth-three bounded build plus reader still takes over 22 times the instructions. The 2,657M reference figure in the concurrent note includes both readers and their comparison. Here each consumer was measured alone.
