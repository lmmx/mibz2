# The film's traces

Everything a frame shows about data is read from the four files in `fixtures/`. The schema tag is
`mibz2-film/1`. `src/trace.rs` holds the same structure as Rust types; an unknown layout fails to load.

| file | what it is | written by | checked by |
|---|---|---|---|
| `mini.json` | the miniature: `a banana, a banana, a banana!!!!!!`, a long run is 3 rows or more | `make_fixtures.py` | `check_fixtures.py` |
| `loop.json` | the periodic text `bananabananabanana`, same limit | `make_fixtures.py` | `check_fixtures.py` |
| `block.json` | block 1 of the repository's Wikidata corpus, limit 16 as shipped | `make_fixtures.py --corpus` | `check_fixtures.py --corpus` |
| `bench.json` | benchmark figures, recomputed from raw runs on the `evidence` branch | `make_bench.py` | `make_bench.py --check` |

The two small texts are **illustrative**: libbzip2 compressed them and every state follows the shipped rule, but with
a long run from 3 rows on instead of 17. mibz2 itself would not build this map for them: the first has too many runs for
its rows, and in the second every row would be kept. The block is **genuine**: the shipped kernel takes it.

## Conventions

- A **row** is a rotation of the block in sorted order, from 0. `first[r]` and `last[r]` are its first and last
  bytes. Letters are byte values. A word is a list of bytes in reading order.
- `psi[r]` is the row whose last letter is the same letter as `first[r]`; `lf` is its inverse. libbzip2's and
  lbzip2's tables hold `psi[r]` with `last[r]`, so a walk along `psi` from `primary` reads the block forwards.
- A **run** is a longest stretch of equal bytes in `last`. It is long (`strips`) above `limit` rows. Rows of
  short runs, and the primary row, are kept (`retained`, `m` of them, in row order; a row's place there is its rank).
- The **exchange** has `m + n` columns: `m` dock places, then the rows. Each `ribbon` is a group of neighbouring
  columns that leave the upper edge and land on the lower edge together, with the word they carry. `leaves` and
  `lands` list the ribbons in the order of the upper and of the lower edge.

| ribbon `kind` | from | to |
|---|---|---|
| `from-dock` | a kept row's place in the dock | that row's own column |
| `strip` | rows starting with a letter | the long run of that letter |
| `to-dock` | rows starting with a letter | the kept row that ends in it, as a dock place |

## `mini.json`, `loop.json`

| field | meaning |
|---|---|
| `text`, `stream`, `crc`, `stream_crc` | the text; its `.bz2` file in hex, as libbzip2 wrote it; the block's and the file's checksum |
| `n`, `block`, `rle1` | rows; the block's bytes after bzip2's first step; each repeat that step shortened |
| `primary`, `first`, `last`, `psi`, `lf` | as above |
| `walk`, `loops` | the rows in the order of the ordinary walk from `primary`; all cycles of `psi` |
| `alphabet`, `codebooks`, `selectors`, `payload_bits` | letters in use, code lengths per table, table of each group of 50 codes, length of the coded symbols |
| `symbols[]` | one Huffman symbol each: `at` (bit offset), `code`, `table`, `front` (the move-to-front list before it), `name` (`A`, `B`, a place in the list, or `END`), `byte`, and the `rows` rows it writes from `row` |
| `runs[]` | `row`, `width`, `byte` |
| `open.ribbons[]`, `lands`, `leaves` | the exchange before the first join |
| `open.steps[]` | one join each. `into` is the ribbon that lands on the last rows, `out` the one that leaves them; `rows` rows go. `kind`: `equal`, `cut-out` (`out` was wider and is cut), `cut-in` (`into` was wider and is cut), `loop` (they are the same ribbon). `joined` is `into_word` then `out_word`; `tape` is where it was copied, if both had letters |
| `open.final_*`, `open.tape` | what is left: ribbons, widths, words; the tape after the letters' 256 bytes |
| `open.bands[]` | neighbouring dock places with one word: `at`, `width`, `source` (rank of the first), `letter` they arrive by, `word` |
| `open.links[]`, `open.tour[]` | rank to (next rank, band); (rank, band) hop by hop from the primary row |

## `block.json`

Counts, samples, and the whole first exchange, so that the film can replay all 11,215 joins.

| field | meaning |
|---|---|
| `corpus*`, `index`, `first_bit`, `crc`, `primary`, `n`, `out_bytes` | which block this is |
| `codebooks`, `selectors*`, `symbol_count`, `symbols` | the six code tables, 1,795 selectors (first 64), and 30 symbols from number 36 on, across the first change of table |
| `runs`, `open`, `codes`, `code_bytes` | counts. `records` counts a long run once for every 127 rows, as the decoder does. `letter`, `short` (2 to 16 letters) and `long` (17 or more) are the three kinds of word |
| `walk_first`, `walk_new_line`, `walk_new_page` | the ordinary walk's first 240 rows; how often its next 4-byte entry is on another 64-byte line or 4 KiB page |
| `left` | rows left after 0 to 400 four-hundredths of the joins |
| `strips`, `strip_from`, `exchange` | each long run as (row, width, letter), the first row it comes from, and the exchange before the first join |
| `words[]` | four words that are used often: every place they are written to, and how many neighbouring kept rows share them (`bands`, each stored as one word) |
| `parts` | the tour in the shipped decoder's 96 parts: hops of each, and the order in which they are written |

## `bench.json`

Speeds are in GB/s of decoded bytes, 10⁹ to the GB. `bundles` names the raw results on the `evidence` branch that each part
comes from; `make_bench.py` checks their hashes and works the figures out again.

| field | meaning |
|---|---|
| `machine`, `copy_bytes`, `copy_compressed` | the processor; one copy of the corpus, decoded and compressed |
| `readers` | 0.5.36's stream and in-memory readers on `copies` copies, at `threads` 1, 2, 4, 8, 10, 12, 16 and 20. Up to `pinned` threads each has a core of its own; beyond, the system places them. `stream_workers` is how many workers the stream's reader starts |
| `scanner` | what one thread can read of this file's codes (`ceiling`), and the time of reading and of working, whose ratio the lanes use |
| `whole` | `decode_parallel` at `threads` threads on each of `sizes`: `before` is 0.5.35, `after` 0.5.36. `limit_bytes` is where 0.5.35 started again |
| `changed` | new time over old: the stream at ten threads, the in-memory reader at 1 to 4, each on `copies` copies |
| `touch`, `load` | new pages of the result and of a reader's buffers; one dependent load from memory |
| `process` | whole-program times of mibz2 and lbzip2 by thread count. The film does not show them |
| `costs` | the shares of one thread's cycles by stage, with the version they belong to |

## What the checks compare

`check_fixtures.py` does not import the code that wrote the files. It compares

- the text, the block and the checksum with libbz2's decode of the stream in the fixture;
- the rotations, sorted by brute force, with `first`, `last`, `primary` and `psi`;
- **after every join, every column's word and landing place with the first return found by walking** `psi`;
- the bands, links and tour with the block's bytes;
- the block's 19 counts with its row in `research/cost-map/results/block-costs.tsv`, which the repository published
  from the instrumented decoder, and its bytes and words with libbzip2's output for the corpus.

`tests/film.rs` then checks that the film's own replays of the traces end in the recorded states.
