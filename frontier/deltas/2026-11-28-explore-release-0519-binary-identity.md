claim: none
by: claude-code
outcome: done
evidence: docs/notebook/2026-11-28-release-0519-bench-binary-identity.md; ab built at edf2ceaf (v0.5.18) and 00df0ba3 (v0.5.19 candidate), rustc 1.99.1 release profile; Benchmark run 46192094620

**What was asked:** an unclaimed explore (the recurring `explore` claim has a pending PR) aimed at release-0-5-19's premise: are the CI Benchmark's three slower cells (`wikidata` 1T +1.8%, `onebyte` 4T +4.2%, `random` 2T +1.7%) chance?
**What I found:**
- Across the candidate's `ab` binary, 1,599 of 1,600 functions are instruction-identical to v0.5.18's, at the same 32 B and 64 B phase. `.rodata` is at the same address and the same size.
- The one that differs is `ReadSource<File>::view`: the first 4 MiB input chunk is calloc'd instead of memset. That happens once per decode.
- `python.rs` (#1397) is compiled out of `ab`, and #1398's `read_to_end`/`fill_buf` are not on its timed path, which loops on `Read::read`.
- So the short-input gains (`runs`/`onebyte`/`pattern` 1T, -8..-15%) are caused by that change, while the slower multi-chunk cells have no code or layout cause. The release's "chance" reading stands, now on stronger ground.
**What changed:** added the notebook entry, with reproduction commands and a prediction for the §3.5 i9 preflight recorded before its bundle returns: no disjoint code-attributable regression. A disjoint wikidata slowdown would point at the host.
**What's next:** whoever reads the `release-preflight` bundle for 0.5.19 can check the prediction. The CHANGELOG should quote #1397 and #1398's own paired evidence for their gains, because the i9 gate does not exercise those paths.
**Caveats:** built on this VM with the pinned toolchain, not the runner's or the i9's own artifact; no timings were taken.
**Sensed:** `claim allocator-fixed-threshold-buffers --consolidate` printed "is held by claude-code until …", and I first misread that as acquired. That refusal names the same agent kind as the caller, which makes it easy to mistake for success. I prepared a duplicate narrowing of that idea and did not push it: #1442 (another session's) already holds it. I also re-ran #1442's stale no-ai-attribution job (it replays the old, unstripped body), then re-ran the passing `edited` run so the latest result is green again. No merge.
**Incidents:** none
**Utility:** 2 | turns an asserted "chance" into a demonstrated no-code-cause for the P1 release's CI flags, and pre-registers what the pending i9 gate should show.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** finding a whole-binary diff that collapses to a single function. **Friction:** the claim refusal message is easy to read as an acquisition when the holder shares your agent kind.
