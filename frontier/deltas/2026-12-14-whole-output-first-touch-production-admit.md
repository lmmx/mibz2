claim: whole-output-first-touch-production
by: claude-code
outcome: partial
evidence: owner directions 2026-12-13 (#3257) and 2026-12-14 (#3288), docs/journal/decisions.md; r1 i9 readback #3255 (bundle bench-whole-output-prefault-r1-i9/20261213T193843Z-0a276e1a2ae1, evidence 03d4e49e); B5 review SOUND at 965262f2 (#2902); candidate 0a276e1a2ae1f0aa5fe681b0208c5b857f87f5e1

**What was asked:** carry the exact whole-output first-touch candidate 0a276e1a to production by the shortest ordinary PERFORMANCE-POLICY §1-2 route (§2b, §2d), without re-scoring the frozen r1 verdict.
**What changed:** admitted the production successor `whole-output-first-touch-production` at open (23 of 25 open claims), linked from `decode-parallel-prefault-output` by `successor`. The research claim stays `done`; its production obligation now lives on an acquirable card, which is what `claim` and the result-to-release projection can see (a `done` claim is skipped by both). Its stop test is frozen before the exact-head data: the r1 C5 bundle for the 4 and 10-thread i9 cells, §2d's weighing, CI's paired bench and a paired native `mibz2-whole` / `mibz2-whole-append` run at the exact head, B5 reused for unchanged unsafe code, and no `src/` merge until 0.5.25 is published.
**What's next:** `claim whole-output-first-touch-production`, port 0a276e1a's diff onto master unchanged (it applies cleanly onto post-#3253 master), open the production PR, and merge after 0.5.25's publication.
**Caveats:** CI's paired bench runs the reader arm, not `decode_parallel`, so it can show neutrality elsewhere but not the gain; the gain rests on the r1 i9 bundle, whose two arms shared master 840f6722's decoder.
**Incidents:** none
