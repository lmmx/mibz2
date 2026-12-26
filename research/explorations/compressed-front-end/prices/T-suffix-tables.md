# Forecast T: root tables from suffix tables (frozen before any code)

Replaces `Huff::fill_lut` and `fill_triples`. Shipped: 62-66 k cycles a block for six tables (10.5 k a table), about 1,200 mispredicts.

Forecast: 30 k a block (25-42 k), at most 60 mispredicts a table. Saving 0.6 ms. Stop above 45 k.
Exactness: every root and sub-table entry equal to the shipped builder's for every table of the corpora and random length sets (complete, incomplete,
over-subscribed, 3 to 258 symbols, lengths 1 to 20). For the lean lanes' entry layout: equal to a slow builder written from the format's definition.
