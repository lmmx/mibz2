# Result H: lean Huffman lanes (builder's report; the independent attack is still running)

Against `H-lean-lanes.md`, frozen at 02aa7023a and left as it was. Model cycles from traces of code that ran, thousands a block. Nothing was timed.

| | result | forecast | range | stop |
|---|---:|---:|---:|---:|
| one lane, loop (block 73; shipped 571) | 418 | 460 | 430-510 | 520 |
| two lanes, loop (blocks 73+75; shipped 560 a block) | 260 | 305 | 285-350 | 400 |
| three lanes, loop (71+73+75; shipped 553 a block) | 221 | - | - | - |
| whole stage, block 73, two lanes and shipped tables (a sum, not a run) | 335 | 385 | - | - |
| whole stage, two lanes and T's builder (run) | 280 | - | - | - |

- The whole shipped stage is 652 k on block 73. With two lanes and T's builder it is 280 k: 372 k less, which contains T's saving. At 0.0185 ms per 1,000 cycles that is 6.9 ms
  before any discount and before the cost of pairing. **Not a measurement.**
- The model may flatter it: it gives the earlier, closed pair 0.13 of the stage, where a virtual machine once measured 0.08 to 0.11.
- Not priced: blocks without a partner, the second symbol array read back from L3, the small blocks between full ones, the longer block's lone tail in a driver.
- Secondary, two lanes, loop, both blocks together: text 10+11 1,924 against 3,984; `cargo` 10+11 5,854 against 12,955 (from an earlier build with the same loop).
- Exactness, as the builder reports it: every block of eight corpora in one, two and three lanes; 36,826 damaged copies and 3,118 cuts ending at an unreadable page; 6,000 made
  codebooks. Same output, same refusal and same error bit as the shipped stage. Where a lane cannot decide, it asks the shipped stage (2 cases in all).
- The loops are assembly behind an unsafe trait: they trust the table they are given. This needs the unsafe review before any use.
