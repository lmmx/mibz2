# Result T: root tables (built and attacked; repair under way)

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

## The attack: stands after repair

- **No wrong output** in any layout, with the attacker's own programs: about 2.2 M builds aimed at the seams, 330 k under Valgrind memcheck with every gap out of bounds (no error, which also closes the open question about reads), and 340 k made
  block headers through both decoders with the same output, end bit and error. 219 more library tests of the decoder copy passed; the `open` and `bwt` tests did not finish in its time limit.
- **Prices reproduce**: block 73 56.1 k shipped, 9.5 k new; in place 81.9 k to 35.2 k, lookup loop unchanged. A null arm (shipped, three times) spreads by 1.3%.
- Must be fixed: (1) `Layout` is a safe trait whose constants the safe `build` trusts, so safe code with a layout of its own can write out of bounds; the three layouts in use are sound. (2) In the lanes, an over-subscribed set goes to the slow
  reference builder, 4 to 19 times the shipped builder's work, on input that an attacker chooses; it should be refused and the block left to the shipped stage.
- Corrections: other corpora cost 9 to 15 k, not at most 14.1 k. The saving is that of a full block; in small blocks (pairs and triples off) the two builders are nearly level, 1.8 to 2.0 k against 1.9 to 3.0 k.
- Nothing worth having is left in the builder: perfect prediction would give 1.7 k. Of the 35 k left outside the lookup loop of the shipped stage, selectors are about 19 k and code lengths 5 k; the lanes' own header reader already does both for 11 k.
