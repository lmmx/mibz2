# Discovering RLE1 weight exceptions and prescribed output cuts

The 233 selected full blocks (more than 500,000 encoded rows each) are the MONODROMY 1 corpus from the repository's twelve raw windows. The inputs contain 209,697,662 pre-RLE1 byte positions. Column decoding and the independent direct Ψ walk follow the earlier stripe census. Inputs are pinned by manifest.json, with SHA-256 digests.

## Queries and checks

With the unchanged right-end band geometry, the constructor emits the Ψ-forward binary orbit grammar in child-before-parent order. At each move a single primary-row mark (band, lane, offset into word) follows its retained or moved lane. This recovers the rotation at which the physical RLE1 decoder starts fresh. The two slices on either side of this rotation form a disjoint cover of the primary-anchored block.

A word stores its initial byte, its encoded length, its (additive) row displacement, and five head-relative entries. For each entry it stores absolute exit state, total emitted length, and an all-unit flag. Relative entries are ordinary, matching literal streaks of length 1, 2, 3 and pending count, in that order. The full exit state encodes the prior literal even when a count is pending. The all-unit flag holds when every transition emits exactly one byte. Joins use conjunction after feeding the left exit to the right child. Thirteen possible all-unit masks fit in four bits. The independent symbolic closure program proves this for the byte alphabet and also enumerates the nine pair-equality partitions. The straightforward timed C++ reference uses five bool fields and five gain/exit entries.

One traversal opens every non-unit occurrence, skipping all-unit subtrees while adding their encoded length and row displacement. At a non-unit leaf it records its destination row and weight. Looking at its immediate neighbours identifies all supplemental adjacency gaps where L is equal and weights differ. The direct oracle checks each exception and every one of the n−1 possible gaps. Here rhat uses the physically anchored increments, without optional extra sampling for wrap or primary conventions.

A second traversal finds the earliest encoded boundary attaining or exceeding each of nine decoded byte targets ceil(j D/10), with D obtained from the grammar cover. It returns each boundary's row, complete RLE1 state, encoded and decoded offset. All have been checked against the direct walk, including earliest attainment. A target falling within an emitting step selects the boundary following it.

The census found 12,026 true count positions, 11,563 non-unit weight positions, and zero within-L-run weight changes in all 233 full blocks. Thirty-seven blocks have at least one byte used both with unit and non-unit weights. In those 37, byte 10 accounted for all 111 mixed-symbol non-unit occurrences and 5,613 unit occurrences. The two query traversals use 184,812 and 119,702 node tests respectively, following 31,942 tests to form the shared rotation cover (8,102 complete nodes). The ordinary right-ended grammar contains 27,439,723 binary rules, identical to MONODROMY 1's count. The two requested positions before and after an exceptional step refer to physical encoded positions. The census's gap count charges one adjacency whenever its equal L letters emit different amounts.

## Marginal timing

timing.csv has five serial repeated timings of the two input models on a shared development host (AMD EPYC 9V74, GCC 14.2, -O3). Per block, first prepare both the ordinary grammar and a one-word-per-row table (source row and byte packed into 32 bits), and validate a trial. Then time postorder annotation of the bare child array, including reading the original run records and copying child references, plus both grammar queries. Alternate its order with a direct row walk by repetition and block parity. The row baseline receives the final decoded length for free so one walk answers both queries. Tests compare every returned offset, row, state and exception. Equality checking and result destruction follow the timer. Deriving the grammar, the primary rotation and the row table are outside these two timers, as is actual decoded byte output. The timed tasks finish at the exceptionally weighted edge list and the nine checkpoints. Comparing each exception with its two neighbours is an independently checked operation in discover.cpp.

Over all full blocks the five reports give median 0.731 s to annotate, 0.00635 s to query and 3.089 s for the direct row walk. This is a reference single-threaded marginal comparison. The shipped compressed residual walk, an integrated build, multi-worker contention and end-to-end wall time require their own measurements.

## Reproduce

Fetch the twelve raw inputs from the mibz2 bench-data branch, windows/wikidata-20261019/w00.bin through w11.bin. Verify their SHA-256s against manifest.json. The file names used in the archived CSVs were relative and began stripe_census_sources/.

```sh
c++ -O3 -std=c++17 discover.cpp -o discover
c++ -O3 -std=c++17 timing.cpp -o timing
./discover stripe_census_sources/w*.bin > reproduced.csv 2> mixed_reproduced.log
cmp census.csv reproduced.csv
cmp mixed.log mixed_reproduced.log
./timing 5 stripe_census_sources/w*.bin > machine_timing.csv
python3 entry_partitions.py
```

- [Benchmark input manifest](https://github.com/lmmx/mibz2/blob/master/bench/wikidata.json)
- [Archived windows](https://github.com/lmmx/mibz2/tree/bench-data/windows/wikidata-20261019)
