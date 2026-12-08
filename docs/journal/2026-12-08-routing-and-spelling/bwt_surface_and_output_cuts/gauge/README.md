# RLE1 trace horizons and the orientation lift

Run `python first_rle1_disagreement_check.py` to compare the three-run first
mismatch oracle with direct emission traces on 30,524 words. It also checks
that the first four bytes decide trace equality when 0x01 never occurs four
times consecutively. Run `python twisted_rle_gauge_check.py` to reproduce
the order-preserving byte relabellings, equal LF orbits, adjacent chains,
and 2-or-3 versus constant-2 drift per 16-byte macro.

The C++ program reads the same 12 archived bzip2 windows as the Wikidata
stripe census, and reuses its entropy decoder. It computes the number of
0x01 symbols and cyclic 0x01 0x01 factors from the BWT run records. Build
and run from a directory with the windows in stripe_census_sources/:

    c++ -O3 -std=c++17 one_census.cpp -o one_census
    ./one_census stripe_census_sources/w*.bin > reproduced.csv
    cmp reproduced.csv one_counts.csv

In all 431 complete blocks there are 463 encoded symbols 0x01 and zero
occurrences of two consecutive ones. The 233 full blocks (n > 500,000)
have 209,697,662 encoded positions and all 463 single ones. With arbitrary
binary input the unbounded part of the oracle is a single next-non-one
query. Costs of reaching the starting chain row and getting its states
remain separate.
