# Fused Segmented post-walk on the chunk arena: powered text 1T STOP

*2 December 2026, claim `segmented-fused-postwalk-powered`. The registration ([registration.md](registration.md)) was frozen and pushed (`build/sfp-rebase-2341` at `cf1984d0`) before any timing.*

## What was tested

#2341 (merged as `ff7a43d2`) replaced the Segmented walk's per-segment buffers with a chunk arena, so #1311's fused reverse + RLE1 + CRC-32 post-walk (rebased as `36539bf2`) no longer compiled. The port (`dfe30d8e` on `build/sfp-rebase-2341`) streams each segment from the arena through a bounded, bounds-checked reverse-chunk iterator. It passes the full suite (312), Miri 5/5, 18/18 libbzip2 parity cells and fuzz-smoke; see [b5-arena-port.md](b5-arena-port.md).

## Result (frozen rule)

Machine: 4-vCPU cloud VM, Intel Xeon @ 2.30 GHz. Corpus `ab gen DIR 4` text (sha256 `dfdb0c7c…`). Binaries: candidate `ab` sha256 `7c9417d2…` (`dfe30d8e`), base and A/A `ab` `8ca82ede…` (master `6a73ae96`). `ab run --arms mibz2,mibz2@ab-base,mibz2@ab-aa --threads 1 --rounds 200 --settle 0.5`. Raw records: [powered.jsonl.gz](powered.jsonl.gz); judge: [judge.py](judge.py); output: [verdict.txt](verdict.txt).

    complete rounds 200; invalid children 0
    candidate/base 1.0138 [0.9924, 1.0358] sd(log) 0.1537
    A/A (aa/base)  1.0041 [0.9813, 1.0274] sd(log) 0.1645
    VERDICT: STOP (candidate/base interval not wholly below 1.000)

The run is valid: every child succeeded with libbzip2's output hash, and the A/A interval holds 1.000. The primary clause fails. The point estimate is 1.4% *slower*, and the interval excludes the −4% that the pre-#2341 runs suggested.

## Reading (scoped)

- This STOP covers text at 1 thread, for this port on master after #2341. #2341 itself made text 1T 4.3% faster on CI's bench by rewriting the assembly that the fused path replaces. The fusion's earlier 1T advantage (`s.ll` materialisation plus a second CRC pass) is not visible against that base on this machine.
- Not measured here: the multi-thread `decode_owned` path, where the exploratory pre-#2341 re-price showed text 2T −7% and 4T −18%, and runs and onebyte. The claim's primary was text 1T. Re-scoping it to those cells after seeing this result would be a relabel, so it is not done. A rescue must be a distinct, justified investigation with its own frozen rule, for example the `unrle_in_place` multi-thread path on the arena.
- The chunk-granular reverse (≤ 512-byte pieces instead of whole segments) may cost something. It was not isolated, and that is not established.

The ported code is preserved on `build/sfp-rebase-2341` (`dfe30d8e`, notebook through `cf1984d0`) and is not merged. No independent B5 review was requested, because nothing is proposed for merge.
