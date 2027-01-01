# High-expansion and one-worker decoding: review, and one i9 question

Reviewed: `research/high-expansion-short-streams` at 79728a336b, on 0.5.42's source. Its own record is in
[`../high-expansion-short-streams/`](../high-expansion-short-streams/README.md), unchanged. The source
commit of this change carries it with Miri tests added, and is the candidate of `bench-high-expansion-i9`.
Nothing here is an i9 result.

**What changes.** A block that expands to more than twice its inverted size, and to at least 256 KiB, has
its CRC computed from its runs before any byte is delivered, and is then expanded straight into the
caller's buffer. `decode_parallel` at one worker calls `decode`. A single-block input of at most 128 KiB is
decoded on the calling thread.

## Safety (B5)

The reviewer did not write the branch.

- **New `unsafe`:** `apply_repeat_clmul` and `update_repeat_clmul` in `src/crc.rs`. They read and write registers
  only, and are reached only behind `k.clmul`.
- **Extended argument:** `whole::assemble_output` now takes the prefix written by
  `DeferredRle::expand_into_uninit` as initialised. Every step of that function writes `dst[d..d + m]` before it
  adds `m` to `d`, and returns `d`.
- **Miri:** `rle::tests::miri_high_expansion_paths_match_plain` and `whole::b5::miri_deferred_blocks_cross_epochs` run the
  new paths, with and without AVX2 and PCLMULQDQ. Both pass. `miri.yml` picks both up in its
  plain job, and the first in its AVX2 job, by their names.
- **Differential:** 13,629 comparisons with 0.5.42, over eleven ways of calling the library at 1, 2 and 4
  threads, gave the same bytes, and the same error after the same prefix. 11,506 of them ended in an error.
- **Mutations:** a shifted CRC reduction, a dropped run-merging check, a threefold size threshold and a strict
  256 KiB bound are all caught. Removing the early exit of `decode_single_block_if_exact` is not: a later check
  repeats it, so the output is the same.
- **Suite:** 414 library tests and every integration test pass; clippy and fmt are clean.

## What the VM timings do not settle

- `text-256k` is one small block. `decode_parallel` at one worker took 1.072 [1.017, 1.131] of 0.5.42's time on
  a similar file in review, where the branch measured 0.747 at the same size. It is a guard here.
- The branch's 7% loss on one-worker `random` did not repeat in review: 0.994 [0.956, 1.034].
- `runs` at one worker, stream, was 0.70 in review and 0.46 to 0.50 on the branch.

## The run

`bench-high-expansion-i9`: one attempt, 60 paired rounds, eight files at 1 and 10 threads. The rule is
`i9/score.py`'s docstring, and the forecast is in the registration. Wikidata x4 and the lent and in-memory
readers are not timed here; the release preflight times x4.
