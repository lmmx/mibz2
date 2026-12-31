claim: release-0-5-42
by: claude-code
outcome: partial
evidence: Benchmark run 52914275690; git log v0.5.41..970c8c7c -- src Cargo.toml; frontier/deltas/2026-12-31-v0541-c4-readback.md; PR #4187 at 6d2e2dd

# 0.5.42 is opened at 970c8c7c, with #4187 alone

**What is unreleased.** One change to the decoder since v0.5.41 (e2981453): #4187. Whole-output `decode_parallel` spells each block straight into its place in the output, instead of into a buffer that is then copied.

**The text reading left open in #4187's read-back is settled.** The third CI Benchmark (Xeon 8573C, at 737b657a) read the streaming reader slower on `text`: 1.9% [0.4, 3.4] at one thread and 5.3% [0.1, 10.8] at two. PERFORMANCE-POLICY section 2 allows one re-run of a flagged loss. It was fixed as the only one before it ran, and at 6d2e2dd (EPYC 9V74, run 52905389612) it read -0.4% [-1.2, 0.3] and -0.8% [-6.7, 5.5]. Under Callgrind the instruction counts agree to within 0.1%. #4187 merged without an exception. That does not cover a new loss in this release's paired Benchmark.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | running |
| 2. paired Benchmark against v0.5.41 | run 52914275690, queued |
| 3. feature retention review | done, below |
| 4. early target evidence | #4187: 96ccba91, PASS |
| 4. worker-count sweep | registered in docs/journal/2026-12-31-recalibration-0542-registration.md, no data yet |
| 5. i9 preflight | row added to bench/workstation-queue.txt, not signalled |

**Feature review.** `Cargo.toml` is unchanged since v0.5.41, so no feature is new. The review recorded in `2026-12-27-release-0539-opened.md` stands.

**Losses and limits the release record must carry, from #4187.**

- The gain is 2.5% on Wikidata x4, well short of the 6.7% its registration forecast.
- On the i9 no input is slower and peak memory is level. CPU time on `onebyte` rises by 0.7%.
- In the re-run above, the streaming reader's CPU time on `text` at four threads rose by 1.6% [0.2, 3.0], with wall time level.
- The two new Miri tests are not in `miri.yml`'s by-name list.

**What the gates do not measure.** The sweep and preflight time the streaming reader. The gain is in whole-output `decode_parallel`. No figure for the published 0.5.42 against 0.5.41 is claimed until the released tags are timed.

**Next:** the paired Benchmark and one sweep attempt. If nothing adopts, one preflight attempt, then publication.

incidents: none
