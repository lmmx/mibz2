claim: release-0-5-31
by: claude
outcome: partial
evidence: Test 49715560062 at 45586f43e0a3cf66bdd892a91f2b68b956e143bc, Test 49680948937 attempts 1 and 2 at the pin, CI and bench in 2026-12-16-release-0-5-31-ci-bench.md

# Test at the 0.5.31 candidate

The Test run on master at the pin 6c86a9648a027c5ef7c033a6648f069cf6577511 (49680948937) was cancelled twice by the master concurrency group ("a higher priority waiting request for Test-refs/heads/master exists"). Attempt 1 stopped in the whole-block pool step and attempt 2 in the sampled-anchor step. Neither was a test failure, and every other job in the run, including pre-commit, typing, scope, python 3.10 to 3.15, ab-recipe-validation and fuzz-smoke, succeeded.

Test 49715560062 was dispatched on branch claude/optimistic-fermi-vg446h, which has its own concurrency group, at 45586f43e0a3cf66bdd892a91f2b68b956e143bc, and every job succeeded, including rust. `git diff` between that commit and the pin over .github, .cargo, .just, Cargo.toml, Cargo.lock, src, Justfile, examples, tests, build.rs, rust-toolchain.toml and python is empty. Only docs, deltas, the workstation queue and bench evidence data differ, so the compiled and tested inputs are identical. Fingerprint 49680948929 and Miri 49680948864 succeeded at the pin itself.
