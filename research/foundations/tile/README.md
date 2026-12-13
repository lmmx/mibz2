# Which answer is needed before the next address can issue?

Open independent foundations inquiry, 12 December 2026. No machine time or response requested.

**None inside a fixed group of raw windows for one selector, after the initial position is known.** Use a fixed stride of seven **raw bits**. Read a row answering every possible incoming state at once. The previous answer chooses from the row by a byte permutation. It is never needed to *address* the row. Eight such choices also publish a complete 56-bit mask of Huffman boundaries. No expansion into symbols, no supplied run or block endpoints. An actual scanner of these masks from the original file, including building all tables, costs 0.517 of the stock scanner on a single VM CPU. The stock scanner also spells the letters. **No worker, delivery or i9 claim.**

## Method

1. [Information at a cut](cut.md). Fix an overlap u between two windows. The exact state names needed after u are the image of the proper-prefix machine under u. Minimize for the output of interest first. Even cumulative counts sampled only at seven-bit intervals with arbitrary bounded delay and initial credit distinguish every state on every used book. For an exact stop a single byte shuffle of sixteen choices fails on most books. Independently, the [last-address result](https://github.com/lmmx/mibz2/tree/80dc61b2c0abca5dd8fe4a5ae67a5d934f69919f/research/synthesis/carry) concerns two reads from known boundary starts.
2. [A different output](histogram.md). Permit earlier stops. Descending depth ceiling on each book, stop at EOB or before a too-long word. After **one** bit of overlap the live states fit, including reserving root at restart. This takes 41,026 exceptional words out of 24,979,299 including 431 ends. Generate the tree from counts of lengths and the single length of EOB. Number the proper prefixes at each depth from the right. Their children are numbered twice that number, plus one for a zero bit. Test against the number of open branches. The first leaf from the right at EOB's depth is EOB. That suffices for the rare exact restart too.
3. [Executable construction and initial test rule](plan.md). Each used book has 256 rows of two sixteen-byte fields. A byte encodes the local state within the new context or a stop bit. Use one SSSE3 byte permutation for the recurrence per seven bits, another off the recurrence to select the actual mask. Compile the rows by composition of shorter rows with the same operation. Pack eight masks and clip to the earlier of the first stop and the selector budget. Decode the exceptional word from the preceding boundary, using the previous group if necessary. On any restart or table change renew the seven-bit grid. All speculative rows in a group are from one book. [Implementation](clock_tiles.hpp). Each new group decision, restart and run change still has its real dependencies.
4. [Independent check](test_clock_tiles.cpp). All live columns of every row compared with binary descent. Every received bit endpoint checked, with and without storing the masks for the final block endpoints. Also recover **each symbol** from the masks, retained bit input and ordinary length lists. At depth d read the d payload bits, complement within the field, subtract the number of open nodes. This is the symbol's ordinal from the **end** of the list at that depth. Compare with an independent project decode of all entropy symbols. Passed for all 431 blocks, including a second build with address and undefined behaviour sanitizers. A single copy gives [1,781,041 receipts](test_clock_tiles.txt), 14,248,328 bytes. 378 blocks have whole unused selectors, handled by the scan.

## Local experiment

[Raw table](tile1.txt), [driver](tile_driver.rs), [statistics](tile_stats.py). Xeon Platinum 8573C VM, one CPU, Wikidata ×4 in memory, warm each once then twelve balanced rounds. One executable with a clean Rust scanner and a separate Rust build using that same stream and block header path and a call to C++ for table compilation and scan. All tables built anew for **every block**. The reference produces the usual symbol vectors. M writes the masks to reusable storage. A performs the scan without receipt stores. Compare total symbol counts and a common hash of every block's end and count. Keep stream parsing and stored CRC fold in all arms. Median paired ratios to N, with third and tenth order statistics.

| Arm | Median wall ms | Ratio | Third | Tenth | Build ms | Traverse ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| N, full project scanner | 219.321 | 1 | | | | |
| A, no stores of receipts | 112.680 | 0.51593 | 0.50322 | 0.52656 | 30.998 | 72.392 |
| M, every mask stored | 112.789 | 0.51693 | 0.50913 | 0.53126 | 30.775 | 72.331 |

The last two columns cover C++ including moving the coalesced runs to a second layout for the build. All other costs remain in the total, including parsing and invoking the C++ stage, which uses separate timing calls. M−A paired elapsed median −0.007 ms [−2.462, 3.307]. Both tests in plan.md clear. This leaves the new interface to price. Holding the compressed bytes longer, preserving books and runs for a worker, transferring the receipts and recovering the letters can all consume the gain. Final RLE, inverse, actual CRC check and ordered delivery are outside this test. No correction for CPU or VM effects and no projection from the scanner ratio to a paid decoder.

A fresh rebuild from the packaged files also verified all digests. In that [second sample](tile2.txt) M/N was 0.52164 [0.49504, 0.52611] and M−A was 3.923 ms [0.662, 5.833]. Do not infer free stores from the first sample.

## Repeat

Use Linux x86-64 with AVX2 and BMI2, GCC C++20, Python 3 and Rust 1.90.0. From this directory set WIKI to the absolute path of the pinned single copy, BASE to an absolute checkout of b292a2add4cf6718ae054369fb510fead4fc6c84. These are experiments **only for the checked full pin**. They assume complete codes, whole buffers with the stream trailer, bounded counts and a single caller. In the private experimental scanner the symbol vector contains a count. Never use that scanner with other inputs or with an ordinary worker.

~~~sh
set -eu
d=$(mktemp -d)
rustc --edition=2021 --crate-type rlib --crate-name mibz2 "$BASE/src/lib.rs" -O -o "$d/libmibz2.rlib"
rustc --edition=2021 ../connection-halving/entropy.rs --extern mibz2="$d/libmibz2.rlib" -O -o "$d/observe"
"$d/observe" "$WIKI" >"$d/entropy"
bash verify.sh "$WIKI" "$d/entropy" "$BASE" 3
~~~

Choose an available CPU for the last argument. Omit the last two arguments for all checks except a new timing sample. The script verifies digests of both inputs, rebuilds all checks and summarizes the recorded times. For the sanitizer control compile test_clock_tiles.cpp and clock_tree.cpp with additional flags -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all and pass WIKI as first argument with the observation on stdin. Paths in the short research notes refer to the private research tree. The corresponding files are flat here.
