# Result W: the records front by traced windows, for text and binaries (built, attacked, repaired)

Against `wave2-verdicts.md`, frozen before any code and left as it was. Model cycles in thousands, from traces of code that ran. Nothing was timed. **Secondary targets: no Wikidata block that the rank-writing front takes comes here.**

| | shipped | forecast | range | came to |
|---|---:|---:|---:|---:|
| R1, text 11 | 1,686 | 1,000 | 920-1,150 | 944 |
| R1, cargo 11 | 8,707 | 2,850 | 2,650-3,500 | 2,714 |
| R2 on top, text 11 | | 55 less | 20-80 | 79 less |
| R2 on top, cargo 11 | | 230 less | 150-320 | 313 less |

Both together, whole front: text 11 865 (0.51 of shipped), text 2 860, text 13 945; cargo 11 2,401 (0.28), cargo 3 2,300, cargo 13 1,777; rustc 3 950, rustc 7 1,180. All four forecasts were met and no stop rule fired.

- Most of what is saved is mispredicted branches: 174,671 shipped on cargo 11, 1,866 here. So the condition set with the forecasts still stands: **read the i9's branch misses before any of this is relied on**. Under 90 k there on that block, reprice.
- Better than the shipped front from about 430 literals on text and 150 on binaries; to be used from 512.
- Exact, as its builder reports it, on 863 sound blocks of nine files (all taken), damaged copies, 137 M made symbols, and in a copy of the decoder; 17 planted faults caught. One difference was found on the way (symbol 256's places out of order, which no Huffman stage writes) and such a block is now left to the shipped front.
- The front alone. The fill that reads its records is `ordinary/`, priced apart. Blocks that take `mtf_compact` would save some 21 cycles a literal here, but what comes after it would have to change and is not priced: not claimed.

## The attack: stands after repair

- **No wrong output, no wrong refusal, no overrun**, with the attacker's own program (some 230,000 made cases against unmapped pages and guard words, and all 863 corpus blocks). Every price reproduces; five blocks not priced before come to 0.26 to 0.56 of shipped.
- In a whole decoder no later stage moves by more than 0.2%: text 11 loses 0.77 M of 12.6 M, cargo 11 6.2 M of 22.8 M.
- To be mended: two pointers taken from one array and used for its neighbours; two library calls newer than the crate's oldest compiler.
- **The price leans on the third address port** (without it 15% dearer: cargo 11 2,762, text 11 993, still inside the frozen ranges) and on places 4 KiB apart (a gap of 1,280 bytes answers that at no cost). At worst 0.34 of shipped on cargo and 0.62 on text.
- Correction: 5.0 to 6.0 cycles a literal on binaries, and those with small alphabets gain about half, as text does.
- The larger question is still the frozen one: does the i9 mispredict 174,000 times in the shipped front on cargo 11?

## After the repair (27 December): these are the figures to use

| k cycles, whole front | shipped | as attacked | **final** | ratio |
|---|---:|---:|---:|---:|
| text 11 | 1,686 | 865 | **782** | 0.46 |
| text 2, 13, 44 | 1,726, 1,912, 2,387 | | 801, 880, 1,103 | 0.46 |
| cargo 11 | 8,707 | 2,401 | **2,251** | 0.26 |
| cargo 3, 13, 26, 37 | 10,322, 6,653, 10,453, 1,659 | | 2,162, 1,675, 2,526, 822 | 0.21 to 0.50 |
| rustc 3, 7, 111, 156 | 2,553, 4,014, 9,153, 763 | | 855, 1,073, 2,411, 402 | 0.26 to 0.53 |

Inside a decoder: text 11 1,639 to 789, cargo 11 8,575 to 2,261; no other stage moves by more than 0.5%.

- All eight findings of the attack were right and are mended, the pointers and the oldest compiler (1.80; there by reading and lint, no such compiler at hand) among them.
- **The repair made a memory error of its own and found it**: a count that could go below zero on a damaged block with a small alphabet. The quick checks passed; the long run of made blocks crashed on five seeds of eight. Made blocks aimed at it and a planted fault now stand for it.
- 31 planted faults, all caught; 863 blocks with the right checksum in the copy of the decoder, 473 of them by this front.
- It pays from about 410 literals on text and 135 on binaries; used from 512, the most it loses below is 1,200 cycles a block.
- Still leaning on the third address port: without it cargo 11 is 2,712 and text 11 949. With that, 5 cycles an alias and a slow third level together: 2,777 and 983.
- Three of the four figures are now better than the frozen ranges. A forecast missed on the good side is still a forecast missed: the paper prices of this family run high by 10 to 15%.
- What is left in this family lies outside the front: blocks that go by `mtf_compact` would save 21 to 25 cycles a literal here if a fill from records were built for them (about 19 M on a block of random bytes). Not built, not claimed.
