claim: release-0-5-39
by: claude-code
outcome: partial
evidence: git log v0.5.38..2f3ac8b4 -- src Cargo.toml; frontier/deltas/2026-12-26-settled-front-ranks-adopt-readback.md; frontier/deltas/2026-12-26-strip-constructor-lb64-readback.md; Benchmark run 52081695880; Test runs 52066655998 and 52079907412

# 0.5.39 is opened at 2f3ac8b4, with #4027 and #4111 and without #4110

Owner direction, 27 December 2026: do not hold the next release for failed #4110, and bring the recommendation once the accepted changes and the combined physical preflight have cleared. That is not approval to publish. `bench/release-chain.toml` stays unarmed, because an armed chain publishes on a pass.

**What is unreleased.** Three changes to the decoder since v0.5.38 (d89d109f): #4027 (1e842bc1), #4111 (d7c4a073) and #4122 (47946bf9), which only limits a helper to x86-64. #4103 changes comments. The two that affect speed have not been preflighted together.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | Test run 52079907412 has its `rust` job running. Fingerprint and Miri passed at 47946bf9, whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate's; the holder confirms their other inputs before relying on them |
| 2. paired Benchmark against v0.5.38 | run 52081695880, running |
| 3. feature retention review | done, below |
| 4. early target evidence | #4027: cc4476ae, ACCEPT, then one check repaired in `src/runs/ranks.rs` that the i9 has not run. #4111: 91030ed8, PASS |
| 4. worker-count sweep | registered in docs/journal/2026-12-27-recalibration-0539-registration.md, no data yet |
| 5. i9 preflight | row added to bench/workstation-queue.txt, not signalled |

**A failed Test run to account for.** Test failed at 47946bf9 (run 52066655998) in `settle_zero_samples_only_before_the_first_run`, a test of the benchmark harness in `examples/ab.rs`. Another process kept a CPU 0.88 busy, so the harness sampled again. No decoder test failed. The candidate needs its own pass, not this explanation.

**Feature review.** One feature is new since v0.5.38: `settled-ranks`, in the default set. It stays, because it is the shipped route, and turning it off builds 0.5.38's. The review recorded in `2026-12-25-release-0538-opened.md` stands for the rest.

**Losses the release notes must carry, from #4027.** In CI's bench `random` was 1.5% [0.7, 2.3] slower at 1 thread and 2.4% [1.6, 3.4] at 4. Peak memory was up to 6.9% higher on the i9, 6.2 MiB, on distinct blocks at 10 threads. From 8 threads there is no gain in wall time.

**What the gates do not measure.** The preflight times the streaming reader. #4111 acts in whole-output `decode_parallel`, and its i9 run compared it with a base that already had #4027. So no i9 run compares whole-output decoding in this candidate with 0.5.38 itself. The recommendation must say so.

**Next:** one sweep attempt after #4119's and #4113's runs. If nothing adopts, one preflight attempt, then the recommendation to Louis.

incidents: none
