# A table whose entries act on move widths

[Question](PLAN.md) · [Carry](entry.hpp) · [Smaller table](narrow.hpp) · [Bitmap control](bitmap.hpp) · [Trial](check.cpp)

**A real move and its width have the same arithmetic origin.** Keep one unfinished word V with a rank r below a positive counter v, using p bits for the rank. At a literal of rank r initialize V to 2^p + r. The next k repeat digits, low bit first, of unsigned value b act by

    X = 2^k − 1 + b
    V ← V + (X << floor(log₂ V)).

Indeed after t digits v equals 2^t plus their low-first value. Its high bit is exactly the first unconsumed place of the scaled counter. This law includes an incoming prefix of unknown length. Initialize once with a rank-zero dummy at counter one, and subtract one from its counter at the end. Drop the dummy if zero. The transition is independent of Huffman table changes.

For a packet of known symbols only the initial digits need this action. Everything following the first positive move can be evaluated in advance relative to the packet itself. If h moves occur, write the adjusted boundary word followed by the first h−1 closed words and retain the new last word. If none occur, advance no pointer and retain the adjusted word. Both cases use one stencil of stores with a small allowance for dead words. At EOB write the pending word. Combining packets is associative. Where the second packet starts with digits, they either extend the first packet's own last move or add to its initial digits by the same operation. This is also a repair law. A known interior can receive an unknown entering word without redoing **any** closed interior move. The initial carry and the aggregate represented by the last word remain sensitive to adjoining events. This observation alone supplies neither a known interior from unaligned bits nor its symbol index.

## Comparison

Use the [earlier trusted header interface](../cylinders/README.md) including complete active tables with depths through 17, end at most 255 and padded input. All readers start from the payload bit, build the root and tail tables afresh, obey every selector limit through EOB and produce the **same u32 per move** with p=8. No full symbol tape given. X1. Every delivered pair and ending bit checked on 431 blocks against independently unpacked runs and the bitwise reader. The harness constructs reference data before timing. The time includes the table transforms and writing the moves. No time for loading, memory allocation of the reused buffers, headers, MTF resolution to letters, inversion or delivery. The measured code is for valid input within the row bound.

* Bitmap decodes up to three whole symbols in one root lookup to bytes. Using nonzero and literal masks, the bit at the next literal is the high one of the current count. Includes the end bit. A 32-position batch also loads the next 32 positions.
* Pack transforms each base entry to 64 bits. It can close three records, using deposit to widen two 16-bit interior words. At width ten it closes 14,810,635 moves in the fast path. Out of 11,751,264 main steps, 1,391,398 fast entries only extend a previous move and 1,841,188 both extend and start. There are 166,851 slow steps plus 258,707 tail singles.
* Slim caps positive moves at two and uses a 32-bit table. Up to three Huffman symbols. Use p=7 internally, ten bits sufficient for a new word. An entry entirely of digits has no new word, even if applied to the dummy it would generate a value outside ten bits. The initial assertion forgot this. The final version writes zero to the unused field. Includes a vectorizable pass for widening the low rank fields to p=8. Up to 128 letters.

[Paired prices](price.csv), [reduction](report.txt), [inclusive instructions](bill.ir). GNU C++ 14.2 on the development Xeon VM. 19 shuffled orders, each reading one copy. Callgrind 3.24 collected once separately with a brk growth warning. Relative to Bitmap 10, using paired medians.

| Arm | ms | Ratio | Wins | Instructions |
|---|---:|---:|---:|---:|
| Bitmap 10 | 114.63 | 1 | – | 631,590,110 |
| Bitmap 9 | 119.50 | 1.037 | 7 | 602,118,335 |
| Pack 10 | 109.44 | .953 | 16 | 700,670,024 |
| Pack 9 | 104.07 | .901 | 18 | 641,561,182 |
| Slim 10 | 111.00 | .968 | 13 | 754,179,701 |
| Slim 9 | 108.99 | .957 | 16 | 683,592,506 |

The fastest measured implementation did more instructions than the control. Against the stock front the ledger changes again. The bitmap stage in stock spends its per-move operations on MTF at the same time, avoiding a separate normalized tape. The real compiler and entropy reader are different. A complete experiment must put this information to use.

[Small controls](tiny.cpp) · [ASan and UBSan](tiny.txt). 398,164 rank-width tests. All digit and two-move streams up to eight symbols, long random cases, widths up to 1,048,575 including synthetic values beyond the block bound. Alternative packet lengths one to three, guarded bitmap and Pack carry. Tiny covers the **arithmetic**, including empty cases, independently of Huffman parsing. The C++ readers do not check malicious input. In particular unrestricted successive digit appends could overflow. The actual implementation needs either bounded updates or detection and refusal on the first oversized counter, and a checked sum and end.

Recheck with `bash research/synthesis/directors/replay.sh "$w"` after [fixture recovery](../diagonal/replay.sh) with an absolute w. For fresh samples run `"$w/di-check" "$w/blocks" 19`. For instruction totals add `-DBILL -g` to its build, run with one repeat under Callgrind with collection off initially, then use inclusive annotation. [Coding ranges](coding.txt) are a root-table census, unweighted by use. Optional sample.cpp prints code lengths by table for a blocks directory and one or more indices.
