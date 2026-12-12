# Add the unobserved suffix to the last emitted rank

Independent synthesis · 12 December · [Prefix evidence](../lengths/README.md) · [Scanner](pack.hpp) · [Trials](paid.csv)

On a canonical code the leaves below a prefix sometimes have the same depth and consecutive symbol values. In that case a window ending at this prefix already knows the number of emitted symbols and the next boundary. The packed output is a base plus a displacement of m bits read immediately after the window. Check this cylinder by its endpoints in the sorted within-length list. The end symbol is always excluded. This offers a way of obtaining part of the next rank action without passing any partial buffer to the worker.

Three-symbol form, ten-bit window. Take seven additional bits q, with the needed m at their high end. For a last output at byte i of the packed word place the lowest 7−m set bits of a mask in discarded space below bit 6, and m more at positions 6+8i through 6+8i+m−1. For m=0 use mask zero. Then

    increment = deposit(q,mask) >> 6

adds exactly the desired displacement. No bit needed for the next boundary depends on this deposit. A second version stores a BEXTR control and derives the shift from the count field. It accommodates a fourth output byte. The bill for both versions includes the larger root table. An aligned suffix with a gap in its symbol list is left for the next step or the ordinary tail table. The [reader](prices.cpp) charges per-used-table construction, locating consecutive equal selectors, refills, every payload bit through EOB and a store of all emitted symbols as bytes. Supported fixture trees are complete through depth 17 and have an end representable in a byte. The maximum length *used* is 16, but 17 is required by an active dictionary. It accepts a supplied parsed header and padded bytes with an adequate output area, and excludes parsing headers, collecting the fixture, widening, downstream construction, checksums and delivery. It is for trusted inputs. All eight readers matched the separate parser symbol by symbol and at the exact ending bit of all 431 blocks. An address/undefined behaviour sanitizer run also completed.

| Width, cap, reader | Main steps | Tail singles | Slow steps within main | Additions | Callgrind Ir | Median of paired ratios |
|---|---:|---:|---:|---:|---:|---:|
| 10, 3, whole | 11,751,264 | 258,707 | 166,851 | 0 | 354,160,566 | 1 |
| 10, 3, deposit | 10,661,577 | 241,493 | 113,936 | 1,889,908 | 414,350,755 | 1.026 |
| 10, 3, extract | 10,661,577 | 241,493 | 113,936 | 1,889,908 | 447,202,787 | .994 |
| 10, 3, whole in wide entries | 11,751,264 | 258,707 | 166,851 | 0 | 377,992,226 | 1.032 |
| 10, 4, whole | 11,255,197 | 425,931 | 165,129 | 0 | 382,979,255 | 1.041 |
| 10, 4, extract | 10,061,694 | 406,413 | 112,698 | 2,133,283 | 446,085,287 | 1.054 |
| 9, 4, extract | 11,138,747 | 426,453 | 190,624 | 2,188,644 | 407,735,654 | .990 |
| 11, 4, extract | 9,212,857 | 387,366 | 55,217 | 2,322,088 | 566,460,263 | 1.191 |

[Development Xeon VM, 17 randomized rounds](report.txt). High variation. In particular the 9-bit version has ratios from .665 to 1.960. [Instruction totals](totals.ir) from Callgrind 3.24, one execution each, on GNU C++ 14.2. There was a Valgrind brk growth warning. Every fold agreed. Reject this particular physical construction. It buys fewer table steps but pays for wider descriptors and extra instructions even in entries without displacement. This comparison is local to the C++ readers, with the same unoptimized table expansion and refill discipline. Neither the control nor the trials are directly comparable with the faster shipped scanner.

Run here after [fixture recovery](../diagonal/replay.sh) to w, an absolute directory. Policy numbers 0 whole, 1 deposit, 2 extract, 3 whole wide. In census rows after the arm are selector runs, steps, tail, slow, additions, bits, builds, root slots and tail slots. A paid row gives arm, round, milliseconds, fold.

~~~sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -mbmi -mbmi2 -mavx2 -mpopcnt -I"$inc" prices.cpp -o "$w/prices"
"$w/prices" "$w/blocks" 17 >"$w/paid.csv"
python3 report.py
g++ -std=c++17 -O3 -g -DBILL -mbmi -mbmi2 -mavx2 -mpopcnt -I"$inc" prices.cpp -o "$w/bill"
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file="$w/steps.cg" "$w/bill" "$w/blocks" 1
callgrind_annotate --inclusive=yes --auto=no "$w/steps.cg" | grep 'prices.cpp:Arm<'
~~~

The report script reads the archived samples in the working directory. To report a local run, run the script from the directory containing the new paid.csv.
