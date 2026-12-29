claim: release-0-5-36
by: release-0-5-36
outcome: partial
verdict: published
evidence: [Deploy Release run 51574769635](https://github.com/lmmx/mibz2/actions/runs/51574769635), [tag CI run 51575610259](https://github.com/lmmx/mibz2/actions/runs/51575610259), preflight receipt `receipts/bench-release-preflight/20261224T104444Z-0b845988af98` (bundle `release-preflight/20261224T104449Z.tar.gz` at 0aaab0d8, SHA-256 63100cb428d35b8421a058196afccf97f927d80e370fb54e1549a96b651295dd, checked), sweep receipt `receipts/bench-recalibrate-0535-retuned/20261224T080326Z-8cc3954e253c` (bundle at 89cdb355, SHA-256 6d3768a72b603b91dc0f73dd3dca61dc3e929d3b9f7b7f097e33eb6bfd42b08d, checked)

# 0.5.36 published

Candidate 8cc3954e, with #3910 (the whole-block pool for low-thread in-memory reads) and #3628 (`decode_parallel` decodes large outputs once). The release chain (#3999) signalled one preflight, which came back VALID PASS, then dispatched Deploy Release. It tagged `v0.5.36` and `py-0.5.36` at 89156737. 0.5.36 is on crates.io, on PyPI (five wheels and the sdist, the same set as 0.5.35) and on docs.rs.

- **§3.1 checks on the candidate:** green. The test suite (run 51537457652) passed on its third attempt, after later pushes to master had cancelled two. #3967 stops that happening.
- **§3.2 paired Benchmark:** run 51537713388, no corpus slower at 1, 2 or 4 threads.
- **§3.3 feature review:** nothing new; `Cargo.toml` is unchanged since v0.5.35.
- **§5c sweep at the candidate:** every reference stays at every count and no family is VOID, as predicted. One finding, not adopted by the frozen rule: 4 workers at 6 pinned threads take 0.965 [0.957, 0.973] of 5 workers' time on Wikidata x4, but are slower on text and random. The unpinned 10-thread intervals are about ±4% wide, so that part of the run is weak evidence either way.
- **§3.5 preflight**, streaming reader, pinned, against v0.5.35: no primary regression. Wikidata is 1.0049 at 1 thread, 1.0112 at 2, 1.0031 at 4, 0.9918 [0.9832, 1.0004] at 8, 1.0061 at 10, 0.9798 at 12, 1.0126 at 16 and 1.0034 at 20. Every Wikidata and text interval includes 1.

**What this says about the failed candidate.** 06f2cce2 measured 1.0182 [1.0078, 1.0287] at 8 threads and 8cc3954e measures 0.9918, on the same stream-decoder source. That fits run-to-run variation, which [the attribution](2026-12-24-release-0536-8t-attribution.md) already favoured. It does not rule out code placement, since the code moved again between the two. The first verdict stands as recorded.

**Release notes.** The generated section quoted #3910's figures from 0.5.34's kernels and named text's CPU cost at 4 pinned threads only. The CHANGELOG now gives the repeat on 0.5.35's kernels (5e3238ba, SHA-256 1d2ba2ed) and the CPU cost at 2 and 3 unpinned threads as well.

Open: the four History runs (#4016) and their readback, the section 6a reader review, and the claim close.

incidents: 06f2cce2's preflight was a VALID FAIL and it was retired by owner decision; master pushes cancelled the candidate's test suite twice
