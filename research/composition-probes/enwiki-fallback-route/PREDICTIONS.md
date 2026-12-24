# English Wikipedia's fallback route: predictions and rule

Investigation `decoder-composition--enwiki-fallback-route`, 24 December 2026, source `8cc3954e`. English Wikipedia
articles are a secondary target by the owner's decision of 24 December 2026. Wikidata x4 stays the objective.

## Seen before this file

Twelve windows of 2 MB at `(2i + 1)/24` of `enwiki-20261201-pages-articles.xml.bz2` (26,008,885,529 bytes, ETag
`6b11cb70-60e401919`), 97.2 MB decoded. One worker, best of 5, ns a decoded byte: Huffman 0.97, MTF front 0.81, table fill
0.75, walk 2.57, RLE1 plan 0.12, finish 0.33. The walk is 44% of the call and takes one row a step.

## Mechanism

Seven letters, at most, have a 3-bit tag. An entry of the backward table is `link (20) | byte (8) | tag (3)` and the
segment mark: 32 bits, as now. Where row q holds a tagged letter c, its successor q' = LF(q) can be folded in: the entry becomes q''s
entry with c's tag, and the step emits c and then q''s byte. Rows of one letter map to consecutive rows, so
the fold reads each letter's rows in order: seven sequential streams, by whole run records, with no random read and
no second table. A row already folded, or marked, is not folded into another. The walk stores 16-bit tokens and
steps as before; the join turns tokens into bytes with one shuffle for eight.

This is not the closed two-step table (dead-ends row 29, `tiled-lf2-segmented`, `segmented-inplace-lfk`): those composed every row, through up to 256
streams, and doubled the entry or paid a gather.

## Predictions, before any run of it

| | quantity | prediction | interval |
|---|---|---|---|
| E1 | steps a row | 0.72 | 0.65 to 0.82 |
| E2 | fold pass, ns/B | 0.35 | 0.2 to 0.6 |
| E3 | fill + fold + walk + join, against shipped | 0.88 | 0.78 to 1.02 |
| E4 | whole call, one worker | 0.93 | 0.87 to 1.01 |

## Rule

Decided on whole calls of these twelve windows, one and four workers, paired rounds with an A/A, exact output.

- **Carry on to a production patch** if the whole call's 95% interval is below 0.97 at both, and `text` is not slower.
- **STOP** if inversion (E3) is not under 0.95.
- Wikidata takes no such block: its routes and bytes must be unchanged, checked by count and by an A/B.
- Held out for confirmation, not looked at until the code is fixed: twelve windows of 2 MB at `(i + 1)/13` of the file.
