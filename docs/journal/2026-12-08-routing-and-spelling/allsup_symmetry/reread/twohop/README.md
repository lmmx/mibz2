# Which two visits?

Both conventions keep about 40.91% of the eight-visit saving before construction. Both lose once this builder pays for the new edge addresses.

[Same replay](../../reread/REPLAY.md), 233 large blocks, 26,567,581 retained visits, four lanes, 16 original anchors, 256 KiB four-way LRU. Modelled line fills at offset zero follow. [Totals at all three offsets](summary.csv) and [per block](blocks.csv) use stock's one-based replay numbering.

| Window | Cold walk and assembly | From first wire store | Second band stream free |
|---|---:|---:|---:|
| Stock | 19,895,493 | 21,317,743 | — |
| Eight starting at x | 11,476,998 | — | — |
| Current and successor | 16,451,207 | 27,715,798 | 25,693,918 |
| First and second successors | 16,451,455 | 34,973,117 | 32,979,846 |

The shifted window saves **17.31%** through assembly. Both versions win on every block before construction. After including formation neither beats stock on any block, even when granted the second stream, at all three alignments.

## Same permutation, different words

For edge x → y = f(x), rank the occupied keys k(x) = 2 min(x,y) + [y < x]. The tie rule agrees with [the original window](../../reread/minima/README.md). Even keys identify their source and odd keys identify their target, hence their unique source by injectivity. Let J(x) count the occupied keys below k(x).

For the question's shifted window, J′(x) = J(f(x)) since f permutes the input ranks. Thus J′ f (J′)⁻¹ = J f J⁻¹. Both physical tables have identical successor bits. The shifted table carries x's code at J(y) instead of J(x), and every anchor shifts too. The issue order on cache lines can differ. The replay verifies every code, destination, tag, encoded byte and CRC.

## One gather can be enough

In band order mark the used keys in a 2m-bit vector while writing the normal four-byte edges. Store a 32-bit prefix count per 64-bit bitmap word, bringing the directory to three bits per rank plus rounding. A prefix and masked popcount locate each occupied key. No inverse or full label array is required.

In a rank-order scan of old edges, each x → y already gives J(x). If key 2y is occupied, f(y) > y, so it directly gives J(y). Otherwise gather f(y) once to locate the odd key 2f(y)+1. This uses 13,219,307 extra gathers for the current window, including anchor conversion. Write J(y) into the successor field at J(x). Put the code there too for the current window. For the shifted window, put it at J(y) instead, charging a cleared table and separate masked updates. No f³ gather is needed. The shifted counts are 13,219,219 conditional gathers plus 3,728 reads of the old anchor edges for conversion. For the unshifted case both fields can be written together, and the replay’s two consecutive touches to that line incur at most one fill.

The optimistic second-stream control grants another delivery of every band and its queued targets at no cost in original order. It stores just descending entries in their original slots, plus anchor edges for shifted lookup, then performs the same translations on that free stream. In the current window this still costs 4,376,175 more fills than stock. The conclusion applies to these traces. Instructions, writebacks and queue reads are excluded. There is no cycle estimate or general lower bound.

## Reproduce

Use C++17, Python 3.9+ and the same twelve local windows in order. Run from the repository root.

```sh
set -eu
b=docs/journal/2026-12-08-routing-and-spelling
d=$b/allsup_symmetry/reread
p=$b/allsup_symmetry/reread/twohop
s="$(mktemp -d)"
python3 -B "$d/prepare.py" "$s/gen"
g++ -O3 -std=c++17 -I"$s/gen" -I"$d" -I"$b/open_walk_skip" \
    -I"$b/bwt_surface_and_output_cuts/grammar" "$p/twohop.cpp" -o "$s/test"
"$s/test" "$windows"/w??.bin > "$s/full.csv"
python3 -B "$p/reduce.py" "$s/full.csv" "$s"
for file in blocks summary; do cmp "$p/$file.csv" "$s/$file.csv"; done
```

[twohop.cpp](twohop.cpp) uses separate aligned regions for old edges, bitset and prefixes, at line numbers 8, 9 and 10 times 65,536. The output starts at the specified line offset. The same cache carries through assembly. In wired and replay rows, old, dir, fetch and put count fills on temporary stores, all directory traffic, edge scans and gathers, and final edge updates respectively. Gathers count references. The oracle mapping and assertions are outside the measured traffic. [reduce.py](reduce.py) checks the earlier stock totals for both scopes and min8 for the cold walk, including every offset-zero block.
