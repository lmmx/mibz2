# Compact 16-bit root tables against the lean lanes

Outside result: `research/two-stream-huffman-l1d` at 01cd9d832b52a8f4edcaad9471ac3c49ede5a2b8. Two blocks' Huffman streams in one loop, three root tables of ten bits: `u32 v4` (4 KiB, up to three symbols),
`u16 A2` (2 KiB, up to three small symbols, unpacked by `pdep`), `u16 K1` (2 KiB, one symbol). It is the same mechanism as this campaign's candidate H, two lanes over two blocks. **Its gain is therefore an
alternative to H's and is never added to it.**

## What had to be made equal first

- Its prices are this model's, at e1a43808, by the rules wave 1 used; the rules changed afterwards (`sim/README.md`). Here everything is run again under the present rules.
- Its marks hold the lookup loop alone. Selector runs are ready in memory and tables are built outside. Here header, tables, loop, run ends and the longer block's lone tail are all counted.
- Its block numbers skip blocks of under 64 selectors, so on Wikidata its "73" is our 136. Here blocks are chosen by their first bit.
- Check: on `records` 0+1, by its own rules, K1 comes out at 11.37 M against 10.82 M published (5% more, 6% more slots, the same misses and mispredicts) and v4 at 15.40 M against 15.99 M (4% less). A different build of the same source.
  `records` is the one file both sides have (1,799,945 symbols and 27,687 selector runs in the pair, in both). Its `random` and `text` are other files than ours, so its figures for them are not set beside ours.

## The same pairs, the same rules (thousands of cycles a pair; loop with run ends and tails)

| pair | shipped-style, one lane | u32 v4 | u16 A2 | u16 K1 | **lean lanes (H)** | K1's table in the lean loop |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata 73+75 | 1,115 | 883 | 967 | - | **520** | - |
| text 11+12 | - | 3,745 | 3,980 | - | **2,079** | - |
| `cargo` 11+12 | - | 11,444 | - | - | **5,838** | 7,287 |
| `records` 0+1 (the shared file) | 17,253 published | 16,369 | - | 11,554 | 10,887 | **8,463** |
| `random` 0+1 (our file) | - | 13,786 | - | 10,967 | 9,039 | **7,907** |

Published figures are by the older rules, which read 1 to 6% lower. K1 and v4 on `records`, `random` and `cargo` ran without a warm-up pair (a limit of the tracer), the lean lanes with one; over 900 k symbols a block that is small. Wikidata was not replayed there; it is here, and the order it expected holds: v4 before A2.

Whole stage on Wikidata 73+75, header and tables included: shipped 1,281, v4 1,002 with its own builder (923 with this campaign's header and tables), A2 1,147 (about 1,007), **lean lanes 560**.
Its builders cost 85 (u32) and 146 (u16) a pair, T's 19. The scheduling cost of pairing blocks is the same for all of them and still not priced.

## What survives

1. **A2's packed table in the lean loop: no.** In its own loop on Wikidata the smaller table saves 36 of cache misses and the unpacking costs 120. In the lean loop all misses together cost 53 a pair, so it could save
   39 at most. On text it could save 228 at most, and the unpacking costs 468 in its own loop. It also needs `pdep`, which this campaign does not use.
2. **K1's table in the lean loop: a real, separate composition, for blocks without any two-symbol root entry.** Built and traced: `records` -22%, `random` -13% of the lean loop; 20 M slots in both, so all of it is cache
   misses (530 k to 51 k on `records`). A lookup never passes its run's end, so the run end needs no give-back. Exact against the shipped stage on 588 readings of five corpora. On `cargo` it is 25% **worse**.
3. **No real block qualifies.** Of 233 full blocks of Wikidata, 52 of text, 39 of `cargo` and 170 of `librustc_driver`, none is without a two-symbol entry; all 43 of `records` and 27 of 36 of `random` are. Even by table, only 6% of
   `cargo`'s symbols lie in such tables, and 0.1% of `librustc_driver`'s.
4. Its B = 9 result closes the "9-bit roots" that H's notes left on paper: more lookups cost more than the misses they save.

## Decision

- H's forecast, result and share of the total stay as they are. **Nothing is added for Wikidata, text or binaries.**
- K1's table in the lean loop goes on the reserve list, priced as above. Rule if it is ever wanted: both blocks of a pair have no literal or run code of five bits or fewer; seen in the header, no processor test.
- The next wave's order does not change (`wave2-verdicts.md`): admission, fill by rows, traced windows; reversed bits after the lanes' repair.

Not measured on the i9. Programs: `waves/compact-tables/` (patches against `lanes/src` at 9aafa27ab and against the outside `simbench/src/main.rs`; the census; the exactness check).
