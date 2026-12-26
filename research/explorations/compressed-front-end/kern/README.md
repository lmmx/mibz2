# Kernels, each against the shipped stage it would replace

`check KERNEL FILE BLOCKS EVERY FUZZ` compares what the constructor would read (each byte's ranks, strips, totals, primary
row) on sound blocks and on damaged copies; `price KERNEL FILE LEVEL TRACED BIT...` is for `trace` and `sim`.
`control` is the shipped front behind the same trait. The crate needs `shipped/make.py HEAD target/cfe-shipped/head` first,
and builds with `CARGO_TARGET_DIR=target/cfe-kern`. Block lists come from `cfe`'s `blocks`.

Checks of the harness: `control` against itself on every 24th block with 12 damaged copies each: 52 the same, 31 refused by
both, none taken or declined alone. Traced alone, the shipped front of block 73 is 804 k model cycles; inside the
decoder it is 801 k. So a candidate priced alone may be compared with the decoder's figure.

`stage FILE LEVEL TRACED BIT...` is the shipped Huffman stage alone: mark 6 is the lookup loop, mark 1 all the rest (header, selectors, tables).
Block 73 by the simulator's present rules (`results/shipped-alone-block73.txt`): front 798 k cycles; lookup loop 571 k; rest of the stage 81 k.
