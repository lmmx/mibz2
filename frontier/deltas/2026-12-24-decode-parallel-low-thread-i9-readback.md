claim: decode-parallel-low-thread-i9-queue
by: decoder-composition--decode-parallel-low-thread-pool
outcome: done
evidence: origin/evidence 5030932c763 (decode-parallel-low-thread/run-20261224T095858Z, sha256 0f6a99ef6cb4d5a9e523ca74759618344137819ce8716adfa329eaa53a77b20a) at 60cb1b75fe68255f605a67f841d1ea45b03bdf99, exit 0

# decode_parallel on few threads: large Wikidata gains at 1 to 3 threads, but the frozen rule admits only unpinned 2

`bench-decode-parallel-low-thread-i9`, PR #3965. Bundle digest checked; `score.py` rerun offline at the pin gives the same report. Verdict: **`ADMIT(u2)`, `WHOLE_POOL_PINNED_TO = none`, `WHOLE_POOL_SHARED_TO = 2`**.

| placement | Wikidata, ms shipped to pool | ratio | x4 | text | rule |
|---|---|---|---|---|---|
| pinned 1 | 404 to 263 | 0.650 | | 0.954 | FAIL: `runs` 1.076 [1.061, 1.091] |
| pinned 2 | 236 to 140 | 0.595 | | 0.893 | pass |
| pinned 3 | 179 to 103 | 0.572 | | 0.962 | pass |
| pinned 4 | 96 to 82 | 0.852 | 0.859 | 0.997 | pass |
| pinned 5 | 84 to 75 | 0.894 | 0.895 | 1.046 | FAIL: text, `small-32` 1.080 |
| unpinned 2 | 194 to 102 | 0.527 | | 0.907 | pass, admitted |
| unpinned 3 | 144 to 83 | 0.579 | | 1.028 | FAIL: text (1.015 [1.007, 1.024] in the aligned build) |
| unpinned 4 | 66 to 76 | 1.141 | 1.185 | 1.023 | FAIL: Wikidata |
| unpinned 5 / 6 / 7 | | 1.303 / 1.393 / 1.382 | 1.404 / 1.471 / 1.478 | 1.151 / 1.080 / 0.957 | FAIL: Wikidata, late error above 2.0 |

- **Why so narrow.** Only an unbroken run from pinned 1 is admitted, so pinned 2 to 4 fall with pinned 1. That failure is 0.16 ms on a 2.1 ms file; unpinned 3's is 0.4 ms on 13 ms.
- **Against the in-memory reader:** within 1% on Wikidata at every admitted or passing placement (0.992 to 1.001). On text it is 9% slower at pinned 4 and unpinned 3.
- **Exactness:** outputs, errors and routes as required in all 4,260 rows; damaged inputs the same at every placement. Late errors take 1.37 to 1.56 times as long at pinned 1 to 5 and unpinned 2 and 3.
- **Memory:** peak RSS on Wikidata is 0.67 to 0.89 of the shipped route's at pinned 1 to 5 and unpinned 2 and 3.
- **Routes left alone:** unchanged on Wikidata (0.993 to 1.008). Their text cells are too noisy to say anything at pinned 10 and unpinned 8 and 10 (intervals up to 0.42 to 2.2); the rule judged `UNCLEAR` on Wikidata only.

**Missed predictions.** Pinned 1 and unpinned 3 were to pass. Wikidata at unpinned 4 to 7 was to be 0.91 to 0.93 and was 1.14 to 1.39. Text was worse than predicted at pinned 3, 4 and 5 and unpinned 3 to 6. Against the reader, text was outside 0.96 to 1.04 at pinned 4 and 5 and unpinned 3. Late errors were cheaper than predicted at pinned 3, 4 and 5 and dearer at unpinned 5 to 7. The causes have not been measured.

**Not settled by this run.** PERFORMANCE-POLICY section 2 judges production admission separately from a frozen experimental verdict, and its limits would accept both small losses: `runs` under rule 3 (between 5% and 10%, with a Wikidata gain of 35% at that thread count) and text under rule 2's envelope. But this registration fixed that the constants are lowered to the admitted range before any production proposal. Proposing pinned 1 to 4 and unpinned 2 and 3 would depart from that, so it is the owner's decision. Unpinned 4 to 7 and pinned 5 are out either way.

**Signal.** The queue row could not signal itself: the site `preview` job had failed because its host never served the page (it passed when re-run), and two macOS jobs had been cancelled with no runner and no steps, which the reconciler holds on. The owner approved the manual `ready` dispatch for this exact pin. #3997 was merged while #3965's checks read `failed` for that preview; a queue-only change waits for no CI, but the failure should have been read first.

incidents: none
