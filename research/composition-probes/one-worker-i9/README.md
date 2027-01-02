# One worker, or one short block: decode on the calling thread

**Question.** `decode_parallel` starts a scanner, workers and copiers even at one worker, or for an input with a
single block. Does calling `decode` there shorten it on the i9?

**Answer: LOSS.** One worker takes 0.754 of the time on Wikidata, and a short one-block file at ten takes 0.483. But Wikidata
at ten workers is slower beyond noise, 1.004 [1.001, 1.007], and the rule allows no such loss. The source is not merged. See
[the result](#the-result).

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

## The result

One attempt on the i9 on 2 January, `bench-one-worker-i9/20270102T012523Z-ecd310362e94`, two batches, 3,840 samples, every output hash
right. `readback/verdict.json` is the frozen scorer's output. Wall time of the whole process, candidate over 0.5.42, both layouts pooled:

| file | 1 worker | 10 workers |
|---|---|---|
| **wikidata** | **0.754 [0.747, 0.761]** | **1.004 [1.001, 1.007]** |
| text | 0.994 [0.991, 0.998] | 0.996 [0.990, 1.002] |
| one block of text | 0.637 [0.624, 0.650] | 0.483 [0.480, 0.486] |
| two blocks of text | 0.764 [0.750, 0.779] | 0.999 [0.984, 1.014] |
| runs | 0.464 [0.459, 0.470] | 0.512 [0.505, 0.520] |
| onebyte | 0.446 [0.440, 0.452] | 0.594 [0.581, 0.608] |
| pattern | 0.929 [0.914, 0.945] | 1.013 [0.996, 1.029] |
| **pattern-gen** | **1.095 [1.083, 1.108]** | 1.002 [0.997, 1.008] |
| records | 1.034 [1.026, 1.042] | 1.000 [0.991, 1.009] |
| random | 1.009 [1.003, 1.016] | 0.999 [0.994, 1.004] |

- **The loss.** Wikidata at ten workers is 1.0073 [1.0005, 1.0141] in the default layout and 1.0008 [0.9944, 1.0072] in the other. That
  is about 0.24 ms of 58.6 pooled.
- **Against the forecast.** Wikidata at one worker was forecast at 0.50 to 0.64 and took 0.754, 340 to 260 ms. The time inside
  `decode` was as expected, 234 ms. 0.5.42's was 309 ms, where the forecast used an earlier 402 ms. That difference is not explained.
  `random` was forecast at 0.98 to 1.07 and is inside.
- **Processor time and memory at one worker, Wikidata:** 447 to 263 ms, and 240 to 218 MiB at the peak. No file's peak grew by 1 MiB.
- **`pattern-gen` at one worker** is 4.4 ms slower. The policy would accept that, because Wikidata gains 2.6 times as much there.

**Is the loss real?** The verdict does not depend on it, and the run cannot say. At ten workers Wikidata takes the same route in both
builds, after two added tests of the arguments. `readback/functions.tsv` compares the two builds made on the VM, not the i9's own binaries, which
the bundle does not hold. Apart from `decode_parallel` and the new calls out of it, one decoding function differs in the default layout,
`PageSettlement::settle`, by 16 instructions, and none in the other. The remaining decoding functions match and have moved by 448 bytes. So placement, or that one
function, could explain it. A false loss of this kind was expected in about 6% of attempts. Neither is shown.

**Not recorded:** the i9's vector-instruction counts. `arms.py` checked them and passed, but writes them out only when it refuses. CI's
higher `%ymm` count stays unexplained, and the cause given in its docstring is a guess.
