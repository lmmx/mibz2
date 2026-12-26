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

**Whole input, streamed output: `BzReader::parallel_in_memory`.** When the input is already in memory (a `Vec<u8>`, an `Arc<[u8]>`, a memory map) but the output is too large to hold, or you consume it as it arrives, this reader holds only the blocks in flight. With the whole input at hand it can decode out of order on the whole-block pool, and falls back to the streaming reader where that is not the measured choice, byte for byte and error for error the same. Since 0.5.36 the pool also runs at low thread counts: 1 to 5 threads on exactly that many CPUs, one a core, and 2 or 3 threads on 8 or more unrestricted cores. There, in 0.5.38, one Wikidata copy takes 38%, 8% and 10% less time than the streaming reader at 1, 2 and 4 pinned threads on the reference workstation. (In 0.5.36 the lead at 2 threads was 43%; 0.5.37 made the streaming reader itself much faster there.) Text can use more CPU for a smaller gain (11% less time for 57% more CPU at 3 unrestricted threads); use `BzReader::parallel` over a `std::io::Cursor` where CPU matters more.

**Streamed input: `BzReader::parallel`.** For a file, pipe or socket read in order, this is the general reader: `Read` and `BufRead`, at most four blocks per thread in flight. Python's `mibz2.open` is this reader (with `threads=1`, the single-threaded `BzReader::new`).

**Lent blocks: no copy at all.** Both readers lend the current decoded block through `BufRead::fill_buf`: read it, `consume` it, and the buffer goes back to the decoder. The push decoder `StreamDecoder` does the same explicitly: `next_block` returns a `BlockGuard` borrowing one decoded block, and dropping it returns the buffer. Use these when you hash, scan or forward the output and never need it contiguous.

**One thread:** `mibz2::decode` and `BzReader::new` decode on the calling thread.

## Measured throughput

Release 0.5.34 against 0.5.33 on the project's reference workstation (Intel Core i9-10900K, ten unrestricted threads), from the paired release comparison `bench-release-0534-apis` (20 December 2026; bundle `release-0534-apis/run-20261220T205027Z` on the `evidence` branch). Decoded GB/s at the median of 12 paired rounds. Wikidata is a slice of the Wikidata JSON dump (209,700,196 decoded bytes), x4 four copies of it. Text is the benchmark's generated text corpus.

| API | Wikidata x1 | Wikidata x4 | text |
|---|--:|--:|--:|
| `decode_parallel` | 2.81 → 2.88 | 3.14 → 3.16 | 0.37 → 0.38 |
| `BzReader::parallel_in_memory` | 4.74 → 5.22 | 5.65 → 5.67 | 0.69 → 0.67 |
| `BzReader::parallel_in_memory`, lent (`fill_buf`) | 4.99 → 5.43 | 5.74 → 5.95 | 0.70 → 0.69 |
| `BzReader::parallel` | 4.83 → 4.91 | 5.49 → 5.50 | 0.78 → 0.81 |
| `BzReader::parallel`, lent (`fill_buf`) | 4.40 → 4.52 | 4.96 → 5.02 | 0.76 → 0.75 |
| file to file, streaming reader | 0.70 → 0.72 | 0.74 → 0.72 | 0.48 → 0.47 |
| file to file, in-memory reader | 0.70 → 0.71 | 0.73 → 0.73 | 0.44 → 0.43 |
| file to file, `decode_parallel` | 0.64 → 0.65 | 0.67 → 0.68 | 0.25 → 0.25 |

Two notes on reading it:

- `decode_parallel`'s time includes allocating and filling a fresh output buffer the size of the whole output. The readers never pay that cost, because they reuse a few block-sized buffers. If you need the whole output in one `Vec`, the cost is part of the job.
- File to file, writing the output dominates, so all three routes land within a few percent of each other. Choose by memory: the streaming reader holds only the blocks in flight.

In 0.5.34 the in-memory reader's lent form is 2.5% slower on text than in 0.5.33, and file to file through the in-memory reader peaks 10.5 MiB higher on highly repetitive input. Both are accepted trade-offs of its new default route (the CHANGELOG has the details).

## Cargo features

Everything above is the default build. Its default features (`par-fused`, `out-scratch-flat` and the others `Cargo.toml` lists under `default`) are not experimental: they ship, and these numbers measure them. The features whose `Cargo.toml` comment says research or never a default (for example `memory-lever`, `dose`, `retained-ranks`, `spell-inline-long`) stay opt-in. Each is a kernel or route still being measured against the default on the reference workstation. One becomes a default only when it passes the project's performance policy across the benchmark corpora, and until then its behaviour and API may change between releases.
