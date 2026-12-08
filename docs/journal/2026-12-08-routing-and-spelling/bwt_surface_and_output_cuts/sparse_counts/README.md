# Acquiring RLE1 count edges from the ordinary run records

The input is a single-cycle cyclic BWT with its physical primary row. The census selects the same 233 full blocks as the MONODROMY experiment. The input manifest identifies the twelve benchmark windows. The code uses the unmodified run decoder from the preceding LF stripe census.

For each occurring byte x, backward search for xxxx. For each row in this interval, take four forward Ψ moves. The destination is the encoded position t whose preceding four bytes are equal. Discard any occurrence for which one of the four moves reaches the primary row, since its context would cross the physical start. Take one additional Ψ move to read the candidate byte and identify the corresponding row of the last column.

An encoded byte is a count precisely when it is a candidate and the preceding four positions contain no actual count. Every candidate has at most one nearest following candidate within four steps before the physical end. Finding these links needs at most three additional Ψ moves per candidate, since the first is already known. They form disjoint paths. Traverse each from its start, accept the first candidate and then accept the next one at distance at least five from the last accepted candidate. Count byte 1 is retained even though its output weight equals that of a literal.

With M cyclic quartet occurrences, the implementation constructs its run index in O(r+q) and then uses O((q+M) log(r+1) + M log(M+1)) time for an alphabet of q occurring bytes, plus the fixed byte alphabet scan. It uses O(r+q+M) words. Homogeneous inputs can have M of order n. A full Ψ walk is called separately as an independent exact comparison. It is excluded from acquisition timing.

## Results

All 12,026 candidate bytes on 209,697,662 input rows were actual counts. There were no links within four positions and no candidates removed by a physical seam in these blocks. Exactly 11,563 counts have non-unit output weight. None splits an original BWT run. The search used 96,205 Ψ moves. census.csv includes individual counts as well as a single development-host timing sample for constructing the index and querying it. See the paired scalar/control timing for the cuts experiment.

## Reproduce

Fetch the twelve w00.bin to w11.bin files under windows/wikidata-20261019 from the bench-data branch of lmmx/mibz2. Verify their digests using the included manifest. With a C++17 compiler and the window files in a directory named stripe_census_sources, run these commands.

```sh
c++ -O3 -std=c++17 sparse_counts.cpp -o census
./census stripe_census_sources/w*.bin > reproduced.csv
c++ -O3 -std=c++17 sparse_counts_test.cpp -o check
./check
```

The test compares primitive words on two symbols through length 13, on three through length 8, and 1,000 seeded long-run cases. Of its 26,927 cases, 5,393 have candidate neighbours within four positions, 7,039 lose a candidate at the physical seam, and 4,256 add weighted boundaries inside ordinary runs.
