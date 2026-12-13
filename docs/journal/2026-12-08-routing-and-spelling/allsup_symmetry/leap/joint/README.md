# Direct contraction while wiring

Run from the repository root with `s` set to this directory and `windows` to the directory of the twelve Wikidata w??.bin windows from the reread replay.

```sh
set -eu
b=docs/journal/2026-12-08-routing-and-spelling
d=$b/allsup_symmetry/reread
t="$(mktemp -d)"
python3 -B "$s/prepare.py" "$t/gen"
g++ -std=c++17 -O3 -I"$t/gen" -I"$d" -I"$b/open_walk_skip" -I"$b/bwt_surface_and_output_cuts/grammar" "$s/ready.cpp" -o "$t/replay"
"$t/replay" "$windows"/w??.bin >"$t/raw.csv"
python3 -B "$s/reduce.py" "$t/raw.csv" "$t"
cmp "$s/blocks.csv" "$t/blocks.csv"
cmp "$s/summary.csv" "$t/summary.csv"
```

## Construction

Number retained rows y in bottom rank order. Write a for the retained L byte at y, C[a] for the number of smaller retained bytes and seen[a] for C[a] plus the number of earlier copies of a. Set j(y) = seen[a] before incrementing the counter. This is the stable scatter permutation. Number band positions i in top order by prefix widths, splitting at byte buckets. For a band spelling h ending in byte b, Open's successor f(y) is occurrence i − C[b] of b on the bottom, counting from zero. Hence j(f(y)) = i. The writer can store (h, i) straight to T[j(y)]. It never needs to look up that occurrence's rank.

While walking the top list, record each surviving node's consecutive range of bands. Traverse the bottom list to consume these ranges without sorting. In this order, i < seen[b] iff f(y) < y iff T[i] has already been written. The ready part is a prefix of each band, since i advances by one and seen[b] by at most one. The replay tests each row separately.

If h is a selected literal and T[i] is ready, read that packed 32-bit word. If the second code is also a selected literal and has no anchor bit, write the two-byte spelling and T[i]'s successor directly to T[j(y)]. The selected bytes are 32–63 and 96–127. Their six-bit indices give 4096 static two-byte codes starting at 2048. The replay checks the dictionary and successor widths fit under bit 31 on each block. Outside this scope the decoder would need a fallback.

Uniqueness of the original incoming edge prevents any other row needing the bypassed entry. A two-byte product cannot itself pass the second literal test, so folds are disjoint. Keeping every anchor as a live source preserves the segments. All m writes remain. Only the final reader skips the bypassed entries.

For `baca`, retained L is `cbaa`, primary 2. With just the primary protected, j = [3,2,0,1] and i(y) = y. Write T[3] = (a,0), T[2] = (a,1), T[0] = (ba,1), T[1] = (ca,0). The walk from slot 0 reads two records and emits `baca`.

## What the numbers cover

The checker uses the established dense graph as an oracle, validates bottom order, packed successors, translated anchors, pre-RLE1 bytes, decoded lengths and CRCs. The independent writer only needs the labels, band descriptors and anchor ranks. Stock, ordinal alone and ordinal with folding use one cold 256 KiB 4-way LRU per block and arm, from edge stores through the four-lane M2 walk and assembly, at alignment zero. Stock reproduces every prior wire_stock total. The 16 original anchors keep their rank identities.

In the CSV, down counts ready rows. Full, none and mixed count the corresponding bands. Lookups counts packed tests, dropped counts successful folds and steps counts live visits. Stores and fetch count fills for writer stores and readiness-qualified reads. Edge, word and storage count reader edge, dictionary and slab/assembly fills. Total sums these five fields. The ordinal column of blocks.csv is the control's total.

The model excludes reading and maintaining the inputs, including labels, counters, surviving bottom links and band ranges. It excludes initializing the static dictionary and the instructions to form or use this layout. A native implementation must keep the bottom order available until the ranges are recorded and avoid clobbering live descriptors when reusing workspace. Charge the extra streams and state against the queue it replaces. The replay measures a structural opportunity only.
