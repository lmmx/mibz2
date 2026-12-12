# The choice of addends is the spelling

[Plan](PLAN.md) · [Dual load and producer](sum.hpp) · [Actual instructions](loads.asm) · [Earlier solution with a future page](../early_base/README.md)

This gives a small answer to [III](https://github.com/lmmx/mibz2/commit/61ccc46cb). A CPU can indeed ignore bits of a fully exact address, even though they are all loaded and go straight into generating the next address. It does this by ignoring the distinction between different pairs of numbers with the same sum. **The chosen pair can spell a word of unrelated content.** There is a small physical cost per operation in this case. That is already enough to reject it.

## A tight reach

Ask for one load location at displacement D + u + sv with scale s in {1,2,4,8}. The two independent 16-bit operands u,v were at the previous location. Allow every one of C different words for every destination x of a table with m consecutive four-byte positions. No restriction on what words can follow each other or which destinations can carry the same word. Assume C≤8192. Set H=65535.

At scale 8 the number of pairs giving t is the number of integers v with

    max(0, ceil((t−H)/8)) ≤ v ≤ min(H, floor(t/8)).

For 0≤t≤H that is 1+floor(t/8). From H to 8H it is 8192 since H+1 is a multiple of eight. At the other end it is symmetric by replacing both arguments by their complements. Thus the usable sums are exactly [8(C−1),9H−8(C−1)]. The largest number of positions is

    1 + floor((9H − 16(C−1))/4).

Even at C=8192 this exceeds the entire available span at scale four and smaller. This bound holds for a common displacement, two unsigned halves, no address wrap and the per-destination requirement. In particular it is not a bound on a single tour where each destination has just one realized incoming word.

At C=2048 this gives **139,266** slots. Put D at table start less 16,376. Given desired successor x and word w in [0,C), let k=w if x<126978 and k=w+6144 otherwise. Store

    u = 4(x mod 2)+8k
    v = floor(x/2)+C−1−k.

Then u+8v=4x+8(C−1), the sum needed. On the low side floor(x/2)≤63488. On the high side it runs from 63489 to 69632, so both cases fit. Recover w as floor(u/8) mod C off the recurrence. A starting address uses the same equation with word zero. The assembly loads the two unsigned halves directly into the index registers. It performs no masking, addition or spelling operation on the inter-load register paths.

## The producer can do it to a whole band

Take [S letters and T bands](../between/README.md). Within each band the successor x advances by one while w is constant. At most one band crosses the split since the destinations partition S. Within one side of the split, advancing x by two adds just 65,536 to the 32-bit record. Advancing by one from an even position adds four. Two vector constants selected by the parity of the start and an initial broadcast suffice. Write eight lanes and advance by four units of 65,536 each time. Overshoot goes into the next band or into seven guard records. The final selection is unchanged. No per-link conversion. This addresses a real cost in the first attempt, even though the consumption test below still fails.

Fixed-displacement measurements use a single statically placed scratch table in a non-PIE binary. To allow a variable location the Linux x86-64 executable separately tests a thread-relative base held in GS and restored on exit. This is an experiment in a standalone process with an otherwise unused GS. No production or other application uses the segment here. Setting and restoring it are once per process outside the measurement. Both placements are compared with their corresponding regular 32-bit tables. Larger blocks use the ordinary mask version.

[Verification](verify.cpp) and [totals](check.txt). Check the full 285,216,768 arithmetic pairs and both real load programs at all 139,266 addresses in synthetic self loops. On the 233 large blocks, 190 qualify, accounting for **19,063,893** of 26,567,581 positions. Check every eligible record and every word in walk order, and all 233 marked walks against known output bytes and CRCs via the checked ordinary sequence. 28,159 actual addresses require the higher representation.

## A verdict for this dependency

[VM measurement](price.cpp) · [First](price.csv) · [Repeat](confirm.csv) · [Paired reductions](price.txt) and [repeat](confirm.txt). Xeon 8573C, one thread CPU 2, GCC 14, the same ordered fold as [early base](../early_base/walk.hpp), warmup then twelve balanced rounds per block. Sums per ×1 then medians. Start from valid supplied geometry, dictionary and letters. No allocation, small blocks, byte delivery, verification, receipt of these observations or service inside the clock. The first measurement overlapped an unrelated worktree checkout briefly. The repeat ran alone. The following table is repeat ms for the 190 eligible blocks and corresponding paired total ratios.

| Layout | Build | Chain | Total | Paired to its ordinary placement |
|---|---:|---:|---:|---:|
| Dynamic regular | 32.024 | 110.873 | 143.189 | 1 |
| Fixed regular | 33.678 | 107.067 | 140.321 | 1 |
| Convert each link, fixed | 51.749 | 114.953 | 166.186 | 1.1887 |
| Generate in bands, fixed | 36.555 | 116.225 | 152.832 | 1.0736 |
| Generate in bands, GS | 36.114 | 136.274 | 171.478 | 1.2159 |
| Convert each link, GS | 51.163 | 132.432 | 183.154 | 1.2886 |

The fixed band constructor costs .6666 and .7251 of the individual conversion in the two runs. But consumption alone loses at 1.0650 and 1.0791 of the fixed regular placement. The total with 43 ordinary fallbacks still loses at 1.0485 and 1.0539. Merely arranging two arithmetic-free register paths did not make the physical operation cheaper. The same negative finding with both forms of early addressing makes this a poor organizing principle for the core investigation. No i9 result.

Reproduce on a standalone x86-64 Linux process with a free GS and non-PIE support. Run `bash research/synthesis/sums/replay.sh "$scratch" "$data"` with absolute directories and the [pinned data](../diagonal/replay.sh). A fresh geometry export also uses [Rust](../couples/export.sh).
