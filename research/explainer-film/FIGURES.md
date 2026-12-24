# Every figure on screen, and its source

Written by `cargo run --release --bin words figures`, which works each one out from the recorded data. A test reads the
pictures of the whole film and fails if a number on screen is not in this table, or one of these is never shown.

`mini`, `loop`, `block` and `bench` are the files in `fixtures/`. A path to a source file is one of mibz2's own, at the
release that is shown.

| scene | on screen | source |
|---|---|---|
| Arrange | +2 | mini: rle1, the count byte |
| Arrange | 0 to 32, as labels | mini: rows, in order |
| Arrange | Miniature: 33 rows | mini: n |
| Unpack | +2 | mini: rle1, the count byte |
| Unpack | 0 to 32, as labels | mini: rows, in order |
| Unpack | Miniature: 33 rows | mini: n |
| Walk | +2 | mini: rle1, the count byte |
| Walk | 0 to 32, as labels | mini: rows, in order |
| Walk | Miniature: 33 rows | mini: n |
| Wait | +2 | mini: rle1, the count byte |
| Wait | 0 to 32, as labels | mini: rows, in order |
| Wait | Miniature: 33 rows | mini: n |
| Ribbons | +2 | mini: rle1, the count byte |
| Ribbons | 0 to 32, as labels | mini: rows, in order |
| Ribbons | Miniature: 33 rows | mini: n |
| Ribbons | . A long run is 3 or more | mini: open.limit |
| Return | +2 | mini: rle1, the count byte |
| Return | 0 to 32, as labels | mini: rows, in order |
| Return | Miniature: 33 rows. A long run is 3 or more | mini: n, open.limit |
| Joins | +2 | mini: rle1, the count byte |
| Joins | 0 to 32, as labels | mini: rows, in order |
| Joins | Miniature: 33 rows. A long run is 3 or more | mini: n, open.limit |
| Expand | +2 | mini: rle1, the count byte |
| Expand | 0 to 32, as labels | mini: rows, in order |
| Expand | Miniature: 33 rows. A long run is 3 or more | mini: n, open.limit |
| Loop | +2 | mini: rle1, the count byte |
| Loop | 0 to 32, as labels | mini: rows, in order |
| Loop | Miniature: 33 rows. A long run is 3 or more | mini: n, open.limit |
| Tape | +2 | mini: rle1, the count byte |
| Tape | 0 to 32, as labels | mini: rows, in order |
| Tape | Miniature: 33 rows. A long run is 3 or more | mini: n, open.limit |
| Tour | +2 | mini: rle1, the count byte |
| Tour | 0 to 32, as labels | mini: rows, in order |
| Tour | Miniature: 33 rows. A long run is 3 or more | mini: n, open.limit |
| Settle | +2 | mini: rle1, the count byte |
| Settle | 0 to 32, as labels | mini: rows, in order |
| Settle | Miniature: 33 rows | mini: n |
| Opening | 1 to 33 steps, counted | mini: walk |
| Opening | 1 to 6 hops, counted | mini: open.tour |
| Opening | An ordinary decoder walks this text in 33 steps. | mini: walk |
| Opening | mibz2's method joins steps first, then makes six hops. | mini: open.steps, open.tour |
| Arrange | 34 letters | mini: text |
| Arrange | 6 to 4 times, counted | mini: rle1; the bracket lets go of the letters that become a count |
| Arrange | First, long repeats: four equal letters, then a count. | mini: rle1; bzip2 1.0.8, bzlib.c:215-247 |
| Arrange | 33 bytes, with the count | mini: block |
| Arrange | , headers and tables: 52 bytes | mini: stream |
| Arrange | Store only the last column, and the number 14. | mini: primary |
| Arrange | Runs of equal letters pack into 66 bits. | mini: payload_bits |
| Unpack | place 1 | mini: codebooks, alphabet |
| Unpack | place 2 | mini: codebooks, alphabet |
| Unpack | place 3 | mini: codebooks, alphabet |
| Unpack | place 4 | mini: codebooks, alphabet |
| Unpack | place 5 | mini: codebooks, alphabet |
| Unpack | place 6 | mini: codebooks, alphabet |
| Unpack | once more | mini: symbols |
| Unpack | twice more | mini: symbols |
| Unpack | 2×2 | a count's second digit, B: bzip2 1.0.8, decompress.c:385-402 |
| Unpack | A real block: 899,931 rows | block: n |
| Unpack | … 1,795 in all, from 6 tables | block: selectors, codebooks |
| Unpack | Table for each 50 codes | block: symbol_count, selectors |
| Unpack | In a real block, the code table can change every 50 codes. | block: symbol_count, selectors |
| Walk | 1 to 33, as labels | mini: walk, the steps taken |
| Walk | Start at row 14. Follow the line down, and write the letter. | mini: primary |
| Walk | 33 steps write all 33 bytes, in order. | mini: walk, block |
| Wait | next row, 24 bits | bzip2 1.0.8, decompress.c:565-572; lbzip2 2.5, decode.c:924 |
| Wait | letter, 8 bits | bzip2 1.0.8, decompress.c:565-572; lbzip2 2.5, decode.c:924 |
| Wait | A real block: 899,931 rows | block: n |
| Wait | the table: 3.6 MB | block: n, at four bytes a row |
| Wait | one wait: about 60 cycles | bench: load.cycles |
| Wait | Rows: this block's own walk. Cycles: a memory probe, random reads over 4 MiB, i9-10900K | block: walk_first; bench: load.bytes, machine |
| Wait | block 1 | a name, not a measurement |
| Wait | block 2 | a name, not a measurement |
| Wait | block 3 | a name, not a measurement |
| Wait | block 4 | a name, not a measurement |
| Wait | block 5 | a name, not a measurement |
| Wait | 0 to 33 visits, counted | mini: walk |
| Ribbons | Six equal letters, side by side, land side by side. | mini: open.strips[3] |
| Ribbons | One shift moves them all: 12 places to the left. | mini: open.strips[3] |
| Ribbons | A real block: 899,931 rows. A long run is 17 or more | block: n, open.limit |
| Ribbons | 51,184 runs | block: runs.all |
| Ribbons | 899,931 rows | block: n |
| Ribbons | 6.7% are long | block: runs.thick / runs.all |
| Ribbons | 90% are in long runs | block: runs.thick_rows / n |
| Ribbons | In a real block, 6.7% of the runs hold 90% of the rows. | block: runs |
| Return | mibz2 finds all six words without this walk. | mini: open.links |
| Return | Six places open, one for each kept row. | mini: open.m |
| Joins | 0 to 14 joins, counted | mini: open.steps |
| Joins | 33 to 6 steps left, counted | mini: n, less the rows of each of open.steps |
| Joins | 33 bytes, none lost | mini: block; tests/film.rs, replay |
| Joins | Six times, a is followed by n. | mini: text; open.steps[0] |
| Joins | One join. Six places in the text. | mini: open.steps[0].rows |
| Joins | 3 rows | mini: open.steps[2].rows |
| Joins | a ribbon of 6 | mini: open.steps[2].out_width |
| Joins | Three rows meet a ribbon of six. | mini: open.steps[2] |
| Joins | Three of the six an follow a b, and three follow an n. | mini: text |
| Joins | Two bananas are followed by a comma, one by an exclamation mark. | mini: text; open.steps[6] |
| Joins | 14 joins make this map: six hops, not 33. | mini: open.steps, n, open.m |
| Expand | Nine steps, one word, no kept row between. | mini: open.final_leaves, final_word |
| Loop | Another miniature: 18 rows. A long run is 3 or more | loop: n, open.limit |
| Loop | lands on rows 0 and 1 | loop: open.steps, the last |
| Loop | leaves rows 0 and 1 | loop: open.steps, the last |
| Tape | 0 to 255: single letters | mini: open.tape |
| Tape | 256, 258, 260, 264, 270, 277, 285, 294, 304, 312 | mini: open.steps[].tape, where each copy starts |
| Tape | Joining two words copies both to the end of a tape. | mini: open.steps[].tape |
| Tape | one copy, for six rows | mini: open.steps[].tape, rows |
| Tape | Here 11,215 joins turn 899,931 steps into 89,874 hops. | block: open.steps, n, open.hops |
| Tape | A real block: 899,931 rows. A long run is 17 or more | block: n, open.limit |
| Tape | length 0 | mini: open.bands, the words of one letter |
| Tape | 312, | mini: open.bands; open.steps[].tape of the join that made it |
| Tape | 304, | mini: open.bands; open.steps[].tape of the join that made it |
| Tape | 0 to 11,215 joins, counted | block: open.steps, counted as they go |
| Tape | 899,931 to 89,874 steps left, counted | block: n, less the rows of every join so far |
| Tape | 51,184 runs, 3,448 of them long | block: runs.all, runs.thick |
| Tape | 899,931 rows | block: n |
| Tape | the largest takes 11,904 rows at once | block: open.removed_max |
| Tape | this block: 6.3 runs for every 100 rows | block: runs.records / n |
| Tape | 1.6 | src/open.rs:2287, one in 64; 10 and 21 are OPEN_OUTRIGHT and OPEN_BAND, src/open.rs:2213-2214 |
| Tape | in 32 places at once | src/bwt.rs:864, FLAGGED_LANES |
| Tape | the miniature: 33.3 | mini: runs / n |
| Tape | mibz2 0.5.36, src/open.rs. A run counts once for every 127 rows: 56,386 here, not 51,184 | src/open.rs:2272-2292; src/runs.rs:30, CAP; block: runs.records, runs.all |
| Tour | Six hops | mini: open.tour |
| Tour | Match the letters once more, now only six. | mini: open.links |
| Tour | Six hops instead of 33 steps. | mini: open.tour, walk |
| Tour | A real block: 899,931 rows | block: n |
| Tour | the whole walk, from the text’s first word to its last, in 96 parts | block: parts.hops, parts.order |
| Tour | A line is 11,234 hops. Each part starts at a kept row. In the end the parts are put in the text’s order. mibz2 0.5.36, src/open/out_tail_tour.rs | block: open.hops, over the eight lines of the picture; src/open/out_tail_tour.rs |
| Tour | 1 waits, the others go | the first walker's number |
| Tour | 0 to 89,874 hops, counted | block: parts.hops, open.hops |
| Tour | On the real block, 89,874 hops: twelve walkers take turns on one thread. | block: open.hops; src/open/out_tail_tour.rs |
| Settle | A short word takes a 16-byte copy. The next one covers the spare bytes. | src/open/out_tail_tour.rs:495-520; src/open.rs:3015-3017 |
| Settle | 16 bytes | src/open/out_tail_tour.rs:495-520; src/open.rs:3015-3017 |
| Settle | 7 spare | mini: walk, open.retained; 16 less the first word |
| Settle | The last word is a count: two more of the letter before it. | mini: rle1; open.links |
| Settle | 33 bytes of the block | mini: block |
| Settle | 34 letters of the text | mini: text |
| Settle | the checksum of the letters so far, up to 59c87301 | mini: text; crc, as stored |
| Settle | 33 steps, one after another | mini: walk |
| Settle | 14 joins, then 6 hops | mini: open.steps, open.tour |
| Settle | The same bytes, by another path: 14 joins, then six waits instead of 33. | mini: open.steps, open.tour, walk |
| Work | Miniature: 33 rows | mini: n |
| Work | A real block: 899,931 rows. A long run is 17 or more | block: n, open.limit |
| Work | A real block: 899,931 rows | block: n |
| Work | A real block: of 899,931 rows, 89,874 are kept. | block: n, open.m |
| Work | a table of all rows, four bytes each: 3.6 MB | block: n |
| Work | a table of the kept rows: 0.36 MB | block: open.m |
| Work | 89,874 hops, one for each kept row | block: open.hops |
| Work | 2 to 16 | src/open/out_tail_tour.rs:495-520; src/open.rs:3015-3017 |
| Work | 17 or more | src/open/out_tail_tour.rs:495-520; src/open.rs:3015-3017 |
| Work | 83.0% | block: codes.letter / open.hops |
| Work | 9.5% | block: codes.short / open.hops |
| Work | 7.5% | block: codes.long / open.hops |
| Work | 8.3% | block: code_bytes.letter / n |
| Work | 5.4% | block: code_bytes.short / n |
| Work | 86.3% | block: code_bytes.long / n |
| Work | Most hops write one letter. 7.5% of them write 86% of the text. | block: codes, code_bytes |
| Work | These 320 letters are written 161 times. | block: words[0] |
| Work | 0 to 161 places, counted | block: words[0].at |
| Work | stored once | block: words[0].bands |
| Work | ","type":"string"},"datatype":"external-id"}],"P813":[{"snaktype | block: words[0].text |
| Work | ":"value","property":"P813","datavalue":{"value":{"time":"+2017- | block: words[0].text |
| Work | 09-04T00:00:00Z","timezone":0,"before":0,"after":0,"precision":1 | block: words[0].text |
| Work | 1,"calendarmodel":"http:\/\/www.wikidata.org\/entity\/Q1985727"} | block: words[0].text |
| Work | ,"type":"time"},"datatype":"time"}]},"snaks-order":["P248","P698 | block: words[0].text |
| Work | The whole Wikidata file, four times over | bench: costs.copies |
| Work | mibz2 0.5.33, one thread, i9-10900K. Shares of its time, rounded | bench: costs |
| Work | 21% | bench: costs.share, huffman + mtf |
| Work | 29% | bench: costs.share, pass1 + induction + wiring |
| Work | 26% | bench: costs.share, chase + spelling |
| Work | 20% | bench: costs.share.settle, rle1 + crc |
| Work | 41% the same, whatever the walk | bench: costs.share, huffman + mtf + settle |
| Work | 55% the map, its hops and their words | bench: costs.share, the other five |
| Work | Ten times fewer steps is not ten times faster: building the map takes time, and the rest stays. | block: open.hops / n |
| Lanes | Three ways to call it | a name, not a measurement |
| Lanes | One decoder, three calls. Each waits for something different. | src/read.rs, src/parallel.rs, src/lib.rs |
| Lanes | 1 to 40, as labels | numbers of blocks, and of threads on the axis |
| Lanes | Speeds: Wikidata JSON, packed 18 to 1 | bench: copy_bytes / copy_compressed |
| Lanes | four threads asked for: three workers | bench: readers.threads, readers.stream_workers |
| Lanes | ten threads asked for: mibz2 starts seven workers | bench: readers.threads, readers.stream_workers |
| Lanes | 8 GB/s | the axis |
| Lanes | Lanes: a model, every block alike. Curves: four copies in memory, blocks lent, i9-10900K, pinned up to ten threads | bench: readers |
| Lanes | Lanes: a model, every block alike. Curves: four copies in memory, blocks lent, i9-10900K, pinned up to ten threads. One thread’s limit: 0.5.33 | bench: readers; scanner |
| Lanes | at most 5.8 GB/s | bench: scanner.ceiling |
| Lanes | From eight threads on, the workers wait for that one thread. | bench: readers.stream; scanner.ceiling |
| Lanes | 0.5.36: unchanged | bench: changed.stream_10 |
| Lanes | up to three threads: | src/parallel.rs:700-742, 3209-3211: the map from four threads on |
| Lanes | ten threads | bench: readers.threads |
| Lanes | all ten cores busy | bench: readers.in_memory, readers.in_memory_cores_busy |
| Lanes | With few threads, 0.5.35 still took the stream’s way. | CHANGELOG.md |
| Lanes | 0.5.36: 1.7 to 1.9 times as fast | bench: changed.in_memory |
| Lanes | as 0.5.35, up to three threads | bench: changed.in_memory, its first three |
| Lanes | Lanes: a model, every block alike. Curves: four copies in memory, blocks lent, i9-10900K, pinned up to ten threads. 1.7 to 1.9 times: one copy | bench: readers; changed |
| Lanes | the first two calls: | src/read.rs, src/parallel.rs |
| Lanes | 0 to 204,786 new pages, by ten threads, counted | bench: touch.output_pages |
| Lanes | Four copies, 4 KiB a page, i9-10900K. The small buffers with four threads | bench: touch |
| Lanes | ×1, ×4, ×8: one file of Wikidata JSON, once, four and eight times over. | bench: whole.sizes, copies |
| Lanes | ×1 | bench: whole.sizes, copies of the corpus |
| Lanes | 210 MB decoded | bench: whole.sizes, bytes |
| Lanes | 5.4 GB/s, as before | bench: whole.sizes, before and after |
| Lanes | ×4 | bench: whole.sizes, copies of the corpus |
| Lanes | 839 MB | bench: whole.sizes, bytes |
| Lanes | 6.1 GB/s, as before | bench: whole.sizes, before and after |
| Lanes | ×8 | bench: whole.sizes, copies of the corpus |
| Lanes | 1.68 GB | bench: whole.sizes, bytes |
| Lanes | 3.0 GB/s | bench: whole.sizes, before |
| Lanes | 6.3 GB/s | bench: whole.sizes, after |
| Lanes | The call alone, ten threads, not pinned, i9-10900K. Not the clock of the curves | bench: whole |
| Lanes | 1 GiB of result | bench: whole.limit_bytes; src/placed |
| Lanes | 0.5.35 | CHANGELOG.md |
| Lanes | 0.5.36 | CHANGELOG.md |
| Lanes | Past 1 GiB of result, 0.5.35 had to start again. 0.5.36 does not. | bench: whole; CHANGELOG.md |
| Guide | after 4 MiB of input, | src/read.rs:14, CHUNK |
| Guide | Only on x86-64 Linux, as a rule with eight or more cores, do the second and third search; elsewhere they read in order, like the first. | src/parallel.rs:3565-3747; src/lib.rs:1262 |
| Guide | mibz2 0.5.36 | Cargo.toml of the release |
| Close | mibz2 0.5.36. Texts, counts and speeds come from recorded runs. The lanes are a model. | Cargo.toml of the release; fixtures/ |
