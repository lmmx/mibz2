# Send only the future page

[Origin](PLAN.md) · [Constructors](address.hpp) · [Loads](walk.hpp) · [Actual instructions](low.asm) · [Question about ignoring address bits](https://github.com/lmmx/mibz2/commit/61ccc46cb)

Take any permutation F on up to 2²⁰ positions with outgoing labels W of 12 bits. Let L and H retain the low 16 and remaining four address bits respectively. Use a record at x containing

    L(Fx)   |   H(F²x)   |   W(x) shifted left by 20.

Enter with L(x), the physical base for H(x), and a second base for H(Fx). On the current slot issue MOVZX of its low half and a full load of the same word. The low half is the next index, usable as is. The word carries the label and forms the next-but-one base. The two bases alternate. The index chain needs only one memory instruction per step. The other chain needs a memory instruction and a mask and scaled addition every two steps. The extra load and the addressing mode are real costs. This changes no line identity and uses no padding on a supplied 20-bit permutation. The calculation of H(F²x) may itself be a full extra dependent lookup during construction. At [III's](https://github.com/lmmx/mibz2/blob/449b0deefee087446da0b9862e7392ef824b67b1/research/inverse-floor/three.md) word widths the same shared payload layout is possible because those four high address bits are merely sent two positions before use. Marked entry needs one extra page indication. No assertion about the price of the load on the i9.

## Getting the right bits without chasing a second address

In the [retained geometry](../between/README.md) use 18 bits for addresses. In S order one can obtain the two necessary bits by indexing a second time. In T order there is a cheaper observation. Let N assign to each S occurrence its ordinal in T. Leave a gap **before** any letter group that would straddle a 65,536-slot address page. Within-letter ranks are unchanged. Let B be the band landing map, with the same gaps skipped in T. Work with

    F(t) = N(B(t)),     W(t) = the reversed band word.

Start at N(mark). Write g(a) for the high bits assigned to a whole bucket and Ls(s) for the S letter. Then

    H(F²t) = g( Ls(B(Ft)) ).

This can use a byte at F(t) prepared by **one range copy per band** of the S letters during setup. No ordinal of B(Ft) is needed. Or follow the band cursor for Ls(B(t)) to obtain B(Ft) and read the same letter there. Enumerate B(t) in S order using a sparse directory initialized at the start of each band. This gives N by incrementing cursors. To initialize the two bases read the record at the unique band position with B(t)=mark. Its low half and the mark letter give N(mark). Its remaining address bits give the next base.

The largest retained letter count is only 13,790. [Whole letters](partition.txt) fit four pages on every large block, three on all but 14. Padding takes 563,970 slots, 2.12% of the initial position count. The construction requires a guard on page count and individual letter size on other data.

## Does it pay?

[Checks](verify.cpp) · [Totals](check.txt). Compare against stable sort on synthetic permutations including exact page boundaries, and on every large block. Both T variants checked at all rows as well as in the actual loaded chain. Reverse, expand RLE1, compare all final bytes and block CRCs. [Clock](price.cpp) · [Raw](price.csv) · [Reductions](price.txt). Xeon 8573C VM CPU 2, GCC 14, warmup then twelve balanced rounds per block. Median summed ms ×1. Setup starts with bands, dictionary, S letters and marked position, workspace provisioned. Use folds the ordered identifiers in a single chain. No fixture loading, geometry induction, small blocks, service, spelling, output or checking in these numbers.

| Layout | Setup | Use | Total |
|---|---:|---:|---:|
| S, 32 bits, mask | 43.520 | 148.763 | 193.173 |
| S, 32 bits, second lookup | 65.360 | 156.489 | 222.053 |
| S, 64 bits, separate fields | 53.932 | 242.072 | 296.895 |
| T, 32 bits, mask | 46.162 | 148.255 | 195.917 |
| T, 32 bits, preparatory copy | 60.967 | 154.132 | 215.276 |
| T, 32 bits, band cursor | 82.589 | 154.360 | 236.538 |

Moving the page calculation off the immediate arithmetic chain is real. It is not enough here. The paired use ratios to their corresponding controls are 1.0637 in S and 1.0559 or 1.0462 in T. The additional preparation is also real. Reject these exact executions. The [next construction](../sums/PLAN.md) has no lookahead and uses redundancy in the hardware address calculation itself.

Run `bash research/synthesis/early_base/replay.sh "$scratch" "$data"` with absolute paths to scratch and the [pinned data](../diagonal/replay.sh) on x86-64 with GCC. A fresh geometry export uses [Rust](../couples/export.sh). Keep the supplied-geometry and trusted-index assumptions when interpreting these tests.
