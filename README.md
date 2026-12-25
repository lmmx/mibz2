# mibz2

[![PyPI](https://img.shields.io/pypi/v/mibz2?color=%2300dc00)](https://pypi.org/project/mibz2)
[![crates.io: mibz2](https://img.shields.io/crates/v/mibz2.svg)](https://crates.io/crates/mibz2)
[![docs.rs](https://img.shields.io/docsrs/mibz2)](https://docs.rs/mibz2)
[![Documentation](https://img.shields.io/badge/docs-lmmx.github.io%2Fmibz2-blue)](https://lmmx.github.io/mibz2/)
[![MIT OR Apache-2.0](https://img.shields.io/crates/l/mibz2.svg)](https://github.com/lmmx/mibz2/blob/master/LICENSE-MIT)

A bzip2 decoder built for memory-level parallelism. It is block-parallel like lbzip2.
Within a block, compressible blocks invert straight from move-to-front run records
(`Cells` and `OpenCells`), and all other blocks fall back to a T-vector walked as 32
interleaved chains, keeping many of the walk's cache-missing loads in flight instead of
one.

- Its output is byte for byte libbzip2's, and every block CRC and stream CRC is checked.
- It runs on any x86-64 or aarch64 CPU. Its SIMD kernels (AVX2, PCLMULQDQ) are chosen at
  run time, and each has a portable scalar twin.
- It depends on std only.

It was written in [wikidata-pq](https://github.com/lmmx/wikidata-pq), whose split decodes
the Wikidata dump with it (`WIKIDATA_BZ2_DECODER=native`), and moved here with its history
and journals (`docs/journal/`). It knows nothing of Wikidata. Its name is for "multi-chain
inversion of bzip2".

## Install

```sh
cargo add mibz2     # Rust
pip install mibz2   # Python 3.10+ (abi3 wheels: Linux x86-64 and aarch64, macOS, Windows x64)
```

## What is checked, and when

- **Every block's CRC is checked before any of that block's bytes are returned.** A block
  whose CRC does not match returns none of its bytes: the error comes instead.
- **Each stream's combined CRC is checked at the stream's end.** The bytes of a stream's
  blocks are returned as each block is verified, before the stream's own CRC has been
  read. A streaming caller has the whole stream verified only once a read reaches its end
  without an error; until then what it has read is provisional (in Python,
  `BZ2Reader.verified`).
- **An error says where decoding failed** (`Error { block, bit }`): which block, and the
  bit it starts at. A damaged bit can be found later than where it lies, since the input
  is only known to be wrong once something it encodes fails a check.
- **bzip2 1.0 and later output is decoded** (libbzip2 1.0.8's format). Randomised blocks,
  written only by bzip2 0.9.0 and earlier, are refused with their own error (see
  [Choices](#choices)).

## Python

```python
import mibz2

data = mibz2.decompress(open("file.bz2", "rb").read())  # a whole .bz2, on every CPU
data = mibz2.decompress(compressed, threads=1)           # or on one thread

# a path or a binary file object, decoded as it is read (a buffered binary file)
with mibz2.open("file.bz2") as f:
    for line in f:
        ...
    assert f.raw.verified  # the end was reached and every CRC matched
```

A bad input raises `mibz2.DecodeError` (a `ValueError`): from `decompress`, or from the
read at which it is found.

## Rust

```rust
use std::io::Read;

// a whole .bz2 in memory (its streams one after another): on this thread, or on 4
let data = std::fs::read("file.bz2")?;
let text = mibz2::decode(&data)?;
let same = mibz2::decode_parallel(&data, 4)?;

// several files, one after another: the output's memory is kept from call to call
let mut kept = mibz2::OutputBuffer::new();
for name in ["a.bz2", "b.bz2"] {
    let text: &[u8] = mibz2::decode_parallel_into(&std::fs::read(name)?, 4, &mut kept)?;
}
kept.release(); // or drop it: until then it holds room for the largest output

// any Read, as a Read: on this thread, or block-parallel on 4 worker threads
let mut out = Vec::new();
mibz2::BzReader::new(std::fs::File::open("file.bz2")?).read_to_end(&mut out)?;
mibz2::BzReader::parallel(std::fs::File::open("file.bz2")?, 4).read_to_end(&mut out)?;

// the block boundaries (each block's header and Huffman symbols read, nothing decoded),
// then any range of whole blocks decoded on its own, on any thread: a caller's own
// parallelism, or a sweep over block-aligned segments
for span in mibz2::scan(&data) {
    let span = span?;
    let mut part = Vec::new();
    let range = mibz2::decode_blocks(&data, span.start_bit, span.end_bit, span.level,
                                      mibz2::Kernels::detect(), &mut part)?;
    // range.blocks: each block's (start bit, end bit, CRC); mibz2::combine(...) gives a
    // stream's combined CRC from its blocks'
}
```

| API | what |
|---|---|
| `decode`, `decode_parallel(data, threads)` | a whole .bz2 in memory (on this thread with `bwt::Cells`, or parallel via `StreamDecoder::new`) |
| `decode_parallel_into(data, threads, &mut OutputBuffer)` → `&[u8]` | the same bytes and errors as `decode_parallel`, into memory kept between calls; `OutputBuffer::release()` or its drop gives the memory back |
| `BzReader::new(r)`, `with_kernels(r, kernels)`, `BzReader::parallel(r, threads)`, `parallel_with(r, threads, slots, kernels)`, `parallel_planned(r, plan, slots, kernels)` | a `Read` and `BufRead` adaptor (`fill_buf` lends the current decoded block directly); a bad stream is an `io::Error` (`InvalidData`) wrapping `mibz2::Error` |
| `StreamDecoder::new(threads, slots, kernels)`, `planned(plan, slots, kernels)` | the push form: `write` compressed chunks from one thread (reusing buffers via `spare`), `read` decoded bytes from another, or borrow them a block at a time without a copy with `next_block` (a `BlockGuard` that returns its buffer to the decoder when dropped), `close`, `cancel`; at most `slots` blocks in flight |
| `scan(data)` → `BlockSpan { index, start_bit, end_bit, crc, stream, level }` | block boundaries, without decoding |
| `decode_blocks(data, start_bit, end_bit, level, kernels, out)` → `Range` | a range of whole blocks, each CRC checked; `combine(...)` computes a stream's combined CRC |
| `Error { kind: ErrorKind, block, bit }` | what is wrong with the input, and where |
| `Kernels::detect()`, `Kernels::scalar()`, `restrict(avx2, clmul)`, `unsafe new_unchecked(avx2, clmul)`; `avx2()`, `clmul()` | the SIMD kernels, or the portable ones, or fewer; safe code cannot claim a feature the CPU lacks |
| `bwt::InverseBwt` (`Cells`, `OpenCells`, `LazyCells`, `Segmented`, `Plain`, `Cooperative<K>`), `decode_with::<I>`, `StreamDecoder::with_inverse::<I>` | the inverse-BWT kernel, swappable and timeable as part of the whole decoder (`Cells` is the calling-thread and `< 8`-worker default; `OpenCells` runs from 8 workers; `Segmented` is the multi-chain fallback and `Scratch`'s default parameter) |

**How the threads are spent** (`Plan::for_threads`, the default for `decode_parallel`,
`BzReader::parallel`, `StreamDecoder::new` and Python's `threads`, whose default `None` is every
CPU the process may use):
- **Below 6 physical cores, or where the topology can't be read:** one block a worker thread.
- **Up to 10 threads, each with a physical core of its own:** one block a worker thread.
- **More threads than physical cores, on 8 to 10 of them:** one block a worker, one worker a
  core. The other hardware threads stay idle: on the i9-10900K, workers on a core's second
  hardware thread were slower, not faster.
  - **On the i9-10900K itself:** at 10 threads or more, eight `OpenCells` workers unpinned
    (six at exactly 10 threads, seven at exactly 12), and six at 10 threads when pinned one
    CPU per core, with the window scaled to them; at 4 to 7 threads
    unpinned, the plan's workers also run `OpenCells`. This is the profile measured; another
    CPU, even one of the same shape, keeps the generic plan.
- **Otherwise** (11 or more threads on 11 or more cores, or more threads than cores on 6 or 7
  of them): teams of 2 threads sharing each block, as many as fit the L3.

From 8 workers (`LAZY_FROM_THREADS`), each worker switches from `Cells` to `OpenCells`
(open-return interval-exchange elimination with `LazyCells` fallback), which keeps less
working memory per block when many workers contend for shared L3 cache. The window, the
blocks in flight (`SLOTS_PER_THREAD`, 4 per thread asked for), is scaled to the teams or
trimmed workers the plan runs, and plain workers also cap unread decoded bytes at
`READY_BYTES` (12 MiB).

The output is the same on every plan: only the speed can differ. To choose another plan, pass it
explicitly: `BzReader::parallel_planned(r, plan, slots, kernels)` or
`StreamDecoder::planned(plan, slots, kernels)`, with `Plan::Workers(n)` or
`Plan::Teams { teams: 4, k: 2 }`, say.

**Errors** (`ErrorKind`) cover the following:

- the input: `Empty`, `NotBz2`, `Truncated`, `TrailingData`;
- each of libbzip2's block checks: `BadBlockMagic`, `BadOrigPtr`, `NoSymbols`,
  `BadGroups`, `BadSelectors`, `BadSelector`, `BadCodeLength`, `BadHuffmanCode`,
  `SelectorOverrun`, `RunTooLong`, `BlockTooLong`, `RunUnfinished`;
- `BlockCrc` and `StreamCrc`, with the stored and computed values;
- this decoder's refusals: `Randomised`, `BlockTooLarge`;
- `Io` (from a `BzReader`'s source), `RangeOvershoot`, `Cancelled`, and `Internal`
  (a caught panic: a bug).

The bytes before an error are exactly the stream's up to the bad block.

## Choices

The format is libbzip2 1.0.8's, with every check it makes. Four choices differ from it,
and each has its own error:

- **randomised blocks** (written only by bzip2 0.9.0 and earlier, before 1999) are
  refused;
- **bytes after the last stream** that do not begin another stream are an error. lbzip2
  and bzip2 ignore them. Refusing them means nothing after a stream is ever silently
  dropped;
- an **oversubscribed Huffman code** pointing past the alphabet, where libbzip2 reads a
  stale table entry, is an error;
- a block whose **compressed form passes 64 MiB** is an error. A real block is at most
  about 4.2 MB.

## How it works

- **The scanner.** One thread reads each block's header and Huffman-coded symbols in
  order. This is the one sequential phase: a block's end is known only once they are read.
  It is roughly a tenth of a decode on well-compressed text, more on poorly compressible
  data.
- **The workers.** Each worker finishes a block: move-to-front (emitting run records on
  compressible blocks), the inverse BWT, RLE1 (undone in place on the worker's output
  buffer) and the CRC.
- **The reader** takes the blocks in order.
- **Memory is bounded:** at most `slots` blocks are in flight (`SLOTS_PER_THREAD = 4`
  per thread by default), unread decoded bytes on plain workers are capped at
  `READY_BYTES` (12 MiB), and buffers are reused.
- **The walk:**
  - Compressible blocks invert from run records via `bwt::Cells` (calling thread and `< 8`
    workers) or `bwt::OpenCells` (open-return interval-exchange elimination with
    `LazyCells` fallback, from 8 workers).
  - Every other block falls back to `bwt::Segmented` (`walk_back_room` /
    `walk_segments_room`): 512 pseudo-random rows flagged in the T-vector as segment
    starts, 32 lanes walking segments in lockstep `room`-round passes with prefetching,
    and segments joined in order (blocks under 64 KiB are walked plainly).

  Both routes equal the plain walk on every block, lists of several cycles included.

## Prior work

- **The format and its checks are libbzip2's** (Julian Seward, bzip2 1.0.8,
  `decompress.c`). This decoder follows its decoding rules and makes each of its checks,
  in its terms. Its Huffman decode tables are built as `BZ2_hbCreateDecodeTables` builds
  them, so a stream libbzip2 refuses is refused here too. It is a separate implementation
  in Rust, not a port of libbzip2's code. The tests use libbzip2 itself (the `bzip2`
  crate's bundled 1.0.8) as the oracle.
- **Interleaving several traversals of one BWT inversion** on one thread, so that
  out-of-order execution keeps their loads in flight, is Kärkkäinen, Kempa and Puglisi's
  idea: "Slashing the Time for BWT Inversion", DCC 2012, pp. 99–108.
  - They also use a super-alphabet (an LF² table: two characters a dependent lookup) and
    "Precopy" for repetitive data. Neither is used here.
  - What is particular here is only how the traversals are found in an existing bzip2
    file, which carries no metadata for them: the random starts, the flagged starts, and
    the joining in order.
- **Block-parallel decoding** is lbzip2's (Mikołaj Izdebski) and pbzip2's approach.

## Tests and benchmarks

```sh
cargo test --release      # against libbzip2: the corpora below, crafted and malformed streams
cargo bench               # decode speed on the corpora below
cargo run --release --example fuzz -- 600 1            # a mutation fuzz loop, libbzip2 the oracle
cargo build --profile fuzz --example fuzz              # (with overflow checks and debug assertions)
cargo run --release --example bzcat -- 4 < f.bz2 > f   # the parallel decoder as a command
cargo run --release --example windows -- OUT w.bin...  # blocks found in byte-range windows of a .bz2, checked
```

**On aarch64:** `rustup target add aarch64-unknown-linux-gnu`, then `apt install qemu-user
gcc-aarch64-linux-gnu`, then `cargo test --release --target aarch64-unknown-linux-gnu`
with `--config .cargo/aarch64-qemu.toml` (it sets the linker and the qemu runner).

**The tests' corpora, none of them Wikidata** (`tests/common/mod.rs`, `corpora`), each
compressed by reference bzip2 (libbzip2 1.0.8):

- a text corpus: this crate's own sources and README, repeated;
- random bytes;
- one byte repeated;
- a 7-byte pattern repeated;
- runs of random lengths;
- binary records.

They are decoded by every entry point. Beside them are crafted blocks (random
permutations, lists of several cycles, block-size bounds at every level 1–9) and malformed
streams (truncation at every point, CRC flips, every header and table bit flipped,
oversized runs, trailing data).

## Benchmark disclosure

Historical initial `cargo bench` snapshot (best of 3, decoded MB/s, cycles a byte at the
nominal clock; current release and workstation scaling figures are tracked on the
[benchmarks page](https://lmmx.github.io/mibz2/benchmarks/)). The machine
is a **shared 4-vCPU cloud VM** (`Intel(R) Xeon(R) Processor @ 2.80GHz`, AVX2 and
PCLMULQDQ) with other jobs running, so the figures are indicative only. Between two runs,
libbzip2's own figure on the text corpus moved from 18 to 34 MB/s. Corpora at the default
scale (8–20 MB each), level 9:

| corpus | ratio | libbzip2, 1 thread | mibz2, 1 thread | scalar kernels, 1 thread | plain walk, 1 thread | mibz2, 4 threads |
|---|--:|--:|--:|--:|--:|--:|
| text (sources) | 19.8× | 34 MB/s | 84 MB/s | 66 MB/s | 17 MB/s | 155 MB/s |
| random | 1.1× | 8 | 31 | 28 | 17 | 89 |
| one byte | 392,157× | 347 | 2,029 | 1,034 | 2,372 | 831 |
| pattern (7 bytes) | 17,563× | 139 | 93 | 64 | 210 | 302 |
| runs | 263× | 250 | 1,434 | 594 | 797 | 666 |
| records | 1.0× | 8 | 32 | 27 | 9 | 31 |

What the table shows:

- **Text and random data:** 2.5–4× libbzip2 on one thread.
- **A short pattern repeated** was the one case slower than libbzip2 under the original
  segmented walk (0.67× on one thread), since its walk is cache-resident and prefetchable
  so the segmented bookkeeping only added overhead; current releases choose run-compressed
  inversion per block (`Cells` / `OpenCells`) with `Segmented` fallback.
- **Poorly compressible binary records** do not scale past one thread. The sequential
  Huffman scanner is most of their decode. Random bytes scale 2.9×.
- **Data of near-infinite ratio** (one byte, runs) is bound by copying its output, at
  0.7–2 GB/s.
- On the Wikidata dump's own blocks (its JSON, 12–21×), this decoder is 2.0–2.3× lbzip2
  on one thread (`docs/journal/2026-10-27-bz2-decoder.md`). Against other decoders, on
  the dump's blocks at 4 threads, pbz2 0.2.0 takes 1.06× its time (a tie on the CI slice,
  interleaved: wall 1.00×), and lbzip2, fbz, the `lbzip2` crate and indexed_bzip2 take
  1.46–1.86× (`docs/journal/2026-10-27-bz2-bakeoff.md`).
  These are decoder-level figures; in wikidata-pq's split, end to end, the decoder took
  20% less CPU and 16% less wall time than lbzip2 (lmmx/wikidata-pq#197).

## Working with the agent team

[![Swarm health](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Foverall.json)](https://lmmx.github.io/mibz2/health/) [![CODE RED](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fcode-red.json)](https://lmmx.github.io/mibz2/health/#hl-code-red) [![Incidents](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fincidents.json)](https://lmmx.github.io/mibz2/health/#hl-incidents) [![Flags](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fflags.json)](https://lmmx.github.io/mibz2/health/#hl-flags) [![Workstation supply](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fworkstation.json)](https://lmmx.github.io/mibz2/health/#hl-workstation) [![Convergence](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fconvergence.json)](https://lmmx.github.io/mibz2/health/#hl-convergence) [![Sensate flow](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fflow.json)](https://lmmx.github.io/mibz2/health/#hl-flow) [![Health observed](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Flmmx%2Fmibz2%2Fobservatory%2Fhealth%2Fcurrent%2Fbadges%2Fobserved.json)](https://lmmx.github.io/mibz2/health/)

These badges are the swarm's last observed health ([what they mean](https://lmmx.github.io/mibz2/health/guide/)). An image
can be cached for some minutes, and if observation stopped it would keep its last reading:
check the *health observed* time, or the [live page](https://lmmx.github.io/mibz2/health/), before relying on a colour.

The decoder is worked on through [`frontier/`](frontier/README.md), with standing policies in
[`docs/team/`](docs/team/README.md) and hard invariants in [`CLAUDE.md`](CLAUDE.md). Agents
without a shell (including ChatGPT conversations pointed at this repository) follow
[`CHATGPT.md`](CHATGPT.md) and read the published status page on issue #943.

## Licence

**MIT OR Apache-2.0** (`LICENSE-MIT`, `LICENSE-APACHE`), at the licensee's option.
