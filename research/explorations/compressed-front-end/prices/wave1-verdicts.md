# Wave 1: thirteen candidates and one draft, priced and attacked before any was built

Five inventors worked apart, two red teams repriced everything, a third attacked our own draft (A1), and a fourth tested the model on
past failures. Full texts: `waves/wave1.json` (`python3 show.py inv LENS`, `check 0`, `check 1`, `a1`, `cal`). Their programs:
`waves/wave1-src/`. Thousands of model cycles saved a full Wikidata block, by the first rules; 100 k = 1.85 ms of the 125.8 ms wall.

| candidate | claimed | red team | verdict |
|---|---:|---:|---|
| Slot register: a list's positions by byte, and not its bytes by position | 130 | 130 | build, inside the next |
| Dense literal front: widths and ranks by vector passes, strips as appends of width 0 read back from a log | 290 | 245 | **build** |
| Room for 64 literals proved at once over the 32 slots | 28 | 18 | build as an option of it |
| Two lean Huffman lanes over two blocks | 240 | 170 (270 in the model) | **build** |
| One lean lane (the first step of it) | 100 | 80 | **build** |
| Root tables from suffix tables | 43 | 33 | **build** |
| Tables by halving | 33 | 30 | the other way to the same tables; held in reserve |
| Scheduled tables | 54 | 38 | held: only the joined loop needs it |
| Front and lookups in one loop, 4 lookups to 5 literals | 210 | 130 | held: see below |
| The block before's chase inside the front | 210 | 110, 0-16 beside a dense front | dropped unless the dense front fails |
| The next block's lane inside the front | 210 | 155, worse than two lanes | rejected |
| Front a few hundred symbols behind Huffman | 75 | 40 | rejected |
| Table-order wiring with overrun | 85 | 25 | rejected: free order lost 1.23x before |
| Light queue tail | 45 | 5 | rejected: its slots are not on the bound path |
| Literal-counted windows | 40 | 17 | rejected: contained in the dense front |
| Two-tier run limit | 90 | 0 | rejected: a splice costs 80 cycles a segment and not 45 |
| A1, late labels in token space (our draft) | 380 | 230 | superseded: 497 k at best against 498 k for the simpler slot register; its structure pass and strip record are kept |

By the present rules, block 73: shipped front 757 k as a hand list (798 k traced), dense front 520 k, with the room test about 490 k. Shipped lookups
about 577 k, one lean lane 456 k, two lanes 297 k, three 263-270 k. One loop of scheduled lookups and dense literals 789 k, the same as
490 + 297. So the two lanes and the front stay two loops: simpler to prove, and each can fail alone.

Two facts of the wave worth keeping whatever is built. A byte keeps its slot while it stays among the first 32, so the slot is its name: a list move
needs no shuffle and the queue's cursor needs no byte. An append of width 0 is harmless, so a strip needs no branch.
