# Reducing requests and reducing time in the public reader

[Design before pricing](PLAN.md) · [New inversion](actual.rs) · [Archive adapter](patch.py) · [All observations](times.csv) · [Summary](price.txt) · [Change of direction](direction.txt)

**Stop this route to the target.** An 83% cut in reply positions written did not even establish a speed advantage. Reversing a whole-width walk more than halves its copy requests and wins a more modest amount of elapsed time. It remains at least 2.66 times the tour in every paired observation here. One request and its consequences are still much larger than a tour visit. A small number of active answers does not give a cheap machine for detecting and assigning them.

## From real records to decoded bytes

As in the [reader experiment](../reader/README.md), build a temporary archive from a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c, source-identical to the base of this branch. Compare the same Open and tour, using the [existing driver](https://github.com/lmmx/mibz2/blob/a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c/research/composition-probes/sentinel-tour-paid/driver.rs). Same Rust 1.99.1, optimization, fat LTO, one binary per arm. The new implementations are safe Rust. After the stock initial cap check the new arms take the Open decision in the runs inverse. Other decisions use the existing code. No changes to the user's installation or product code. These are research decoders with potentially large scratch. No adoption or cap suitability on other populations.

All three reassemble maximal runs from the 127-capped u16 records and pay to acquire both sets of coordinates. Cut the primary as a singleton in F, construct a strip vector and one u32 position at **every** raw row. The same real output loan is used for both first appearances and copies. A short marked period is repeated and clipped within the loan. The normal decoder still does finite RLE1 and CRC. The public three-worker run includes scanning, symbol transfers, scheduling, all decoding and checking, ordered delivery and the driver's fold. A fresh process first decodes the four copies as warmup, then repeats the whole four in the clock. File input, replication of the compressed stream and external references are outside.

* Eager. Compute the two incidences for the [priority policy](../poles/README.md) from the explicit positions. As soon as a frame closes with width greater than one, replace its entries by a tagged answer ID. Restore the original strip identity for a landing from the answer.
* Delay. Apply the [one-parent rule](../addresses/README.md) to exactly the same calls. Execute one-letter answers fresh. Carry multi-byte answers in a pending list until required. Still replicate each installed ID across its interval. A rank is never looked up for an actual demand after that row of the orbit is past, so we omit all retirement maintenance. For calls inside the current period no type is installed twice.
* Broad. No priorities. At a proper containment execute the whole wider strip through its first failure to fit. Jump later calls by its stored displacement, paying one memo number per full definition. Align equal-width steps in the current frame. See the [width proof](../calls/README.md) and [first-use construction](https://github.com/lmmx/mibz2/blob/992c9d0ea69aa4f45cd43d56c8f84fdd05ce77fe/research/inverse-floor/convergence.md). A frame holds the actual lane among a contiguous set of rows moving together. Therefore on a short marked orbit it also stops before skipping the isolated primary.

## Verification

[First three programs](examples.txt) agree with stable dense inversion on 1,351,857 tests, including 1,214,544 short-orbit cases. Exhaustive binary through length 13 and ternary through 9 with every primary, fixed-seed random tests, long runs and cap boundaries, up to 900,000. Runtime overflow checks and debug assertions on for these tests. [Parallel differential](altered.txt) on 37 generated streams, a concatenation and 225 alterations, checking bytes delivered **before** an error as well as error parity.

[Full checks](check.csv). Every release arm on three routes, w3, seq and d10, compared every byte to libbzip2 and checked the expected fold 2207528678264994632 for 1,724 blocks and 838,800,784 bytes. The parallel routes include combined CRCs. Seq uses Scanner and decode_block. These check runs do not enter the timing table. Instrumented w3 builds confirm 932 large blocks per arm, n=838,790,648 before RLE1. Both priority implementations make 104,884,748 requests. The [summary program](score.py) also checks their exact counts against the corresponding earlier C++ tests.

| Paid inverse arm | Copy calls | Registered answers | Answer positions overwritten | Peak extra vector capacity B |
|---|---:|---:|---:|---:|
| Eager | 25,871,540 | 20,329,160 | 780,106,600 | 13,013,904 |
| Delay | 18,204,600 | 3,717,136 | 131,036,024 | 11,835,792 |
| Broad | 44,529,828 | 7,876,684 | 0 | 12,226,704 |

The table excludes the initial 838,790,648 position entries common to all three. Capacity is per observed worker, excluding the output and the rest of the reader. The original tour made 106,270,324 visits. Its outside setup and per-visit work are very different.

## Paid observation and a countercheck

Shared Xeon VM, four-CPU quota. Ten paired rounds of w3, each arm twice in every position and twice after each different arm in a round. RSS high water in KiB for the entire process. No exclusions. Medians of paired ratios need not equal ratios of medians. Run variation is large, and separate binaries have different code layouts. These measurements cannot be transferred to the i9.

| Arm | Median ms | CPU ticks | RSS | Paired to Open | Paired to tour |
|---|---:|---:|---:|---:|---:|
| Open | 748.55 | 249.5 | 95,242 | 1 | — |
| Tour | 696.02 | 234.5 | 98,762 | .9471 | 1 |
| Eager | 2,893.82 | 893.5 | 118,372 | 3.7326 | 4.1677 |
| Delay | 2,962.42 | 912.5 | 115,652 | 3.8640 | 4.1565 |
| Broad | 2,511.02 | 783.0 | 114,884 | 3.2333 | 3.4184 |

The paired Delay/Eager median 1.0499 (3/10 faster) and CPU 1.0440 include the costs of distinguishing the different obligations. There is no estimate here of the isolated cost of a store.

Broad made far more copy calls than the earlier LF work. For this reason the [second experiment](reverse.py) uses the same code to enter the strips from L, goes to F, and reverses the result before repeating a short period. This changes strip order and mark split as well as direction, and charges reversal. [Exact](back.txt) in 450,619 raw tests, [differential](aback.txt) and [paid w3 byte checks](two.csv). 21,651,232 copies, 82,217,704 requests. Six [balanced permutations](direction.csv) of the three controls and treatments, reverse/forward paired .8793, reverse/tour 2.8620. The answer still requires discovering the correct address and acting on it tens of millions of times.

This is evidence against pursuing this family of **per-request lookup** as the main approach to the target. Even a miracle on its 929k directory entries would leave almost all of the work of allocating and traversing the positions. The [next question](../line_dates/PLAN.md) concerns whether the moment of actual construction can determine the destination of entire sets of independent actions.

Use `bash research/synthesis/public_width/replay.sh "$scratch" "$data"` with Rust 1.99.1 and the [original data](../diagonal/replay.sh) including gold. The script reruns the measurements, so use a scratch checkout to retain the observations here.
