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
