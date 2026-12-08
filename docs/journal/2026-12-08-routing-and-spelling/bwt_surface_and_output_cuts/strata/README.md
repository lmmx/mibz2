# BWT suspension profiles

Run `python3 bwt_stratum_check.py` for the alphabet-sized streaming algorithm, endpoint-cycle oracle and exhaustive incidence checks. The table includes the endpoint marks of degree zero. It was computed on the same 233 full MONODROMY Wikidata blocks, with the threshold of 65,536 rows separating the 233 large blocks from the interleaved tiny blocks. The 12 one-MiB source windows are listed in the attached manifest, also available in [mibz2](https://github.com/lmmx/mibz2/blob/master/bench/wikidata.json).

To reproduce the table, put the published input windows in a directory named `stripe_census_sources` in filename order, then run

```sh
c++ -std=c++17 -O2 wikidata_strata.cpp -o wikidata_strata
./wikidata_strata stripe_census_sources/w*.bin > measured.csv
cmp measured.csv wikidata_strata.csv
```

The C++ implementation checks every streaming profile against an independent walk of Veech's endpoint permutation. For a genuinely streaming execution, the profile itself needs only one live path per distinct byte. The reference verifier also allocates tables proportional to the number of runs.
