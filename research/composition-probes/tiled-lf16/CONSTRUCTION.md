# Pay the frequent short record once

First [training pass](data/paid1-train/results.txt), with the construction
at 86f248a264b26345947edd07d1a66192cd0469cd. The total CPU ratios
over production were 0.899 on random and 0.857 on records. Against the
distance walk they were 0.916 and 0.934. Text missed badly at 1.235
and 1.166. The build alone cost 2.17 times stock on text. The median
build gap of 8.54 ms exceeded the 4.92 ms gap in median total time.

An occurrence completing its 128th slot is rare. The scalarised
write of eight successors is frequent. In the paid1 executable,
the loop at 27730 does four 16-bit stores and one 64-bit store in
each eight-code iteration (objdump, no raw bytes). Another copy at
27850 shows the same effect. Production emits eight entries with
one 256-bit store.

Use the one allowed constructor revision on training blocks.
For a short record wholly inside one tile and one page, update one
cursor and write two packed words of four increasing entries each.
The unused suffix is overwritten by following records. Keep all
record spanning work, large records and validation failures in the
exception path. The length and count checks still precede the walk.
Keep the dense constructor, exact table format and PAID.md gates.
No fresh time series on the first constructor.
