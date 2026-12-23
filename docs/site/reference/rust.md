---
description: "The mibz2 Rust crate: decode, decode_parallel, BzReader, StreamDecoder, scan, decode_blocks and Error."
---

# mibz2 (Rust)

The crate's API documentation is on [docs.rs](https://docs.rs/mibz2).

| API | what |
|---|---|
| `decode`, `decode_parallel` | a whole .bz2 in memory (on this thread with `bwt::Cells`, or parallel via `StreamDecoder::new`) |
| `BzReader::new`, `with_kernels`,<br>`parallel`, `parallel_with`,<br>`parallel_planned`,<br>`parallel_in_memory` | a `Read` and `BufRead` adaptor (`fill_buf` lends the current decoded block directly; `parallel_in_memory` takes the whole input in memory and streams the output: see [Which API should I use?](../getting-started/which-api.md)); `parallel` defaults to `SLOTS_PER_THREAD` (4) blocks per thread; a bad stream is an `io::Error` (`InvalidData`) wrapping `mibz2::Error` |
| `StreamDecoder::new`, `planned` | the push form: `write` compressed chunks from one thread (reusing buffers via `spare`), `read` decoded bytes from another, or borrow them a block at a time without a copy with `next_block` (a `BlockGuard` that returns its buffer to the decoder when dropped), `close`, `cancel`; at most `slots` blocks in flight (`Plan::for_threads` chooses workers or cooperative teams) |
| `scan` → `BlockSpan` | block boundaries (`index`, `start_bit`, `end_bit`, `crc`, `stream`, `level`), without decoding |
| `decode_blocks` → `Range`, `combine` | a range of whole blocks, each CRC checked; `combine` computes a stream's combined CRC from its blocks' |
| `Error { kind, block, bit }` | what is wrong with the input (`ErrorKind`), and where |
| `Kernels::detect`, `scalar`,<br>`restrict`, `new_unchecked` | runtime SIMD selection (`avx2()`, `clmul()`), portable fallback, or feature narrowing; safe code cannot claim a feature the CPU lacks |
| `bwt::InverseBwt`,<br>`decode_with::<I>`,<br>`StreamDecoder::with_inverse::<I>` | swappable inverse-BWT kernels: `Cells` (calling-thread and `< 8`-worker default), `OpenCells` (from 8 workers), `LazyCells`, `Segmented` (32-chain fallback and `Scratch` default), `Plain`, and `Cooperative<K>` |

```rust
// the block boundaries (each block's header and Huffman symbols read, nothing decoded),
// then any range of whole blocks decoded on its own, on any thread
let data = std::fs::read("file.bz2")?;
for span in mibz2::scan(&data) {
    let span = span?;
    let mut part = Vec::new();
    let range = mibz2::decode_blocks(&data, span.start_bit, span.end_bit, span.level,
                                      mibz2::Kernels::detect(), &mut part)?;
    // range.blocks: each block's (start bit, end bit, CRC); mibz2::combine(...) gives a
    // stream's combined CRC from its blocks'
}
```
