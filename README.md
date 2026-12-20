# Benchmark data

Data only, never merged: the input of mibz2's benchmark (`.github/workflows/bench.yml` on
master) that its sources no longer serve. The Benchmark workflow adds to it from master's
runs.

## windows/wikidata-20261019

12 byte-range windows of `wikidata-20261019-all.json.bz2` (103,488,697,311 bytes,
SHA-1 `a05b8b809ab80576da6d838c67138ddf401055e6`, from https://dumps.wikimedia.org/wikidatawiki/entities/20261019/wikidata-20261019-all.json.bz2): Byte-range windows of a dated Wikidata JSON dump (Wikimedia's own bzip2 blocks, CC0): 12 windows of 1 MiB at (2i + 1)/24 of the file. examples/windows.rs keeps each window's whole blocks, their bits untouched, as a stream of its own; the streams one after another are the corpus wikidata.bz2. `wikidata.json` beside
them (the repository's `bench/wikidata.json`) holds each window's offset, length and
SHA-256, and the corpus's SHA-256.

Wikidata's data is CC0.

## prefix/wikidata-20261214

The first 268,435,456 bytes of `wikidata-20261214-all.json.bz2` (104,412,760,500 bytes,
SHA-1 `c93c8fb5d0a8be5faac1dd5dbd1b3db5ccdd5598`, from https://dumps.wikimedia.org/wikidatawiki/entities/20261214/wikidata-20261214-all.json.bz2), as 8 chunks.
The first 256 MiB of a dated Wikidata JSON dump (Wikimedia's own bzip2 blocks, CC0), kept as 8 chunks of 32 MiB. examples/cut.rs keeps the prefix's complete blocks but the last, their bits untouched, as one stream: the corpus wikidata-distinct.bz2, 3,532 different blocks (2.67 GB decoded), where wikidata-x4.bz2 repeats the same 431 blocks four times. lmmx/wikidata-pq#241 cut the same corpus (its slice body) with the same program. `wikidata-distinct.json` beside them (the repository's `bench/wikidata-distinct.json`) holds
each chunk's offset and SHA-256, the prefix's and the corpus's SHA-256, and the corpus's
decoded size and SHA-256.

Wikidata's data is CC0.
