# Bounded tape test, frozen before implementation

**Question.** Does the quantum structure itself give enough order to
replace 96 independent shrinking and growing arrays by *one* packed
arena, keeping the direct writer useful on the real reader?

Each segment starts and stops on one lane at known quanta. It has one
64-byte page per quantum, with only its last page possibly partial. While
new segments can be assigned the live lane mask stays full. Thereafter
bits clear and never return. Thus at most eight time intervals of fixed
mask. Within an interval, the page number of a lane is the interval's
base plus (tick minus first tick) times popcount(mask), plus its ordinal
among set bits. Only the 96 segments and eight intervals need records.
An eight-page scratch suffix permits in-place left compaction during
the final intervals. The required arena in pages is at most
ceil(m / 32) + 96 + 7, no proportional directory.

Keep the primary validation and measurement contract. Build a new
paired dispatch with this lean walker (L) and the incumbent (C). Separately
rebuild the stock (S) unchanged. Use the same sizes, compilers, runner,
routes and randomization, replacing T by L. Repeat tests. Success
requires tape reservation per worker <= 540,000 bytes on this workload
and the original Seq or W3 wall gate (median <= 0.95, upper bound <1,
other route lower <=1). Report every route and comparison with stock
including RSS. Do not infer an L/T interaction by subtracting results
of the separate grids. On success consider a single bounded physical
experiment with T and L in the same comparison. Otherwise retain the
earlier signal with its caveats and no production recommendation.

## Disposition

The packed tape meets the memory bound and **misses the timing rule**.
All 12 valid and 146 damaged fixtures agreed with stock. Both modules
passed 304 random and ordered marked tours and their refusals plus
four adversarial lane-drain schedules. Every corpus check matched bytes,
block and stream checks and the fold. Exactly 932/932 eligible Open walks
took L each time, 106,270,324 visits per pass.

| Route | L/C wall | L/S wall | L/C CPU | L/C peak RSS |
|---|---:|---:|---:|---:|
| Calling thread, OpenCells | 0.9603 [0.8997, 1.0153] | 0.9837 [0.9209, 0.9924] | 0.9565 | 0.9877 |
| BzReader, 3 lazy workers | 0.9544 [0.7767, 1.0493] | 1.0069 [0.9219, 1.0395] | 0.9648 | 1.0107 |
| BzReader, 8 requested | 0.9870 [0.9594, 1.0704] | 0.9730 [0.8853, 1.0399] | 1.0038 | 1.0358 |

[Build and machine](results/two/host.txt), [checks](results/two/check.tsv),
[all observations](results/two/observations.tsv) and
[summary](results/two/summary.tsv). Retained heap per worker max
469,824 bytes, down 78.83% from T. Stack bookkeeping extra. The serial
stock comparison alone does not satisfy the rule. Trial order and the
binaries differ across grids. The workload may reward contiguous
fragment replay enough to offset savings, or reject a more demanding
inner loop. No mechanism attribution from cross-grid timing. Retain
the simpler T signal only. Test its physical scaling separately as
specified by the first grid, with an explicit memory gate.
