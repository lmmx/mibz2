# Price list

i9 figures are measurements from the repository's records. VM figures are marked. Sources are in
`evidence/ev-pricing.json` and `evidence/ev-consumer.json`.

`decode_parallel` is bound by work: wall is close to (CPU inside the call)/10.3 at ten workers, so
**10 core-ms are about 1.0 ms of wall**.

| stage, x4 at 10 workers, i9 | core-ms | unit price |
|---|---:|---|
| Huffman | 139-143 | 14-14.5 cycles a lookup; the dependency chain alone is 7 |
| MTF/RLE2 front, records version | 129 | 8.91 cycles an MTF run as the cost map counts them (9.6 a literal), IPC 2.92 |
| first pass of the constructor | 134 | 9.75 cycles an MTF run (10.5 a literal) |
| (rank-writing front, merged the two rows above) | about -105 | |
| elimination, nodes, seal | 189-191 | 4.5 ns a step, 5.55 ns a put, 9.3 ns a band |
| wiring | 48-55 | 0.214 ns a row + 8.65 ns a band |
| chase, with eight lanes (twelve ship: about 104, derived) | 148-152 | 1.0-1.3 ns a hop |
| spelling and settling | 232-242 | 0.52 ns a short word, 8.7 ns a long visit |
| first touch of fresh output | 12.5 ms of the critical path | no front changes this |

**The bound this places on a front.** Huffman and the front together are about 300 core-ms. Half of
that is 15.6-17 ms of wall and leaves about 109 ms. All of it leaves about 92 ms. A front end alone
does not reach 83.88 ms; it has to remove work downstream as well, or be one of several parts.

VM stage laps with the rank-writing front (x1, Mcycles): Huffman 91, front 96, nodes 18, elimination
58, seal 28, wiring 31, RLE1 edit 8, chase 56, emission 187. A VM gain has been worth about half as
much on the i9 (the rank-writing front: 0.90 on the VM, 0.955-0.961 on the i9, whole process).

Unit prices on the i9 core: mispredict 17.8 cycles; L1d 32 KiB; L2 256 KiB; 4 issue slots; one
shuffle port; 256-bit integer ports 3; loads 2 and stores 1 a cycle; 4.88-4.90 GHz at ten workers.
