claim: release-0-5-38
by: claude-code
outcome: partial
verdict: reader-reviewed
evidence: [History readback](2026-12-26-release-0-5-38-history-readback.md), [#4025's i9 readback](2026-12-25-scanner-input-window-i9-readback.md), CHANGELOG section 0.5.38, #3940, #3992

# 0.5.38 reader review (RELEASING section 6a)

A modest release: three separate gains, no new milestone, and no new post.

- *What's new?* On the i9-10900K, released version against released version: `BzReader::parallel` takes 0.957 of the time on one Wikidata copy at 10 threads and 0.967 at 8. A `decode_parallel` call at 10 threads takes 0.917 on four copies, 6.67 GB/s. Executables decode in 0.78 to 0.83 of the time with `decode_parallel`, measured on #3992 before release.
- *How?* The streaming reader stops copying its compressed input (#4025). Whole-output decoding writes Open's queues straight from the move-to-front stage, so run records and Pass 1 go (#3940). Blocks that use all 256 byte values stay on the vector front (#3992).
- *What does it cost?* CI has `pattern` at 4 threads 5.4% slower on #4025 (1.3% to 9.7%), accepted by Louis for that change alone, and `random` 4.5% slower. The reader at 12 threads is unresolved in release scaling.

| page | disposition |
|---|---|
| Shrinking worker scratch speeds the scanner (28 November) | said the input-window work had not shipped; dated update on the change that has |
| In-memory reader (17 December) | dated update on the narrower lead (#4096) |
| Pass 1; MTF and runs | described the only route; each now says when `decode_parallel` skips Pass 1 |
| The film's page | the three calls' speeds carry 0.5.38's figures beside 0.5.36's |
| Which API should I use? | figures corrected (#4096) |
| When returning the output becomes the bottleneck (22 December) | about fresh memory, which did not change; no change |

incidents: none
