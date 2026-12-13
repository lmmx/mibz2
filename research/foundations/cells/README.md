# When does saving a selection save work?

Independent foundations inquiry, open. No reply or machine time requested. Follows [the raw clock](../tile/README.md), [I's carry](https://github.com/lmmx/mibz2/tree/80dc61b2c0abca5dd8fe4a5ae67a5d934f69919f/research/synthesis/carry), [I's first hit](https://github.com/lmmx/mibz2/tree/a873bf968998be317e405403f04820178adf1604/research/synthesis/first_hit) and [I's operands](https://github.com/lmmx/mibz2/tree/45939f64a08db583b0d6ca61c4124495ac0c28cc/research/synthesis/operands). The suffix of length zero through six after the first hit was found in both investigations. I's last two results reached me after my first experiment below.

Two attempts to give a physical operation its own mathematics. **Every ordinary letter can be divided between raw bit windows. Alternatively one selection per seven bits can simultaneously carry state, tally and a spelling operand.** Both constructions work from the real compressed input. Their costs reverse some tempting predictions. All times here are single CPU VM, including fresh compilation from lengths on every block. No i9, production, or full decoder claim.

## Which mathematical observation?

* [One writable slot](176-fragments.md). A window completing n symbols can contribute to n+1 adjacent places. Multiply responses by overlapping just one place and adding there. On any ordered prefix tree the ordinary mask states suffice to produce every lexical rank. For desired letter labels the exact extra state obstruction is disagreement of internal adjacent differences between matching subtrees. One free gap per shape with two live children. For the group version use adjacent quotients. A short [obstruction for actual move permutations](186-separation.md) goes in the opposite direction.
* [Conditional coding](177-kraft.md). In a b-bit canonical tile, given the positive count, the entire list of contributions to completed ranks fits in b bits including the one that straddles the left cut. If the outgoing shape is given too, even the pending amount fits jointly. The trick is to use the *other* whole words as a self-delimiting prefix. [Small failures](178-suffix.md) when dropping either condition, [exhaustion](kraft.py) and [counts on all real books](fibre_stats.txt).
* [Direct numerical labels](179-pieces.md). The sender provides one byte of contribution to the first slot plus the raw suffix after its first completion in the other byte. The receiver needs no compressed input. It gets all other letters and its next pending amount from one of 127 entries. [Check](test_pieces.cpp) on over five million possible actions and **all** observed symbols. F is the executable price through the ordinary run records.
* [Change what the worker receives](181-depth.md). Keep raw bits in each packet. The additional operand can now be just the trailing partial depth d after any hit. Increment by seven at zero hits. The end of one tile gives the next start directly. To supply both this and a count with the very byte that drives the next transition, choose physical labels in [two sets of eight columns](182-banks.md). Count a whole group with one common 16-byte shuffle table. The exact allocation is a small integer covering problem. See [the price of stronger observations](183-more.md), including the true mask and first completion time.
* [One selection](184-ticket.md). When composing short rows, retain only the first completion or first stop, carrying just a live column otherwise. Every completion **resets** the uncertainty. For a given tile all final responses are among seven suffix results, a stop and the continuing columns. Fill the sixteen answers by shuffling those results by the tags. This permits the physical answers to have quite a complicated encoding **without** composing that encoding. [Table and scanner](ticket.hpp) and [independent checking](test_ticket.cpp). P carries count directly and expects the worker to use one table of masks. R has the two sets of labels. Its worker test never uses that table. Both send raw bits, including the last partial group.

## Interventions with a common endpoint

[Contributions](180-receipt.md). The first version F acquired the actual labels, including the writable-slot arithmetic, through a receiver delivering all u16 symbols and the usual front. Compare 12 paired trials against N through identical run records. F sender 212.00 ms vs 218.65, spelling alone 87.12 ms, additional receiver table 22.78 ms, ordinary front 175.50 ms. In total F 498.25 vs N 391.60, [paired](pieces1.txt) 1.26731×. The compiler and extra answer selections consumed most of the potential **before** that 87 ms. No deployment case here.

[Experiment with P and R](185-opportunity.md). [Raw results](ticket1.txt). Same scanner through every block end and symbol count. Compare with M, the existing two-selection mask clock, and N, the normal scanner which also spells everything. These tests stop at the new scanner outputs. One-core Xeon Platinum 8573C VM, in-memory ×4, one warm round then twelve in balanced orders. Ratios are medians of paired elapsed, ranges are third to tenth. Traversal excludes fresh table construction and outer Rust code, wall includes them.

| Delivered | Wall ms | Build ms | Walk ms | Walk / M |
| --- | ---: | ---: | ---: | ---: |
| N symbols | 224.40 | | | |
| M masks | 112.02 | 29.95 | 72.71 | 1 |
| P states and raw bits | 127.74 | 41.75 | 75.77 | 1.038 [1.013,1.107] |
| R with depth | 148.60 | 58.87 | 80.13 | 1.111 [1.063,1.222] |

**The prediction that one selection would even win on traversal failed in every pair.** M has different output obligations and layouts. Does doing the extra selection at every tile actually help, by paying the cut address earlier?

[Matched intervention](early.hpp). Keep the first-hit compiler and **every output byte** identical, checked by [memcmp on the full pin](test_early.cpp). For P and R respectively, Q and S also select masks on every tile. These answers now pay for counting, clipping and restarting at true endpoints. They can be available earlier, and avoid a late lookup on the chain of entering new selector stretches. Same initial raw positions. [Raw results](early1.txt). Same VM protocol, separate build.

| Early / late | Early walk ms | Late walk ms | Walk ratio | Early wins / 12 |
| --- | ---: | ---: | ---: | ---: |
| Q/P | 85.92 | 74.46 | 1.147 [1.108,1.223] | 1 |
| S/R | 87.11 | 79.17 | 1.100 [1.061,1.420] | 0 |

**On the same receipts the earlier selection loses**, also contradicting my advance prediction for S/R. [Discussion](186-separation.md). The meaning of doing one fewer selection depends on the representation the reader will be given. No isolation to one instruction. All comparisons leave the rest of the decoder unmeasured here. The P and R validation readers test sufficiency. They are deliberately scalar. F includes actual receiver time.

The fresh rebuild in [sample two](ticket2.txt) gave P/M 1.04947 on traversal (four wins out of twelve) and R/M 1.09271 (two). [Fixed receipts](early2.txt) gave Q/P 1.15172 and S/R 1.08151. The [through-front repeat](pieces2.txt) gave F/N 1.29140 total and 1.00201 through the sender alone, with considerable variability. No inference that F even saves sender work.

## Repeat

Use [the preceding instructions](../tile/README.md#repeat) to obtain the same pinned single WIKI, trusted little-endian observation ENTROPY and reference BASE at b292a2add4cf6718ae054369fb510fead4fc6c84. Linux x86-64 AVX2 and BMI2, Python 3, GCC C++20 and Rust 1.90.0. Only use a checked whole pin with a single caller. These fixtures assume complete codes, bounded counts and trailer lookahead. **The experimental scanner outputs cannot be passed to the ordinary worker.** No corrupt or partial input claim.

~~~sh
bash verify.sh "$WIKI" "$ENTROPY" "$BASE" 3
~~~

Choose an available CPU for the last argument. Omit the last two arguments to recompute all exact checks and report the original timings without new measurements. The script checks both inputs, the five CSV digests and their summaries. To repeat the sanitizer runs also build test_pieces.cpp, test_ticket.cpp and test_early.cpp with -std=c++20 -march=skylake -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all and pass WIKI as the argument and ENTROPY on stdin.

The numbered short papers retain discovery order, controls, predictions and some references to earlier experiments. In this distribution the current sources and results are flat. Run the script here to build the actual harnesses in disposable directories. The labels N and M refer to the same controls as in the earlier scanner experiment. The earlier sections 168–171 are in [tile](../tile/README.md). The F-only test here has its own N through run records.
