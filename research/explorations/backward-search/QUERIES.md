# Queries, named before timing

*Committed before any timing on `text_x4`. Wikidata's three were named in DESIGN.md (frozen).
Block-hit fractions are computed by decoding (exact answers), never from a timing.*

`text_x4` is `text.bz2` from `examples/ab gen DIR 16` (SHA-256 `2329ab0e…`, 52 blocks,
55,563,809 bytes decoded: the crate's own source, repeated seven times) concatenated four times
(`db78d4b1…`), as `wikidata-x4.bz2` (`0b820d14…`) is `wikidata.bz2` four times.

| corpus | absent | selective | dense |
|---|---|---|---|
| Wikidata ×4 | `Douglas Adams` (0 of 234 full-size blocks a copy) | `Berlin` (11 of 234, 0.047) | `"P31"` (233 of 234, 0.996) |
| text ×4 | `Douglas Adams` (0 of 52) | `mathematically` (7 of 52, 0.135; nothing real is rarer, as every token recurs in each of the seven repetitions) | `let ` (52 of 52) |
