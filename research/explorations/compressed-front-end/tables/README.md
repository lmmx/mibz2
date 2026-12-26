# Tables: a block's Huffman tables in a sixth of the cycles

(Being written. The builder works and is checked; what a lane needs to know is below.)

For the lanes: `with-lanes/src/lib.rs` is `Quick`, an `impl Build` for `../lanes/src/tree.rs`'s `Tree` as it stands
(`Flip` in `src/lib.rs`: symbols from byte 3 down, reversed pointers, cell 0 for the end, 256 and no code). It gives the
same table as `Plain` for every table of the corpora and random length sets, `root`, `len`, `sub`, `limit`, `base`, `perm`,
`min` and `alpha` alike, and takes about 1,600 model cycles a table. To use it, depend on `cfe-tables = { path = "../tables" }`
and copy the file.
