claim: release-0-5-38
by: claude-code
outcome: partial
evidence: git log v0.5.37..b6bdc98f -- src Cargo.toml; bench-recalibrate-0537-r3 registration; Cargo.toml [features] at b6bdc98f

# 0.5.38 is opened, and waits for #4025's merge commit

Owner direction, 25 December 2026: proceed with the focused 0.5.38 release once its normal gates pass.

**What is unreleased.** Two commits touch `src/` or `Cargo.toml` after v0.5.37 (72607217): #3992 (eef547f6) and #3940 (903076de). Neither is an ancestor of the tag. #4025 is the third and is still open.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | waits for #4025's merge commit |
| 2. paired Benchmark against v0.5.37 | waits for the same commit |
| 3. feature retention review | done, below |
| 4. early target evidence | #4025: f6cb63f3 (STOP on text at 2 threads), then ac12f75e (CLEARED). #3940: 645819c3, ACCEPT. #3992: 24622f64, PASS |
| 4. worker-count sweep | required; registered in docs/journal/2026-12-25-recalibration-0538-registration.md |
| 5. i9 preflight | its queue row needs the candidate's SHA |

The three have not been timed together. The sweep, the paired Benchmark and the preflight all run on the merged tree.

**Feature review.** Two features are new since v0.5.37, both from #3940: `front-ranks`, in the default set, and `program-ranks`, which it enables. Both stay, because they are the shipped route, and turning both off builds the earlier one. Every other feature is unchanged, so the review recorded for 0.5.35 stands (docs/journal/2026-12-22-release-0535-published.md). Still proposed for removal, each in its own PR and not in this release: `elim-pair33`, `spell-xmm8`, `atlas-fused-seal-wire`, `atlas-elim-v6c` and `atlas-stack`.

**The accepted CI flag.** Louis accepted `pattern` at 4 threads, 5.4% slower (1.3% to 9.7%, about 1 ms), for #4025 alone at 83eb821b. The release notes must carry it as measured.

**Next:** when #4025 merges, add `candidate_pin` and the preflight row, dispatch the paired Benchmark and signal the sweep.

incidents: none
