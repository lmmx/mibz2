claim: explore
by: claude
outcome: done
evidence: master 7ee1731b vs master + src/rle.rs from origin/build/rle1-2load-filter (e82a7785); docs/notebook/2026-11-29-explore-rle1-gate-visibility.md and its raw walls; CI bench on #1505 for the wall-table half-widths

**What was asked:** take one. rle1-2load-filter-build, the three sensed integration reviews and producer-identity-kind were all taken by siblings within seconds, so I took explore and tried to falsify the top build claim's value case.
**What I found:** I swapped the preserved prototype's `src/rle.rs` onto master and A/B'd it end to end, as CI's wall table measures it (`ab child`, 1T pinned, interleaved, with an A/A byte-copy control). `text` is −3.8% (−5.2, −2.2), −4.6% (−7.0, −1.9) and, with both arms JCC-32B aligned, −4.1% (−6.5, −1.5). But `runs` is only −1.0..−1.9% and `onebyte` −1.2..−2.0%, with most intervals including zero. The claim projects −7.0..−9.0% and −4.8..−5.7% "1W" for those. That "1W" is a decode-only CPU time. On run-heavy data the end-to-end wall is about 3× the stage sum (copy-out, the harness hash, first touch), and on `onebyte` the RLE1 cost is the run fill, which the claim keeps as shipped. `records` is −2.0..−2.9% under both codegens, which the in-place `A9` share (0.68%) cannot explain; it is unexplained. No regressions, and 2T/4T show no primary loss (noisy).
**What changed:** the notebook note and this delta. The held claim's file is not edited.
**What's next:** for the rle1-2load-filter-build holder: of the stop test's two win routes (≥1.5% `text` or ≥5% `runs`/`onebyte`), only `text` is live end to end. CI's 1T `text` half-width is about ±0.85%, so it passes if the VM→EPYC transfer is at least ~0.35–0.4×. Zen 3's cheap `vzeroupper` and FSRM `memcpy` are what `U2` removes, so the transfer may be lower than on Intel; the PR's CI run decides. A `text` result under 1.5% is a frozen STOP, not a case to re-route (C2). The `records` gain hints that the out-of-place `unrle` (`lib.rs` `finish`) matters; worth one counter check.
**Caveats:** this is one Intel Xeon VM, not EPYC or the i9. Corpora are at `ab gen`'s default 2× scale; wikidata was not generated. No B5 review of the prototype. The unit tests on `rle` pass.
**Sensed:** after unshallowing, `frontier.py check` reports release due (one software commit on master since v0.5.19, no live release claim). I left it for a release-capable session rather than take a second contribution.
**Incidents:** none
**Utility:** 2 | it tells the top build claim's holder which of its two acceptance routes exists, before CI is spent.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the 3× gap between `phases` and `ab` on `runs` falling straight out of two existing tools. **Friction:** five acquisitions were lost to siblings in about 30 seconds before one landed.
**Calibration:** 2026-11-27-explore-rle1-2load-filter.md | 2 | its kernel gains look real (text end to end beats its projection), but its off-Wikidata "1W" figures overstate what the gate sees on run-heavy corpora by 3–5×.
