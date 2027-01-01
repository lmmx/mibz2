# The in-memory pool with the joined front end: review, repair and one i9 question

Reviewed: `research/inmem-lent-delivery` at a2b337e8, on f08bbb9c (0.5.42's source). It gives the
in-memory pool (`src/pooled/par_fused.rs`) the joined front end that `decode_parallel` has, one
worker generation for scan and decode, and scratch shared on a shelf. Its own record is in
[`research/inmem-lent-delivery/`](../../inmem-lent-delivery/README.md), unchanged.

**Result.** The gain is real on a 4-core VM and survives review. The code as pushed does not: it can
hang, and on some files its memory grows without bound. Both are repaired in c72a380f, which is the
candidate of `bench-inmem-lent-delivery-i9`. Nothing here is an i9 result.

## The two faults in a2b337e8

- **A hang when the input panics.** The thread that finishes the scan last merges the stripes and
  reads the caller's input again (`finish_stripe`, `header_level`) with the pool's lock held. Its
  guard was already disarmed. A panic there left the others waiting for ever: with four threads, an
  `AsRef` that panics at its sixth call hung `parallel_in_memory` and left threads behind. 0.5.42
  returns at all 80 panic points tried. Now the guard is disarmed after the merge, and the reader
  owns its workers before its own stripe, so an unwind joins them.
- **Memory that follows the file's length.** A block that the rank route declines gave its edge buffer to
  the shelf, then grew a new one in `decode_owned`. Nothing took the old one back. On short JSON
  records, resident memory above the input reached 169 MB after 200 blocks and 601 MB after 800, where
  0.5.42 holds 28 to 29 MB. Policy section 2 rule 4 refuses this whatever the speed. It also cost
  time: 6 to 9% slower than 0.5.42 on that file. Repaired: 30 MB after 800 blocks, and level in time.

The library tests passed on a2b337e8 because neither case was in them. Both are now
(`a_panicking_input_never_hangs_the_scan_barrier`, `the_shelf_does_not_grow_with_the_file`), and both
fail on a2b337e8's code.

## What was checked and holds

- **Early drop and failed spawn.** 200 early drops at 1 to 7 workers leave no thread. A failed spawn
  halts and joins; this was read, not provoked.
- **Wake-ups.** `wake_count` counts all claimable places each time, not the change, so a worker
  already signalled but not yet awake cannot cost another its wake-up (read).
- **A refused block is intact.** `take`, which moves the symbols out, is called only once the
  constructor has succeeded, and nothing after that refuses (`run_ranks_with_words`).
- **Errors.** 6,224 damaged files (flips, cuts, damaged headers, false block marks) over four inputs give
  the bytes and error of `BzReader::parallel` (`review/damaged.rs`).
- **Tests.** a2b337e8: 411 library tests pass, the exhaustive
  `room_walk_crafted_permutations` included (158 s on its own, which is why the branch's run timed out).
  c72a380f: 412, without that one, whose code it does not touch. Clippy, fmt and the
  `out-scratch-flat,par-fused` build's pool tests pass.

## The branch's figures

Its ratios recompute from `compare.jsonl`. Three readings of them do not stand:

- **"Flat" memory on Wikidata x4 is the loading.** The probe's peak includes reading the file and copying it
  into an `Arc`: twice 47.4 MB is 90.4 MiB, the 91.5 MiB reported for both arms. With the peak reset after
  loading, x4 goes from 24 to 30 MiB on a2b337e8 and to 26 on c72a380f.
- **The two-block file's 1.34 is not reproduced:** 0.91 and 0.93 here, in 16 paired rounds a layout.
- **The `Read` forecast (+9.3%, 7.40 GB/s) is the model's own misfit.** The model puts 0.5.42 at 114.3 ms
  where 123.8 was measured, and the candidate at 113.3. Against itself it predicts 1 ms.

The lent forecast (8.98 GB/s on x4) is arithmetically sound: 127.5 ms of front-end CPU over ten cores is 12.7
of its 13.2 ms. It assumes that all of that CPU reaches the wall and that nothing else slows.

## VM timings of the repair

4 vCPUs (Xeon, 2.1 GHz, 260 MiB L3), pinned, one process a sample, the two arms interleaved, candidate over
0.5.42, default / JCC32 layout (`review/pair.py`, `review/vm.jsonl`). Memory is above the loaded input, default layout.

| file, 4 threads, lent | wall | MiB |
|---|---|---|
| wikidata-x4 | 0.848 [0.804, 0.895] / 0.864 [0.836, 0.894] | 24.2 to 26.1 |
| wikidata | 0.860 [0.833, 0.888] / 0.860 [0.841, 0.881] | 29.5 to 33.1 |
| wikidata, `Read` | 0.862 [0.845, 0.879] / 0.844 [0.827, 0.861] | 32.9 to 38.1 |
| 431 distinct blocks | 0.861 [0.829, 0.894] / 0.863 [0.839, 0.887] | 79.5 to 91.0 |
| short JSON records | 0.998 [0.961, 1.037] / 0.970 [0.950, 0.990] | 20.3 to 23.1 |
| text | 0.930 [0.865, 0.999] / 0.946 [0.859, 1.041] | 41.9 to 43.6 |
| pattern-gen | 1.022 [0.992, 1.052] / 1.018 [0.953, 1.087] | 37.8 to 37.7 |
| records | 1.013 [0.979, 1.047] / 0.997 [0.921, 1.079] | 28.5 to 27.1 |
| random | 0.993 [0.935, 1.055] / 1.049 [1.015, 1.084] | 24.8 to 26.7 |

At 2 threads Wikidata is 0.839 / 0.836 and no guard is slower beyond noise. Two blocks take 6.1 to 12.8 MiB.
`random` in the JCC32 layout is the one guard slower beyond noise. The intervals use 2.3 standard errors.

## Forecast, frozen before any i9 sample

Wikidata x4, lent, ten threads: **0.88 to 0.94 of 0.5.42's time, 8.4 to 9.0 GB/s**. The fast end is the branch's.
The slow end credits half the saving, about what `bench-stream-critpath-i9` returned of its own forecast.
`Read` is 0.90 to 1.00. The main risk is the generated pattern file, on which that run lost at ten
threads; the in-memory pool already fills the cores there in 0.5.42, so the same loss is not expected.

## The gates

`i9/score.py`'s docstring is the rule: 60 paired rounds in each layout, ten files, 10 and 2 threads, wall and peak
memory in the verdict. `pattern-gen` is the file that lost in `bench-stream-critpath-i9`. `json-x16` is the kind
of file on which memory grew; a2b337e8 would fail on it. A PASS qualifies the in-memory reader only.

One attempt, queued after upigz's 0.1.6 qualification (owner, 1 January 2027).
