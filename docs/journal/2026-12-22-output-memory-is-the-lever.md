# The bigger lever is the output's memory (22 December 2026)

**Result.** On one thread, `decode` spends 27% of its time writing finished bytes into memory the
kernel has not supplied yet. On a VM, asking for each block's pages in one call and using the fused
settle takes 7–8% off Wikidata, with no API change. Letting a repeat decode reuse its output memory
takes about 20% off. These are exploratory VM results; nothing here is admitted.

This follows [the Huffman to MTF bound](2026-12-22-huffman-mtf-handoff.md), whose ceiling was under
2%. Files: [research/explorations/single-thread-fused-settle](../../research/explorations/single-thread-fused-settle/README.md).

## 1. The registered idea failed

`decode` inverts a block, reads it again for RLE1, then reads the result for its CRC. Parallel workers
do all three in one pass. The i9 stage counters priced the difference at about 12% of one-thread
decode, and `single-thread-fused-settle` was opened for it on 19 December.

Built in an overlay, it is exact and a **null**: 1.0083 default, 0.9958 JCC-32B on Wikidata, against a
stop line of 0.97. **STOP as registered.**

## 2. Why

All 233 Open blocks took the fused path. The time was somewhere else:

| step, Wikidata ×1 | ms |
|---|--:|
| shipped RLE1, CRC and output write | 102 |
| appending already finished bytes, nothing else | 90 |

The stage called `rle1` is mostly page faults on the fresh output, about 52,000 a decode. The fused
pass still writes that output, so it could not save them. The i9 counters fit this: `rle1` ran at IPC
1.26 and 41% backend bound. They do not separate kernel time, so the i9 share is not known.

## 3. Changing only the memory

One thread, paired against shipped, median of five rotated repeats, default / JCC-32B:

| output memory | shipped settle | fused settle |
|---|--:|--:|
| **Wikidata**, fresh pages | 1 | 0.983 / 0.990 |
| each block's pages in one `MADV_POPULATE_WRITE` | 0.939 / 0.938 | **0.923 / 0.931** |
| memory reused from the last decode | 0.845 / 0.846 | **0.797 / 0.807** |
| **text**, fresh pages | 1 | 0.990 / 0.995 |
| each block's pages in one call | 0.980 / 0.971 | 0.962 / 0.967 |
| memory reused | 0.887 / 0.919 | 0.902 / 0.930 |

Huge pages were 22% slower here, as earlier VM screens of `decode_parallel` found. Text ranges are
wide, up to 1.18.

With pages out of the way the fused settle gains about 5% on Wikidata and nothing on text.

## 4. The sequential reader

`BzReader` already recycles its block buffer. The fused settle was a null there too (1.0061 / 1.0036).
Swapping the finished buffer in instead of copying it gave 0.9806 / 0.9695, faster in 29 of 30 rounds.
That misses the 0.97 line in the default build, so it is not nominated. It is safe Rust and small.

## 5. The same cost at ten threads

The 0.5.35 release gate timed both public routes in one i9 run, Wikidata ×4:

| route | output memory | ms |
|---|---|--:|
| `BzReader::parallel_in_memory`, lent | recycled | 131.35 |
| `decode_parallel` | fresh, contiguous | 256.95 |

The two differ in more than memory, so the 126 ms gap is not all recoverable. An earlier i9 pair put
it at 46 ms (#3437). Two pieces of work already address it and are waiting:

- **Batched page requests in the workers** (#3709): 0.89–0.96 on Wikidata ×4 on a VM. Its i9 recipe is
  written and reviewed. It is blocked by a file reservation held for #3628.
- **A caller-owned output buffer** (#3634, #3653, #3709): 20–29% off repeat decodes on a VM. It needs
  an owner decision on the public API.

## 6. Checks

- `decode`: equal to libbzip2 on Wikidata and six generated corpora, both paths.
- 9,000 mutated files gave the same bytes, or the same error, block and bit position, as the shipped
  path. Repeated with the swap: 9,000 more agree.
- The crate's 325 library tests pass with the fused path on, with and without the swap.
- The populate and reuse arms were timed only. They have no error or low-memory testing.

## 7. Next decisive test

An i9 run at one thread of {shipped, populate + fused} on Wikidata and text. **Continue** at ≤ 0.96 on
Wikidata and ≤ 1.005 on text in both builds; otherwise stop. `populate` needs one `madvise` call, so
it carries a B5 review. It must also fall back cleanly on kernels older than 5.14, which reject it.

The VM's page faults cost more than bare metal's, so expect a smaller gain on the i9.

## Addendum, 22 December 2026: do not read a budget from section 5

The i9's 257 ms `decode_parallel` and 131 ms lent reader are different APIs, and their gap is not
the cost of page provisioning. Matched runs, where only the output's pages differ, are in
[the fresh-output entry](2026-12-22-fresh-output-matched.md). The one-thread production change
proposed here is parked by owner direction until the fresh-buffer i9 result is read.
