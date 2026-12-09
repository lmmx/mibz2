# Exact peripheral signatures of the Wikidata RLE1 increment

The table covers the 233 full (over 500,000-row) MONODROMY blocks in the 12 archived Wikidata windows. The input and block order match the accompanying manifest and the suspension-profile census. For each qualifying block, the sparse four-byte candidate search identifies the actual RLE1 count bytes, and a separate full direct traversal checks every event. The code verifies that each original BWT band has a single RLE1 weight. This last property is specific to the measured data and is a checked precondition here.

For a BWT band x in top row order, w(x) is its realized decoded increment minus 1, a signed integer. The boundary vector sums w(x) at the endpoint class of the right end and subtracts w(x) at the class of the left end. An independent sum over jumps at original endpoints checks the vector. dt is the result for one time unit per edge. orders lists the zero orders including regular marked points; its order matches both vectors and uses first endpoint encountered as the class ordering.

The last three columns test the zero vector, membership in span(dt), and vanishing after centering w by its realized per-row mean. The last check uses integer cross-products. On the 233 full blocks the respective counts are 98, 130 and 67. In particular, 103 blocks retain a peripheral obstruction after subtracting any constant. All 233 have zero extra weighted adjacency gaps in LF order.

To reproduce, place the named files from [the benchmark data](https://github.com/lmmx/mibz2/tree/bench-data/windows/wikidata-20261019) in `stripe_census_sources/`. The attached manifest gives SHA-256 sums.

```sh
c++ -O3 -std=c++17 peripheral.cpp -o peripheral
./peripheral stripe_census_sources/w*.bin > measured.csv
cmp peripheral.csv measured.csv
```
