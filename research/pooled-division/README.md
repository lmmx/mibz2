# Equal-core whole-block pool: the build and its VM screen

Claim: `pooled-division-equal-cores-i9`. This is the investigation's append-only record. Its
question is the claim's: at the same 10-core budget on the i9-10900K, does a pool of
whole-block workers beat the shipped plan (a serial scanner, OpenCells workers and the reader)
on Wikidata x4 wall, with the guards and peak RSS intact?

## Why this route

The serial scanner takes about 140 ms of the 174.9 ms v0.5.23 reference (Wikidata x4, 839 MB
decoded, pinned 10T), so no worker-side work can take the shipped plan past about 6 GB/s, and
10 GB/s is 83.9 ms ([DECODER.md](../../frontier/DECODER.md)). Prior attempts at removing the
serial scan, and how this differs from each:

- **Pooled scan (#942, KILL, 26 November).** Equal *worker* counts: the control kept its
  scanner core, so moving the scan onto the workers lost below the knee. It also kept a serial
  chain copy and a symbol queue. This arm has no scanner thread, no handover, and is compared
  at equal *cores*, after the forward lanes made the workers cheaper (#1775).
- **Within-block self-synchronisation (dead-ends, STOP):** about 30x redundant decode. Here every
  candidate is a 48-bit block magic, so each block is read once from its exact start; only
  magics inside a block's payload are wasted, and they are rare (none on Wikidata).
- **Whole-stream split (multistream-head-split, STOP on the i9):** independent full decodes and a
  serial append. Here blocks, not streams, are the unit, and delivery overlaps decoding.
- **The research pool (`decoder-composition-capability` V5/V6/V8):** the same shape, but with
  about 100 vendored unreviewed unsafe sites. This build uses production's own kernels inside
  the crate, and the finder is `#![forbid(unsafe_code)]`, so no new unsafe enters.

## The build (`src/pooled.rs`, feature `pooled-division`, never default)

1. A stride-4 finder (the F4 construction from `research/parallel-bitstream-scan`, proof in the
   module header) lists every block magic at any bit offset, in disjoint stripes on the workers.
2. Workers take candidates by an atomic counter, at most `4 x workers` past the block being
   delivered (production's `SLOTS_PER_THREAD`), and decode each with
   `block::read_item_with_scratch` and `decode_owned` on `Scratch<OpenCells>`, recycling
   output buffers the calling thread hands back.
3. The calling thread follows the exact chain: stream header, each block at the bit its
   predecessor ended, the end marker and the stream's combined CRC, the next stream or the
   end of input. The level a candidate was read at (that of the `BZh` just before it) must
   match its stream's.
4. Anything the chain does not accept (a gap, an error, a level mismatch, trailing bytes)
   decodes the input with `decode_parallel(data, threads)` instead, so errors and bytes are
   production's on every input.

`examples/ab.rs` gains `mibz2-pooled` (`threads - 1` workers beside the delivering thread) and
`mibz2-pooled-w` (`threads` workers). Both read the file whole inside the timed region and copy
the bytes through a 4 MiB buffer into the hash, as `drain` does for the production arm, so the
delivery copy is charged to both.

## Attempt 1: exactness and a VM screen (7 December 2026)

Pins: build on `292ee01a` plus this branch's working tree; Rust 1.99.1; a 4-vCPU Intel Xeon @
2.30 GHz cloud VM, unpinned, shared. Exploratory, not target-machine evidence.

- **Exactness** (`data/vm-check.txt`, `pooled_division check`): Wikidata (431 blocks,
  209,700,196 bytes, corpus SHA-256 checked) and eleven guard files, each at 1, 2, 3, 4 and 10
  threads, against `decode_parallel`: **60/60 identical**, bytes or `Error` values. The files:
  3 MB random (level 9), synthetic text at levels 1 and 9, their concatenation as one
  mixed-level multistream file, a tiny runs stream, the multistream file truncated, the same
  with a corrupted payload byte, a stored-CRC bit flip, trailing garbage, an empty file and a
  non-bzip2 file. (The log's final panic is a missing extra path on the command line, after
  the 60 checks.) The finder's unit test checks every bit offset against a bit-by-bit reference
  at 1, 2, 3 and 7 stripes.
- **VM timing** (`data/vm-ab-2-4t.jsonl`, `ab run --rounds 6 --settle 0`, Wikidata, ratios to
  the production `mibz2` arm, paired by round):

  | threads | arm | wall ratio [95% CI] | CPU ratio [95% CI] | peak RSS |
  |---|---|---|---|---|
  | 2 | `mibz2-pooled` | 1.461 [1.213, 1.760] | 0.716 [0.608, 0.843] | 25 vs 55 MB |
  | 2 | `mibz2-pooled-w` | 0.800 [0.687, 0.932] | 0.749 [0.663, 0.845] | 30 vs 55 MB |
  | 4 | `mibz2-pooled` | 0.840 [0.708, 0.998] | 0.729 [0.618, 0.860] | 36 vs 86 MB |
  | 4 | `mibz2-pooled-w` | 0.843 [0.723, 0.984] | 0.836 [0.729, 0.958] | 41 vs 86 MB |

  A second, in-process timer (`data/vm-time-{2,4}t.tsv`, `decode_parallel` against the pool's
  `Vec` output, 9 rotated rounds) agrees in sign: at 4 threads 171-177 ms against 220 ms, with
  0.81-0.84x the process CPU.
- **Reading.** The pool spends about a quarter less CPU than production for the same bytes:
  it has no scanner-to-worker symbol handover, no symbol queue, and a smaller window. With one
  worker fewer than threads it loses at 2 threads, where one worker must do everything; with
  as many workers as threads it wins at both counts on this VM. None of this prices the i9's
  10 physical cores, its L3 or the shipped pinned plan, which is the claim's question.

**Next:** freeze the C6 registration (`registration.md`) against the shipped arm at the
i9's 10T budget, with the guard panel and RSS bars, before any physical data.
