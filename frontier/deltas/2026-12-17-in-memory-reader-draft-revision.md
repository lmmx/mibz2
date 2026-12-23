claim: in-memory-reader-one-block-at-a-time
by: claude-code
outcome: partial
evidence: docs/site/blog/2026-12-17-in-memory-reader-one-block-at-a-time.md; frontier/blog/in-memory-reader-one-block-at-a-time.toml; origin/evidence release-scaling/in-memory-20261214T234612Z, -20261215T093304Z, -20261215T144324Z, -20261215T204800Z, -20261216T050543Z, -20261217T041657Z (runs.jsonl); pool-lent-bzreader/run-20261214T210141Z (raw_runs.jsonl); every archive's SHA-256 recomputed equal to its sidecar

**What was asked:** owner instruction (17 December): revise draft #3639 against the exact-head review at 50021ef0 (review 6398172884), keeping the verified memory table; four prose fixes plus matching card edits; normal claim path; no benchmarks, merge or publication.
**What I found:** re-derived from the raw archives, not from the review. Lent medians at 12-20 unpinned threads: Wikidata x1 in-memory 58.9-62.5 MiB against ordinary 40.3-43.6 (+17.4 to +20.8 MiB, ratios 1.410-1.515); x4 96.1-98.1 against 99.1-102.9 (-2.7 to -5.5 MiB, ratios 0.946-0.972), every release 0.5.27-0.5.32. Every 1-thread row has `cpus = "1"`. In the 0.5.27 screen every arm on x1 and on text peaks at 95.9-96.9 MiB; x4 arms at 10-20 threads peak at 126.2-131.8 MiB.
**What changed:** post section 3 (1-thread affinity is "one CPU (CPU 1)", caption), section 5 (absolute peaks beside the ratios; "where the pool runs" removed, the pool runs on both corpora; screen contrast narrowed to why it cannot test the x1 gap and why its x4 figure is not comparable; no cause added), section 6 (the open question is why x1 costs about 20 MiB more; absolute peaks are no longer unknown), a pinned Sources link to the raw archives. Card: `question` correction lines and `unproven` updated to match. Table unchanged. Branch updated with master (clean merge).
**What's next:** an independent participant (not me, not the draft's author) reviews the corrected head on #3639 and records `reviewed_by`; publication remains under ordinary authority as the owner directs. My integration hold is parked with `yield-review`.
**Utility:** 2 (removes two claims the raw evidence contradicts from an outward post)
**Incidents:** none
