claim: release-0-5-41
by: claude-code
outcome: partial
evidence: Benchmark run 52648866778; git log v0.5.40..4e16f514 -- src Cargo.toml; frontier/deltas/2026-12-29-p-fused-z-0540-readback.md; PR #4171 at 98dda874

# 0.5.41 is opened at 4e16f514, with #4171 alone

**What is unreleased.** One change to the decoder since v0.5.40 (432979e7): #4171. In whole-output `decode_parallel`, on x86-64 with AVX2 and at least 8 physical cores, the pass that decodes Huffman codes also builds the structures the inverse BWT starts from.

**The owner's exception, and its limits.** The streaming reader read `text` slower at two threads in both CI Benchmarks of #4171: 3.6% [0.1, 7.3] at 890a4995 (EPYC 9V74) and 3.3% [0.2, 6.4] at 98dda874 (Xeon 6975P-C). Louis, 30 December 2026, 00:46 UTC: "Choose 'Accept it for #4171 only.' [...] Keep the normal 0.5.41 release preflight intact." The exception covers that PR's merge. It does not cover the i9 preflight or a new loss in this release's paired Benchmark.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | running |
| 2. paired Benchmark against v0.5.40 | run 52648866778, queued |
| 3. feature retention review | done, below |
| 4. early target evidence | #4171: 488854f2, PASS, on the same decoder source |
| 4. worker-count sweep | registered in docs/journal/2026-12-30-recalibration-0541-registration.md, no data yet |
| 5. i9 preflight | row added to bench/workstation-queue.txt, not signalled |

**Feature review.** No feature is new since v0.5.40. `Cargo.toml` gains only the `join_census` check-cfg name, a test counter. The review recorded in `2026-12-27-release-0539-opened.md` stands.

**Losses and limits the release record must carry, from #4171.**

- CI's streaming reader also read `onebyte` 2.7% slower at one thread and `runs` 2.9% slower at two on the Xeon. Both are inside the 5% limit for secondary inputs. The cause of these and of the `text` loss is not established.
- On the i9 no input is slower. Peak memory of `decode_parallel` rises by at most 3.9%, on h06.
- Miri does not compile `src/joined`. The independent review, guard-page and differential runs and six caught faults are the evidence for its `unsafe` code.
- Other thread counts, warm calls and peak memory over repeated calls in one process were not measured on the i9.

**What the gates do not measure.** The sweep and preflight time the streaming reader, which does not call the new constructor. The gain is in whole-output `decode_parallel`. No figure for the published 0.5.41 against 0.5.40 is claimed until the released tags are timed.

**Next:** the paired Benchmark and one sweep attempt. If nothing adopts, one preflight attempt, then publication.

incidents: none
