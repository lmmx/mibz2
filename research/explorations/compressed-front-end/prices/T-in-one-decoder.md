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
