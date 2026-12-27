# V: text and binaries, the four changes as one patch on the decoder. Frozen before it is made (27 December, 13:15 UTC)

W (records front by traced windows), S (one question to Open), L (the fill by rows) and R (the run finder) are exact and priced together in a marked copy (`T-in-one-decoder.md`: 0.71 to 0.77 of shipped on text, 0.53 to 0.68 on binaries, front to finish). That copy has marks, features and test hooks, one worker, and no memory figure. This is the same code as **one patch on the shipped source**, to be judged as the Wikidata candidates were. It is a secondary target: no figure here is part of the Wikidata forecast.

## What is made

One patch on 29ce1ebc, no cargo feature, no marks: `runs::front_compact` asks the windows front from some number of literals on; `Decoder::plan` asks Open once and hands the answer on; the fill by rows for the blocks it should have; the run finder. Every other caller of these functions gets the same answers as today. Where the kernels cannot run (no AVX2, BMI1, BMI2, LZCNT, POPCNT; off x86-64; under Miri) the shipped code runs.

**Memory is designed first this time.** The windows front works in a state of about 105 kB; kept by each worker, that would be some 6% of the least that a level 1 block takes, and more of a small file. So it is not kept: it is made when a block's front begins and given back when it ends, before the inverse's table (4 bytes a row) is made, and it is not asked for blocks so small that their table would be smaller than it.
What the shipped front allocates and this one does not need (its bitmaps) is not made; what may grow is reserved exactly, as large as shipped's or smaller. If a kernel's own room is larger than shipped's (records: one for each 127 rows of the bound more), it is to be shown that something larger is allocated later in the same block, or it is cut.

## Forecast

Front to finish, one worker, the same nine blocks and simulator as `T-in-one-decoder.md`, thousands of cycles:

| | shipped | the marked copy | **this patch** | range |
|---|---:|---:|---:|---:|
| text 11 | 10,423 | 7,435 | **7,480** | 7,350-7,700 |
| cargo 11 | 16,224 | 8,637 | **8,700** | 8,550-9,000 |
| the state made and given back for each block | | 0 | +15 | 5-40 |

With the Huffman stage, which it does not touch: text 0.76 of shipped, `cargo` 0.67. Memory: at most +0.5% on any file at one worker, and lower than shipped where the bitmaps counted.

## Rules

- **Stop** if text 11 is above 7,900 or cargo 11 above 9,300 (half of what the changes save is then still there, but the patch is not the thing that was priced).
- **Wikidata and h06**: no more than +15 a full block by the meter's sample; `records`, `random`, `runs`, `pattern`, `onebyte`: no more than +1% of U (the meter's count) on any.
- **Memory: above +5% of shipped's peak on any input, at 1, 2, 4 or 10 workers, stops it**, by the procedure of `P-fused.md` with shipped against itself beside it (`Q-fused-build.md`, section 2). Unlike there, whoever looks for such files does so **while it is built**, and what is found may be mended until the tree is frozen. After that it may not.
- Bytes and errors as shipped: every corpus, every made and damaged file so far, a new generator, all routes that reach the changed functions (pool, calling thread, reader), 1, 2, 4 and 10 workers.
- Planted faults, closed pages, memcheck, Rust 1.80, two copies in one program, frame pointers, no optimisation, the crate's whole suite with its integration tests.
- An independent review of the frozen tree. **No i9 run and no pull request without Louis.** The first thing to read on the i9 is a counter of the shipped decoder: branches missed in the front on text and binaries, from which more than half of this comes.
