claim: release-0-5-40
by: claude-code
outcome: partial
evidence: Benchmark run 52533569223; git log v0.5.39..80350326 -- src Cargo.toml; frontier/deltas/2026-12-29-frame-demand-repeat-readback.md; frontier/deltas/2026-12-29-frame-demand-production.md; PR #4163 at 2e817134

# 0.5.40 is opened at 80350326, with #4163 alone

Louis, 29 December 2026, 13:21 UTC: "I accept the measured 0.7% one-thread Wikidata CI streaming slowdown as a specific exception for PR #4163. [...] Run the normal release preflight and worker-count sweep under the shared i9 lock, with the usual publication gates unchanged. Ship 0.5.40 and publish History if those gates pass."

**What is unreleased.** One change to the decoder since v0.5.39 (5678c94b): #4163, shared scratch frames allocated on first demand in the contiguous decoder.

**The exception, and its limits.** The CI Benchmark at ecb97413 (run 52509754027, Intel 8370C) read the streaming reader 1.0066 [1.0003, 1.0130] on Wikidata at 1 thread. The runs at f22bca48, b1dc417d and 2e817134 (52512145245, 52514487365, 52523001409, all EPYC 7763), with the same default source, read 0.973, 0.988 and 0.997 there and no primary loss. The exception covers that PR. It does not cover the i9 preflight, where a Wikidata loss still blocks publication.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | running |
| 2. paired Benchmark against v0.5.39 | run 52533569223, running |
| 3. feature retention review | done, below |
| 4. early target evidence | #4163: b169c1dc, FRAMES, on the same default source |
| 4. worker-count sweep | registered in docs/journal/2026-12-29-recalibration-0540-registration.md, no data yet |
| 5. i9 preflight | row added to bench/workstation-queue.txt, not signalled |

**Feature review.** No feature is new since v0.5.39 and `Cargo.toml` changes only its version. The review recorded in `2026-12-27-release-0539-opened.md` stands.

**Losses and limits the release record must carry, from #4163.**

- On the i9 `records` is 1.27% slower, 1.0127 [1.0024, 1.0232], inside its 1.5% limit. `runs` is unresolved at 1.016.
- **Tight address space.** Under an 11 MiB limit one worker aborted in three of three trials where master succeeded. Both succeeded at 9, 10 and 12 MiB. A later allocation can fail after the slab is reserved.
- **Repeated calls in one process.** By the fourth call peak memory was 15.6% higher on text at 10 workers (11.96 MiB), 19.4% on text at 4 (10.13 MiB) and 11.4% on random at 10 (2.72 MiB). The slab is at most 48,560,128 bytes a call.

**What the gates do not measure.** The sweep and preflight time the streaming reader, which does not use the pool. The gain is in whole-output `decode_parallel`, measured on the research build. No figure for 0.5.40 against 0.5.39 is claimed until the released tags are timed.

**Next:** the paired Benchmark and one sweep attempt. If nothing adopts, one preflight attempt, then publication.

incidents: none
