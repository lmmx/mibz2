# One worker, or one short block: decode on the calling thread

**Question.** `decode_parallel` starts a scanner, workers and copiers even at one worker, or for an input with a
single block. Does calling `decode` there shorten it on the i9?

**What changes.** `decode_parallel` calls `decode` at one worker, and for an input of at most 128 KiB that holds at
most one block marker. Nothing else changes, and there is no new `unsafe`. The marker search is the one that
`decode_parallel` already runs on larger inputs. Source: `ca49f7d997`.

**Where it comes from.** `research/high-expansion-short-streams` (79728a336b) carried this together with a run CRC
and a deferred expansion. Those two are held, with their reasons, in
[the successors](../../../docs/journal/2027-01-01-performance-research/successors.md). Three things differ from
that branch:

- Its test for a single block decoded the first block's symbols, and did so again if a second block followed.
  Two and six blocks just under 128 KiB took 1.09 to 1.15 of 0.5.42's time. Counting markers avoids it.
- Its limit on the copier threads at low worker counts is left out. It touches Wikidata at two workers, and no
  measurement supports it.
- Its whole-output assembly change is left out. It makes an existing `set_len` trust a count from new code, so it
  belongs with the deferred expansion.

## Checks

- **Output and errors:** 56,126 comparisons with 0.5.42 on valid and damaged inputs, 47,468 of them ending in an
  error, gave no difference. 40,110 of them were `decode_parallel` at 1, 2 or 4 threads.
- **Tests:** `tests/calling_thread.rs` compares `decode`, `decode_parallel` and the streaming reader on seven
  shapes, whole, cut, and damaged in the header, markers, CRCs and ends. The suite passes.
- **Machine code:** on the VM both sources give the same vector-instruction counts in both layouts (`machine-code.tsv`).
  `arms.py` compares the candidate with 0.5.42 again on each machine that builds them. It first compared both with
  the VM's table, and CI refused that: 0.5.42 itself has 6,255 `%ymm` there and 4,973 on the VM.

## VM timings of the two registered builds

4 vCPUs, 60 rounds, both layouts pooled, candidate over 0.5.42, time inside the call.

| file | workers | ratio |
|---|---|---|
| one block, 54 KB | 1 | 0.659 [0.651, 0.667] |
| one block, 54 KB | 4 | 0.600 [0.594, 0.605] |
| two blocks, 129 KB | 1 | 0.784 [0.774, 0.794] |
| two blocks, 129 KB | 4 | 0.997 [0.986, 1.008] |
| runs, one block | 4 | 0.432 [0.425, 0.439] |
| pattern-gen, 44 blocks | 4 | 0.994 [0.973, 1.016] |
| text | 1 | 0.990 [0.983, 0.997] |
| **random** | 1 | **1.038 [1.031, 1.046]** |

`random` is slower because "one worker" in 0.5.42 is really several threads that overlap. The candidate uses one.
The policy accepts a secondary loss up to 5%, and up to 10% where Wikidata gains at least twice as much at the
same worker count. Either is reported. Wikidata is not in this container. The branch measured 0.583 there at one worker, by the same call to `decode`.

## The run

`bench-one-worker-i9`: one attempt, 48 paired rounds, ten files at 1 and 10 workers. The rule is the docstring of
`i9/score.py`, and the forecast is in the registration.
