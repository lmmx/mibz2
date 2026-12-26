# Result T: root tables (builder's report; the independent attack is still running)

Against `T-suffix-tables.md`, frozen at 02aa7023a and left as it was. Model cycles for six tables, from traces of code that ran. Nothing was timed.

| block | shipped | new, shipped layout | new, lanes' layout |
|---|---:|---:|---:|
| Wikidata 73 | 56,677 | 9,432 | 9,227 |
| Wikidata 71 | 64,227 | 9,605 | 9,357 |
| Wikidata 200 | 65,105 | 10,510 | 10,146 |
| Wikidata 350 | 74,901 | 10,696 | 10,410 |
| text 20 | 73,520 | 11,011 | 10,810 |
| cargo 20 | 75,804 | 14,102 | 13,959 |

- Forecast 30 k (25-42 k), at most 60 mispredicts a table. Result 9-11 k on Wikidata, about 19 mispredicts a table. **The forecast missed, on the cheap side**: it priced
  either of two designs alone, and the builder joins them in one pass over the root.
- In place in a copy of the decoder, the Huffman stage outside its lookup loop falls from 81.9 k to 35.2 k cycles on block 73 and from 88.6 k to 34.5 k on block 71. By the
  forecast's own rule (0.0185 ms per 1,000 cycles a block) that is 0.86 and 1.00 ms, against 0.6 ms forecast. A model price, not a measurement.
- Exactness, as the builder reports it: every table of 603 corpus blocks, 1.3 M random length sets, and 120,600 damaged blocks refused or read as the shipped decoder does; 15
  deliberate breakages all caught. 42 of the decoder copy's 357 library tests were run, not the whole suite. No Miri.
- Over-subscribed sets and sets that need more than 1,024 second-level cells are refused and must go to the shipped builder, which therefore stays.
- What is left of that stage, about 26 k cycles a block, is header, selectors and the reading of code lengths.
