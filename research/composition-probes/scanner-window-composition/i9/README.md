# The window and the pool on the i9: all four combinations

`bench-stream-pool-predict-i9` admitted #3923's reader at 8, 10 and 20 unrestricted threads (#4047).
It reads the first block's header and sends the stream to the whole-block pool or to
`BzReader::parallel`. This run asks what #4025's scanner change does beside it. No gain is assumed
to add to another: each is a paired ratio of its own.

## Why it might matter with the pool

The pool has its own feeder, so the in-place window never runs in it. Two parts of #4025 can
still show: the pool calls `Scanner::next_compact` for a block it does not hold whole, with the new
lookahead, and a stream the header sends to `BzReader::parallel` takes the window as usual.

## Registration (frozen before any i9 data)

- **Programs:** `base` is the master commit named in `../../scanner-input-window/child.sh`, `window`
  this checkout. Both get #3923's source at 5b0a6b66 from `pool.patch`: its `src/`,
  `examples/stream_pool.rs` and `Cargo.toml`, as a merge with that master leaves them.
- **Arms:** `scanner`, `scanner+window`, `pool`, `pool+window`. A `pool` arm is the header's choice
  (`route`), with ten decoding threads when 20 are asked for, as admitted.
- **Cells:** 10, 8 and 20 unrestricted threads; Wikidata x4, 1,200 distinct Wikidata blocks,
  Wikidata x1 and text x8. One decode a process, 12 rounds in a rotated and reversed order after a
  dropped warm-up, 1.5 s apart. About 25 minutes with the builds. Every arm's output is compared on
  every input first, at 10 threads. At 8 and 20 the runner checks lengths and the decoder its CRCs.
- **Judged:** `pool+window` over `pool`, wall time, on Wikidata x4 and the distinct blocks.
  - **LOSS** at a thread count: either is slower beyond noise (its interval lies above 1) and its ratio is above
    1.01. If the pool becomes a
    default there, it must first get master's old lookahead back, or show the loss gone.
  - **GAIN:** either is faster beyond noise and neither is slower beyond noise.
  - **LEVEL:** anything else. #4025 then claims nothing where the pool runs.
- **Reported:** the window on the scanner, the pool alone, both together, and the interaction (the
  window's ratio with the pool over its ratio on the scanner); the same on Wikidata x1 and text;
  peak RSS; medians, and the runs above 1.3 times theirs. #4047 found that a few pool decodes take
  about twice as long, so one such run can widen a pool interval. None is dropped.
- **Invalid:** a missing or repeated run, outputs that differ, a stream sent to the other reader, or
  a block the pool had to repair.

**What it does not decide.** #4025's own adoption is judged only by `bench-scanner-input-window-i9`, on
the current scanner. Nothing here admits the pool.

**Predictions.** `pool+window` over `pool` on both primaries: 1.00 (0.98 to 1.02), so LEVEL at all three
counts. `scanner+window` over `scanner` on Wikidata x4 at 10: 0.96 (0.94 to 0.98). The interaction at 10:
1.04 (1.01 to 1.06). Text x8: 1.00 (0.98 to 1.02) for both window ratios.

`run.sh` builds, runs and scores; `validate.py` is the dry run; `registered.sha256` pins the runner, the
scorer and the patch.
