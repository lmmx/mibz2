# The CI stage table's intervals are about half as wide as its null spread

In one line: on nine CI bench runs whose head and base compile byte-identical decoder source, the main wall table is calibrated (10 of 189 cells flagged, 5.3%). The stage table ("Where a decode's time goes, stage by stage") is not. Between runs, the walk row's paired ratio spreads 2.06% (SD of the log geometric mean) against a mean standard error of 0.85%, and the total spreads 1.20% against 0.57%. Two of the nine runs flag the total, in opposite directions: #1497 −1.9% (−2.9%, −0.9%) and #1505 +1.6% (+1.2%, +2.0%), both from the same source. Read a single run's stage table as about ±2.5% (total) and ±4% (walk) at 95%, not the printed interval.

- **Claim:** `explore` (recurring). Primary evidence only: the sticky `mibz2-bench` comments, `git diff` of the decoder's inputs, and a local build.
- **Strict null:** head and base, as each comment names them, differ in none of `src/`, `examples/`, `benches/`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `rust-toolchain.toml` or `bench/stages.py`. 132 of the 370 PRs carrying a stage table pass this filter on merge base; the nine below are the latest, all bench 3.9.0, 5 rounds × 2 passes, pinned to one CPU.

| PR | head / base | CPU | walk change [95%] | total change [95%] | t (total) |
|---|---|---|---|---|--:|
| #1497 | c35328b / c5c0d71 | EPYC 7763 | −3.5% (−5.4, −1.5) | −1.9% (−2.9, −0.9) | −5.2 |
| #1505 | 65461f6 / e10d799 | EPYC 7763 | +2.5% (+1.3, +3.8) | +1.6% (+1.2, +2.0) | +11.2 |
| #1494 | d0353b5 / e10d799 | EPYC 9V45 | −4.1% (−8.1, +0.0) | −1.8% (−4.5, +0.9) | −1.8 |
| #1467 | 01c3278 / 1ed4278 | EPYC 7763 | −0.1% (−4.4, +4.5) | +0.1% (−2.5, +2.7) | 0.1 |
| #1413 | 90e2fd7 / e26f0f8 | EPYC 7763 | −0.1% (−2.7, +2.7) | −0.1% (−1.6, +1.4) | −0.2 |
| #1367 | dc6cffd / 0b3d231 | EPYC 7763 | +0.5% (−1.0, +2.1) | +1.2% (−0.7, +3.1) | 1.8 |
| #1357 | 87b6a41 / a5b51da | EPYC 7763 | +0.1% (−2.6, +2.8) | +0.1% (−1.7, +2.0) | 0.2 |
| #1346 | d5f52fb / b77913d | EPYC 7763 | −1.2% (−2.9, +0.4) | −0.7% (−1.6, +0.2) | −2.2 |
| #1324 | 334f08c / e23d8c7 | Xeon 6975P | +0.1% (−0.7, +0.9) | +0.5% (−0.8, +2.0) | 1.0 |

- **Overdispersion:** `bench/report.py`'s `ratio_ci` is a t-interval on the logs of 5 paired ratios (4 df), under which the RMS t-statistic is √2 = 1.41. Observed: 2.75 (walk) and 4.28 (total). A t of 11.2 on 4 df has p ≈ 0.0004.
- **Not code layout:** built locally the way CI builds them (head in the checkout, base in a `.base-src` worktree sharing `CARGO_TARGET_DIR`), the two `phases` binaries from one commit have byte-identical `.text` (SHA-256 `d16c9f5e…`, same section addresses; the files differ by 8 bytes outside `.text`, the source path). #1497 and #1505 also compiled the same source (no decoder-input change between c5c0d71 and e10d799) and got opposite signs, so a fixed layout effect cannot be the cause. The extra variance is random per CI run but persistent across that run's rounds for one arm.
- **Mechanism: not settled.** Candidates are anything fixed for a binary file within a run and redrawn between runs: where its text and rodata pages sit in physical memory (page cache), or a slow drift the 5-round alternation (3 one way, 2 the other) leaves uncancelled. A local test (6 A/B pairs of byte-identical copies written fresh with `cat`, against 3 same-file A/A controls, 5 rounds each, Xeon VM pinned to CPU 1) was inconclusive. Here the stage intervals are ±8–11%, 4–5× CI's, and a same-file A/A control flagged +8.3% (+1.1, +16.1). The between-copy spread (2.9% total) sat inside that noise. CI runners are quieter than this container, so the test needs a CI or i9 run.
- **What this changes:** a single CI run's stage-table flag is weak evidence. For the total, |change| < ~2.5% is within the null; for the walk, < ~4%. The main wall table and the open-route diagnostic are unaffected by this reading. Earlier readings that leaned on one stage flag (e.g. the MTF + RLE2 +7.6% in `scanner-a2-fast-build`, well outside this band and reproduced on a second run) are not overturned; smaller single-run stage moves should be re-read with this band.
- **Smallest fixes (not made here; `bench/` is striated):** (a) run stages with an A/A arm (a second copy of base) so each report carries its own null; (b) more rounds with randomised rather than alternating order; or (c) state the empirical null in the table's header beside the "one run in three" note.
