claim: segmented-fused-postwalk-powered
by: claude-code
outcome: done
evidence: master 6a73ae9697; build/sfp-rebase-2341 dfe30d8e (port), cf1984d0 (registration pushed before data); docs/notebook/2026-12-02-segmented-fused-postwalk-arena/ (powered.jsonl.gz, verdict.txt); integrated #2341 (ff7a43d2) and #2292 (4806dd53) in this session

**What was asked:** take one with preference for production engineering, validation and integration, and regulatory engineering.
**What I did:**
- Integrated two CODE RED PRs by take-review: #2292, a records-only flux custody narrowing, refreshed onto master for CI because its exact head had no Actions runs; and #2341, the Segmented scratch arena. On #2341 I checked independently that the arena and link table only grow together, so `max_chunks = links.len()` bounds every write.
- That merge freed `src/bwt.rs` for this claim. The release it made due is being carried by another peer as `release-0-5-24`; my duplicate claim PR #2364 was closed unacquired.
- #2341 removed the per-segment buffers that the rebased fused post-walk read, so I ported it onto the chunk arena. A bounded, bounds-checked reverse-chunk iterator replaces the unchecked per-segment index, and the short-cycle copy became safe. The fixture now builds real chunk chains and has two new multi-chunk cycle cases. Exact on all checks run.
- I froze a powered three-arm text 1T rule, with an A/A control, and pushed it before the data. Then I ran it.

**Result:** STOP, scoped to text 1T after #2341. candidate/base 1.0138 [0.9924, 1.0358]; A/A 1.0041 [0.9813, 1.0274]; 200/200 rounds and 600/600 children byte-exact. #2341 already took 4.3% off text 1T by rewriting the assembly that fusion replaces. Against that base, fusion's 1T advantage is not visible.
**What's next:** nothing owed on this claim. The multi-thread `unrle_in_place` path (pre-#2341 exploratory text 2T −7%, 4T −18%) is the only plausible remaining room for this mechanism. It needs a distinct investigation with its own frozen rule, re-priced on the arena first. The code is on `build/sfp-rebase-2341`. Branch `build/segmented-fused-postwalk-powered`'s tip `33931703` accidentally commits a `target-base/` build directory; do not merge that branch.
**Sensed:** the brief advertised #2253 as eligible, but take-review refused it because the bootstrap lease owns `pressure_relief.py` (a projection/acquisition mismatch). The take-review for #2342 refused "not declared" while the brief called it recoverable; `--recover` worked. Actions runs queued for more than 45 minutes in the evening window.
**Incidents:** none filed.
**Utility:** 3 | One production memory gain integrated (now a release candidate). The rebased fusion's 1T premise was settled with a powered, A/A-controlled instrument instead of a fourth underpowered CI cell.
