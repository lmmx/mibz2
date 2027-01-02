claim: release-0-5-43
by: claude-code
outcome: partial
evidence: Benchmark run 53202251939; git log v0.5.42..c83763d5 -- src Cargo.toml; frontier/deltas/2027-01-01-inmem-low-threads.md; PR #4258 at 0c1d6889; PR #4248

# 0.5.43 is opened at c83763d5, with #4258 and #4248

**What is unreleased.** Two changes to `src/` since v0.5.42 (139e39d3):

- #4258: the in-memory reader uses the joined front end at two and three threads, and at three and four pinned one a core. i9 verdict PASS, about 14% less time on Wikidata.
- #4248: reading to the end into a buffer of exactly the decoded size no longer reallocates it, which could abort where memory is limited.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | running |
| 2. paired Benchmark against v0.5.42 | run 53202251939, queued |
| 3. feature retention review | done, below |
| 4. early target evidence | #4258: bench-inmem-low-threads-i9/20270101T192733Z-3cdd79ec3841, PASS |
| 4. worker-count sweep | registered in docs/journal/2027-01-01-recalibration-0543-registration.md, no data yet |
| 5. i9 preflight | row added to bench/workstation-queue.txt, not signalled |
| in-memory reader at ten threads | registered in docs/journal/2027-01-01-release-0543-inmem-registration.md, no data yet |

**The extra comparison.** #4258's run has no cell at ten threads, and its review asked the release to cover them. The preflight times only the streaming reader, so `bench-release-0543-inmem` times the in-memory one against v0.5.42. `bench/release_apis.py` gains `--only` for it; its rule is unchanged.

**Feature review.** `Cargo.toml` is unchanged since v0.5.42, so no feature is new. The review recorded in `2026-12-27-release-0539-opened.md` stands.

**Losses and limits the release record must carry.**

- #4258 has no effect at four unpinned threads and above, or on machines with fewer than 8 physical cores unless the threads are pinned one a core. One machine was timed.
- #4258's peak memory rises by at most 4.8 MiB.
- #4248's CI Benchmark read random data 2.1% [0.8, 3.4] slower at one thread, inside the secondary allowance. That path executes the same number of instructions.

**Not in this release.** #4252, #4244 and #4250 wait for the owner. #4243 and #4233 stay LOSS.

**Next:** the paired Benchmark and one sweep attempt. If nothing adopts, one preflight attempt and one in-memory attempt, then publication.

incidents: none
