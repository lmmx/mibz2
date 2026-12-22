---
description: "Which mibz2 decoding API to use: decode_parallel, the in-memory reader, the streaming reader or lent blocks, with measured throughput for each."
---

# Which API should I use?

mibz2 has four ways to decode on many threads. They produce the same bytes and report the same errors at the same places; they differ in where the input comes from and where the output goes.

| you have | you want | use (Rust) | use (Python) |
|---|---|---|---|
| the whole .bz2 in memory | the whole output in memory | `mibz2::decode_parallel(&data, threads)` | `mibz2.decompress(data)` |
| the whole .bz2 in memory | to process the output as it arrives, in bounded memory | `BzReader::parallel_in_memory(data, threads)` | — |
| a file, pipe or socket | to process the output as it arrives | `BzReader::parallel(reader, threads)` | `mibz2.open(path_or_file)` |
| any of the above | the decoded blocks without a copy | `fill_buf` on either reader, or `StreamDecoder::next_block` | — |

## Recommendations

**Whole input, whole output: `decode_parallel`.** If the compressed file fits in memory and you need all of the decoded bytes at once, this is the fastest route: it decodes blocks on every thread and assembles the output in place, a helper thread first-touching it ahead of the copies. Python's `mibz2.decompress` is this function.

**Whole input, streamed output: `BzReader::parallel_in_memory`.** When the input is already in memory (a `Vec<u8>`, an `Arc<[u8]>`, a memory map) but the output is too large to hold, or you consume it as it arrives, this reader holds only the blocks in flight. With the whole input at hand it can decode out of order on the whole-block pool where enough cores are available, and falls back to the streaming reader elsewhere, byte for byte and error for error the same.

**Streamed input: `BzReader::parallel`.** For a file, pipe or socket read in order, this is the general reader: `Read` and `BufRead`, at most four blocks per thread in flight. Python's `mibz2.open` is this reader (with `threads=1`, the single-threaded `BzReader::new`).

**Lent blocks: no copy at all.** Both readers lend the current decoded block through `BufRead::fill_buf`: read it, `consume` it, and the buffer goes back to the decoder. The push decoder `StreamDecoder` does the same explicitly: `next_block` returns a `BlockGuard` borrowing one decoded block, and dropping it returns the buffer. Use these when you hash, scan or forward the output and never need it contiguous.

**One thread:** `mibz2::decode` and `BzReader::new` decode on the calling thread.

## Measured throughput

Release 0.5.35 against 0.5.34 on the project's reference workstation (Intel Core i9-10900K, ten unrestricted threads), from the paired release comparison `bench-release-0535-apis-r2` (21 December 2026; bundle `release-0535-apis-r2/run-20261221T214003Z` on the `evidence` branch). It measured the release branch before 0.5.35's one later change, 6 instead of 8 streaming workers at exactly 10 threads, which the streaming rows below therefore do not include. Decoded GB/s at the median of 12 paired rounds. Wikidata is a slice of the Wikidata JSON dump (209,700,196 decoded bytes), x4 four copies of it. Text is the benchmark's generated text corpus.

| API | Wikidata x1 | Wikidata x4 | text |
|---|--:|--:|--:|
| `decode_parallel` | 2.87 → 2.99 | 3.21 → 3.26 | 0.38 → 0.38 |
| `BzReader::parallel_in_memory` | 5.26 → 5.44 | 5.80 → 6.02 | 0.65 → 0.69 |
| `BzReader::parallel_in_memory`, lent (`fill_buf`) | 5.38 → 5.87 | 6.01 → 6.39 | 0.70 → 0.68 |
| `BzReader::parallel` | 4.93 → 4.98 | 5.47 → 5.56 | 0.80 → 0.81 |
| `BzReader::parallel`, lent (`fill_buf`) | 4.50 → 4.53 | 5.01 → 5.01 | 0.76 → 0.77 |
| file to file, streaming reader | 0.71 → 0.71 | 0.74 → 0.72 | 0.48 → 0.48 |
| file to file, in-memory reader | 0.70 → 0.69 | 0.73 → 0.72 | 0.42 → 0.42 |
| file to file, `decode_parallel` | 0.64 → 0.64 | 0.67 → 0.68 | 0.26 → 0.26 |

Two notes on reading it:

- `decode_parallel`'s time includes allocating and filling a fresh output buffer the size of the whole output. The readers never pay that cost, because they reuse a few block-sized buffers. If you need the whole output in one `Vec`, the cost is part of the job.
- File to file, writing the output dominates, so all three routes land within a few percent of each other. Choose by memory: the streaming reader holds only the blocks in flight.

No row is slower than 0.5.34 beyond its 95% interval. The in-memory reader gains most (lent 7.3% faster on Wikidata x4); the file-to-file rows are bound by writing the output. The 0.5.34 page's trade-offs (the in-memory reader's lent form 2.5% slower on text, and file to file through it peaking 10.5 MiB higher on highly repetitive input) are those of 0.5.34 against 0.5.33.

## Cargo features

Everything above is the default build. Its default features (`par-fused`, `out-scratch-flat` and the others `Cargo.toml` lists under `default`) are not experimental: they ship, and these numbers measure them. The features whose `Cargo.toml` comment says research or never a default (for example `memory-lever`, `dose`, `retained-ranks`, `spell-inline-long`) stay opt-in. Each is a kernel or route still being measured against the default on the reference workstation. One becomes a default only when it passes the project's performance policy across the benchmark corpora, and until then its behaviour and API may change between releases.
