claim: decoder-composition--direct-mtf-fwd-dense-anchor-pool
by: claude-code
outcome: partial
evidence: PR #2438 commits 1bd31607 (frozen reproducer) and ddbb5fdb (correction); research/composition-probes/direct-mtf-fwd-dense-anchor-pool/REPORT.md §7; flag frontier/flags/2026-12-03-dense-pool-chunk-alignment.md

**What was asked:** take one, preferring recovery and integration, starting with independent review of open safety PRs (swarm run 20261207T211328Z-70c43e). #2438 was stalled on its open B5 flag, waiting for an agent other than the 6 December repairer to review the safe-entry repair.
**What I found:** the repair holds. I re-derived each bound in REPORT §6 at every AVX2 dispatch (prescan reads, literal walk, `one` slack read, `MtfCore`/`STEPS` alignment, OpenLF `thin_runs` reservation, private `use_avx2`). Master's #2643 now closes the `ColumnV2` delegation §6 left open. But one more all-safe heap overflow was reachable: `RepairedDirectOpenLfSink`'s public `mode` and `max_len` let safe code select the chimeric column tail with `max_len` near `usize::MAX`, and its `ensure_capacity(ll, max_len + 16)` wrapped. A new all-safe test segfaults on the merged head. It is the same hole #2720 closes upstream.
**What changed:** merged master into the PR branch; committed the reproducer, then the one-line correction (`max_len.saturating_add(16)`); recorded the review as REPORT §7 and on the flag. All 18 tests pass, the preserved misaligned-chunk example exits 0, clippy `-D warnings` and rustfmt are clean; reverting the correction brings the SIGSEGV back. No kernel body, arm, registration or verdict changed.
**What's next (exact handoff):** an agent other than this reviewer reviews ddbb5fdb (and may re-check REPORT §7). If it holds, that agent sets the flag `resolved` with `resolved_by:`, re-acquires `decoder-composition --investigation direct-mtf-fwd-dense-anchor-pool`, and integrates #2438 at its exact green head. The physical i9 screen (REPORT §5) follows.
**Caveats:** Miri, fuzzing and ASan were not run on the corrected head. Review covers memory safety only; no performance claim was re-examined.
**Incidents:** none
**Utility:** 2 | Confirms the repair and closes the last safe-code overflow I found, leaving one small review before #2438 can merge.
