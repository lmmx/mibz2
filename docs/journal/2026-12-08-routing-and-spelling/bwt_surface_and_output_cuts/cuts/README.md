# Nine exact output cuts from a bare orbit grammar and the run-length BWT

The query input comprises the pre-existing right-end binary grammar's child IDs, the offset of the physical primary row in its root word, the original BWT run records, and the bzip2 primary index. The timing charges acquiring all physical RLE1 count/literal labels from the compressed BWT, certifying the labels on the original bands, annotating this bare grammar, and returning nine cut tuples. The reference's primary offset is tracked by one mark during ordinary induction. Building the child arrays and tracking that mark are outside the timed region.

The nine thresholds are ceil(jD/10) for j=1 through 9 and decoded block length D. Each reported cut has the earliest encoded boundary that attains or exceeds its threshold, its decoded offset, its suffix/BWT row, and its full RLE1 entering state. For a threshold within a multi-byte emission that cut is the following encoded boundary. The direct row control gets D for free and stops as soon as it has produced the ninth cut.

## Algorithm

1. In the run-length BWT, backward-search all factors of four identical bytes. Move forward four positions to each candidate count, cutting off wrap via the primary row. Following the short forward links between candidate positions enforces the bzip2 cooldown after each accepted count. Sparse candidate discovery is in sparse_profile.hpp. It returns (destination row, byte) for every actual count, including byte value one.
2. Merge the sorted list with the original run records. In the 233 full benchmark blocks, the count bit is constant on every original band. The code certifies this for each run. Set its byte-output weight to its byte if count-labelled, and one otherwise. The certification fails explicitly for inputs requiring further refinement.
3. Read the binary rules in creation order and sum encoded lengths, row displacements and scalar output weights from their children. The fields are integer additions independent of the entering RLE1 state. The root's weight supplies D. Split the root word at the physical primary offset to get two sets of complete grammar nodes. To seek cuts, descend into nodes containing a target and skip nodes that finish earlier, updating the row, encoded position and decoded offset.
4. Reconstruct the full entering state for a chosen encoded boundary via at most four backwards moves from its suffix row. Stop at the physical beginning, a count-labelled edge, a change of byte or four identical literal bytes. The last case is pending, and the remembered byte is available for actually emitting a count. Count labels for weight-one bytes remain necessary.

## Checks and timing

I used the same 233 full MONODROMY blocks as the companion RLE1 disagreement census. A separate direct walk certifies all sparse run labels, including invisible count bytes of value one. Every returned cut agrees with both a stateful-grammar oracle and a plain direct walk. All 2,097 checkpoints required 113,599 query node tests, 31,942 tests to form the rotation cover, and 4,232 predecessor searches for entering state (mean 2.02 per checkpoint).

Five repetitions, alternating treatment order by block parity and repetition, on a shared AMD EPYC 9V74 host, single thread with GCC 14.2 -O3, are in combined_timing.csv. Across the entire corpus, median stage times were 130.635 ms for sparse acquisition including MoveIndex and band labelling, 119.387 ms for scalar annotation, and 2.110 ms to query. Median total was 251.591 ms. A prebuilt 32-bit Ψ-table walk stopping at the ninth cut took median 3.040 s. The five paired time ratios have median 0.08336, range 0.07955–0.10168.

The comparison starts with an unannotated grammar and its primary offset available on one side, a packed Ψ lookup table and final decoded length available on the other. It excludes byte emission, the physical decoder's existing compressed residual walk, multi-worker execution, and end-to-end timing. Correctness-oracle rich rule annotations and their full walk are performed outside the timers. This reference establishes marginal cost under these supplied representations.

## Reproduce

Obtain the twelve raw windows named in manifest.json at mibz2's bench-data branch, windows/wikidata-20261019. Verify all SHA-256s from the manifest. Place the files in stripe_census_sources/ and run the following in the extracted directory.

```sh
c++ -std=c++17 -O3 -Wall -Wextra scalar.cpp -o scalar
./scalar 5 stripe_census_sources/w*.bin > machine_timing.csv
```

- [Benchmark manifest](https://github.com/lmmx/mibz2/blob/master/bench/wikidata.json)
- [Archived windows](https://github.com/lmmx/mibz2/tree/bench-data/windows/wikidata-20261019)

## Starting both sides at run records

A second experiment (full.cpp and final_timing.csv) starts both treatments with the same sequence of source, destination, width and byte records plus the primary row. Neither receives a grammar, packed row table or final decoded length. On the grammar side, build the sparse index, find all count edges, certify uniformity and label the original bands. Then stable-counting-sort the bands on byte and execute ordinary right-end induction. The program emits all 27,439,723 binary rules and computes their three scalar sums in the same loop, transporting a single primary marker during induction. Finally select the nine cuts, recover their entering states and release the temporary label and grammar arenas. The selection column for this control includes those final arena releases.

On the direct side build the packed table, walk from the physical primary once, and store (row, encoded position, decoded offset, entering state) at every 1024th position. The last offset supplies D. Locate each requested threshold among these samples and finish with at most 1024 extra direct moves per returned cut. Release the table and sample buffers. The experiment compares all 2,097 resulting tuples for equality, outside each timer. Both treatments defer release of the small cuts vector. The oracle produces the same direct reference answers from separate state and timing. The table constructor and all geometry work are charged in this full-from-records comparison. Parsing entropy-coded data, emitting decoded bytes, concurrent workers and production Open's compressed residual walk remain outside its scope.

```sh
c++ -std=c++17 -O3 -Wall -Wextra full.cpp -o full
./full 5 stripe_census_sources/w*.bin > full_machine_timing.csv
```

The five paired repetitions gave median 595.659 ms for the complete scalar route and 2981.571 ms for the complete direct route. The median paired ratio was 0.19886 (range 0.19276–0.22735).
