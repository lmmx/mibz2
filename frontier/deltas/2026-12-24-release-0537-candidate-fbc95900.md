claim: release-0-5-37
by: claude-code
outcome: partial
evidence: candidate fbc959009975b558292b758d7c287ce168fe9512, base 8915673701f3867c67e6155d46f53c3b4095dbf7; paired Benchmark run 51658498283; bench/release_inputs.py on v0.5.36..fbc95900

# 0.5.37 is pinned at fbc95900, with #4028 alone

Owner direction, 24 December 2026: "proceed with the focused 0.5.37 release". #4028 is the only change to `src/`, `Cargo.toml` or `Cargo.lock` since v0.5.36.

| gate (RELEASING section 3) | state when written |
|---|---|
| 1. checks on the candidate | running on the push of fbc959009975b558292b758d7c287ce168fe9512 |
| 2. paired Benchmark against v0.5.36 | running, 51658498283 |
| 3. feature retention review | done, below |
| 4. early target evidence | `bench-low-thread-worker-only-i9` at 79c7d558, the same `src/`: PASS, evidence 416fcbff |
| 4. worker-count sweep | required, since `src/parallel.rs` changed; registered in docs/journal/2026-12-24-recalibration-0537-registration.md |
| 5. i9 preflight | queue row names this candidate; the ready signal is left to the release chain |

**Feature review.** `[features]` is unchanged since v0.5.36, so the review recorded for 0.5.35 stands (docs/journal/2026-12-22-release-0535-published.md, section 3.3). Still proposed for removal, each in its own PR and not in this release: `elim-pair33`, `spell-xmm8`, `atlas-fused-seal-wire`, `atlas-elim-v6c` and `atlas-stack`.

**The CI flag carried in.** #4028's paired bench at 27a44b8a reads `pattern` at 4 threads 5.1% slower (0.6% to 9.8%). Louis accepted that for #4028 alone, with no general exception and no repeat to erase it. The release notes report it as measured. A flag in this release's own paired Benchmark needs its own disposition.

**Next:** read the paired Benchmark and the candidate's checks, read the sweep, then arm the release chain.

incidents: none
