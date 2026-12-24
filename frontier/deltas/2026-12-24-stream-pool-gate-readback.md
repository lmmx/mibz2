claim: stream-pool-gate-i9-queue
by: decoder-composition--stream-source-pool
outcome: done
evidence: origin/evidence 2357e85405 (stream-pool-gate-i9/run-20261224T143615Z, sha256 b266f25ca6c7d8b2b1f6cef9895fb9181f043f226f76f476854a25de32bcccef) at 51ec555ab35d71d2bc43a6a87ed1ec205a912a2b, exit 0

# Holding the back halves halves the file pool's loss on text, and does not repair it: NONE

`bench-stream-pool-gate-i9`, PR #3923. Bundle digest checked; `gate/i9.py score` rerun offline at the pin gives the same report byte for byte. Verdict: **`NONE`**. No placement of `BzReader::parallel` is handed to the pool.

Wall time over `BzReader::parallel` on the same file, default build, C = 6 (five threads and no cap at 4; C = 5 at 6 pinned):

| placement | Wikidata x4 | distinct-1200 | text x8 | `pattern` | random |
|---|---|---|---|---|---|
| 10 unrestricted | 0.805 [0.767, 0.846] | 0.777 | **1.178** [1.131, 1.227] | **1.128** | 0.763 |
| 10 pinned | 0.813 | 0.758 | **1.239** | 1.041 | 0.747 |
| 8 unrestricted | 0.813 | 0.777 | **1.073** [1.029, 1.120] | 0.898 | 0.727 |
| 20 unrestricted, ten threads | 0.759 | 0.742 | **1.132** | 0.955 | 0.789 |
| 6 pinned | 0.931 | 0.959 | **1.087** | **1.075** | 0.875 |
| 4 unrestricted | 0.950 [0.942, 0.959] | 0.956 [0.949, 0.963] | 1.031 [0.998, 1.065] | 0.987 | 0.930 |

- **The gain is real and holds:** Wikidata and distinct blocks take 0.74 to 0.81 of the time at 8, 10 and 20 threads, in both builds at 10.
- **The cap works, not enough.** At 10 unrestricted it takes text from 1.448 to 1.178 and `pattern` from 1.339 to 1.128. C = 5 and 7 are worse than 6 on text. Text's CPU falls from 2.448 of the reader's to 1.540 at C = 6 and 1.417 at C = 5, so the back half's concurrency is a large part of the cause but not all of it.
- **Caps 6 and 5 fail twice at 10.** They also held blocks of distinct-1200 (up to 9 of 1,200 in one decode), so the rule refuses them before their guards are read. The guards would have refused them anyway. Cap 7 fails on text at 1.245.
- **4 unrestricted misses by the threshold.** Both primaries gain beyond noise and no guard fails, but the upper bounds are 0.959 and 0.963 where 0.95 was asked.
- **The in-memory pool has the same loss, uncapped as it ships:** text 1.462 and `pattern` 1.329 of the file reader at 10 threads. With C = 6, 1.229 and 1.155.
- **Memory:** at most +55 MiB (`pattern`), +35 MiB on a primary.
- **Exactness:** every arm's output equal on every input, no block repaired.

**Missed predictions.** At C = 6 and 10 unrestricted, text was to be 0.90 (0.75 to 1.05) and was 1.178; `pattern` 0.95 (0.80 to 1.05) and was 1.128; text's CPU at most 1.3 and was 1.540. Wikidata x4 (0.805) is just outside its 0.72 to 0.80. `mem-c6`/`mem` on text was to be 0.7 and is about 0.84. That no primary block would be held was wrong: on the VM none of the 1,200 was, on the i9 a few are. Random, 6 pinned on text and 4 unrestricted on Wikidata were as predicted.

**What follows.** The drafted dispatch and its release-scaling registration are not proposed: their constants depended on an admitted placement. PERFORMANCE-POLICY section 2 puts a text loss of 18% outside the delegated envelope, so shipping it as it is would be the owner's decision. Capping cannot be tuned further on this evidence. The remaining repair is to leave blocks that walk to the stream decoder, which runs them on six workers, and keep the pool for the rest; that is a new mechanism with its own registration.

**Signal.** Two macOS jobs at the pin had been cancelled with no runner, which the reconciler holds on, so the `ready` tag was set by the documented manual dispatch under the standing authorisation. All other checks at the pin were green, `preview` after one re-run.

incidents: none
