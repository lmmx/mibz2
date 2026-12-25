# Every figure on screen, and its source

Written by `cargo run --release --bin words figures`, which works each one out from the recorded data. A test reads the
pictures of the whole film and fails if a number on screen is not in this table, or one of these is never shown.

`mini`, `loop`, `block` and `bench` are the files in `fixtures/`. A path to a source file is one of mibz2's own, at the
release that is shown.

| scene | on screen | source |
|---|---|---|
| Arrange | +2 | mini: rle1, the count byte |
| Arrange | 0 to 32, as labels | mini: rows, in order |
| Arrange | Our small text: 33 rows | mini: n |
| Square | +2 | mini: rle1, the count byte |
| Square | 0 to 32, as labels | mini: rows, in order |
| Square | Our small text: 33 rows | mini: n |
| Unpack | +2 | mini: rle1, the count byte |
| Unpack | 0 to 32, as labels | mini: rows, in order |
| Unpack | Our small text: 33 rows | mini: n |
| Walk | +2 | mini: rle1, the count byte |
| Walk | 0 to 32, as labels | mini: rows, in order |
| Walk | Our small text: 33 rows | mini: n |
| Wait | +2 | mini: rle1, the count byte |
| Wait | 0 to 32, as labels | mini: rows, in order |
| Wait | Our small text: 33 rows | mini: n |
| Bundle | +2 | mini: rle1, the count byte |
| Bundle | 0 to 32, as labels | mini: rows, in order |
| Bundle | Our small text: 33 rows | mini: n |
| Bundle | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Groups | +2 | mini: rle1, the count byte |
| Groups | 0 to 32, as labels | mini: rows, in order |
| Groups | Our small text: 33 rows | mini: n |
| Shorter | +2 | mini: rle1, the count byte |
| Shorter | 0 to 32, as labels | mini: rows, in order |
| Shorter | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Shorter | Our small text: 33 rows | mini: n, open.limit |
| Return | +2 | mini: rle1, the count byte |
| Return | 0 to 32, as labels | mini: rows, in order |
| Return | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Words | +2 | mini: rle1, the count byte |
| Words | 0 to 32, as labels | mini: rows, in order |
| Words | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Joins | +2 | mini: rle1, the count byte |
| Joins | 0 to 32, as labels | mini: rows, in order |
| Joins | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Expand | +2 | mini: rle1, the count byte |
| Expand | 0 to 32, as labels | mini: rows, in order |
| Expand | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Tape | 0 to 32, as labels | mini: rows, in order |
| Tour | +2 | mini: rle1, the count byte |
| Tour | 0 to 32, as labels | mini: rows, in order |
| Tour | Our small text: 33 rows. A ribbon takes 3 or more | mini: n, open.limit |
| Settle | 0 to 32, as labels | mini: rows, in order |
| Settle | Our small text: 33 rows | mini: n |
| Opening | 1 to 33 steps, counted | mini: walk |
| Opening | 1 to 6 hops, counted | mini: open.tour |
| Arrange | 34 letters | mini: text |
| Arrange | 6 to 4 times, counted | mini: rle1; the bracket lets go of the letters that become a count |
| Arrange | 33 bytes, with the count | mini: block |
| Arrange | , headers and tables: 52 bytes | mini: stream |
| Front | +2 | mini: rle1, the count byte |
| Front | 0 to 6, as labels | mini: alphabet, symbols: places in the list, and how many more |
| Square | row number 14 | mini: primary |
| Square | row number 5 | mini: walk |
| Square | row number 26 | mini: walk |
| Square | 12 of them: which one is ours? | mini: last |
| Groups | 12 together | mini: first |
| Words | 9 characters | mini: walk, open.retained |
| Words | 1 character | mini: open.links, the word of row 2 |
| Unpack | place 1 | mini: codebooks, alphabet |
| Unpack | place 2 | mini: codebooks, alphabet |
| Unpack | place 3 | mini: codebooks, alphabet |
| Unpack | place 4 | mini: codebooks, alphabet |
| Unpack | place 5 | mini: codebooks, alphabet |
| Unpack | place 6 | mini: codebooks, alphabet |
| Unpack | one more | mini: symbols |
| Unpack | two more | mini: symbols |
| Walk | 1 to 33, as labels | mini: walk, the steps taken |
| Wait | A real block: 899,931 rows | block: n |
| Wait | the table: 3.6 MB | block: n, at four bytes a row |
| Wait | one wait: about 60 cycles | bench: load.cycles |
| Wait | Rows: this block's own walk. Cycles: a memory probe, random reads over 4 MiB, i9-10900K | block: walk_first; bench: load.bytes, machine |
| Wait | block 1 | a name, not a measurement |
| Shorter | 3 together | mini: open.strips |
| Shorter | only 2 | mini: last |
| Large | A real block: 899,931 rows | block: n |
| Large | A real block: 899,931 rows. A ribbon takes 17 or more | block: n, open.limit |
| Large | 899,931 rows | block: n |
| Large | 899,931 steps | block: n |
| Large | 89,874 hops | block: open.hops |
| Large | 11,215 joins | block: open.steps |
| Large | the widest one passes over 11,904 rows at once | block: open.removed_max |
| Large | one row in ten keeps its own entry | block: open.m / n |
| Large | nine rows in ten belong to ribbons | block: open.m / n |
| Large | 3 or more | mini: open.limit |
| Large | 17 or more | block: open.limit |
| Large | The longest run in our small text is 6, so it would have none. | mini: open.strips; block: open.limit |
| Gain | 8 | bench: first.threads |
| Gain | 11% | bench: first.ratio |
| Gain | 10 | bench: first.threads |
| Gain | 7% | bench: first.ratio |
| Gain | 12 | bench: first.threads |
| Gain | 8% | bench: first.ratio |
| Gain | 16 | bench: first.threads |
| Gain | 7% | bench: first.ratio |
| Gain | 20 | bench: first.threads |
| Gain | 9% | bench: first.ratio |
| Gain | mibz2 0.5.7 against 0.5.6, i9-10900K. Whole decode, ten paired rounds | bench: first |
| Joins | 0 to 14 joins, counted | mini: open.steps |
| Joins | 33 to 6 steps left, counted | mini: n, less the rows of each of open.steps |
| Joins | 33 bytes, none lost | mini: block; tests/film.rs, replay |
| Joins | 6 paths | mini: open.steps[0].rows |
| Joins | 3 paths | mini: open.steps[2].rows |
| Joins | One join gives six shortcuts. | mini: open.steps[0].rows |
| Tape | 256, 258, 260, 264, 270, 277, 285, 294, 304, 312 | mini: open.steps[].tape, where each copy starts |
| Tape | A real block: 899,931 rows. A ribbon takes 17 or more | block: n, open.limit |
| Tape | this block: 6.3 runs for every 100 rows | block: runs.records / n |
| Tape | 1.6 | src/open.rs:2287, one in 64; 10 and 21 are OPEN_OUTRIGHT and OPEN_BAND, src/open.rs:2213-2214 |
| Tape | in 32 places at once | src/bwt.rs:864, FLAGGED_LANES |
| Tape | our small text: 33.3 | mini: runs / n |
| Tape | mibz2 0.5.36, src/open.rs. A run counts once for every 127 rows: 56,386 here, not 51,184 | src/open.rs:2272-2292; src/runs.rs:30, CAP; block: runs.records, runs.all |
| Tour | A real block: 899,931 rows | block: n |
| Tour | the whole walk, from the text’s first word to its last, in 96 parts | block: parts.hops, parts.order |
| Tour | A line is 11,234 hops. Each part starts at a kept row. In the end the parts are put in the text’s order. mibz2 0.5.36, src/open/out_tail_tour.rs | block: open.hops, over the eight lines of the picture; src/open/out_tail_tour.rs |
| Tour | 1 waits, the others go | the first walker's number |
| Tour | 0 to 89,874 hops, counted | block: parts.hops, open.hops |
| Settle | 16 bytes | src/open/out_tail_tour.rs:495-520; src/open.rs:3015-3017 |
| Settle | 7 spare | mini: walk, open.retained; 16 less the first word |
| Settle | 33 bytes of the block | mini: block |
| Settle | 34 letters of the text | mini: text |
| Settle | 33 steps, one after another | mini: walk |
| Settle | 14 joins, then 6 hops | mini: open.steps, open.tour |
| Work | The whole Wikidata file, four times over | bench: costs.copies |
| Work | mibz2 0.5.33, one thread, i9-10900K. Shares of its time, rounded | bench: costs |
| Work | 21% | bench: costs.share, huffman + mtf |
| Work | 29% | bench: costs.share, pass1 + induction + wiring |
| Work | 26% | bench: costs.share, chase + spelling |
| Work | 20% | bench: costs.share.settle, rle1 + crc |
| Lanes | 1 to 40, as labels | numbers of blocks, and of threads on the axis |
| Lanes | Speeds: Wikidata JSON, packed 18 to 1 | bench: copy_bytes / copy_compressed |
| Lanes | four threads asked for: three workers | bench: readers.threads, readers.stream_workers |
| Lanes | ten threads asked for: mibz2 starts seven workers | bench: readers.threads, readers.stream_workers |
| Lanes | 8 GB/s | the axis |
| Lanes | Lanes: a model, every block alike. Curves: four copies in memory, blocks lent, i9-10900K, pinned up to ten threads | bench: readers |
| Lanes | Lanes: a model, every block alike. Curves: four copies in memory, blocks lent, i9-10900K, pinned up to ten threads. One thread’s limit: 0.5.33 | bench: readers; scanner |
| Lanes | at most 5.8 GB/s | bench: scanner.ceiling |
| Lanes | up to three threads: | src/parallel.rs:700-742, 3209-3211: the map from four threads on |
| Lanes | ten threads | bench: readers.threads |
| Lanes | all ten cores busy | bench: readers.in_memory, readers.in_memory_cores_busy |
| Lanes | On Linux, with an Intel or AMD processor and, as a rule, at least eight cores. | src/parallel.rs:3565-3747; src/lib.rs:1262 |
| Lanes | About 6 GB/s, and nothing until the end. | bench: whole.sizes, four copies, after |
| Lanes | the first two calls: | src/read.rs, src/parallel.rs |
| Lanes | 0 to 204,786 new pages, by ten threads, counted | bench: touch.output_pages |
| Lanes | Four copies, 4 KiB a page, i9-10900K. The small buffers with four threads | bench: touch |
| Guide | after 4 MiB of input, | src/read.rs:14, CHUNK |
| Guide | Only on x86-64 Linux, as a rule with eight or more cores, do the second and third search; elsewhere they read in order, like the first. | src/parallel.rs:3565-3747; src/lib.rs:1262 |
| Guide | mibz2 0.5.36 | Cargo.toml of the release |
| Close | mibz2 0.5.36. Texts, counts and speeds come from recorded runs. The lanes are a model. | Cargo.toml of the release; fixtures/ |
