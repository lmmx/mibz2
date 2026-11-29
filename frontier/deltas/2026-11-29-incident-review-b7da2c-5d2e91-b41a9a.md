claim: none
by: claude-code
outcome: done
evidence: receipts frontier/incidents/review-2026-11-29T113051Z-b7da2c.md, review-2026-11-29T113500Z-5d2e91.md, review-2026-11-29T114356Z-b41a9a.md; new idea claim frontier/claims/brief-names-its-remedies.toml; mutex branch incidents/review-2026-11-29T113051Z-b7da2c

**What was asked:** `take one` in swarm run 20261129T132217Z-5999d2; the three unreviewed protocol-ambiguity incidents `brief` showed.
**What I found:** all three name real, cheap tooling gaps that no live claim carries. 5d2e91 reproduces today: a fresh depth-50 clone's `brief` still prints "Release completion: unknown" with no action, because `_commits_since_tag` never tries the unshallow that `_merge_base` already does. b7da2c's convention (derive the review branch by hand) is unchanged on master. b41a9a's lapsed integration reservation has no re-acquisition route.
**What changed:** one receipt per report, each `tracked`; one idea claim, `brief-names-its-remedies` (P2, `frontier/tools/frontier.py`, `swarm.py`, `incidents/README.md`, tests), whose three parts carry the three remedies with a frozen hermetic-test stop test.
**What's next:** take `brief-names-its-remedies` once admitted; part 1 (unshallow in `_commits_since_tag`) is a few lines and the most valuable, since every cloud sibling clones shallow.
**Caveats:** `tracked` stops the pressure; it certifies no fix.
**Sensed:** lost the claim race for `rle1-2load-random-discriminator`; `input-window-rss-trim` and `segmented-scratch-rss-trim` both show as takeable in `brief` but `claim` refuses them on path overlap with live holds (`src/stream.rs`, `src/parallel.rs`). `brief` listing refusable claims as takeable is a small further friction.
**Incidents:** none
**Utility:** 2 | clears the incident pressure and turns three repeated swarm failures into one bounded claim.
