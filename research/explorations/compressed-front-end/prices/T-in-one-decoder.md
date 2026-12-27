# T: every change to text and binaries in one decoder (frozen 27 December, before any price of it)

W (the records front by windows), S (one question), L (the fill by rows) and R (the run finder) were priced in different copies, and no sum of them has been claimed. This is the one copy (`ordinary/decoder/four.sh`), front to finish, one worker, block after block.

If nothing they do touches the others, each block costs what S, L and R leave less what W saved in its own copy:

| k cycles | shipped | S, L and R | W saved alone | **forecast** | range |
|---|---:|---:|---:|---:|---:|
| text 11 | 10,423 | 8,290 | 850 | **7,440** | 7,360-7,560 |
| cargo 11 | 16,224 | 14,976 | 6,314 | **8,660** | 8,500-8,900 |

**What could break it**: W writes the records the fill reads, in another place and order of stores, and leaves out the shipped front's bitmaps, which something after it may ask for; the two fronts' buffers together may turn out more of the first two caches.

**Stop** if either block is outside its range on the dear side: find what one takes from the other before anything is said of all four. Same way taken, end, checksum and bytes as shipped on all 863 blocks, made blocks and damaged copies, or nothing is said at all.

The Huffman stage is left out as in S and L's tables; it is the shipped one in every copy.

# Result (27 December): they add up

| k cycles, front to finish | shipped | S, L and R | **all four** | forecast | of shipped |
|---|---:|---:|---:|---:|---:|
| text 11 | 10,423 | 8,290 | **7,435** | 7,440 (7,360-7,560) | 0.71 |
| cargo 11 | 16,224 | 14,976 | **8,637** | 8,660 (8,500-8,900) | 0.53 |
| text 11, third level at 90 | 13,217 | 11,156 | 10,372 | | 0.78 |
| cargo 11, third level at 90 | 19,053 | 17,957 | 11,683 | | 0.61 |

Neither stop rule fired. Stage by stage nothing after the front moves by more than 0.6% when the front is put in.

Seven more blocks, named before they were priced only by being the ones S, L and R had been priced on:

| k cycles, front to finish | shipped | S, L and R | all four | of shipped | of shipped, third level at 90 |
|---|---:|---:|---:|---:|---:|
| text 5 | 9,966 | 8,837 | 7,722 | 0.77 | 0.84 |
| text 21 | 10,717 | 8,510 | 7,560 | 0.71 | 0.78 |
| text 45 | 10,126 | 8,939 | 7,695 | 0.76 | |
| cargo 20 | 14,933 | 13,668 | 8,359 | 0.56 | 0.64 |
| cargo 33 | 10,825 | 8,759 | 6,798 | 0.63 | 0.71 |
| rustc 3 | 11,505 | 9,461 | 7,796 | 0.68 | 0.75 |
| rustc 60 | 16,712 | 15,430 | 8,821 | 0.53 | 0.61 |

With text 11 and cargo 11: **0.71 to 0.77 of shipped on text, 0.53 to 0.68 on binaries**. The Huffman stage before it is not in these figures and is not changed by them (2,136 on text 11: with it 12,557 to 9,571, 0.76).

Exact: all 863 blocks of nine files, 1,412 damaged copies of six, 902 made blocks and 3,608 damaged copies of those go the same way to the same end, checksum and bytes as shipped; 352 unit tests pass, 7 ignored. Builds on Rust 1.80.
Not done: the decoder's integration tests, any build without AVX2, more than one worker, memory, and the guards' prices (records and random do not come this way).

Model prices of one worker, nothing timed. Text and binaries only: no figure here is part of the Wikidata forecast. More than half of it is mispredicted branches of the shipped front (175 k a block on cargo 11): **the first thing to read on the i9 is that counter, on the shipped decoder, before anything is built further**.
